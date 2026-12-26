# isrepo

Search, download and convert Islamic scholarly works from the [Open Islamic Repo](https://github.com/openislamicrepo/openislamicrepo): hadith, tafsir, fiqh, history, literature and more. The catalog is built in, so search works offline.

## Install

```text
pip install isrepo
npm install -g isrepo-js
cargo install isrepo
```

Each gives you the same program under two names, `isr` and `isrepo`. Programs without an installer are attached to every [release](https://github.com/openislamicrepo/isrepo/releases).

## Use

Search in any script or spelling:

```text
isr search buhari
isr search "صحيح البخاري"
isr search mesnevi
isr search "ibn hacer" --category rijal
```

Look at a work, its editions and its commentaries. A work is named by its ID, `oir-000023`, or just `23`:

```text
isr show 23
```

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
| `-e N` | Uses edition N from `isr show` |
| `-o -` | Writes to standard output |

Other commands: `isr list`, `isr sources`, `isr update` for the latest catalog. Add `--json` to any command for machine-readable output, and `--help` for its options.

Conversion removes the markup of the source files and leaves the wording as it is. Page numbers are given only where the source file has them.

## Python

```python
import isrepo

for work in isrepo.search("buhari"):
    print(work["id"], work["title"]["tr"])

text = isrepo.export(23, "txt", links=False)
path = isrepo.fetch(23)
```

## Node

```js
const isrepo = require("isrepo-js");

const [work] = isrepo.search("buhari");
const text = isrepo.exportText(work.id, "txt", { links: false });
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

The program is under the [MIT licence](LICENSE). The built-in catalog is from Open Islamic Repo, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

**The texts have their own licences.** Those from OpenITI are [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/): no commercial use, credit required, and adaptations under the same licence. Every export ends with its source and licence for this reason, also with `--no-links` and `--no-ids`.
