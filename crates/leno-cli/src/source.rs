//! Where items come from: the versions inside this CLI, or a folder of versions.

use std::fs;
use std::path::PathBuf;

use semver::Version;

use crate::failure::{Failure, Result, plain};
use crate::lock::{file_name, item_name};
use crate::modrs;
#[cfg(feature = "bundle")]
use crate::registry::bundle;
use crate::registry::item::{Index, Item};
use crate::registry::kit::sha256;

/// A folder like the published one: `<version>/<renderer>/<name>.json`. For tests and rehearsals.
const FOLDER: &str = "LENO_REGISTRY";

pub trait Registry {
    /// The version that `init` installs and `update` moves to.
    fn latest(&self) -> &str;
    fn index(&self, version: &str, renderer: &str) -> Result<Index>;
    fn item(&self, index: &Index, name: &str) -> Result<Item>;
}

pub fn open() -> Result<Box<dyn Registry>> {
    match std::env::var_os(FOLDER) {
        Some(folder) => Ok(Box::new(Folder::open(folder.into())?)),
        None => Ok(Box::new(Bundle)),
    }
}

/// `gpui`, `rune`.
#[cfg(feature = "bundle")]
pub fn renderers() -> Vec<&'static str> {
    bundle::renderers().collect()
}

#[cfg(not(feature = "bundle"))]
pub fn renderers() -> Vec<&'static str> {
    Vec::new()
}

/// Names the version, since the only cure is to get it.
fn missing(version: &str, latest: &str) -> Failure {
    let failure = Failure::new(
        "version_missing",
        format!("this needs the files of Leno {version}, and this leno only has {latest}"),
    )
    .hint(format!(
        "Get that leno-cli:         cargo install leno-cli --version {version}"
    ));
    match (Version::parse(version), Version::parse(latest)) {
        (Ok(version), Ok(latest)) if version < latest => {
            failure.hint(format!("Or move the app to {latest}:  leno update"))
        }
        _ => failure,
    }
}

fn invalid(what: &str, why: impl std::fmt::Display) -> Failure {
    Failure::new("invalid_registry", plain(&format!("{what}: {why}")))
}

/// Everything that becomes a path or code in the user's project is checked here.
fn check(index: &Index, item: &Item) -> Result<()> {
    let name = &item.name;
    let own = Version::parse(env!("CARGO_PKG_VERSION"));
    if let (Ok(own), Ok(wanted)) = (own, Version::parse(&item.cli))
        && (own.major, own.minor, own.patch) < (wanted.major, wanted.minor, wanted.patch)
    {
        return Err(Failure::new(
            "cli_too_old",
            format!("{name} needs leno-cli {wanted}, and this is {own}"),
        )
        .hint("Install a newer leno-cli"));
    }
    let listed = index
        .item(name)
        .filter(|_| item.version == index.version && item.renderer == index.renderer);
    let Some(listed) = listed else {
        return Err(invalid(name, "it is not the item the index lists"));
    };
    if listed.files.len() != item.files.len() {
        return Err(invalid(name, "its files are not those of the index"));
    }
    for (file, listed) in item.files.iter().zip(&listed.files) {
        let same = file.path == listed.path
            && file.sha256 == listed.sha256
            && file.module == listed.module;
        if !same || sha256(&file.content) != file.sha256 {
            return Err(invalid(&file.path, "it does not match its hash"));
        }
    }
    Ok(())
}

fn check_index(index: &Index, version: &str, renderer: &str) -> Result<()> {
    if index.version != version || index.renderer != renderer {
        return Err(invalid(
            "index.json",
            "it belongs to another version or renderer",
        ));
    }
    for item in &index.items {
        if !item_name(&item.name) {
            return Err(invalid(
                "index.json",
                format!("`{}` is not an item name", item.name),
            ));
        }
        for file in &item.files {
            let exports = file.module.iter().flat_map(|module| &module.exports);
            if !file_name(&file.path) || !exports.into_iter().all(|name| modrs::is_name(name)) {
                return Err(invalid(
                    "index.json",
                    format!("`{}` has a file or name that is not allowed", item.name),
                ));
            }
        }
    }
    Ok(())
}

struct Bundle;

#[cfg(feature = "bundle")]
impl Registry for Bundle {
    fn latest(&self) -> &str {
        bundle::VERSION
    }

    fn index(&self, version: &str, renderer: &str) -> Result<Index> {
        if !bundle::has(version) {
            return Err(missing(version, self.latest()));
        }
        let index = bundle::index(version, renderer)
            .map_err(|error| invalid("the components in this leno", error))?;
        check_index(&index, version, renderer)?;
        Ok(index)
    }

    fn item(&self, index: &Index, name: &str) -> Result<Item> {
        let found = bundle::item(&index.version, &index.renderer, name);
        let item = found
            .map_err(|error| invalid("the components in this leno", error))?
            .ok_or_else(|| invalid(name, "there is no such item"))?;
        check(index, &item)?;
        Ok(item)
    }
}

/// The generator is built without the components.
#[cfg(not(feature = "bundle"))]
impl Registry for Bundle {
    fn latest(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    fn index(&self, version: &str, _: &str) -> Result<Index> {
        Err(missing(version, "no components"))
    }

    fn item(&self, index: &Index, _: &str) -> Result<Item> {
        Err(missing(&index.version, "no components"))
    }
}

struct Folder {
    path: PathBuf,
    latest: String,
}

impl Folder {
    fn open(path: PathBuf) -> Result<Self> {
        let entries =
            fs::read_dir(&path).map_err(|error| invalid(&path.display().to_string(), error))?;
        let versions = entries
            .flatten()
            .filter_map(|entry| Version::parse(entry.file_name().to_str()?).ok());
        let latest = versions
            .max()
            .ok_or_else(|| invalid(&path.display().to_string(), "it holds no version"))?;
        Ok(Self {
            path,
            latest: latest.to_string(),
        })
    }

    fn read(&self, version: &str, renderer: &str, name: &str) -> Result<String> {
        let folder = self.path.join(version);
        if !folder.is_dir() {
            return Err(missing(version, &self.latest));
        }
        let file = folder.join(renderer).join(format!("{name}.json"));
        fs::read_to_string(&file).map_err(|error| invalid(&file.display().to_string(), error))
    }
}

impl Registry for Folder {
    fn latest(&self) -> &str {
        &self.latest
    }

    fn index(&self, version: &str, renderer: &str) -> Result<Index> {
        let text = self.read(version, renderer, "index")?;
        let index = Index::parse(&text).map_err(|error| invalid("index.json", error))?;
        check_index(&index, version, renderer)?;
        Ok(index)
    }

    fn item(&self, index: &Index, name: &str) -> Result<Item> {
        let text = self.read(&index.version, &index.renderer, name)?;
        if index
            .item(name)
            .is_none_or(|item| item.sha256 != sha256(&text))
        {
            return Err(invalid(name, "it does not match its hash in the index"));
        }
        let item = Item::parse(&text).map_err(|error| invalid(name, error))?;
        check(index, &item)?;
        Ok(item)
    }
}
