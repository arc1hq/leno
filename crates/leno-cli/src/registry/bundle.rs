//! The components of this CLI's own version. No network.

use super::item::{Error, Index, Item};
use super::kit::{Catalog, Kit, Release};

#[path = "../../kits/files.rs"]
mod files;

/// The version `leno` installs.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// `gpui`, `rune`.
pub fn renderers() -> impl Iterator<Item = &'static str> {
    files::KITS.iter().map(|(renderer, ..)| *renderer)
}

/// The index with every item. Items are sorted by name.
pub fn release(renderer: &str) -> Result<Release, Error> {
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

pub fn index(renderer: &str) -> Result<Index, Error> {
    Ok(release(renderer)?.index)
}

pub fn item(renderer: &str, name: &str) -> Result<Option<Item>, Error> {
    let items = release(renderer)?.items;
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
        for renderer in renderers() {
            let Release { index, items } = release(renderer).unwrap();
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
            let items = index(renderer).unwrap().items;
            let components = items.into_iter().filter(|i| i.kind == Kind::Component);
            components.map(|item| item.name).collect::<Vec<_>>()
        });
        assert_eq!(gpui, rune);
        assert!(gpui.len() >= 45, "a component went missing");
    }

    #[test]
    fn new_apps_get_a_window() {
        for (renderer, name) in [("gpui", "gpui_platform"), ("rune", "rune")] {
            let style = item(renderer, "style").unwrap().unwrap();
            let krate = style.crates.iter().find(|c| c.when == When::NewApp);
            assert_eq!(krate.unwrap().name, name);
        }
    }

    #[test]
    fn an_unknown_renderer_or_item_is_not_a_panic() {
        assert!(index("web").unwrap_err().to_string().contains("`web`"));
        assert!(item("gpui", "nope").unwrap().is_none());
    }
}
