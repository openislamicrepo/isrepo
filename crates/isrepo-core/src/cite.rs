//! Citations, in the styles that scholars are asked for and for reference managers.
//!
//! Names are cited as the catalog has them. They are not turned around ("Bukhari, Muhammad"), as
//! names of this kind have no family name to sort by, and the print behind a text is given in the
//! words of its archive, because it does not tell a publisher from an editor.

use std::fmt;
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::catalog::Names;
use crate::{Block, Edition, Error, Result, Source, Work};

const HOME: &str = "Open Islamic Repo";
const ADDRESS: &str = "https://openislamicrepo.com";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    Apa,
    Chicago,
    Mla,
    Isnad,
    Bibtex,
    Ris,
}

impl Style {
    pub const ALL: [Style; 6] =
        [Style::Apa, Style::Chicago, Style::Mla, Style::Isnad, Style::Bibtex, Style::Ris];

    pub fn name(self) -> &'static str {
        match self {
            Style::Apa => "APA",
            Style::Chicago => "Chicago",
            Style::Mla => "MLA",
            Style::Isnad => "İSNAD",
            Style::Bibtex => "BibTeX",
            Style::Ris => "RIS",
        }
    }

    /// For programs such as Zotero, not for readers.
    pub fn is_data(self) -> bool {
        matches!(self, Style::Bibtex | Style::Ris)
    }

    pub fn extension(self) -> &'static str {
        match self {
            Style::Bibtex => "bib",
            Style::Ris => "ris",
            _ => "txt",
        }
    }
}

impl FromStr for Style {
    type Err = Error;

    fn from_str(name: &str) -> Result<Style> {
        match name.to_lowercase().as_str() {
            "apa" => Ok(Style::Apa),
            "chicago" => Ok(Style::Chicago),
            "mla" => Ok(Style::Mla),
            "isnad" | "i̇snad" | "ısnad" => Ok(Style::Isnad),
            "bibtex" | "bib" => Ok(Style::Bibtex),
            "ris" => Ok(Style::Ris),
            _ => Err(Error::Invalid(format!(
                "unknown style \"{name}\"; use apa, chicago, mla, isnad, bibtex or ris"
            ))),
        }
    }
}

/// A place in a text, as printed: volume and page, or the number of a hadith or verse.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Spot {
    pub volume: Option<u32>,
    pub page: Option<u32>,
    pub label: Option<String>,
}

impl Spot {
    pub fn is_empty(&self) -> bool {
        self.page.is_none() && self.label.is_none()
    }
}

impl From<&Block> for Spot {
    fn from(block: &Block) -> Spot {
        Spot { volume: block.volume, page: block.page, label: block.label.clone() }
    }
}

/// `23`, or `1/23` for a page of a volume.
impl FromStr for Spot {
    type Err = Error;

    fn from_str(text: &str) -> Result<Spot> {
        let number = |part: &str| part.trim().parse().ok();
        let read = match text.split_once(['/', ':']) {
            Some((volume, page)) => number(volume).zip(number(page)).map(|(v, p)| (Some(v), p)),
            None => number(text).map(|p| (None, p)),
        };
        let (volume, page) =
            read.ok_or_else(|| Error::Invalid(format!("\"{text}\" is not a page; write 23 or 1/23")))?;
        Ok(Spot { volume, page: Some(page), label: None })
    }
}

/// The day on which a text was read, as `2026-12-28`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Day {
    pub year: i32,
    /// From 1 to 12.
    pub month: u8,
    pub day: u8,
}

impl Day {
    /// Today, by Universal Time.
    pub fn today() -> Day {
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        Day::from_days((seconds / 86_400) as i64)
    }

    /// From days since 1970, after Howard Hinnant's `civil_from_days`.
    fn from_days(days: i64) -> Day {
        let days = days + 719_468;
        let era = days.div_euclid(146_097);
        let of_era = days.rem_euclid(146_097);
        let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let shifted = (5 * of_year + 2) / 153;
        let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
        Day {
            year: (year + era * 400 + i64::from(month <= 2)) as i32,
            month: month as u8,
            day: (of_year - (153 * shifted + 2) / 5 + 1) as u8,
        }
    }

