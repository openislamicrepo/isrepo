//! What the page gets to see of works and editions.

use isrepo_core::{Edition, Library, Work};
use serde::Serialize;
use serde_json::Value;

use super::net;

/// Languages written from right to left, which show the original titles.
const RTL: [&str; 3] = ["ar", "fa", "ur"];

/// Archives named in the catalog without any text yet.
pub fn in_use(library: &Library) -> Vec<Value> {
    let count = |id: &str| {
        let all = library.works().iter().chain(library.elsewhere());
        all.flat_map(|w| &w.sources).filter(|e| e.source_id == id).count()
    };
    library
        .sources()
        .iter()
        .map(|s| (s, count(&s.id)))
        .filter(|(_, n)| *n > 0)
        .map(|(s, n)| serde_json::json!({"id": s.id, "name": s.name, "url": s.url, "license": s.license, "editions": n}))
        .collect()
}

/// The order of subjects on a shelf, from the Quran on.
const SUBJECTS: [&str; 21] = [
    "quran",
    "ulum-al-quran",
    "tafsir",
    "hadith",
    "hadith-commentary",
    "usul-al-hadith",
    "rijal",
    "sira",
    "fiqh",
    "usul-al-fiqh",
    "aqidah",
    "tasawwuf",
    "history",
    "biography",
    "geography",
    "bibliography",
    "periodicals",
    "philosophy",
    "science",
    "lexicography",
    "grammar",
];

pub fn subject(work: &Work) -> usize {
    // Filed under the sciences of the Quran, but opens its shelf.
    if !work.has_author() {
        return 0;
    }
    SUBJECTS.iter().position(|s| *s == work.category).map_or(SUBJECTS.len() + 1, |place| place + 1)
}

pub fn century(work: &Work) -> Option<i32> {
    work.author_death_hijri.map(|year| (year.max(1) - 1) / 100 + 1)
}

#[derive(Serialize)]
pub struct Row {
    id: String,
    title: String,
    author: String,
    /// Title in the language of the work, if `title` is another one.
    original: Option<String>,
    original_language: String,
    ah: Option<i32>,
    ce: Option<i32>,
    category: String,
    languages: Vec<String>,
    ours: bool,
    editions: usize,
    size: u64,
}

pub fn row(work: &Work, language: &str) -> Row {
    let (title, original) = titles(work, language);
    Row {
        id: work.id.clone(),
        title,
        author: author(work, language),
        original,
        original_language: work.original_language.clone(),
        ah: work.author_death_hijri.filter(|_| work.has_author()),
        ce: work.author_death_ce,
        category: work.category.clone(),
        languages: work.languages.clone(),
        ours: work.is_ours(),
        editions: work.sources.len(),
        size: work.sources.first().and_then(|e| e.size_bytes).unwrap_or_default(),
    }
}

pub fn title(work: &Work, language: &str) -> String {
    titles(work, language).0
}

fn titles(work: &Work, language: &str) -> (String, Option<String>) {
    let original = work.original_title().map(str::to_owned);
    if RTL.contains(&language) {
        if let Some(original) = original {
            return (original, None);
        }
    }
    // The English titles of the catalog translate the name; readers know the books by the name itself.
    let known = (language != "en").then(|| work.title.get(language)).flatten();
    let title = known.cloned().unwrap_or_else(|| work.title().to_owned());
    let original = original.filter(|o| *o != title);
    (title, original)
}

pub fn author(work: &Work, language: &str) -> String {
    if !work.has_author() {
        return String::new();
    }
    let arabic = RTL.contains(&language).then(|| work.author.get("ar")).flatten();
    work.author.get(language).or(arabic).cloned().unwrap_or_else(|| work.author().to_owned())
}

#[derive(Serialize)]
pub struct EditionView {
    /// The permanent ID, or none for an edition held elsewhere.
    id: Option<String>,
    index: usize,
    language: String,
    source: String,
    source_name: String,
    upstream: Option<String>,
    url: Option<String>,
    note: Option<String>,
    license: String,
    size: u64,
    primary: bool,
    ocr: bool,
    saved: bool,
    readable: bool,
}

#[derive(Serialize)]
pub struct Related {
    kind: String,
    /// Whether the other work is the commentary, abridgement and so on, not this one.
    incoming: bool,
    work: Row,
}

#[derive(Serialize)]
pub struct Details {
    #[serde(flatten)]
    row: Row,
    editions_list: Vec<EditionView>,
    related: Vec<Related>,
    copies: Vec<Row>,
}

pub fn details(library: &Library, work: &Work, language: &str) -> Details {
    let editions = work.sources.iter().enumerate();
    let outgoing = work.relations.iter().filter(|r| r.kind != "same_as").filter_map(|r| {
        let other = library.work(&r.target).ok()?;
        Some(Related { kind: r.kind.clone(), incoming: false, work: row(other, language) })
    });
    let incoming = library.related_to(work).into_iter().map(|(kind, other)| Related {
        kind: kind.to_owned(),
        incoming: true,
        work: row(other, language),
    });
    Details {
        row: row(work, language),
        editions_list: editions.map(|(i, e)| edition(library, i, e)).collect(),
        related: outgoing.chain(incoming).collect(),
        copies: library.copies(work).into_iter().map(|w| row(w, language)).collect(),
    }
}

fn edition(library: &Library, index: usize, edition: &Edition) -> EditionView {
    let text = |key: &str| edition.extra.get(key).and_then(Value::as_str).map(str::to_owned);
    EditionView {
        id: edition.id.clone(),
        index,
        language: edition.language.clone(),
        source: edition.source_id.clone(),
        source_name: library.source(&edition.source_id).map_or(edition.source_id.clone(), |s| s.name.clone()),
        upstream: edition.upstream_id.clone(),
        url: edition.upstream_url.clone(),
        note: text("edition_note"),
        license: edition.license.clone(),
        size: edition.size_bytes.unwrap_or_default(),
        primary: edition.role.as_deref() == Some("primary"),
        ocr: edition.extra.get("uncorrected_ocr").and_then(Value::as_bool).unwrap_or_default(),
        saved: net::file(library.home(), edition).is_some_and(|f| f.exists()),
        readable: edition.format != "TEI data",
    }
}
