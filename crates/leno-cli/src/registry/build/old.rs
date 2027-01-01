//! Earlier releases, which the CLI carries along. Each is read from its tag once, and then
//! its file is the source.

use std::collections::BTreeMap;

use semver::Version;

use super::super::kit::{self, Kit, Old, OldKit};
use super::files::{self, Disk, Files, KITS, OLD, Tag};

/// The text of each release before `now`, oldest first. Candidates are left out.
pub fn releases(disk: &Disk, now: &str) -> Result<BTreeMap<Version, String>, String> {
    let now = Version::parse(now).map_err(|error| error.to_string())?;
    let mut old = BTreeMap::new();
    // No such folder before the second release.
    for file in disk.list(OLD).unwrap_or_default() {
        let version = file.strip_suffix(".json").and_then(|v| v.parse().ok());
        let version: Version = version.ok_or_else(|| format!("{OLD}/{file} is no release"))?;
        old.insert(version, disk.read(&format!("{OLD}/{file}"))?);
    }
    for name in files::tags(&disk.0) {
        let version = name.strip_prefix('v').and_then(|v| v.parse().ok());
        let Some(version) = version.filter(|v: &Version| v.pre.is_empty() && *v < now) else {
            continue;
        };
        let root = &disk.0;
        old.insert(version, read(&Tag { root, name: &name })?);
    }
    Ok(old)
}

fn read(tag: &impl Files) -> Result<String, String> {
    let parse = |error: serde_json::Error| error.to_string();
    let catalog = tag.read(&format!("{KITS}/catalog.json"))?;
    let mut kits = Vec::new();
    for file in tag.list(KITS)? {
        let Some(renderer) = file.strip_suffix(".json").filter(|name| *name != "catalog") else {
            continue;
        };
        let kit: Kit =
            serde_json::from_str(&tag.read(&format!("{KITS}/{file}"))?).map_err(parse)?;
        let mut code = BTreeMap::new();
        for item in &kit.items {
            let text = tag.read(&format!("{KITS}/{renderer}/{}", item.file))?;
            code.insert(item.file.clone(), text);
        }
        kits.push(OldKit { kit, code });
    }
    let catalog = serde_json::from_str(&catalog).map_err(parse)?;
    Ok(kit::json(&Old { catalog, kits })?)
}