    fn in_words(self, months: [&str; 12]) -> &str {
        months[usize::from(self.month - 1)]
    }
}

impl FromStr for Day {
    type Err = Error;

    fn from_str(text: &str) -> Result<Day> {
        let mut parts = text.split('-').map(|p| p.parse::<i32>().ok());
        let mut next = || parts.next().flatten();
        match (next(), next(), next()) {
            (Some(year), Some(month @ 1..=12), Some(day @ 1..=31)) => {
                Ok(Day { year, month: month as u8, day: day as u8 })
            }
            _ => Err(Error::Invalid(format!("\"{text}\" is not a day; write 2026-12-28"))),
        }
    }
}

const ENGLISH: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const SHORT: [&str; 12] =
    ["Jan.", "Feb.", "Mar.", "Apr.", "May", "June", "July", "Aug.", "Sept.", "Oct.", "Nov.", "Dec."];
const TURKISH: [&str; 12] = [
    "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım",
    "Aralık",
];

/// A line of a citation. The title is apart because it is set in italics.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Line {
    pub before: String,
    pub title: String,
    pub after: String,
}

impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}{}", self.before, self.title, self.after)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Citation {
    /// For the text or a footnote, with the place. Empty for BibTeX and RIS.
    pub note: Line,
    /// For the bibliography, or the whole record for BibTeX and RIS.
    pub entry: Line,
}

/// What is cited, and in which language its names are given.
#[derive(Clone, Copy)]
pub struct Cited<'a> {
    pub work: &'a Work,
    pub edition: &'a Edition,
    pub source: Option<&'a Source>,
    /// `tr` for names as they are written in Turkish, `ar`, `fa` and `ur` for Arabic script. Names
    /// that are not known in it are given in Latin letters.
    pub names: &'a str,
}

