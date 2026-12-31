//! Names and versions that people write in `catalog.toml` and the source cannot confirm.

use semver::Version;

use super::super::item::Note;
use super::catalog;
use super::load::Loaded;

/// Whatever in the catalog would never be used, and so is a mistake. `version` is Leno's.
pub fn disagreements(catalog: &catalog::Source, kits: &[Loaded], version: &str) -> Vec<String> {
    let mut faults = Vec::new();
    let has = |kit: &Loaded, name: &str| kit.kit.items.iter().any(|item| item.name == name);
    for (name, also) in &catalog.also {
        for name in also.iter().chain([name]) {
            if !kits.iter().any(|kit| has(kit, name)) {
                faults.push(format!("[also] names `{name}`, which no kit has"));
            }
        }
    }
    for name in &catalog.removed {
        if kits.iter().all(|kit| has(kit, name)) {
            faults.push(format!("`{name}` is in `removed`, but every kit has it"));
        }
    }
    for note in &catalog.notes {
        let Note { item, renderer, .. } = note;
        let mut found = Vec::new();
        if let Some(renderer) = renderer
            && !kits.iter().any(|kit| kit.kit.renderer == *renderer)
        {
            found.push(format!("names the renderer `{renderer}`"));
        } else if !catalog.removed.contains(item)
            && !kits
                .iter()
                .any(|kit| note.is_for(&kit.kit.renderer) && has(kit, item))
        {
            let kit = renderer.as_ref().map_or("no kit has".to_owned(), |name| {
                format!("{name} does not have")
            });
            found.push(format!(
                "is for an item that {kit}. If it is gone, add it to `removed`"
            ));
        }
        found.extend(release(&note.after, version));
        if note.text.trim().is_empty() {
            found.push("has no text".to_owned());
        }
        faults.extend(
            found
                .iter()
                .map(|fault| format!("a note on `{item}` {fault}")),
        );
    }
    faults
        .iter()
        .map(|fault| format!("catalog.toml: {fault}"))
        .collect()
}

/// `update` compares `after` with the version in `leno.lock`.
fn release(after: &str, version: &str) -> Option<String> {
    let Ok(parsed) = Version::parse(after) else {
        return Some(format!(
            "has after = \"{after}\". Write a version like 0.1.0"
        ));
    };
    let now = Version::parse(version).ok()?;
    (parsed > now).then(|| format!("has after = \"{after}\", but Leno is at {version}"))
}
