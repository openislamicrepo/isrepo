//! Readers for the files of other repositories. Each turns a file into the same blocks as
//! [`parse`](crate::parse); the wording is left as it is.

use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;

use crate::{tei, text, Block, Error, Kind, Part, Result};

static TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"</?(?:br|p|a|b|i|u|em|strong|span|div|sup|sub|img|layer|select|option|h[1-6])\b[^>]*>")
        .expect("valid pattern")
});

/// Formats that [`parse_files`] reads.
pub(crate) const READABLE: [&str; 7] =
    ["mARkdown", "quran-json", "hadith-json", "hadith-csv", "tafsir-json", "TEI", "TEI P4"];

/// Reads the files of an edition, in order. `format` is [`Edition::format`](crate::Edition::format).
pub fn parse_files<'a>(format: &str, files: impl IntoIterator<Item = &'a [u8]>) -> Result<Vec<Block>> {
    let mut blocks = Vec::new();
    for file in files {
        match format {
            "mARkdown" => blocks.extend(text::parse(utf8(file)?)),
            "quran-json" => quran(file, &mut blocks)?,
            "hadith-json" => hadith(file, &mut blocks)?,
            "hadith-csv" => hadith_csv(file, &mut blocks)?,
            "tafsir-json" => tafsir(file, &mut blocks)?,
            "TEI" => tei::read(utf8(file)?, false, &mut blocks)?,
            "TEI P4" => tei::read(utf8(file)?, true, &mut blocks)?,
            _ => return Err(Error::Invalid(format!("{format} files cannot be converted"))),
        }
    }
    Ok(blocks)
}

fn utf8(file: &[u8]) -> Result<&str> {
    std::str::from_utf8(file).map_err(|_| Error::Invalid("the text is not valid UTF-8".into()))
}

pub(crate) fn block(kind: Kind, text: String) -> Block {
    let level = u8::from(matches!(kind, Kind::Heading | Kind::Entry));
    Block {
        kind,
        level,
        part: Part::Main,
        volume: None,
        page: None,
        label: None,
        text,
        hemistichs: Vec::new(),
    }
}

pub(crate) fn tidy(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Heading with the name of a surah, such as "2. البقرة (Al-Baqara)".
pub(crate) fn surah(number: usize) -> Block {
    static NAMES: &str = include_str!("../data/surahs.txt");
    let name = number.checked_sub(1).and_then(|n| NAMES.lines().nth(n)).and_then(|l| l.split_once('\t'));
    let text = match name {
        Some((arabic, latin)) => format!("{number}. {arabic} ({latin})"),
        None => number.to_string(),
    };
    block(Kind::Heading, text)
}

/// Adds a text as one block per paragraph. The first one carries the label.
fn paragraphs(text: &str, kind: Kind, label: String, out: &mut Vec<Block>) {
    let plain = TAG.replace_all(text, " ");
    let mut label = Some(label);
    for paragraph in plain.lines().map(tidy).filter(|p| !p.is_empty()) {
        let kind = if label.is_some() { kind } else { Kind::Paragraph };
        out.push(Block { label: label.take(), ..block(kind, paragraph) });
    }
}

#[derive(Deserialize)]
struct Verse {
    chapter: usize,
    verse: u32,
    text: String,
}

fn quran(file: &[u8], out: &mut Vec<Block>) -> Result<()> {
    let chapters: std::collections::HashMap<usize, Vec<Verse>> = serde_json::from_slice(file)?;
    let mut chapters: Vec<_> = chapters.into_iter().collect();
    chapters.sort_by_key(|(number, _)| *number);
    for (number, verses) in chapters {
        out.push(surah(number));
        for verse in verses {
            paragraphs(&verse.text, Kind::Paragraph, format!("{}:{}", verse.chapter, verse.verse), out);
        }
    }
    Ok(())
}

#[derive(Deserialize)]
struct Collection {
    metadata: Metadata,
    hadiths: Vec<Hadith>,
}

#[derive(Deserialize)]
struct Metadata {
    #[serde(default)]
    sections: std::collections::HashMap<String, String>,
}

#[derive(Deserialize)]
struct Hadith {
    #[serde(rename = "hadithnumber")]
    number: serde_json::Number,
    text: Option<String>,
    #[serde(default)]
    grades: Vec<Grade>,
    reference: Reference,
}

#[derive(Deserialize)]
struct Grade {
    name: String,
    grade: String,
}

#[derive(Deserialize)]
struct Reference {
    book: serde_json::Number,
}

fn hadith(file: &[u8], out: &mut Vec<Block>) -> Result<()> {
    let collection: Collection = serde_json::from_slice(file)?;
    let mut section = None;
    for hadith in collection.hadiths {
        let text = hadith.text.unwrap_or_default();
        if text.trim().is_empty() {
            continue;
        }
        let book = hadith.reference.book.to_string();
        if section.as_ref() != Some(&book) {
            let name = collection.metadata.sections.get(&book).map(|n| tidy(n)).unwrap_or_default();
            if !name.is_empty() {
                out.push(block(Kind::Heading, format!("{book}. {name}")));
            }
            section = Some(book);
        }
        paragraphs(&text, Kind::Entry, hadith.number.to_string(), out);
        if !hadith.grades.is_empty() {
            let grades: Vec<_> = hadith.grades.iter().map(|g| format!("{}: {}", g.name, g.grade)).collect();
            out.push(Block { part: Part::Editor, ..block(Kind::Paragraph, tidy(&grades.join("; "))) });
        }
    }
    Ok(())
}

/// Number, hadith and, in some files, a commentary.
fn hadith_csv(file: &[u8], out: &mut Vec<Block>) -> Result<()> {
    let mut rows = csv::ReaderBuilder::new().has_headers(false).flexible(true).from_reader(file);
    for row in rows.records() {
        let row = row?;
        // The files put a right-to-left mark beside every word.
        let cell = |n: usize| row.get(n).unwrap_or_default().replace(['\u{200f}', '\u{feff}'], "");
        paragraphs(&cell(1), Kind::Entry, cell(0), out);
        let commentary = tidy(&cell(2));
        if !commentary.is_empty() {
            out.push(Block { part: Part::Paratext, ..block(Kind::Paragraph, commentary) });
        }
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Surah {
    List(Vec<Comment>),
    Object { ayahs: Vec<Comment> },
}

#[derive(Deserialize)]
struct Comment {
    surah: usize,
    ayah: u32,
    text: Option<String>,
}

/// One surah. A passage on several verses is repeated at each verse in these files; it is
/// given once here, labelled with the range.
fn tafsir(file: &[u8], out: &mut Vec<Block>) -> Result<()> {
    let mut comments = match serde_json::from_slice(file)? {
        Surah::List(comments) | Surah::Object { ayahs: comments } => comments,
    };
    comments.retain(|c| c.text.as_ref().is_some_and(|t| !t.trim().is_empty()));
    if let Some(first) = comments.first() {
        out.push(surah(first.surah));
    }
    for same in comments.chunk_by(|a, b| a.text == b.text && a.ayah + 1 == b.ayah) {
        let (first, last) = (&same[0], &same[same.len() - 1]);
        let mut label = format!("{}:{}", first.surah, first.ayah);
        if last.ayah != first.ayah {
            label += &format!("-{}", last.ayah);
        }
        paragraphs(first.text.as_deref().unwrap_or_default(), Kind::Entry, label, out);
    }
    Ok(())
}