impl Cited<'_> {
    pub fn cite(&self, style: Style, spot: &Spot, read: Day) -> Citation {
        match style {
            Style::Apa => self.apa(spot),
            Style::Chicago => self.chicago(spot, read),
            Style::Mla => self.mla(spot, read),
            Style::Isnad => self.isnad(spot, read),
            Style::Bibtex => self.data(self.bibtex(read)),
            Style::Ris => self.data(self.ris(read)),
        }
    }

    fn data(&self, record: String) -> Citation {
        Citation { note: Line::default(), entry: Line { before: record, ..Line::default() } }
    }

    fn name(&self, names: &Names, language: &str) -> String {
        let arabic = matches!(language, "ar" | "fa" | "ur");
        // The English titles of the catalog translate the name.
        let own = names.get(language).filter(|_| language != "en");
        let name = own.or_else(|| names.get("ar").filter(|_| arabic)).or_else(|| names.get("canonical"));
        name.map(|n| n.trim().to_owned()).unwrap_or_default()
    }

    fn title(&self, language: &str) -> String {
        self.name(&self.work.title, language)
    }

    fn author(&self, language: &str) -> String {
        if self.work.has_author() {
            // A title of honour, not a part of the name.
            let name = self.name(&self.work.author, language);
            name.strip_prefix("İmam ").unwrap_or(&name).to_owned()
        } else {
            String::new()
        }
    }

    /// The print or translation behind the text, in the words of its archive.
    fn imprint(&self) -> Option<String> {
        let note = self.edition.extra.get("edition_note").and_then(Value::as_str)?;
        // Some notes tell how complete a text is instead.
        if note.starts_with("With ") || note.split(' ').nth(1) == Some("of") {
            return None;
        }
        let parts = note.split('|').map(|part| {
            let address = |w: &str| w.contains("://") || w.contains(".html") || w.contains("www.");
            let words: Vec<&str> = part.split_whitespace().filter(|w| !address(w)).collect();
            let text = words.join(" ").replace(" ,", ",").replace(" ،", "،").replace("..", ".");
            text.trim_matches([' ', ',', '،', '-', '.', ';', ':', '/']).to_owned()
        });
        let parts: Vec<String> = parts.filter(|p| p.chars().any(char::is_alphanumeric)).collect();
        (!parts.is_empty()).then(|| parts.join(", "))
    }

    /// The digital text itself: its permanent ID, `oir-000023.ar.1`. A text of another archive goes by
    /// the name it has there: `Hadith API 1, tur-bukhari`.
    fn text(&self) -> String {
        if let Some(id) = &self.edition.id {
            return id.clone();
        }
        // "Open Islamicate Texts Initiative (OpenITI)" is known by its short name.
        let name = self.archive();
        let short = name.split_once('(').and_then(|(_, rest)| rest.strip_suffix(')'));
        let mut text = short.unwrap_or(name).to_owned();
        for (gap, part) in [(" ", &self.edition.upstream_version), (", ", &self.edition.upstream_id)] {
            if let Some(part) = part {
                text += gap;
                text += part;
            }
        }
        text
    }

    fn archive(&self) -> &str {
        self.source.map_or(self.edition.source_id.as_str(), |s| s.name.as_str())
    }

    /// Where the text was read. Works of other archives are read there.
    fn site(&self) -> &str {
        if self.work.is_ours() {
            HOME
        } else {
            self.archive()
        }
    }

    pub fn url(&self) -> String {
        if self.work.is_ours() {
            return format!("{ADDRESS}/{}", self.edition.id.as_ref().unwrap_or(&self.work.id));
        }
        let own = self.edition.upstream_url.clone();
        own.or_else(|| self.source.map(|s| s.url.clone())).unwrap_or_default()
    }

    fn apa(&self, spot: &Spot) -> Citation {
        let (author, title) = (self.author(self.names), self.title(self.names));
        // Turkish writers use the style with their own short forms.
        let (undated, volume, page, number) =
            if self.names == "tr" { ("t.y.", "C.", "s.", "No.") } else { ("n.d.", "Vol.", "p.", "no.") };
        let place = match spot {
            Spot { volume: Some(v), page: Some(p), .. } => format!(", {volume} {v}, {page} {p}"),
            Spot { page: Some(p), .. } => format!(", {page} {p}"),
            _ => spot.label.as_ref().map(|l| format!(", {}", numbered(number, l))).unwrap_or_default(),
        };
        let print = self.imprint().map(|i| format!(" ({i})")).unwrap_or_default();
        let rest = format!("{print} [{}]. {}. {}", self.text(), self.site(), self.url());
        if author.is_empty() {
            return Citation {
                note: line("(", &title, format!(", {undated}{place})")),
                entry: line("", &title, format!(". ({undated}).{rest}")),
            };
        }
        Citation {
            note: line(&format!("({author}, {undated}{place})"), "", ""),
            entry: line(&format!("{} ({undated}). ", ended(&author)), &title, rest),
        }
    }

    fn chicago(&self, spot: &Spot, read: Day) -> Citation {
        let (author, title) = (self.author(self.names), self.title(self.names));
        let place = match spot {
            Spot { volume: Some(volume), page: Some(page), .. } => format!(", {volume}:{page}"),
            Spot { page: Some(page), .. } => format!(", {page}"),
            _ => spot.label.as_ref().map(|l| format!(", {}", numbered("no.", l))).unwrap_or_default(),
        };
        let print = self.imprint().map(|i| ended(&i) + " ").unwrap_or_default();
        let accessed = format!("Accessed {} {}, {}", read.in_words(ENGLISH), read.day, read.year);
        let (site, url) = (self.site(), self.url());
        Citation {
            note: line(&led(&author, ", "), &title, format!("{place}, {site}, {url}.")),
            entry: line(
                &led(&ended(&author), " "),
                &title,
                format!(". {print}{}. {site}. {accessed}. {url}.", self.text()),
            ),
        }
    }

    fn mla(&self, spot: &Spot, read: Day) -> Citation {
        let (author, title) = (self.author(self.names), self.title(self.names));
        let place = match spot {
            Spot { volume: Some(volume), page: Some(page), .. } => format!(" {volume}: {page}"),
            Spot { page: Some(page), .. } => format!(" {page}"),
            _ => spot.label.as_ref().map(|l| format!(", {}", numbered("no.", l))).unwrap_or_default(),
        };
        let print = self.imprint().map(|i| ended(&i) + " ").unwrap_or_default();
        let accessed = format!("Accessed {} {} {}", read.day, read.in_words(SHORT), read.year);
        Citation {
            note: match author.as_str() {
                "" => line("(", &title, format!("{place})")),
                _ => line(&format!("({author}{place})"), "", ""),
            },
            entry: line(
                &led(&ended(&author), " "),
                &title,
                format!(". {print}{}. {}, {}. {accessed}.", self.text(), self.site(), self.url()),
            ),
        }
    }

    /// The Turkish style for theology, so names, words and months are Turkish.
    fn isnad(&self, spot: &Spot, read: Day) -> Citation {
        let (author, title) = (self.author("tr"), self.title("tr"));
        let place = match spot {
            Spot { volume: Some(volume), page: Some(page), .. } => format!(", {volume}/{page}"),
            Spot { page: Some(page), .. } => format!(", {page}"),
            _ => spot.label.as_ref().map(|l| format!(", {}", numbered("No.", l))).unwrap_or_default(),
        };
        let print = self.imprint().map(|i| ended(&i) + " ").unwrap_or_default();
        let read = format!("Erişim {} {} {}", read.day, read.in_words(TURKISH), read.year);
        Citation {
            note: line(&led(&author, ", "), &title, format!("{place}.")),
            entry: line(
                &led(&ended(&author), " "),
                &title,
                format!(". {print}{}. {}. {read}. {}", self.text(), self.site(), self.url()),
            ),
        }
    }

    fn bibtex(&self, read: Day) -> String {
        let clean = |text: &str| {
            let mut out = String::new();
            for c in text.chars() {
                match c {
                    '&' | '%' | '$' | '#' | '_' => out.extend(['\\', c]),
                    '{' | '}' | '\\' => {}
                    _ => out.push(c),
                }
            }
            out
        };
        let key: String = self
            .edition
            .id
            .as_ref()
            .unwrap_or(&self.work.id)
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let author = self.author(self.names);
        let mut fields = Vec::new();
        if !author.is_empty() {
            fields.push(("author", format!("{{{}}}", clean(&author))));
        }
        fields.push(("title", format!("{{{}}}", clean(&self.title(self.names)))));
        fields.extend(self.imprint().map(|i| ("note", clean(&i))));
        fields.push(("howpublished", format!("{}, {}", clean(self.site()), clean(&self.text()))));
        fields.push(("language", self.edition.language.clone()));
        fields.push(("url", self.url()));
        fields.push(("urldate", format!("{}-{:02}-{:02}", read.year, read.month, read.day)));
        let fields: Vec<String> =
            fields.iter().map(|(name, value)| format!("  {name} = {{{value}}}")).collect();
        format!("@book{{{key},\n{}\n}}\n", fields.join(",\n"))
    }

    fn ris(&self, read: Day) -> String {
        let author = self.author(self.names);
        let mut lines = vec![("TY", "BOOK".to_owned())];
        if !author.is_empty() {
            // Without a comma the whole of it is taken for one name.
            lines.push(("AU", author.replace([',', '،'], "")));
        }
        lines.push(("TI", self.title(self.names)));
        lines.extend(self.imprint().map(|i| ("N1", i)));
        lines.push(("N1", self.text()));
        lines.push(("LA", self.edition.language.clone()));
        lines.push(("DB", self.site().to_owned()));
        lines.push(("AN", self.edition.id.as_ref().unwrap_or(&self.work.id).clone()));
        lines.push(("UR", self.url()));
        lines.push(("Y2", format!("{}/{:02}/{:02}", read.year, read.month, read.day)));
        lines.push(("ER", String::new()));
        lines.iter().map(|(tag, value)| format!("{tag}  - {value}\r\n")).collect()
    }
}

