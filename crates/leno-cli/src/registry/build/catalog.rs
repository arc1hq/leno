//! `kits/catalog.toml`, the one file people write.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::super::item::Note;
use super::super::kit::{Catalog, Component};
use super::manifest::Dependencies;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Source {
    pub public_helpers: Vec<String>,
    /// Items of earlier releases that are gone from a kit.
    #[serde(default)]
    pub removed: Vec<String>,
    /// Where apps get the crates that are paths in this repo.
    pub crates: Dependencies,
    pub kits: BTreeMap<String, KitSource>,
    #[serde(default)]
    pub also: BTreeMap<String, Vec<String>>,
    #[serde(default, rename = "note")]
    pub notes: Vec<Note>,
    #[serde(rename = "component")]
    pub components: Vec<Component>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct KitSource {
    /// The folder of the crate that tests the kit.
    #[serde(rename = "crate")]
    pub folder: String,
    /// The folder of an app that opens a window with the kit.
    pub app: String,
    pub new_app: Dependencies,
}

impl Source {
    pub fn read(text: &str) -> Result<Self, String> {
        let source: Self = toml::from_str(text).map_err(|error| error.to_string())?;
        let mut faults = Vec::new();
        for (at, component) in source.components.iter().enumerate() {
            let name = &component.name;
            if source.components[..at].iter().any(|c| c.name == *name) {
                faults.push(format!("`{name}` appears twice"));
            }
            if name.is_empty() || !name.split('-').all(is_word) {
                faults.push(format!("`{name}` is not a name like `button-group`"));
            }
        }
        if faults.is_empty() {
            Ok(source)
        } else {
            Err(faults.join("\n"))
        }
    }

    pub fn json(&self) -> Catalog {
        Catalog {
            components: self.components.clone(),
            notes: self.notes.clone(),
        }
    }

    pub fn has(&self, name: &str) -> bool {
        self.components.iter().any(|c| c.name == name)
    }
}

fn is_word(word: &str) -> bool {
    !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}
