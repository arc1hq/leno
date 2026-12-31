//! What changed since a release, and which changes stop an app from compiling.

use std::collections::BTreeMap;

use super::super::item::{Note, Source as From};
use super::super::kit::{Kit, KitItem};
use super::api::REEXPORT;
use super::files::{Files, KITS};
use super::load::Loaded;
use super::source::Source;

type Api = BTreeMap<String, String>;

/// One line per breaking change without a note.
pub fn missing_notes(
    old: &impl Files,
    now: &Loaded,
    notes: &[Note],
    tag: &str,
) -> Result<Vec<String>, String> {
    let renderer = &now.kit.renderer;
    let kit = old.read(&format!("{KITS}/{renderer}.json"))?;
    let kit: Kit = serde_json::from_str(&kit).map_err(|e| format!("{renderer} at {tag}: {e}"))?;
    let version = tag.trim_start_matches('v');
    let mut missing = Vec::new();
    for item in &kit.items {
        let explained = notes
            .iter()
            .any(|n| n.after == version && n.item == item.name && n.is_for(renderer));
        if explained {
            continue;
        }
        let new = now.kit.items.iter().find(|new| new.name == item.name);
        let changes = if let Some(new) = new {
            let text = old.read(&format!("{KITS}/{renderer}/{}", item.file))?;
            let source =
                Source::read(text, "").map_err(|e| format!("{} at {tag}: {e}", item.file))?;
            let file = new.file.trim_end_matches(".rs");
            let empty = Api::new();
            let api = now.sources.get(file).map_or(&empty, |source| &source.api);
            let mut old = source.api;
            old.retain(|name, _| is_reachable(name, item));
            let mut changes = signatures(&old, api);
            changes.extend(surroundings(item, new));
            changes
        } else {
            vec!["is gone".to_owned()]
        };
        missing.extend(
            changes
                .iter()
                .map(|c| format!("{renderer}/{}: {c}", item.name)),
        );
    }
    Ok(missing)
}

/// Apps name what is in a public file, or exported from a private one.
fn is_reachable(name: &str, item: &KitItem) -> bool {
    let name = name.rsplit(' ').next().unwrap_or(name);
    let name = name.split([':', '.']).next().unwrap_or(name);
    item.module.public || item.module.exports.iter().any(|export| export == name)
}

fn signatures(old: &Api, new: &Api) -> Vec<String> {
    let changed = old.iter().filter_map(|(name, before)| match new.get(name) {
        None => Some(format!("`{name}` is gone")),
        // The type may have moved to another file.
        Some(after) if after == REEXPORT || before == REEXPORT => None,
        Some(after) if after != before => Some(format!("`{name}` was `{before}`, is `{after}`")),
        Some(_) => None,
    });
    changed.collect()
}

/// The root names and the crates.
fn surroundings(old: &KitItem, new: &KitItem) -> Vec<String> {
    let mut changes = Vec::new();
    if old.file != new.file {
        changes.push(format!("`{}` is now `{}`", old.file, new.file));
    }
    if old.module.public && !new.module.public {
        changes.push("its module is private now".to_owned());
    }
    for name in &old.module.exports {
        if !new.module.exports.contains(name) {
            changes.push(format!("`ui::{name}` is gone"));
        }
    }
    for krate in &old.crates {
        let same = |k: &&super::super::item::Crate| k.name == krate.name && k.when == krate.when;
        if let Some(now) = new.crates.iter().find(same)
            && !is_compatible(&krate.source, &now.source)
        {
            changes.push(format!("needs another `{}`", krate.name));
        }
    }
    changes
}

fn is_compatible(old: &From, new: &From) -> bool {
    if let (From::Version(old), From::Version(new)) = (old, new) {
        line(old) == line(new)
    } else {
        old == new
    }
}

/// The part of a version that `cargo update` keeps: `1`, `0.3`, or all of `=0.1.0`.
fn line(version: &str) -> &str {
    if version.starts_with(['=', '{']) {
        return version;
    }
    let major = version.find('.').unwrap_or(version.len());
    let end = version.strip_prefix("0.").map_or(major, |rest| {
        rest.find('.').map_or(version.len(), |dot| dot + 2)
    });
    &version[..end]
}