fn line(before: &str, title: &str, after: impl Into<String>) -> Line {
    Line { before: before.to_owned(), title: title.to_owned(), after: after.into() }
}

/// The text with what follows it, unless there is no text.
fn led(text: &str, gap: &str) -> String {
    if text.is_empty() {
        String::new()
    } else {
        format!("{text}{gap}")
    }
}

/// The text with a full stop, unless it has one.
fn ended(text: &str) -> String {
    if text.is_empty() || text.ends_with('.') {
        text.to_owned()
    } else {
        format!("{text}.")
    }
}

/// `no. 52` for a hadith, but `2:255` for a verse.
fn numbered(word: &str, label: &str) -> String {
    if label.contains(':') {
        label.to_owned()
    } else {
        format!("{word} {label}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Library;

    #[test]
    fn days_are_counted_as_the_calendar_does() {
        for (days, text) in [(0, "1970-01-01"), (11_016, "2000-02-29"), (20_815, "2026-12-28")] {
            assert_eq!(Day::from_days(days), text.parse().unwrap());
        }
        assert!("2026-13-01".parse::<Day>().is_err());
    }

    #[test]
    fn a_page_is_cited_in_every_style() {
        let home = std::env::temp_dir().join("isrepo-cite");
        let library = Library::open(home).unwrap();
        let work = library.work("23").unwrap();
        let edition = &work.sources[0];
        let cited = Cited { work, edition, source: library.source(&edition.source_id), names: "en" };
        let day = "2026-12-28".parse().unwrap();
        let page = "1/23".parse().unwrap();
        let note = |style| cited.cite(style, &page, day).note.to_string();
        let entry = |style| cited.cite(style, &page, day).entry.to_string();
        assert_eq!(note(Style::Apa), "(Muhammad ibn Ismail al-Bukhari, n.d., Vol. 1, p. 23)");
        assert_eq!(
            note(Style::Chicago),
            "Muhammad ibn Ismail al-Bukhari, Sahih al-Bukhari, 1:23, Open Islamic Repo, https://openislamicrepo.com/oir-000023.ar.1."
        );
        assert_eq!(note(Style::Mla), "(Muhammad ibn Ismail al-Bukhari 1: 23)");
        assert_eq!(note(Style::Isnad), "Buhârî, Sahîh-i Buhârî, 1/23.");
        assert_eq!(
            entry(Style::Isnad),
            "Buhârî. Sahîh-i Buhârî. د. مصطفى ديب البغا, بيروت, 1407 - 1987, دار ابن كثير, اليمامة. \
             oir-000023.ar.1. Open Islamic Repo. Erişim 28 Aralık 2026. \
             https://openislamicrepo.com/oir-000023.ar.1"
        );
        assert!(
            entry(Style::Apa).starts_with("Muhammad ibn Ismail al-Bukhari. (n.d.). Sahih al-Bukhari (د. ")
        );
        assert!(entry(Style::Mla).ends_with("Accessed 28 Dec. 2026."));
        let bib = entry(Style::Bibtex);
        assert!(
            bib.starts_with("@book{oir-000023-ar-1,\n  author = {{Muhammad ibn Ismail al-Bukhari}},"),
            "{bib}"
        );
        assert_eq!(bib.matches('{').count(), bib.matches('}').count());
        assert!(entry(Style::Ris).ends_with("ER  - \r\n"));
        let hadith = Spot { label: Some("52".into()), ..Spot::default() };
        assert_eq!(
            cited.cite(Style::Isnad, &hadith, day).note.to_string(),
            "Buhârî, Sahîh-i Buhârî, No. 52."
        );
    }

    #[test]
    fn every_edition_of_the_catalog_can_be_cited() {
        let library = Library::open(std::env::temp_dir().join("isrepo-cite")).unwrap();
        let day = Day::today();
        for work in library.works().iter().chain(library.elsewhere()) {
            for edition in &work.sources {
                for names in ["en", "tr", "ar"] {
                    let cited = Cited { work, edition, source: library.source(&edition.source_id), names };
                    for style in Style::ALL {
                        let Citation { note, entry } = cited.cite(style, &Spot::default(), day);
                        let around = format!("{}|{}", entry.before, entry.after);
                        assert!(around.contains("https://"), "{}: {entry}", work.id);
                        for bad in ["..", ". .", ", ,", "()", "  (", "://."] {
                            assert!(
                                style.is_data() || !around.contains(bad),
                                "{}: {bad} in {entry}",
                                work.id
                            );
                        }
                        assert!(style.is_data() || note.to_string().len() > 4, "{}", work.id);
                    }
                }
            }
        }
    }
}
