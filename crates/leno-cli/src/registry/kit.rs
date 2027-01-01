//! The generated files in `kits/`, and how they become items. They hold no code,
//! hashes or Leno versions, so an edit to a component changes one file.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::item::{
    Crate, Error, File, INDEX_SCHEMA_URL, ITEM_SCHEMA_URL, Index, IndexFile, IndexItem, Item, Kind,
    Module, Note, SCHEMA, Source,
};

/// The oldest CLI that reads what this one writes.
const OLDEST_CLI: &str = "0.1.0";
/// Stands for the Leno version in a crate's version or tag.
pub const VERSION: &str = "{version}";

/// `kits/<renderer>.json`: what the generator found in the source.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kit {
    pub renderer: String,
    pub edition: String,
    pub rust: String,
    pub items: Vec<KitItem>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KitItem {
    pub name: String,
    pub kind: Kind,
    pub license: String,
    pub file: String,
    pub module: Module,
    pub needs: Vec<String>,
    /// What the documented example uses beyond the needs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub example: Vec<String>,
    pub crates: Vec<Crate>,
}

/// `kits/catalog.json`: `catalog.toml` for readers without a TOML parser.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalog {
    /// In the order the site shows them.
    pub components: Vec<Component>,
    pub notes: Vec<Note>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Component {
    pub name: String,
    pub title: String,
    pub category: String,
    pub icon: String,
    pub description: String,
    /// Pairs of keys and what they do.
    pub keys: Vec<(String, String)>,
}

/// `kits/old/<version>.json`: an earlier release, so that `update` can merge edits into its
/// files and `add` can add more of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Old {
    pub catalog: Catalog,
    pub kits: Vec<OldKit>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OldKit {
    pub kit: Kit,
    /// By file name.
    pub code: BTreeMap<String, String>,
}

/// One version of one kit, as published.
#[derive(Clone, Debug)]
pub struct Release {
    pub index: Index,
    pub items: Vec<Item>,
}

impl Kit {
    /// Adds the code, the hashes and the version.
    pub fn release<'a>(
        &self,
        catalog: &Catalog,
        version: &str,
        code: impl Fn(&str) -> Option<&'a str>,
    ) -> Result<Release, Error> {
        let items = self
            .items
            .iter()
            .map(|item| {
                let code = code(&item.file).ok_or_else(|| Error::File(item.file.clone()))?;
                Ok(self.item(item, catalog, version, code))
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let index = Index {
            schema_url: Some(INDEX_SCHEMA_URL.to_owned()),
            schema: SCHEMA,
            cli: OLDEST_CLI.to_owned(),
            version: version.to_owned(),
            renderer: self.renderer.clone(),
            items: items.iter().map(entry).collect::<Result<_, _>>()?,
            notes: catalog
                .notes
                .iter()
                .filter(|note| note.is_for(&self.renderer))
                .cloned()
                .collect(),
        };
        Ok(Release { index, items })
    }

    fn item(&self, item: &KitItem, catalog: &Catalog, version: &str, code: &str) -> Item {
        let facts = catalog.components.iter().find(|c| c.name == item.name);
        Item {
            schema_url: Some(ITEM_SCHEMA_URL.to_owned()),
            schema: SCHEMA,
            cli: OLDEST_CLI.to_owned(),
            version: version.to_owned(),
            renderer: self.renderer.clone(),
            name: item.name.clone(),
            kind: item.kind,
            title: facts.map(|c| c.title.clone()),
            description: facts.map(|c| c.description.clone()),
            category: facts.map(|c| c.category.clone()),
            docs: facts.map(|c| format!("https://leno.rs/components/{}/{}", self.renderer, c.name)),
            edition: self.edition.clone(),
            rust: Some(self.rust.clone()),
            license: item.license.clone(),
            needs: item.needs.clone(),
            crates: item.crates.iter().map(|krate| krate.at(version)).collect(),
            files: vec![File {
                path: item.file.clone(),
                sha256: sha256(code),
                content: code.to_owned(),
                license: None,
                module: Some(item.module.clone()),
            }],
        }
    }
}

impl Crate {
    fn at(&self, version: &str) -> Self {
        let mut krate = self.clone();
        match &mut krate.source {
            Source::Version(text) | Source::Tag { tag: text, .. } => {
                *text = text.replace(VERSION, version);
            }
            Source::Rev { .. } => {}
        }
        krate
    }
}

fn entry(item: &Item) -> Result<IndexItem, Error> {
    Ok(IndexItem {
        name: item.name.clone(),
        kind: item.kind,
        title: item.title.clone(),
        description: item.description.clone(),
        category: item.category.clone(),
        docs: item.docs.clone(),
        needs: item.needs.clone(),
        crates: item.crates.clone(),
        sha256: sha256(&json(item)?),
        files: item
            .files
            .iter()
            .map(|file| IndexFile {
                path: file.path.clone(),
                sha256: file.sha256.clone(),
                module: file.module.clone(),
            })
            .collect(),
    })
}

/// The bytes of a published file. Hashes depend on them.
pub fn json(value: &impl Serialize) -> Result<String, Error> {
    Ok(serde_json::to_string_pretty(value)? + "\n")
}

#[must_use]
pub fn sha256(text: &str) -> String {
    use std::fmt::Write as _;
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}
