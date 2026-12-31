//! Core of [Open Islamic Repo](https://openislamicrepo.com): a catalog of Islamic scholarly
//! works, script-aware search, verified downloads and export to common formats.
//!
//! A copy of the catalog is built in, so search works offline. Works held by other open
//! repositories, such as Hadith API and Quran JSON, are listed after it.
//!
//! ```
//! use isrepo_core::{Filter, Library};
//!
//! let library = Library::open("/tmp/isrepo-doc")?;
//! let hits = library.search("buhari", &Filter::default());
//! assert_eq!(hits[0].slug, "0256-bukhari-sahih-al-bukhari");
//! # Ok::<(), isrepo_core::Error>(())
//! ```

#![warn(rust_2018_idioms)]

mod catalog;
mod cite;
mod compare;
mod document;
mod error;
mod export;
mod library;
#[cfg(feature = "net")]
mod net;
mod pdf;
mod places;
mod readers;
mod search;
mod tei;
mod text;

pub use catalog::{Edition, Relation, Source, Work};
pub use cite::{Citation, Cited, Day, Line, Spot, Style};
pub use compare::{Alignment, Row, Stretch};
pub use document::{Document, Manner, Paper, Pointer};
pub use error::Error;
pub use export::{escape, export, ExportOptions, Format};
pub use library::{default_home, Library, SEPARATOR};
#[cfg(feature = "net")]
pub use net::download;
pub use places::{addresses, set_aside, worth_waiting};
pub use readers::parse_files;
pub use search::{fold, Filter, Sort, Years};
pub use text::{parse, Block, Kind, Part};

pub type Result<T> = std::result::Result<T, Error>;
