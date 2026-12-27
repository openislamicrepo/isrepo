use std::cmp::Reverse;
use std::str::FromStr;

use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

use crate::{Error, Work};

/// Limits and orders a search. Empty fields do not limit. `category`, `language` and `source`
/// take several values with commas between them; one of them is enough.
#[derive(Debug, Clone, Default)]
pub struct Filter {
    pub category: Option<String>,
    pub language: Option<String>,
    pub author: Option<String>,
    /// ID of an archive, or `oir` for everything in Open Islamic Repo.
    pub source: Option<String>,
    pub title: Option<String>,
    /// Words of the printed edition a text follows: publisher, editor, place or year.
    pub imprint: Option<String>,
    /// Hijri years in which the author died. Works without a known year are left out.
    pub died: Option<Years>,
    /// The same in years of the Common Era.
    pub died_ce: Option<Years>,
    /// Only works with a text that is not raw OCR.
    pub corrected: bool,
    /// Only works with a text on this computer.
    pub saved: bool,
    pub sort: Sort,
}

/// The order of the works found. Works without a known year come last.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Sort {
    /// Best match first; without a query, the order of the catalog.
    #[default]
    Relevance,
    Oldest,
    Newest,
    Title,
    Author,
    Longest,
}

impl Sort {
    pub const NAMES: [(&'static str, Sort); 6] = [
        ("relevance", Sort::Relevance),
        ("oldest", Sort::Oldest),
        ("newest", Sort::Newest),
        ("title", Sort::Title),
        ("author", Sort::Author),
        ("longest", Sort::Longest),
    ];
}

impl FromStr for Sort {
    type Err = Error;

    fn from_str(text: &str) -> Result<Sort, Error> {
        Sort::NAMES.iter().find(|(name, _)| *name == text).map(|(_, sort)| *sort).ok_or_else(|| {
            let known = Sort::NAMES.map(|(name, _)| name).join(", ");
            Error::Invalid(format!("cannot sort by \"{text}\"; there are: {known}"))
        })
    }
}

/// A span of years with both ends in it. `None` leaves an end open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Years {
    pub from: Option<i32>,
    pub to: Option<i32>,
}

impl Years {
    fn hold(&self, year: Option<i32>) -> bool {
        year.is_some_and(|y| self.from.is_none_or(|from| from <= y) && self.to.is_none_or(|to| y <= to))
    }
}

/// `256`, `150-300`, `300-` or `-150`.
impl FromStr for Years {
    type Err = Error;

    fn from_str(text: &str) -> Result<Years, Error> {
        let wrong =
            || Error::Invalid(format!("\"{text}\" is not a span of years; write 256, 150-300, 300- or -150"));
        let plain: String = text.chars().map(|c| if c == '–' { '-' } else { digit(c) }).collect();
        let year = |part: &str| match part.trim() {
            "" => Ok(None),
            part => part.parse::<u16>().map(|y| Some(i32::from(y))).map_err(|_| wrong()),
        };
        let years = match plain.split_once('-') {
            Some((from, to)) => Years { from: year(from)?, to: year(to)? },
            None => Years { from: year(&plain)?, to: year(&plain)? },
        };
        match (years.from, years.to) {
            (None, None) => Err(wrong()),
            (Some(from), Some(to)) if from > to => Err(wrong()),
            _ => Ok(years),
        }
    }
}

/// A word in search form, and for Latin letters what all spellings of it have in common.
struct Word {
    exact: String,
    loose: Option<String>,
}

impl Word {
    /// 2 if the word is the term, 1 if it starts with it, 0 if only another spelling does.
    fn fits(&self, term: &Word) -> Option<u32> {
        if self.exact.starts_with(&term.exact) {
            return Some(1 + u32::from(self.exact == term.exact));
        }
        let (own, other) = (self.loose.as_ref()?, term.loose.as_ref()?);
        (other.len() >= 4 && own.starts_with(other.as_str())).then_some(0)
    }
}

/// Makes Ghazali, Gazzali and Gazali one, or Nawawi and Nevevi: names in Latin letters follow the
/// habits of English, Turkish and scholarly transcription.
fn loose(word: &str) -> Option<String> {
    if !word.bytes().all(|b| b.is_ascii_lowercase()) {
        return None;
    }
    let plain = [("kh", "h"), ("gh", "g"), ("sh", "s"), ("ch", "c"), ("th", "s"), ("dh", "z"), ("ou", "u")]
        .iter()
        .fold(word.to_owned(), |word, (two, one)| word.replace(two, one));
    let mut out = String::with_capacity(plain.len());
    for c in plain.chars() {
        let c = match c {
            'e' => 'a',
            'o' => 'u',
            'j' => 'c',
            'q' => 'k',
            'w' => 'v',
            c => c,
        };
        if !out.ends_with(c) {
            out.push(c);
        }
    }
    Some(out)
}

