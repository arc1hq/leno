//! One small app per item, to compile each alone. All apps of a renderer are
//! binaries of one package, so their crates build once.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use super::super::MOD_HEADER;
use super::super::item::{Crate, Source, When};
use super::super::kit::{Kit, KitItem};
use super::load::{BASE, Loaded, closure, module};
use super::source::Set;

/// What a strict app may ask of code it did not write.
const LINTS: &str = "\
[lints.clippy]
all = { level = \"deny\", priority = -1 }
pedantic = { level = \"deny\", priority = -1 }
allow_attributes_without_reason = \"deny\"
expect_used = \"deny\"
incompatible_msrv = \"deny\"
panic = \"deny\"
unwrap_used = \"deny\"

[lints.cargo]
unused_dependencies = \"allow\"
";

const EXAMPLE_LINTS: &str = "\
#[allow(
    unused,
    clippy::all,
    clippy::pedantic,
    clippy::expect_used,
    clippy::unwrap_used,
    reason = \"documentation\"
)]
";

/// Compiled along, so that crates which do not fit the kit's fail here. Browsers have no window.
const WINDOW: &str = "[target.'cfg(not(target_family = \"wasm\"))'.dependencies]";

/// `paths` are the crates of this repo and their folders.
pub fn write(
    loaded: &Loaded,
    paths: &BTreeMap<String, String>,
    folder: &Path,
) -> Result<(), String> {
    let kit = &loaded.kit;
    let source = folder.join("src");
    if source.exists() {
        fs::remove_dir_all(&source).map_err(|e| format!("{}: {e}", source.display()))?;
    }
    let needs = needs(kit);
    for item in &kit.items {
        let file = module(&item.name);
        let example = item.example.iter().map(|name| module(name));
        let start: Vec<_> = example.chain([file.clone()]).collect();
        let start = start.iter().map(String::as_str).chain(BASE);
        let files = closure(start, &needs);
        let app = source.join("bin").join(&file);
        for name in &files {
            if let Some(source) = loaded.sources.get(name) {
                put(&app.join(format!("ui/{name}.rs")), &source.text)?;
            }
        }
        put(&app.join("ui/mod.rs"), &root(kit, &files))?;
        let mut main = "mod ui;\n\nfn main() {}\n".to_owned();
        if let Some(example) = loaded.examples.get(&file) {
            let _ = write!(main, "\n{EXAMPLE_LINTS}fn example() {{\n{example}\n}}\n");
        }
        put(&app.join("main.rs"), &main)?;
    }
    let crates = |when| {
        let crates = kit.items.iter().flat_map(|item| &item.crates);
        crates.filter(move |krate| krate.when == when)
    };
    let manifest = format!(
        "[package]\nname = \"one-app-per-item-{}\"\nversion = \"0.0.0\"\nedition = \"{}\"\nrust-version = \"{}\"\npublish = false\n\n{}\n{WINDOW}\n{}\n{LINTS}\n[workspace]\n",
        kit.renderer,
        kit.edition,
        kit.rust,
        dependencies(crates(When::Always), paths),
        entries(crates(When::NewApp), paths),
    );
    put(&folder.join("Cargo.toml"), &manifest)?;
    put(&folder.join("Cargo.lock"), &loaded.lock)
}

fn needs(kit: &Kit) -> BTreeMap<String, Set> {
    let of = |item: &KitItem| item.needs.iter().map(|name| module(name)).collect();
    kit.items
        .iter()
        .map(|item| (module(&item.name), of(item)))
        .collect()
}

fn root(kit: &Kit, files: &Set) -> String {
    let items: Vec<_> = kit
        .items
        .iter()
        .map(|item| (module(&item.name), item))
        .filter(|(file, _)| files.contains(file))
        .collect();
    let mut text = MOD_HEADER.to_owned();
    for (file, item) in &items {
        let public = if item.module.public { "pub " } else { "" };
        let _ = write!(text, "\n{public}mod {file};");
    }
    text.push('\n');
    for (file, item) in &items {
        if !item.module.exports.is_empty() {
            let _ = write!(
                text,
                "\npub use {file}::{{{}}};",
                item.module.exports.join(", ")
            );
        }
    }
    text.push('\n');
    text
}

/// `[dependencies]` with every crate once. A crate in `paths` comes from its folder.
pub fn dependencies<'a>(
    crates: impl Iterator<Item = &'a Crate>,
    paths: &BTreeMap<String, String>,
) -> String {
    format!("[dependencies]\n{}", entries(crates, paths))
}

fn entries<'a>(
    crates: impl Iterator<Item = &'a Crate>,
    paths: &BTreeMap<String, String>,
) -> String {
    let mut all: BTreeMap<&str, Crate> = BTreeMap::new();
    for krate in crates {
        let known = all.entry(&krate.name).or_insert_with(|| krate.clone());
        known.features.extend(krate.features.iter().cloned());
        known.features.sort();
        known.features.dedup();
    }
    let mut text = String::new();
    for (name, krate) in all {
        let mut parts = Vec::new();
        if let Some(path) = paths.get(name) {
            parts.push(format!("path = {path:?}"));
        } else {
            match &krate.source {
                Source::Version(version) => parts.push(format!("version = {version:?}")),
                Source::Tag { git, tag } => parts.push(format!("git = {git:?}, tag = {tag:?}")),
                Source::Rev { git, rev } => parts.push(format!("git = {git:?}, rev = {rev:?}")),
            }
        }
        if let Some(package) = &krate.package {
            parts.push(format!("package = {package:?}"));
        }
        if !krate.default_features {
            parts.push("default-features = false".to_owned());
        }
        if !krate.features.is_empty() {
            parts.push(format!("features = {:?}", krate.features));
        }
        let _ = writeln!(text, "{name} = {{ {} }}", parts.join(", "));
    }
    text
}

pub fn put(path: &Path, text: &str) -> Result<(), String> {
    let fail = |error: std::io::Error| format!("{}: {error}", path.display());
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(fail)?;
    }
    fs::write(path, text).map_err(fail)
}
