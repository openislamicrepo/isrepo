# isrepo-core

The library behind [`isrepo`](https://github.com/openislamicrepo/isrepo): the Open Islamic Repo catalog, search across Arabic, Persian and Latin spellings, verified downloads, parsers for OpenITI mARkdown, TEI and the JSON and CSV files of seven other open repositories, export to txt, md, json and csv, comparison of two texts, and documents with footnotes as Word, PDF, HTML and Markdown files.

```rust
use isrepo_core::{export, ExportOptions, Filter, Format, Library};

fn main() -> isrepo_core::Result<()> {
    let library = Library::open(isrepo_core::default_home())?;
    let work = library.search("buhari", &Filter::default())[0];
    let edition = library.edition(work, None)?;
    let blocks = library.read(edition)?;
    let source = library.source(&edition.source_id);
    let mut out = std::fs::File::create("bukhari.md")?;
    export(&mut out, Format::Md, work, edition, source, &blocks, ExportOptions::default())
}
```

The `net` feature, on by default, provides downloads. Without it, search, parsing and export still work.

The code is under the MIT licence. The Amiri typeface, used for PDF files, is under the SIL Open Font License. The built-in catalog is from Open Islamic Repo, CC BY 4.0. Texts carry the licence stated for each edition; OpenITI texts are CC BY-NC-SA 4.0 and may not be used commercially.
