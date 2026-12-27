use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

use crate::Work;

/// Limits a search. Empty fields do not limit.
#[derive(Debug, Clone, Default)]
pub struct Filter {
    pub category: Option<String>,
    pub language: Option<String>,
    pub author: Option<String>,
    /// ID of an archive, or `oir` for everything in Open Islamic Repo.
    pub source: Option<String>,
}

impl Filter {
    fn accepts(&self, work: &Work) -> bool {
        self.category.as_ref().is_none_or(|c| *c == work.category)
            && self.language.as_ref().is_none_or(|l| work.languages.contains(l))
            && self.source.as_ref().is_none_or(|s| match s.as_str() {
                "oir" => work.is_ours(),
                _ => work.sources.iter().any(|e| e.source_id == *s),
            })
            && self.author.as_ref().is_none_or(|a| {
                let words = words(work.author.values().map(String::as_str));
                fold(a).split_whitespace().all(|q| words.iter().any(|w| w.starts_with(q)))
            })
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
            '۰'..='۹' => plain.push(digit(c, '۰')),
            '٠'..='٩' => plain.push(digit(c, '٠')),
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

fn digit(c: char, zero: char) -> char {
    char::from(b'0' + (c as u32 - zero as u32) as u8)
}

fn words<'a>(texts: impl Iterator<Item = &'a str>) -> Vec<String> {
    texts.flat_map(|t| fold(t).split_whitespace().map(str::to_owned).collect::<Vec<_>>()).collect()
}

/// Every query word must match the start of a word in the title, author, alias or slug.
/// Title matches come first, then exact words, then catalog order.
pub(crate) fn search<'a>(works: &'a [Work], query: &str, filter: &Filter) -> Vec<&'a Work> {
    let query = fold(query);
    let terms: Vec<&str> = query.split_whitespace().collect();
    let mut hits: Vec<(u32, &Work)> =
        works.iter().filter(|w| filter.accepts(w)).filter_map(|w| score(w, &terms).map(|s| (s, w))).collect();
    hits.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    hits.into_iter().map(|(_, w)| w).collect()
}

fn score(work: &Work, terms: &[&str]) -> Option<u32> {
    let title = words(work.title.values().chain(&work.aliases).map(String::as_str));
    let author =
        words(work.author.values().map(String::as_str).chain([work.slug.as_str(), work.id.as_str()]));
    let best = |words: &[String], term: &str, weight: u32| {
        words.iter().filter(|w| w.starts_with(term)).map(|w| weight + u32::from(w == term)).max()
    };
    terms.iter().try_fold(0, |sum, term| best(&title, term, 4).max(best(&author, term, 2)).map(|s| sum + s))
}

#[cfg(test)]
mod tests {
    use super::fold;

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
}
