//! `leno.lock`: one Leno version for the app, and what it wrote. Edited in place,
//! so that keys of a newer leno survive.

use serde::{Deserialize, Serialize};
use toml_edit::{ArrayOfTables, DocumentMut, Item as Toml, Table, Value};

use crate::failure::{Failure, Result};
use crate::registry::item::{Crate, IndexItem, Module};

pub const FILE: &str = "leno.lock";
const SCHEMA: i64 = 1;
const TOP: &str = "# Written by leno. Commit this file. Do not edit it by hand.\n";

/// The original of a file, whatever the user made of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockedFile {
    pub path: String,
    pub sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<Module>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct LockedItem {
    pub name: String,
    /// The user named it. Otherwise another item brought it.
    #[serde(default)]
    pub requested: bool,
    #[serde(default)]
    pub needs: Vec<String>,
    #[serde(default)]
    pub crates: Vec<Crate>,
    pub files: Vec<LockedFile>,
}

impl LockedItem {
    pub fn new(item: &IndexItem, requested: bool) -> Self {
        Self {
            name: item.name.clone(),
            requested,
            needs: item.needs.clone(),
            crates: item.crates.clone(),
            files: item
                .files
                .iter()
                .map(|file| LockedFile {
                    path: file.path.clone(),
                    sha256: file.sha256.clone(),
                    module: file.module.clone(),
                })
                .collect(),
        }
    }
}

pub struct Lock {
    doc: DocumentMut,
    pub renderer: String,
    pub version: String,
    pub items: Vec<LockedItem>,
}

#[derive(Deserialize)]
struct Shape {
    renderer: String,
    registry: Registries,
    #[serde(default, rename = "item")]
    items: Vec<LockedItem>,
}

#[derive(Deserialize)]
struct Registries {
    leno: Own,
}

#[derive(Deserialize)]
struct Own {
    version: String,
}

/// Lower case with `-`.
pub fn item_name(name: &str) -> bool {
    let part = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    };
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.len() <= 64
        && name.split('-').all(part)
}

/// One lower-case file name with a known ending. The same rule as in the schema.
pub fn file_name(path: &str) -> bool {
    const ENDINGS: [&str; 8] = ["rs", "wgsl", "svg", "png", "ttf", "otf", "woff2", "txt"];
    const RESERVED: [&str; 8] = ["mod", "lib", "main", "build", "con", "prn", "aux", "nul"];
    path.split_once('.').is_some_and(|(stem, ending)| {
        ENDINGS.contains(&ending)
            && !RESERVED.contains(&stem)
            && stem.starts_with(|c: char| c.is_ascii_lowercase())
            && stem
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    })
}

fn broken(why: impl std::fmt::Display) -> Failure {
    Failure::new("invalid_lock", format!("{FILE} cannot be read: {why}"))
        // Without `HEAD`, Git refuses this for a file with a conflict.
        .hint(format!("Restore it:  git checkout HEAD -- {FILE}"))
}

impl Lock {
    pub fn new(renderer: &str, version: &str) -> Self {
        let mut doc = DocumentMut::new();
        doc.insert("schema", toml_edit::value(SCHEMA));
        doc.insert("renderer", toml_edit::value(renderer));
        doc.decor_mut().set_prefix(TOP);
        let mut own = Table::new();
        own.insert("version", toml_edit::value(version));
        let mut registry = Table::new();
        registry.set_implicit(true);
        registry.insert("leno", Toml::Table(own));
        doc.insert("registry", Toml::Table(registry));
        Self {
            doc,
            renderer: renderer.to_owned(),
            version: version.to_owned(),
            items: Vec::new(),
        }
    }

    pub fn parse(text: &str) -> Result<Self> {
        if text.lines().any(|line| line.starts_with("<<<<<<< ")) {
            return Err(Failure::new(
                "invalid_lock",
                format!("{FILE} still has conflict marks from Git"),
            )
            // Git shares lines between the blocks of both sides, so deleting the marks is not enough.
            .hint(format!("Keep your side:  git checkout --ours -- {FILE}"))
            .hint(format!("Then copy in the whole [[item]] blocks that only the other side has:  git show :3:./{FILE}")));
        }
        let doc: DocumentMut = text.parse().map_err(broken)?;
        match doc.get("schema").and_then(Toml::as_integer) {
            Some(SCHEMA) => {}
            Some(newer) if newer > SCHEMA => {
                return Err(Failure::new(
                    "cli_too_old",
                    format!("{FILE} was written by a newer leno"),
                )
                .hint("Install a newer leno-cli"));
            }
            _ => return Err(broken("it has no `schema = 1`")),
        }
        let shape: Shape = toml_edit::de::from_document(doc.clone()).map_err(broken)?;
        for item in &shape.items {
            if let Some(file) = item.files.iter().find(|file| !file_name(&file.path)) {
                return Err(broken(format!(
                    "`{}` is not a file leno could have written",
                    file.path.escape_debug()
                )));
            }
            if !item_name(&item.name) {
                return Err(broken(format!(
                    "`{}` is not an item",
                    item.name.escape_debug()
                )));
            }
        }
        if semver::Version::parse(&shape.registry.leno.version).is_err() {
            return Err(broken("its version is not a version"));
        }
        Ok(Self {
            doc,
            renderer: shape.renderer,
            version: shape.registry.leno.version,
            items: shape.items,
        })
    }

    pub fn item(&self, name: &str) -> Option<&LockedItem> {
        self.items.iter().find(|item| item.name == name)
    }

    pub fn file(&self, path: &str) -> Option<&LockedFile> {
        self.items
            .iter()
            .flat_map(|item| &item.files)
            .find(|file| file.path == path)
    }

