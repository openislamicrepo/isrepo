use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Names by language code, plus `canonical`.
pub type Names = BTreeMap<String, String>;

/// One work. Unknown fields of newer catalogs are kept in `extra`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Work {
    pub id: String,
    pub slug: String,
    pub title: Names,
    pub author: Names,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub author_death_hijri: Option<i32>,
    #[serde(default)]
    pub author_death_ce: Option<i32>,
    pub category: String,
    pub original_language: String,
    pub languages: Vec<String>,
    #[serde(default)]
    pub relations: Vec<Relation>,
    pub sources: Vec<Edition>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Relation {
    #[serde(rename = "type")]
    pub kind: String,
    pub target: String,
}

/// One edition of a work, as held by an archive.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Edition {
    /// Permanent ID in Open Islamic Repo: `oir-000023.ar.1`. Editions held elsewhere have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub source_id: String,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub upstream_id: Option<String>,
    #[serde(default)]
    pub upstream_version: Option<String>,
    #[serde(default)]
    pub upstream_url: Option<String>,
    #[serde(rename = "type")]
    pub layer: String,
    pub format: String,
    pub language: String,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub external_url: Option<String>,
    /// File names of an edition in several files. `external_url` is then their folder.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<String>,
    #[serde(default)]
    pub size_bytes: Option<u64>,
    #[serde(default)]
    pub checksum_sha256: Option<String>,
    pub license: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// An archive that editions come from.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Work {
    pub fn title(&self) -> &str {
        name(&self.title)
    }

    pub fn author(&self) -> &str {
        name(&self.author)
    }

    /// Whether the work is in Open Islamic Repo itself, not in another repository.
    pub fn is_ours(&self) -> bool {
        self.id.starts_with("oir-")
    }

    /// The catalog gives the Quran an author and a year of death, as its form requires.
    pub fn has_author(&self) -> bool {
        !self.slug.ends_with("quran-mushaf")
    }

    /// Title in the original language, if it is recorded.
    pub fn original_title(&self) -> Option<&str> {
        self.title.get(&self.original_language).map(String::as_str)
    }
}

fn name(names: &Names) -> &str {
    names.get("canonical").map_or("", String::as_str)
}
