use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Heading,
    /// An entry of a dictionary, biography or hadith collection.
    Entry,
    Paragraph,
    Verse,
}

/// Who a passage belongs to, where the edition says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    Main,
    Paratext,
    Editor,
}

/// A passage of a text and the printed page it starts on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Block {
    #[serde(rename = "type")]
    pub kind: Kind,
    /// Depth of a heading or entry, from 1. Zero for other passages.
    pub level: u8,
    pub part: Part,
    pub volume: Option<u32>,
    pub page: Option<u32>,
    /// Number of a hadith, or surah and verse, where the source file gives it apart from the text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub text: String,
    /// The halves of a line of verse.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hemistichs: Vec<String>,
}

pub(crate) const HEMISTICH_GAP: &str = "\u{2003}\u{2003}";

static MARKUP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"Page(?:End)?V(?P<vol>\d+)P(?P<page>\d+)",
        r"|ms[A-Z]?\d+",
        r"|(?P<open>@QB@)|(?P<close>@QE@)",
        r"|@QUR@\d*|@(?:MATN|MAB|HUKM)@",
        r"|</?(?:span|a)\b[^>]*>",
        r"|(?P<entity>&(?:lt|gt|amp|quot);)",
    ))
    .expect("valid pattern")
});
static LABEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:\$(?:[A-Z][A-Z_]*\$)?|AUTO\b|\|+)\s*").expect("valid pattern"));

struct Draft {
    kind: Kind,
    level: u8,
    part: Part,
    raw: String,
}

/// Reads an OpenITI mARkdown file. Markup is removed; the wording is left as it is.
pub fn parse(source: &str) -> Vec<Block> {
    let source = source.trim_start_matches('\u{feff}');
    let body = match source.split_once("#META#Header#End#") {
        Some((_, body)) => body,
        None => source,
    };
    let mut reader = Reader::default();
    let mut draft: Option<Draft> = None;
    let mut part = Part::Main;
    let mut depth = 0;
    for line in body.lines() {
        let line = line.trim();
        let (kind, level, rest) = match classify(line) {
            Line::Continues(rest) => {
                let current = draft.get_or_insert_with(|| Draft {
                    kind: Kind::Paragraph,
                    level: 0,
                    part,
                    raw: String::new(),
                });
                current.raw.push(' ');
                current.raw.push_str(rest);
                continue;
            }
            Line::Part(new) => {
                part = new;
                (Kind::Heading, 1, "")
            }
            Line::Heading(level, rest) => {
                part = Part::Main;
                depth = level;
                (Kind::Heading, level, rest)
            }
            Line::Section(rest) => (Kind::Heading, depth + 1, rest),
            Line::Entry(level, rest) => (Kind::Entry, level, rest),
            Line::Paragraph(rest) => (Kind::Paragraph, 0, rest),
        };
        if let Some(done) = draft.replace(Draft { kind, level, part, raw: rest.to_owned() }) {
            reader.finish(done);
        }
    }
    if let Some(done) = draft {
        reader.finish(done);
    }
    reader.blocks
}

