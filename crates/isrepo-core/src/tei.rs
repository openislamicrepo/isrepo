//! Reads the running text of TEI editions.

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

use crate::readers::{block, surah, tidy};
use crate::text::HEMISTICH_GAP;
use crate::{Block, Error, Kind, Part, Result};

/// Not part of the text. Of two readings in a `choice`, the corrected and unexpanded one is kept.
const SKIPPED: [&[u8]; 9] =
    [b"teiHeader", b"facsimile", b"standOff", b"fw", b"figDesc", b"del", b"sic", b"reg", b"expan"];
/// Elements that hold passages, or are passages without a kind of their own.
const CONTAINERS: [&[u8]; 24] = [
    b"text",
    b"front",
    b"body",
    b"back",
    b"group",
    b"div",
    b"div1",
    b"div2",
    b"div3",
    b"lg",
    b"list",
    b"table",
    b"row",
    b"figure",
    b"bibl",
    b"listBibl",
    b"byline",
    b"opener",
    b"closer",
    b"salute",
    b"signed",
    b"trailer",
    b"dateline",
    b"argument",
];

type Passage = (String, Vec<String>, Option<u32>, Option<String>);

struct Open {
    name: Vec<u8>,
    /// What to go back to at the end of the element.
    kind: Kind,
    buckwalter: bool,
    /// The passage a note interrupts.
    interrupted: Option<Passage>,
}

struct Tei<'a> {
    out: &'a mut Vec<Block>,
    open: Vec<Open>,
    kind: Kind,
    buckwalter: bool,
    inside: bool,
    depth: u8,
    masthead: bool,
    page: Option<u32>,
    label: Option<String>,
    /// Inside a dictionary entry on the letter dhal, which is written `*`.
    on_dhal: bool,
    text: String,
    halves: Vec<String>,
    /// Page on which the current passage starts.
    start: Option<u32>,
    notes: Vec<Block>,
}