/// What a work is found by, in search form. Made once for the whole catalog.
pub(crate) struct Keys {
    title: Vec<Word>,
    author: Vec<Word>,
    /// IDs of the work and its editions.
    ids: Vec<String>,
    imprint: Vec<Word>,
    /// Every name with a space on both ends, to find a phrase in.
    names: Vec<String>,
}

impl Keys {
    pub(crate) fn new(work: &Work) -> Keys {
        let titles = || work.title.values().chain(&work.aliases).map(String::as_str);
        let authors = || work.author.values().map(String::as_str);
        let ids = work.sources.iter().filter_map(|e| e.upstream_id.as_deref());
        let notes = work
            .sources
            .iter()
            .filter_map(|e| e.extra.get("edition_note").and_then(serde_json::Value::as_str));
        Keys {
            title: spelled(titles()),
            author: spelled(authors()),
            ids: words([work.slug.as_str(), work.id.as_str()].into_iter().chain(ids)),
            imprint: spelled(notes),
            names: titles().chain(authors()).map(|name| format!(" {} ", fold(name))).collect(),
        }
    }
}

/// A question as people write it: words, `"exact phrases"` and `-words` that must not be there.
struct Query {
    terms: Vec<Word>,
    phrases: Vec<String>,
    without: Vec<String>,
}

impl Query {
    fn new(text: &str) -> Query {
        let mut query = Query { terms: Vec::new(), phrases: Vec::new(), without: Vec::new() };
        for (i, part) in text.split(['"', '“', '”', '«', '»']).enumerate() {
            if i % 2 == 1 {
                let phrase = fold(part);
                if !phrase.is_empty() {
                    query.phrases.push(format!(" {phrase} "));
                }
                continue;
            }
            for word in part.split_whitespace() {
                match word.strip_prefix('-').filter(|rest| rest.starts_with(char::is_alphanumeric)) {
                    Some(rest) => query.without.extend(fold(rest).split_whitespace().map(str::to_owned)),
                    None => query.terms.extend(spelled(std::iter::once(word))),
                }
            }
        }
        query
    }

    /// `None` if the work does not match. Words of the title weigh most, then those of the author.
    fn score(&self, keys: &Keys) -> Option<u32> {
        if self.without.iter().any(|out| keys.title.iter().chain(&keys.author).any(|w| w.exact == *out))
            || !self.phrases.iter().all(|p| keys.names.iter().any(|name| name.contains(p.as_str())))
        {
            return None;
        }
        let best = |words: &[Word], term: &Word, weight: u32| {
            words.iter().filter_map(|w| w.fits(term)).max().map(|f| weight + f)
        };
        self.terms.iter().try_fold(0, |sum, term| {
            // A short number is not looked for inside the IDs: too many hold it.
            let text = &term.exact;
            let short = text.len() < 4 && text.bytes().all(|b| b.is_ascii_digit());
            let id = keys.ids.iter().any(|id| if short { id == text } else { id.starts_with(text.as_str()) });
            let found = best(&keys.title, term, 4).max(best(&keys.author, term, 2)).max(id.then_some(0));
            found.map(|s| sum + s)
        })
    }
}

/// Whether every word of the text is the start of one of the words.
fn starts(text: &Option<String>, words: &[Word]) -> bool {
    text.as_ref().is_none_or(|t| {
        spelled(std::iter::once(t.as_str())).iter().all(|term| words.iter().any(|w| w.fits(term).is_some()))
    })
}

fn one_of(list: &Option<String>, fits: impl Fn(&str) -> bool) -> bool {
    list.as_ref().is_none_or(|l| l.split(',').any(|value| fits(value.trim())))
}

impl Filter {
    fn accepts(&self, work: &Work, keys: &Keys, saved: &impl Fn(&Work) -> bool) -> bool {
        one_of(&self.category, |c| c == work.category)
            && one_of(&self.language, |l| work.languages.iter().any(|own| own == l))
            && one_of(&self.source, |s| match s {
                "oir" => work.is_ours(),
                _ => work.sources.iter().any(|e| e.source_id == s),
            })
            && self.died.is_none_or(|years| years.hold(work.author_death_hijri))
            && self.died_ce.is_none_or(|years| years.hold(work.author_death_ce))
            && starts(&self.author, &keys.author)
            && starts(&self.title, &keys.title)
            && starts(&self.imprint, &keys.imprint)
            && (!self.corrected
                || work.sources.iter().any(|e| {
                    e.layer == "text"
                        && e.extra.get("uncorrected_ocr") != Some(&serde_json::Value::Bool(true))
                }))
            && (!self.saved || saved(work))
    }
}

