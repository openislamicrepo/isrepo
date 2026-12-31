# isrepo

Search, download and convert Islamic scholarly works from the [Open Islamic Repo](https://github.com/openislamicrepo/openislamicrepo): 7,864 hadith, tafsir, fiqh, history and literature works in 12,690 editions, brought together from many archives. What it does not have yet is found in other open repositories. The catalog is built in, so search works offline.

## Install

```text
pip install isrepo
npm install -g isrepo-js
cargo install isrepo
```

Each gives you the same program under two names, `isr` and `isrepo`. Programs without an installer are attached to every [release](https://github.com/openislamicrepo/isrepo/releases).

## The app

A workspace for reading and writing, in twenty languages and nine looks. The library stands on shelves by century. Every text opens in a tab of its own, two of them side by side if you like, with the contents on one side and the edition, its permanent ID and its citation on the other.

```text
isr app
```

It comes with every one of the packages above and needs nothing else. It opens in a window of Chrome, Edge, Chromium or Brave, or in a tab of another browser, and ends when you close it. It works on this computer only: the page is served to your own browser, nothing is sent anywhere, and texts are downloaded once and then read offline.

| Option | Effect |
| :--- | :--- |
| `--tab` | Opens a tab of the default browser instead of a window |
| `--no-open` | Only prints the address |
| `--port N` | Uses this port instead of any free one |

What it can do:

- **Two texts together.** Drag a tab to the side, or press Alt S. Two editions scroll together: the app finds the passage of one in the other, whatever their page numbers.
- **Compare editions.** The differences between two editions of a work are marked word by word. Vowel signs, punctuation and variants of a letter do not count.
- **Write.** Documents with headings, lists, tables, quotations and footnotes. Words selected in a text go into your document with a footnote that cites their page. The bibliography writes itself, in APA, Chicago, MLA or İSNAD, and a document becomes a Word, PDF, HTML or Markdown file.
- **Your own copy.** Copy a section into a document, change it, and see what you changed. The text in the library stays as it is.
- **Everything from one field.** Ctrl K finds works, IDs such as `23.ar.1`, headings, documents and commands.

`pip` also installs `isrepo-app`, which opens it without a terminal.

Want to open it with a click? Turn on a shortcut in Settings, or from the command line:

```sh
isr app --shortcut         # on the desktop and in the menu of programs
isr app --remove-shortcut
```

Settings also has the paper, typeface, line spacing and width for reading, what is chosen when you export, the catalogue update, the texts on your computer, and a backup of your favourites, notes and reading places.

Prefer an installer? Every [release](https://github.com/openislamicrepo/isrepo/releases) has the app as a program of its own: `deb`, `rpm` and AppImage for Linux, a setup file for Windows, a `dmg` for macOS and an archive for FreeBSD. The Windows and macOS files are not signed by a paid certificate, so the system asks before it opens them the first time.

## Use

Search in any script or spelling:

```text
isr search buhari
isr search "صحيح البخاري"
isr search mesnevi
isr search "ibn hacer" --category rijal
```

Turkish, English and scholarly spellings of a name find the same works: `gazali`, `ghazali`, `Gazzâlî`. An ID is a question too, `isr search oir-11`. `"A phrase"` in quotes is found as it is, a `-word` is left out:

```text
isr search 'sahih -bukhari'
```

Narrow the search by title, author, archive, printed edition or the years in which the author died, in either calendar, and choose the order:

```text
isr search --author gazali --sort oldest
isr search --died 150-300 --category fiqh,usul-al-fiqh
isr search --died-ce 1000-1111 --language fa
isr search umm --imprint "دار المعرفة" --corrected
```

`--corrected` leaves out raw OCR, `--saved` keeps to texts on your computer. The app has the same fields under "Detailed search".

Look at a work, its editions and its commentaries. A work is named by its ID, `oir-000023`, or just `23`:

```text
isr show 23
```

Every work has a lasting link made of its ID, `https://openislamicrepo.com/oir-000023`. `isr show` prints it, and the app can copy and share it.

Download a text. It is checked against its published SHA-256:

```text
isr get 23
```

Convert it to `txt`, `md`, `json` or `csv`:

```text
isr export 23 -f md
isr export 23 -o bukhari.csv
isr export 23 -f txt --pages --no-links --no-ids
```

| Option | Effect |
| :--- | :--- |
| `--no-links` | Leaves out web addresses |
| `--no-ids` | Leaves out work and edition IDs |
| `--pages` | Marks printed volume and page in txt and md, such as `[1/23]`. json and csv always carry them. |
| `-l tr` | Uses the first edition in that language |
| `-e N` | Uses edition N from `isr show` |
| `-o -` | Writes to standard output |

Keep both up to date. The catalog and the program each have a command of their own:

```text
isr update             # the latest catalog
isr upgrade            # the latest version of the program
isr upgrade --check    # only say whether there is one
```

`isr upgrade` works with pip, pipx, uv, npm, pnpm, yarn, bun and cargo, and with a program downloaded from a release. Versions before 0.1.1 do not have it yet; upgrade those once with the tool that installed them, such as `pip install --upgrade isrepo`.

Other commands: `isr list` and `isr sources`. Add `--json` to any command for machine-readable output, and `--help` for its options.

Conversion removes the markup of the source files and leaves the wording as it is. The Perseus dictionaries write Arabic in Latin letters; it is turned back into Arabic script. Page numbers are given only where the source file has them.

Cite a work, or a page of it, in APA, Chicago, MLA or [İSNAD](https://www.isnadsistemi.org), or as BibTeX and RIS for Zotero and other reference managers:

```text
isr cite 23 --page 1/23
isr cite 23 --style isnad --page 1/23
isr cite 23 45 2700 --style bibtex -o sources.bib
```

`--number` takes the number of a hadith, or a verse as `2:255`, and `--names tr` gives Turkish spellings. Names stand as the catalog has them, and pages are those of the print behind the text: compare both with the print before you publish.

## Compare

Every edition in Open Islamic Repo has a permanent ID: the work, the language and a number. It can stand wherever a work is asked for, as `oir-000023.ar.1` or `23.ar.1`.

```text
isr show 23
isr export 23.ar.2 -f txt
isr compare 23.ar.1 23.ar.2
isr --json compare 23.ar.1 23.ar.2 -n 1000 > differences.json
```

`[-words-]` stand only in the first text, `{+words+}` only in the second.

## Notes

Select words while reading in the app to highlight them in one of four colours or to write a note. The words can also be copied together with their citation. All notes stand on a page of their own, with a search, and are written out for word processors (`rtf`), as Markdown, as a table or as a file to load on another device. Each quotation has its citation, and the works stand at the end as a bibliography.

```text
isr notes
isr notes 23 --style isnad --names tr -o notes.rtf
```

Documents written in the app are listed and written out in the same way:

```text
isr docs
isr docs "my article" --style isnad --names tr -o article.docx
isr docs "my article" -f pdf
```

Notes and documents are kept on your computer only, and are a part of the backup in Settings.

## Other repositories

Open Islamic Repo always comes first. After it, `isr` knows 101 works in 349 editions from:

| ID | Repository | What is in it |
| :--- | :--- | :--- |
| `quran-json` | [Quran JSON](https://github.com/risan/quran-json) | The Quran in 15 scripts and readings, 130 translations |
| `hadith-api` | [Hadith API](https://github.com/fawazahmed0/hadith-api) | Ten hadith collections in up to nine languages |
| `open-hadith-data` | [Open Hadith Data](https://github.com/mhashim6/Open-Hadith-Data) | The nine books, with vowel signs, seven of them with a commentary |
| `tafsir-api` | [Tafsir API](https://github.com/spa5k/tafsir_api) | 69 tafsirs and related works in 33 languages |
| `corpus-coranicum` | [Corpus Coranicum](https://github.com/telota/corpus-coranicum-tei) | The Cairo edition, commentary, variants, concordance |
| `openarabicpe` | [Open Arabic Periodical Editions](https://github.com/OpenArabicPE) | Five Arabic journals, 1892 to 1931 |
| `perseus` | [Perseus](https://github.com/cltk/arabic_text_perseus) | The Arabic-English dictionaries of Lane and Salmoné |

Ask for a language, and the edition is taken from there if Open Islamic Repo has none:

```text
isr export 23 -l tr -f md
```

Their works have IDs of their own. An edition can also be named by its upstream ID:

```text
isr search bukhari --source hadith-api
isr show quran-json:translations
isr export tafsir-api:ibn-kathir -l en -f txt
isr export turkish_shahin -f json
```

Each file is fetched from its own repository, at a fixed commit, and checked against a SHA-256 like the rest. If GitHub cannot be reached, texts of ours and the catalog come from the [copy on Hugging Face](https://huggingface.co/datasets/openislamicrepo/openislamicrepo), or a text from the archive it came from. Its checksum has to match in any case. `isr show` tells where a text has gaps. An edition in several files, such as a tafsir with a file per surah, is saved by `isr get` as a folder and by `isr export` as one text.


## Python

```python
import isrepo

for work in isrepo.search("buhari"):
    print(work["id"], work["title"]["tr"])

early = isrepo.search(category="fiqh", died="-300", sort="oldest")

source = isrepo.cite(23, "isnad", page="1/23")
print(source["note"], source["entry"])

text = isrepo.export(23, "txt", links=False)
turkish = isrepo.export(23, "txt", language="tr")
path = isrepo.fetch(23)
```

## Node

```js
const isrepo = require("isrepo-js");

const [work] = isrepo.search("buhari");
const persian = isrepo.search("", { language: "fa", diedCe: "1000-1111" });
const text = isrepo.exportText(work.id, "txt", { links: false });
const { note } = isrepo.cite(work.id, "isnad", { page: "1/23" });
```

## Rust

The core library is [`isrepo-core`](https://crates.io/crates/isrepo-core).

```rust
use isrepo_core::{Filter, Library};

let library = Library::open(isrepo_core::default_home())?;
let works = library.search("buhari", &Filter::default());
```

## Files

Downloaded texts and catalogs are kept in the `isrepo` folder of your user data folder. Set `ISREPO_HOME` to use another place.

## Licence

The program and the app are under the [MIT licence](LICENSE); the fonts of the app are under the [Open Font License](crates/isrepo/ui/fonts/LICENSE.txt). The built-in catalog is from Open Islamic Repo, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

**The texts have their own licences.** Those of other repositories are given as each repository states them; whether that covers a modern translation or tafsir is not checked here. Those from OpenITI are [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/): no commercial use, credit required, and adaptations under the same licence. Every export ends with its source and licence for this reason, also with `--no-links` and `--no-ids`.