    /// The text after the change. Items stay sorted, so that branches merge.
    pub fn with(&self, version: &str, items: &[LockedItem]) -> Result<String> {
        let mut doc = self.doc.clone();
        if self.version != version {
            doc["registry"]["leno"]["version"] = toml_edit::value(version);
        }
        let old: Vec<Table> = doc
            .remove("item")
            .and_then(|item| item.into_array_of_tables().ok())
            .into_iter()
            .flat_map(ArrayOfTables::into_iter)
            .collect();
        let mut items: Vec<_> = items.iter().collect();
        items.sort_by(|a, b| a.name.cmp(&b.name));
        let mut tables = ArrayOfTables::new();
        for (index, item) in items.into_iter().enumerate() {
            let same =
                |table: &&Table| table.get("name").and_then(Toml::as_str) == Some(&item.name);
            let mut table = old.iter().find(same).cloned().unwrap_or_default();
            fill(&mut table, item).map_err(|error| broken(error.to_string()))?;
            table.set_position(isize::try_from(index + 1000).ok());
            tables.push(table);
        }
        if !tables.is_empty() {
            doc.insert("item", Toml::ArrayOfTables(tables));
        }
        Ok(doc.to_string())
    }
}

type Encoded<T> = std::result::Result<T, toml_edit::ser::Error>;

fn encode(value: &impl Serialize) -> Encoded<Value> {
    value.serialize(toml_edit::ser::ValueSerializer::new())
}

fn fill(table: &mut Table, item: &LockedItem) -> Encoded<()> {
    // An unchanged entry keeps its bytes.
    let old: Option<LockedItem> =
        toml_edit::de::from_document(DocumentMut::from(table.clone())).ok();
    if old.as_ref() == Some(item) {
        return Ok(());
    }
    table.insert("name", toml_edit::value(&item.name));
    if item.requested {
        table.insert("requested", toml_edit::value(true));
    } else {
        table.remove("requested");
    }
    for (key, value, empty) in [
        ("needs", encode(&item.needs)?, item.needs.is_empty()),
        ("crates", encode(&item.crates)?, item.crates.is_empty()),
        ("files", encode(&item.files)?, false),
    ] {
        if empty {
            table.remove(key);
        } else {
            table.insert(key, Toml::Value(value));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::item::Source;

    fn item(name: &str, requested: bool) -> LockedItem {
        LockedItem {
            name: name.to_owned(),
            requested,
            needs: vec!["style".to_owned()],
            crates: vec![Crate {
                name: "leno-theme".to_owned(),
                package: None,
                source: Source::Version("=0.1.0".to_owned()),
                features: Vec::new(),
                default_features: true,
                when: crate::registry::item::When::Always,
            }],
            files: vec![LockedFile {
                path: format!("{name}.rs"),
                sha256: "ab".to_owned(),
                module: Some(Module {
                    public: true,
                    exports: vec!["Button".to_owned()],
                }),
            }],
        }
    }

    const TEXT: &str = r#"# Written by leno. Commit this file. Do not edit it by hand.
schema = 1
renderer = "gpui"

[registry.leno]
version = "0.1.0"

[[item]]
name = "badge"
needs = ["style"]
crates = [{ name = "leno-theme", version = "=0.1.0" }]
files = [{ path = "badge.rs", sha256 = "ab", module = { public = true, exports = ["Button"] } }]

[[item]]
name = "button"
requested = true
needs = ["style"]
crates = [{ name = "leno-theme", version = "=0.1.0" }]
files = [{ path = "button.rs", sha256 = "ab", module = { public = true, exports = ["Button"] } }]
"#;

    #[test]
    fn it_is_sorted_and_reads_back() {
        let items = [item("button", true), item("badge", false)];
        let text = Lock::new("gpui", "0.1.0").with("0.1.0", &items).unwrap();
        assert_eq!(text, TEXT);
        let lock = Lock::parse(&text).unwrap();
        assert_eq!(
            (lock.renderer.as_str(), lock.version.as_str()),
            ("gpui", "0.1.0")
        );
        assert_eq!(lock.item("button"), Some(&items[0]));
        assert_eq!(lock.with("0.1.0", &lock.items).unwrap(), text);
    }

    #[test]
    fn keys_of_a_newer_leno_survive() {
        let text = TEXT
            .replace("requested = true", "requested = true\npinned = \"why\"")
            .replace(
                "version = \"0.1.0\"\n\n",
                "version = \"0.1.0\"\nurl = \"x\"\n\n",
            );
        let lock = Lock::parse(&text).unwrap();
        let mut items = lock.items.clone();
        items[1].needs.push("theme".to_owned());
        items.push(item("card", true));
        let after = lock.with("0.2.0", &items).unwrap();
        assert!(
            after.contains("pinned = \"why\"") && after.contains("url = \"x\""),
            "{after}"
        );
        assert!(
            after.contains("version = \"0.2.0\"") && after.contains("name = \"card\""),
            "{after}"
        );
        assert_eq!(Lock::parse(&after).unwrap().items.len(), 3);
    }

    #[test]
    fn a_bad_lock_is_refused() {
        let fails = |text: &str, code: &str| {
            let found = Lock::parse(text).err().map(|error| error.code);
            assert_eq!(found, Some(code), "{text}");
        };
        fails(&TEXT.replace("schema = 1", "schema = 2"), "cli_too_old");
        fails(
            &TEXT.replace(
                "[[item]]\nname = \"badge\"",
                "<<<<<<< HEAD\n[[item]]\nname = \"badge\"",
            ),
            "invalid_lock",
        );
        for path in [
            "../x.rs", "/x.rs", "mod.rs", "a/b.rs", ".x.rs", "x.sh", "X.rs", "x.y.rs",
        ] {
            fails(&TEXT.replace("badge.rs", path), "invalid_lock");
        }
        fails("", "invalid_lock");
    }
}