enum Line<'a> {
    Continues(&'a str),
    Part(Part),
    Heading(u8, &'a str),
    Section(&'a str),
    Entry(u8, &'a str),
    Paragraph(&'a str),
}

fn classify(line: &str) -> Line<'_> {
    if let Some(rest) = line.strip_prefix("###") {
        let rest = rest.trim_start();
        let bars = rest.bytes().take_while(|b| *b == b'|').count();
        if bars > 0 {
            let text = rest[bars..].trim_start();
            return match text {
                t if t.starts_with("PARATEXT|") => Line::Part(Part::Paratext),
                t if t.starts_with("EDITOR|") => Line::Part(Part::Editor),
                _ => Line::Heading(bars.min(255) as u8, text),
            };
        }
        let marks = rest.bytes().take_while(|b| *b == b'$').count();
        if marks > 0 {
            // `$DIC_BIB$` and the like name the sort of entry; keep one `$` for LABEL to strip.
            return Line::Entry(marks.min(255) as u8, &rest[marks - 1..]);
        }
        return Line::Paragraph(rest);
    }
    if let Some(rest) = line.strip_prefix("#~:section:") {
        return Line::Section(rest.trim_start().trim_start_matches("- "));
    }
    if let Some(rest) = line.strip_prefix("~~") {
        return Line::Continues(rest);
    }
    match line.strip_prefix('#') {
        Some(rest) => match rest.trim_start().strip_prefix("~~") {
            Some(rest) => Line::Continues(rest),
            None => Line::Paragraph(rest),
        },
        None => Line::Continues(line),
    }
}

#[derive(Default)]
struct Reader {
    blocks: Vec<Block>,
    /// Blocks before this one have a page. Page marks stand at the end of the page.
    paged: usize,
}

impl Reader {
    fn finish(&mut self, draft: Draft) {
        let mut text = String::with_capacity(draft.raw.len());
        let mut place = None;
        let mut last = 0;
        for found in MARKUP.captures_iter(&draft.raw) {
            let whole = found.get(0).expect("group 0");
            text.push_str(&draft.raw[last..whole.start()]);
            last = whole.end();
            if let (Some(vol), Some(page)) = (found.name("vol"), found.name("page")) {
                let number = |m: regex::Match<'_>| m.as_str().parse().ok().filter(|n| *n > 0);
                let mark = (number(vol), number(page));
                self.turn_page(mark);
                if place.is_none() && !clean(&text, draft.kind).is_empty() {
                    place = Some(mark);
                }
            } else if found.name("open").is_some() {
                text.push('﴿');
            } else if found.name("close").is_some() {
                text.push('﴾');
            } else if let Some(entity) = found.name("entity") {
                text.push(match entity.as_str() {
                    "&lt;" => '<',
                    "&gt;" => '>',
                    "&quot;" => '"',
                    _ => '&',
                });
            }
        }
        text.push_str(&draft.raw[last..]);
        let text = clean(&text, draft.kind);
        if text.is_empty() {
            return;
        }
        let (kind, hemistichs) = verse(&text, draft.kind);
        let text = if hemistichs.is_empty() { text } else { hemistichs.join(HEMISTICH_GAP) };
        let (volume, page) = match place {
            Some((volume, page)) if page.is_some() => (volume, page),
            _ => (None, None),
        };
        self.blocks.push(Block {
            kind,
            level: if matches!(kind, Kind::Heading | Kind::Entry) { draft.level } else { 0 },
            part: draft.part,
            volume,
            page,
            label: None,
            text,
            hemistichs,
        });
        if place.is_some() {
            self.paged = self.blocks.len();
        }
    }

    fn turn_page(&mut self, (volume, page): (Option<u32>, Option<u32>)) {
        for block in &mut self.blocks[self.paged..] {
            if page.is_some() {
                block.volume = volume;
                block.page = page;
            }
        }
        self.paged = self.blocks.len();
    }
}

fn clean(text: &str, kind: Kind) -> String {
    let mut out = String::with_capacity(text.len());
    // A lone bar marks the end of a printed line in some editions.
    for word in text.split_whitespace().filter(|w| *w != "|") {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    if let Some(alt) = out.strip_prefix("![").and_then(|t| t.split_once("](")) {
        // A picture that is not part of the text file: keep its caption.
        let rest = alt.1.split_once(')').map_or("", |r| r.1);
        out = format!("[{}]{rest}", alt.0);
    }
    while let Some(label) = LABEL.find(&out).filter(|l| kind != Kind::Verse && !l.is_empty()) {
        out.drain(..label.end());
    }
    out
}

/// Recognises `a %~% b` and the older `% a % b %`, with an optional closing `$`.
fn verse(text: &str, kind: Kind) -> (Kind, Vec<String>) {
    let halves = |parts: std::str::Split<'_, &str>| {
        parts.map(str::trim).filter(|p| !p.is_empty()).map(str::to_owned).collect::<Vec<_>>()
    };
    let as_verse = |kind| if kind == Kind::Paragraph { Kind::Verse } else { kind };
    if text.contains("%~%") {
        return (as_verse(kind), halves(text.split("%~%")));
    }
    if kind == Kind::Paragraph && text.starts_with('%') {
        let line = text.trim_end_matches('$').trim_end();
        if line.len() > 1 && line.ends_with('%') {
            let parts = halves(line.split("%"));
            if parts.len() >= 2 {
                return (Kind::Verse, parts);
            }
        }
    }
    (kind, Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_structure_and_pages() {
        let blocks = parse(
            "######OpenITI#\n#META# x :: y\n#META#Header#End#\n\n### |PARATEXT|\n# front PageV01P001\n\
             ### | AUTO Book ms001\n# one\n~~two @QB@ aya @QE@ PageV01P002 three\n# PageV01P003\n\
             ### $DIC_BIB$ entry\n# % a % b % $\n# 1 c %~% d | PageV00P000\n# &lt;x&gt; <span class=\"matn\">m</span>\n",
        );
        let got: Vec<_> =
            blocks.iter().map(|b| (b.kind, b.level, b.part, b.volume, b.page, b.text.as_str())).collect();
        let gap = |a: &str, b: &str| format!("{a}{HEMISTICH_GAP}{b}");
        assert_eq!(
            got,
            [
                (Kind::Paragraph, 0, Part::Paratext, Some(1), Some(1), "front"),
                (Kind::Heading, 1, Part::Main, Some(1), Some(2), "Book"),
                (Kind::Paragraph, 0, Part::Main, Some(1), Some(2), "one two ﴿ aya ﴾ three"),
                (Kind::Entry, 1, Part::Main, None, None, "entry"),
                (Kind::Verse, 0, Part::Main, None, None, gap("a", "b").as_str()),
                (Kind::Verse, 0, Part::Main, None, None, gap("1 c", "d").as_str()),
                (Kind::Paragraph, 0, Part::Main, None, None, "<x> m"),
            ]
        );
    }
}
