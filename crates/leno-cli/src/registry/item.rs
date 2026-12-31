//! The registry's JSON: one item, and the index of one version and renderer.
//! Unknown fields are ignored. An unknown schema version is an error.

use std::fmt;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub const SCHEMA: u32 = 1;
pub const ITEM_SCHEMA_URL: &str = "https://leno.rs/schema/item-1.json";
pub const INDEX_SCHEMA_URL: &str = "https://leno.rs/schema/index-1.json";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    #[serde(rename = "$schema", default, skip_serializing_if = "Option::is_none")]
    pub schema_url: Option<String>,
    pub schema: u32,
    /// The oldest `leno-cli` that installs this correctly.
    pub cli: String,
    pub version: String,
    pub renderer: String,
    pub name: String,
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The group `leno list` shows it in. Components always have one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docs: Option<String>,
    #[serde(default = "edition")]
    pub edition: String,
    /// The oldest Rust that compiles it: `1.88`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rust: Option<String>,
    pub license: String,
    /// Direct needs, by item name. Follow them to get the whole set.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub crates: Vec<Crate>,
    pub files: Vec<File>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Installed by `init`.
    Base,
    /// Listed.
    Component,
    /// Hidden. Comes with the components that need it.
    Helper,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct File {
    /// One file name, never a folder and never `mod.rs`.
    pub path: String,
    /// Of `content`.
    pub sha256: String,
    pub content: String,
    /// The SPDX expression, if it differs from the item's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<Module>,
}

/// A file's lines in `mod.rs`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Module {
    pub public: bool,
    /// Names for `pub use <file>::{..};`, sorted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exports: Vec<String>,
}