/// Reduces text to its search form: lower case, no diacritics, unified Arabic, Persian and
/// Ottoman letter variants, no leading Arabic article, punctuation as spaces.
/// For matching only, never for display.
pub fn fold(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    for c in text.nfkd() {
        match c {
            c if is_combining_mark(c) => {}
            'ـ' | '\'' | '’' | '‘' | '`' | 'ʿ' | 'ʾ' | 'ʼ' => {}
            'ٱ' => plain.push('ا'),
            'ى' | 'ی' => plain.push('ي'),
            'ة' => plain.push('ه'),
            'ک' | 'گ' | 'ڭ' => plain.push('ك'),
            'ı' => plain.push('i'),
            '۰'..='۹' | '٠'..='٩' => plain.push(digit(c)),
            c if c.is_alphanumeric() => plain.extend(c.to_lowercase().filter(|c| !is_combining_mark(*c))),
            _ => plain.push(' '),
        }
    }
    let mut out = String::with_capacity(plain.len());
    for word in plain.split_whitespace() {
        let bare = word.strip_prefix("ال").filter(|rest| rest.chars().count() >= 2).unwrap_or(word);
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(bare);
    }
    out
}

/// An Arabic or Persian digit as a Latin one; anything else as it is.
fn digit(c: char) -> char {
    match c {
        '۰'..='۹' | '٠'..='٩' => char::from(b'0' + (c as u32 & 15) as u8),
        _ => c,
    }
}

fn words<'a>(texts: impl Iterator<Item = &'a str>) -> Vec<String> {
    texts.flat_map(|t| fold(t).split_whitespace().map(str::to_owned).collect::<Vec<_>>()).collect()
}

fn spelled<'a>(texts: impl Iterator<Item = &'a str>) -> Vec<Word> {
    words(texts).into_iter().map(|exact| Word { loose: loose(&exact), exact }).collect()
}

/// Every query word must match the start of a word in the title, author, alias or an ID.
/// Title matches come first, then exact words, then catalog order.
pub(crate) fn search<'a>(
    works: &'a [Work],
    keys: &[Keys],
    query: &str,
    filter: &Filter,
    saved: impl Fn(&Work) -> bool,
) -> Vec<&'a Work> {
    let query = Query::new(query);
    let mut hits: Vec<(u32, &Work)> = works
        .iter()
        .zip(keys)
        .filter(|(work, keys)| filter.accepts(work, keys, &saved))
        .filter_map(|(work, keys)| query.score(keys).map(|score| (score, work)))
        .collect();
    let year = |w: &Work| w.author_death_hijri;
    match filter.sort {
        Sort::Relevance => hits.sort_by_key(|(score, _)| Reverse(*score)),
        Sort::Oldest => hits.sort_by_key(|(_, w)| year(w).unwrap_or(i32::MAX)),
        Sort::Newest => hits.sort_by_key(|(_, w)| Reverse(year(w).unwrap_or(i32::MIN))),
        Sort::Title => hits.sort_by_cached_key(|(_, w)| fold(w.title())),
        Sort::Author => hits.sort_by_cached_key(|(_, w)| (fold(w.author()), year(w))),
        Sort::Longest => hits
            .sort_by_key(|(_, w)| Reverse(w.sources.iter().filter_map(|e| e.size_bytes).max().unwrap_or(0))),
    }
    hits.into_iter().map(|(_, w)| w).collect()
}

#[cfg(test)]
mod tests {
    use super::{fold, Years};

    #[test]
    fn folds_scripts_and_marks() {
        assert_eq!(fold("صَحِيحُ البُخَارِيّ"), "صحيح بخاري");
        assert_eq!(fold("صحیح بخاری"), "صحيح بخاري");
        assert_eq!(fold("Sahîh-i Buhârî"), "sahih i buhari");
        assert_eq!(fold("İhyâü Ulûmi'd-Dîn"), "ihyau ulumid din");
        assert_eq!(fold("KIRK ḥadīth ʿılm"), "kirk hadith ilm");
        assert_eq!(fold("إحياء علوم الدين"), fold("احياء علوم الدين"));
        assert_eq!(fold("۱۲ ١٢"), "12 12");
        assert_eq!(fold("ال الم"), "ال الم");
    }

    #[test]
    fn reads_years() {
        let years = |text: &str| text.parse::<Years>().ok().map(|y| (y.from, y.to));
        assert_eq!(years("256"), Some((Some(256), Some(256))));
        assert_eq!(years("150-300"), Some((Some(150), Some(300))));
        assert_eq!(years(" 300 – "), Some((Some(300), None)));
        assert_eq!(years("-١٥٠"), Some((None, Some(150))));
        for wrong in ["", "-", "300-150", "abc", "1-2-3"] {
            assert_eq!(years(wrong), None, "{wrong}");
        }
    }
}
