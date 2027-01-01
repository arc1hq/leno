//! The components of this CLI's own version and of the releases before it. No network.

use super::item::{Error, Index, Item};
use super::kit::{Catalog, Kit, Old, Release};

#[path = "../../kits/files.rs"]
mod files;

/// The version `leno` installs.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// `gpui`, `rune`.
pub fn renderers() -> impl Iterator<Item = &'static str> {
    files::KITS.iter().map(|(renderer, ..)| *renderer)
}

/// Whether this CLI has the files of `version`.
pub fn has(version: &str) -> bool {
    version == VERSION || files::OLD.iter().any(|(old, _)| *old == version)
}

/// The index with every item. Items are sorted by name.
pub fn release(version: &str, renderer: &str) -> Result<Release, Error> {
    if let Some((version, old)) = files::OLD.iter().find(|(old, _)| *old == version) {
        let Old { catalog, kits } = serde_json::from_str(old)?;
        let old = kits
            .into_iter()
            .find(|old| old.kit.renderer == renderer)
            .ok_or_else(|| Error::Renderer(renderer.to_owned()))?;
        return old.kit.release(&catalog, version, |file| {
            old.code.get(file).map(String::as_str)
        });
    }
    let (_, kit, code) = files::KITS
        .iter()
        .find(|(name, ..)| *name == renderer)
        .ok_or_else(|| Error::Renderer(renderer.to_owned()))?;
    let kit: Kit = serde_json::from_str(kit)?;
    let catalog: Catalog = serde_json::from_str(files::CATALOG)?;
    kit.release(&catalog, VERSION, |file| {
        code.iter()
            .find(|(name, _)| *name == file)
            .map(|(_, code)| *code)
    })
}

pub fn index(version: &str, renderer: &str) -> Result<Index, Error> {
    Ok(release(version, renderer)?.index)
}

pub fn item(version: &str, renderer: &str, name: &str) -> Result<Option<Item>, Error> {
    let items = release(version, renderer)?.items;
    Ok(items.into_iter().find(|item| item.name == name))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::super::item::{Kind, When};
    use super::super::kit::{json, sha256};
    use super::*;

    #[test]
    fn every_item_is_complete_and_matches_its_hash() {
        let old = files::OLD.iter().map(|(version, _)| *version);
        let all = old
            .chain([VERSION])
            .flat_map(|version| renderers().map(move |renderer| (version, renderer)));
        for (version, renderer) in all {
            assert!(has(version));
            let Release { index, items } = release(version, renderer).unwrap();
            assert_eq!(index.version, version);
            let names: BTreeSet<_> = items.iter().map(|item| &item.name).collect();
            assert_eq!(names.len(), items.len());
            for (entry, item) in index.items.iter().zip(&items) {
                assert_eq!(entry.sha256, sha256(&json(item).unwrap()));
                assert_eq!(item.files[0].sha256, sha256(&item.files[0].content));
                assert!(item.needs.iter().all(|need| names.contains(need)));
                assert_eq!(item.category.is_some(), item.kind == Kind::Component);
            }
            assert_eq!(Index::parse(&json(&index).unwrap()).unwrap(), index);
        }
    }

    #[test]
    fn both_kits_have_the_same_components() {
        let [gpui, rune] = ["gpui", "rune"].map(|renderer| {
            let items = index(VERSION, renderer).unwrap().items;
            let components = items.into_iter().filter(|i| i.kind == Kind::Component);
            components.map(|item| item.name).collect::<Vec<_>>()
        });
        assert_eq!(gpui, rune);
        assert!(gpui.len() >= 45, "a component went missing");
    }

    #[test]
    fn new_apps_get_a_window() {
        for (renderer, name) in [("gpui", "gpui_platform"), ("rune", "rune")] {
            let style = item(VERSION, renderer, "style").unwrap().unwrap();
            let krate = style.crates.iter().find(|c| c.when == When::NewApp);
            assert_eq!(krate.unwrap().name, name);
        }
    }

    #[test]
    fn an_unknown_renderer_or_item_is_not_a_panic() {
        assert!(
            index(VERSION, "web")
                .unwrap_err()
                .to_string()
                .contains("`web`")
        );
        assert!(item(VERSION, "gpui", "nope").unwrap().is_none());
    }
}