/// `p4` is for the older files of Perseus, which write Arabic in Buckwalter letters.
pub(crate) fn read(source: &str, p4: bool, out: &mut Vec<Block>) -> Result<()> {
    let mut xml = Reader::from_str(source);
    let bad = |e: quick_xml::Error| Error::Invalid(format!("the XML cannot be read: {e}"));
    let mut tei = Tei {
        out,
        open: Vec::new(),
        kind: Kind::Paragraph,
        buckwalter: false,
        inside: false,
        depth: 0,
        masthead: false,
        page: None,
        label: None,
        on_dhal: false,
        text: String::new(),
        halves: Vec::new(),
        start: None,
        notes: Vec::new(),
    };
    loop {
        match xml.read_event().map_err(bad)? {
            Event::Start(tag) => {
                if SKIPPED.contains(&tag.local_name().as_ref()) {
                    xml.read_to_end(tag.name()).map_err(bad)?;
                } else {
                    tei.start(&tag, p4);
                }
            }
            Event::Empty(tag) => tei.empty(&tag),
            Event::End(tag) => tei.end(tag.local_name().as_ref()),
            Event::Text(text) => tei.push(&text.decode().map_err(|e| bad(e.into()))?),
            Event::CData(text) => tei.push(&text.decode().map_err(|e| bad(e.into()))?),
            Event::GeneralRef(entity) => {
                let name = entity.decode().map_err(|e| bad(e.into()))?;
                match entity.resolve_char_ref().map_err(bad)? {
                    Some(c) => tei.push(c.encode_utf8(&mut [0; 4])),
                    None => match quick_xml::escape::resolve_predefined_entity(&name) {
                        Some(text) => tei.push(text),
                        None => tei.push(&format!("&{name};")),
                    },
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    tei.flush();
    Ok(())
}

fn attribute(tag: &BytesStart<'_>, name: &str) -> Option<String> {
    let value = tag.try_get_attribute(name).ok()??;
    Some(String::from_utf8_lossy(&value.value).into_owned())
}

impl Tei<'_> {
    fn start(&mut self, tag: &BytesStart<'_>, p4: bool) {
        let name = tag.local_name().as_ref().to_vec();
        let mut open = Open { name, kind: self.kind, buckwalter: self.buckwalter, interrupted: None };
        self.inside |= open.name == b"text";
        if p4 {
            if let Some(language) = attribute(tag, "lang") {
                self.buckwalter = language == "ar";
            }
        }
        if open.name == b"entryFree" {
            self.on_dhal = attribute(tag, "key").as_deref() == Some("*");
        }
        let in_entry = self.open.iter().any(|o| o.name == b"entryFree");
        if self.inside && !in_entry {
            let kind = match open.name.as_slice() {
                b"head" => Some(Kind::Heading),
                b"ab" if attribute(tag, "type").as_deref() == Some("title") => Some(Kind::Heading),
                b"entryFree" => Some(Kind::Entry),
                b"l" => Some(Kind::Verse),
                b"p" | b"ab" | b"item" => Some(Kind::Paragraph),
                // The title of a journal issue: its name, number and date.
                b"bibl" if self.open.iter().any(|o| o.name == b"front") => {
                    self.masthead = true;
                    Some(Kind::Heading)
                }
                name if CONTAINERS.contains(&name) => Some(Kind::Paragraph),
                _ => None,
            };
            if open.name == b"note" {
                open.interrupted = Some((
                    std::mem::take(&mut self.text),
                    std::mem::take(&mut self.halves),
                    self.start.take(),
                    self.label.take(),
                ));
                self.kind = Kind::Paragraph;
            } else if let Some(kind) = kind {
                self.flush();
                self.kind = kind;
            }
            if open.name.starts_with(b"div") {
                self.depth += 1;
                // These follow the printed text and are not on its pages.
                if matches!(attribute(tag, "type").as_deref(), Some("translation" | "transcription")) {
                    self.page = None;
                }
            }
            if let Some(id) = attribute(tag, "xml:id") {
                self.place(&id);
            }
        }
        self.open.push(open);
    }

    /// `sura-002` and `verse-002-255`, also with a language before or after, as in the Cairo
    /// edition of Corpus Coranicum.
    fn place(&mut self, id: &str) {
        let numbers = |text: &str| -> Vec<u32> { text.split('-').map_while(|n| n.parse().ok()).collect() };
        if let Some((_, rest)) = id.split_once("verse-") {
            if let [sura, verse, ..] = numbers(rest)[..] {
                self.label = Some(format!("{sura}:{verse}"));
            }
        } else if let Some((_, rest)) = id.split_once("sura-") {
            if let [number, ..] = numbers(rest)[..] {
                self.out.push(surah(number as usize));
            }
        }
    }

    fn empty(&mut self, tag: &BytesStart<'_>) {
        match tag.local_name().as_ref() {
            // Some editions also count the pages of a digital copy.
            b"pb" if attribute(tag, "ed").is_none_or(|ed| ed == "print") => {
                let number = attribute(tag, "n").unwrap_or_default();
                let digits: String = number.chars().take_while(char::is_ascii_digit).collect();
                if let Ok(page) = digits.parse() {
                    self.page = Some(page);
                }
            }
            b"lb" | b"cb" if attribute(tag, "break").as_deref() != Some("no") => self.push(" "),
            b"gap" => self.push(" [\u{2026}] "),
            _ => {}
        }
    }

    fn end(&mut self, name: &[u8]) {
        let Some(open) = self.open.pop() else { return };
        self.buckwalter = open.buckwalter;
        let in_entry = self.open.iter().any(|o| o.name == b"entryFree");
        if !self.inside || in_entry {
            return;
        }
        if name == b"seg" && self.open.last().is_some_and(|o| o.name == b"l") {
            self.halves.push(tidy(&std::mem::take(&mut self.text)));
            return;
        }
        if let Some((text, halves, start, label)) = open.interrupted {
            let note = tidy(&std::mem::replace(&mut self.text, text));
            if !note.is_empty() {
                self.notes.push(Block {
                    part: Part::Paratext,
                    page: self.page,
                    ..block(Kind::Paragraph, note)
                });
            }
            (self.halves, self.start, self.label, self.kind) = (halves, start, label, open.kind);
            return;
        }
        let passage = matches!(name, b"head" | b"p" | b"ab" | b"item" | b"l" | b"entryFree");
        if passage || CONTAINERS.contains(&name) {
            self.flush();
            self.kind = open.kind;
        }
        if name.starts_with(b"div") {
            self.depth = self.depth.saturating_sub(1);
        }
        if name == b"text" {
            self.inside = self.open.iter().any(|o| o.name == b"text");
        }
    }

    fn push(&mut self, text: &str) {
        if !self.inside {
            return;
        }
        if self.start.is_none() && !text.trim().is_empty() {
            self.start = self.page;
        }
        // An asterisk of the dictionary, not the letter dhal, unless that is what the entry is on.
        let sign = text.trim() == "*" && !self.on_dhal && self.open.last().is_some_and(|o| o.name == b"orth");
        match self.buckwalter && !sign {
            true => self.text.push_str(&arabic(text)),
            false => self.text.push_str(text),
        }
    }

    fn flush(&mut self) {
        let rest = tidy(&std::mem::take(&mut self.text));
        let mut halves = std::mem::take(&mut self.halves);
        if !halves.is_empty() && !rest.is_empty() {
            halves.push(rest.clone());
        }
        halves.retain(|h| !h.is_empty());
        let text = if halves.is_empty() { rest } else { halves.join(HEMISTICH_GAP) };
        let start = self.start.take();
        if !text.is_empty() {
            let level = match self.kind {
                Kind::Heading if self.open.iter().any(|o| o.name == b"front") => 1,
                Kind::Heading => self.depth.max(1) + u8::from(self.masthead),
                Kind::Entry => 1,
                _ => 0,
            };
            let hemistichs = if halves.len() > 1 { halves } else { Vec::new() };
            let label = self.label.take();
            self.out.push(Block { level, page: start, label, hemistichs, ..block(self.kind, text) });
        }
        self.out.append(&mut self.notes);
    }
}

/// Turns Buckwalter letters into Arabic. Perseus writes the hamza seats with a second sign.
fn arabic(text: &str) -> String {
    const LATIN: &str = "'AbptvjHxd*rzs$SDTZEgfqklmnhwYyFNKaui~o`_";
    const ARABIC: &str = concat!(
        "\u{621}\u{627}\u{628}\u{629}\u{62a}\u{62b}\u{62c}\u{62d}\u{62e}\u{62f}\u{630}\u{631}\u{632}\u{633}",
        "\u{634}\u{635}\u{636}\u{637}\u{638}\u{639}\u{63a}\u{641}\u{642}\u{643}\u{644}\u{645}\u{646}\u{647}",
        "\u{648}\u{649}\u{64a}\u{64b}\u{64c}\u{64d}\u{64e}\u{64f}\u{650}\u{651}\u{652}\u{670}\u{640}",
    );
    let mut out = String::with_capacity(text.len() * 2);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let seat = match (c, chars.peek()) {
            ('A', Some('^')) => Some('أ'),
            ('A', Some('_')) => Some('إ'),
            ('A', Some('=')) => Some('آ'),
            ('A', Some('@')) => Some('ٱ'),
            ('w', Some('^')) => Some('ؤ'),
            ('y' | 'Y', Some('^')) => Some('ئ'),
            _ => None,
        };
        if let Some(seat) = seat {
            chars.next();
            out.push(seat);
            continue;
        }
        out.push(LATIN.chars().zip(ARABIC.chars()).find(|(latin, _)| *latin == c).map_or(c, |(_, a)| a));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_buckwalter() {
        assert_eq!(arabic("Ealayoka bika*aA"), "عَلَيْكَ بِكَذَا");
        assert_eq!(arabic("biA@loEilomi A^axa*a"), "بِٱلْعِلْمِ أَخَذَ");
        assert_eq!(arabic("$ayo'N"), "\u{634}\u{64e}\u{64a}\u{652}\u{621}\u{64c}");
    }

    #[test]
    fn reads_passages_notes_and_verse() {
        let source = r#"<TEI><teiHeader><title>no</title></teiHeader><text><body><div><pb n="7"/>
            <head>One</head><p>First <note>aside</note>part<lb/>and <pb n="8"/>more &amp; &#1576;</p>
            <l n="1"><seg n="a">right</seg><seg n="b">left</seg></l></div></body></text></TEI>"#;
        let mut out = Vec::new();
        read(source, false, &mut out).unwrap();
        let seen: Vec<_> = out.iter().map(|b| (b.kind, b.level, b.part, b.page, b.text.as_str())).collect();
        let verse = format!("right{HEMISTICH_GAP}left");
        assert_eq!(
            seen,
            [
                (Kind::Heading, 1, Part::Main, Some(7), "One"),
                (Kind::Paragraph, 0, Part::Main, Some(7), "First part and more & ب"),
                (Kind::Paragraph, 0, Part::Paratext, Some(7), "aside"),
                (Kind::Verse, 0, Part::Main, Some(8), verse.as_str()),
            ]
        );
        assert_eq!(out[3].hemistichs, ["right", "left"]);
    }
}