/// One entry of `[dependencies]`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawCrate", into = "RawCrate")]
pub struct Crate {
    /// The key in Cargo.toml.
    pub name: String,
    /// The published name, if it is different.
    pub package: Option<String>,
    pub source: Source,
    pub features: Vec<String>,
    pub default_features: bool,
    pub when: When,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// crates.io: `0.3.0`, or `=0.1.0` when pinned.
    Version(String),
    Tag {
        git: String,
        tag: String,
    },
    Rev {
        git: String,
        rev: String,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum When {
    #[default]
    Always,
    /// Only when `init` sets up a package that did not use the renderer yet.
    /// The same crate may also appear with `always`. Add the features of both.
    NewApp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Index {
    #[serde(rename = "$schema", default, skip_serializing_if = "Option::is_none")]
    pub schema_url: Option<String>,
    pub schema: u32,
    pub cli: String,
    pub version: String,
    pub renderer: String,
    /// Sorted by name.
    pub items: Vec<IndexItem>,
    /// Every breaking change so far, oldest first. `update` prints the ones it crosses.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Note>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    /// The last version without the change. Shown when updating from it or an older one.
    pub after: String,
    pub item: String,
    /// Both renderers, if absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renderer: Option<String>,
    pub text: String,
}

impl Note {
    #[must_use]
    pub fn is_for(&self, renderer: &str) -> bool {
        self.renderer.as_deref().is_none_or(|name| name == renderer)
    }
}

/// An item without its code. Has everything `leno.lock` records.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexItem {
    pub name: String,
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docs: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub crates: Vec<Crate>,
    /// Of the item's JSON file, byte for byte.
    pub sha256: String,
    pub files: Vec<IndexFile>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexFile {
    pub path: String,
    pub sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<Module>,
}

#[derive(Debug)]
pub enum Error {
    /// The file uses a schema this CLI does not know.
    Schema {
        found: u64,
    },
    Json(serde_json::Error),
    /// The bundle has no such renderer.
    Renderer(String),
    /// The generated files name a file that is not there.
    File(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Schema { found } if *found > u64::from(SCHEMA) => write!(
                f,
                "this registry uses schema {found}, but this leno reads schema {SCHEMA}. Install a newer leno-cli"
            ),
            Self::Schema { found } => write!(
                f,
                "this registry uses schema {found}, but this leno reads schema {SCHEMA}"
            ),
            Self::Json(error) => write!(f, "the registry file is not valid: {error}"),
            Self::File(name) => write!(f, "`{name}` is missing from the kit"),
            Self::Renderer(name) => write!(f, "leno has no components for `{name}`"),
        }
    }
}

impl std::error::Error for Error {}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

impl From<Error> for String {
    fn from(error: Error) -> Self {
        error.to_string()
    }
}

/// Checks the schema version first, so a newer file never fails on its shape.
pub fn parse<T: DeserializeOwned>(text: &str) -> Result<T, Error> {
    #[derive(Deserialize)]
    struct Version {
        schema: u64,
    }
    let Version { schema } = serde_json::from_str(text)?;
    if schema != u64::from(SCHEMA) {
        return Err(Error::Schema { found: schema });
    }
    Ok(serde_json::from_str(text)?)
}

impl Item {
    pub fn parse(text: &str) -> Result<Self, Error> {
        parse(text)
    }
}

impl Index {
    pub fn parse(text: &str) -> Result<Self, Error> {
        parse(text)
    }

    #[must_use]
    pub fn item(&self, name: &str) -> Option<&IndexItem> {
        self.items.iter().find(|item| item.name == name)
    }
}

fn edition() -> String {
    "2024".to_owned()
}

#[derive(Serialize, Deserialize)]
struct RawCrate {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    package: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    git: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rev: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    features: Vec<String>,
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    default_features: bool,
    #[serde(default, skip_serializing_if = "is_always")]
    when: When,
}

fn yes() -> bool {
    true
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde passes references")]
fn is_yes(value: &bool) -> bool {
    *value
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde passes references")]
fn is_always(when: &When) -> bool {
    *when == When::Always
}

impl TryFrom<RawCrate> for Crate {
    type Error = String;

    fn try_from(raw: RawCrate) -> Result<Self, String> {
        let source = match (raw.version, raw.git, raw.tag, raw.rev) {
            (Some(version), None, None, None) => Source::Version(version),
            (None, Some(git), Some(tag), None) => Source::Tag { git, tag },
            (None, Some(git), None, Some(rev)) => Source::Rev { git, rev },
            _ => {
                return Err(format!(
                    "crate `{}` needs a version, or git with a tag or rev",
                    raw.name
                ));
            }
        };
        Ok(Self {
            name: raw.name,
            package: raw.package,
            source,
            features: raw.features,
            default_features: raw.default_features,
            when: raw.when,
        })
    }
}

impl From<Crate> for RawCrate {
    fn from(krate: Crate) -> Self {
        let (version, git, tag, rev) = match krate.source {
            Source::Version(version) => (Some(version), None, None, None),
            Source::Tag { git, tag } => (None, Some(git), Some(tag), None),
            Source::Rev { git, rev } => (None, Some(git), None, Some(rev)),
        };
        Self {
            name: krate.name,
            package: krate.package,
            version,
            git,
            tag,
            rev,
            features: krate.features,
            default_features: krate.default_features,
            when: krate.when,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEM: &str = r#"{
        "schema": 1, "cli": "0.1.0", "version": "0.1.0", "renderer": "rune",
        "name": "badge", "kind": "component", "license": "MIT-0", "later": [1],
        "crates": [
            { "name": "leno-rune", "git": "https://x.y/z", "tag": "v0.1.0", "later": 1 },
            { "name": "leno-theme", "version": "=0.1.0" },
            { "name": "rune", "git": "https://x.y/r", "rev": "abc", "default_features": false, "when": "new-app" }
        ],
        "files": [{ "path": "badge.rs", "sha256": "", "content": "", "later": {} }]
    }"#;

    #[test]
    fn unknown_fields_are_ignored() {
        let item = Item::parse(ITEM).unwrap();
        assert_eq!(item.edition, "2024");
        assert_eq!(item.crates[1].source, Source::Version("=0.1.0".to_owned()));
        assert_eq!(item.crates[2].when, When::NewApp);
        let text = serde_json::to_string(&item).unwrap();
        assert!(!text.contains("later"));
        assert_eq!(Item::parse(&text).unwrap(), item);
    }

    #[test]
    fn a_newer_schema_is_named_before_its_shape_fails() {
        let error = Item::parse(r#"{ "schema": 2, "everything": "moved" }"#).unwrap_err();
        assert!(error.to_string().contains("schema 2"), "{error}");
        assert!(error.to_string().contains("newer leno-cli"), "{error}");
    }

    #[test]
    fn a_crate_has_exactly_one_source() {
        for bad in [
            r#"{ "name": "a" }"#,
            r#"{ "name": "a", "git": "https://x" }"#,
            r#"{ "name": "a", "version": "1.0.0", "git": "https://x", "tag": "v1" }"#,
        ] {
            let error = serde_json::from_str::<Crate>(bad).unwrap_err();
            assert!(error.to_string().contains("crate `a`"), "{error}");
        }
    }
}
