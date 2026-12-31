use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::super::item::{Crate, Kind, Source};
use super::super::kit::Release;
use super::files::Files;
use super::load::closure;
use super::*;

#[derive(Clone)]
struct Memory(BTreeMap<String, String>);

impl Files for Memory {
    fn read(&self, path: &str) -> Result<String, String> {
        self.0
            .get(path)
            .cloned()
            .ok_or(format!("{path} is missing"))
    }

    fn list(&self, folder: &str) -> Result<Vec<String>, String> {
        let folder = format!("{folder}/");
        let names = self.0.keys().filter_map(|path| path.strip_prefix(&folder));
        Ok(names.map(ToOwned::to_owned).collect())
    }
}

const CATALOG: &str = r#"
public-helpers = []

[crates]
own = { git = "https://x.y/own", tag = "v{version}" }

[kits.k]
crate = "ui"
app = "app"
new-app = { big = { features = ["window"] }, pane = "2.0.1" }

[[component]]
name = "check-box"
title = "Checkbox"
category = "Forms"
icon = "check"
description = "Toggle."
keys = [["Space", "Toggle"]]
"#;

const LIB: &str = "\
mod choice;
pub mod check_box;
mod controls;
pub mod style;
pub mod theme;
pub use check_box::CheckBox;
";

/// A small kit where every file is as an author would write it.
fn repo() -> Memory {
    let kit = |name: &str, code: &str| {
        let code = format!("// SPDX-License-Identifier: MIT-0\n{code}");
        (format!("{KITS}/k/{name}.rs"), code)
    };
    let file = |path: &str, text: &str| (path.to_owned(), text.to_owned());
    Memory(BTreeMap::from([
        file(&format!("{KITS}/k/lib.rs"), LIB),
        file(
            "ui/docs/examples/check-box.md",
            "```rust\nuse kit_ui::CheckBox;\n```\n",
        ),
        file(
            "ui/Cargo.toml",
            "[package]\nname = \"kit-ui\"\nrust-version.workspace = true\n[dependencies]\nown.workspace = true\nbig.workspace = true\nclock = \"1\"\n",
        ),
        file(
            "own/Cargo.toml",
            "[package]\nname = \"own\"\nrust-version = \"1.90\"\n",
        ),
        file("app/Cargo.lock", APP_LOCK),
        kit(
            "check_box",
            "use super::controls::Controls;\npub struct CheckBox;\npub fn check(c: Controls) { c.mark() }\n",
        ),
        kit(
            "choice",
            "use super::controls::Controls;\nimpl Controls { pub fn mark(self) {} }\n",
        ),
        kit("controls", "pub struct Controls { pub mark: bool }\n"),
        kit("style", "pub fn now() -> clock::Now { own::now() }\n"),
        kit("theme", "pub const SIZE: big::Size = big::Size(1);\n"),
    ]))
}

const ROOT: &str = r#"
[workspace.package]
version = "0.1.0"
edition = "2024"
rust-version = "1.88"

[workspace.dependencies]
own = { path = "own" }
big = { git = "https://x.y/big", rev = "abc", default-features = false }
"#;

const LOCK: &str = r#"
[[package]]
name = "clock"
version = "1.4.2"

[[package]]
name = "big"
version = "0.0.1"
source = "git+https://x.y/big?rev=abc#abc"
"#;

/// Of the app that opens a window, so it has `pane` too.
const APP_LOCK: &str = r#"
[[package]]
name = "clock"
version = "1.4.2"

[[package]]
name = "big"
version = "0.0.1"
source = "git+https://x.y/big?rev=abc#abc"

[[package]]
name = "pane"
version = "2.0.1"
"#;

fn load_with(files: &Memory, catalog: &str) -> Result<Loaded, String> {
    load_from(files, &Workspace::read(ROOT, LOCK)?, catalog)
}

fn load_from(files: &Memory, workspace: &Workspace, catalog: &str) -> Result<Loaded, String> {
    let catalog = catalog::Source::read(catalog)?;
    load::load(files, workspace, &catalog, "k", &catalog.kits["k"])
}

fn needs(loaded: &Loaded, name: &str) -> Vec<String> {
    let mut items = loaded.kit.items.iter();
    items.find(|item| item.name == name).unwrap().needs.clone()
}

fn put(files: &mut Memory, name: &str, code: &str) {
    let code = format!("// SPDX-License-Identifier: MIT-0\n{code}");
    files.0.insert(format!("{KITS}/k/{name}.rs"), code);
}

fn append(files: &mut Memory, name: &str, code: &str) {
    files
        .0
        .get_mut(&format!("{KITS}/k/{name}.rs"))
        .unwrap()
        .push_str(code);
}

#[test]
fn a_method_from_another_file_is_a_need() {
    let loaded = load_with(&repo(), CATALOG).unwrap();
    assert_eq!(needs(&loaded, "check-box"), ["choice", "controls"]);
    assert!(
        loaded.hidden[0].contains("Controls::mark"),
        "{:?}",
        loaded.hidden
    );
}

#[test]
fn a_field_with_the_name_of_a_method_is_not_a_need() {
    let mut files = repo();
    put(
        &mut files,
        "check_box",
        "use super::controls::Controls;\npub struct CheckBox;\npub fn check(c: Controls) -> bool { c.mark }\n",
    );
    assert_eq!(
        needs(&load_with(&files, CATALOG).unwrap(), "check-box"),
        ["controls"]
    );
}

#[test]
fn a_trait_implemented_in_a_third_file_is_a_need() {
    let mut files = repo();
    put(
        &mut files,
        "choice",
        "use super::controls::Controls;\nimpl From<Controls> for bool { fn from(c: Controls) -> Self { c.mark } }\nimpl Into<u8> for Controls { fn into(self) -> u8 { 1 } }\n",
    );
    put(
        &mut files,
        "check_box",
        "use super::controls::Controls;\npub struct CheckBox;\npub fn check(c: Controls) -> u8 { c.into() }\n",
    );
    assert_eq!(
        needs(&load_with(&files, CATALOG).unwrap(), "check-box"),
        ["choice", "controls"]
    );
}

#[test]
fn a_need_inside_a_macro_counts() {
    let mut files = repo();
    append(
        &mut files,
        "theme",
        "macro_rules! m { () => { super::controls::Controls } }\n",
    );
    assert_eq!(
        needs(&load_with(&files, CATALOG).unwrap(), "theme"),
        ["controls"]
    );
}

#[test]
fn the_catalog_can_add_a_need() {
    let catalog =
        format!("{CATALOG}\n").replace("[crates]", "also = { controls = [\"theme\"] }\n[crates]");
    assert_eq!(
        needs(&load_with(&repo(), &catalog).unwrap(), "controls"),
        ["theme"]
    );
}

#[test]
fn crates_say_where_an_app_gets_them() {
    let loaded = load_with(&repo(), CATALOG).unwrap();
    let style = loaded.kit.items.iter().find(|i| i.name == "style").unwrap();
    let crates = |krate: &Crate| (krate.name.clone(), krate.source.clone());
    let big = Source::Rev {
        git: "https://x.y/big".to_owned(),
        rev: "abc".to_owned(),
    };
    assert_eq!(
        style.crates.iter().map(crates).collect::<Vec<_>>(),
        [
            // The manifest says `1`. Cargo.lock has the version that was tested.
            ("clock".to_owned(), Source::Version("1.4.2".to_owned())),
            (
                "own".to_owned(),
                Source::Tag {
                    git: "https://x.y/own".to_owned(),
                    tag: "v{version}".to_owned()
                },
            ),
            ("big".to_owned(), big),
            ("pane".to_owned(), Source::Version("2.0.1".to_owned())),
        ]
    );
    assert_eq!(style.crates[2].features, ["window"]);
    assert!(!style.crates[2].default_features);
}

#[test]
fn a_local_crate_without_a_public_source_is_refused() {
    let catalog = CATALOG.replace("own = {", "other = {");
    let error = load_with(&repo(), &catalog).err().unwrap();
    assert!(error.contains("`own` is a folder of this repo"), "{error}");
}

fn style(loaded: &Loaded) -> &super::super::kit::KitItem {
    let mut items = loaded.kit.items.iter();
    items.find(|item| item.name == "style").unwrap()
}

#[test]
fn a_new_app_gets_the_versions_that_the_example_app_tests() {
    let refused = |lock: &str, expected: &str| {
        let mut files = repo();
        files.0.insert("app/Cargo.lock".to_owned(), lock.to_owned());
        let error = load_with(&files, CATALOG).err().unwrap_or_default();
        assert!(error.contains(expected), "{expected}: {error}");
    };
    refused(
        &APP_LOCK.replace("2.0.1", "3.0.0"),
        "`pane` 2.0.1 is not in app/Cargo.lock",
    );
    refused(
        &APP_LOCK.replace("1.4.2", "1.5.0"),
        "`clock` is 1.4.2 in the kit, but app/Cargo.lock has 1.5.0",
    );
    refused(
        &APP_LOCK.replace("abc", "def"),
        "`big` is abc in the kit, but app/Cargo.lock has def",
    );
    let two = format!("{APP_LOCK}\n[[package]]\nname = \"clock\"\nversion = \"2.0.0\"\n");
    let pane = "version = \"2.0.1\"";
    refused(
        &two.replace(pane, &format!("{pane}\ndependencies = [\"clock 2.0.0\"]")),
        "`pane` 2.0.1 uses `clock` 2.0.0, but the kit uses 1.4.2",
    );
    // Some other crate may use what it wants.
    let mut files = repo();
    files.0.insert("app/Cargo.lock".to_owned(), two);
    load_with(&files, CATALOG).unwrap();
}

#[test]
fn an_app_gets_the_version_that_was_tested() {
    let mut files = repo();
    let manifest = files.0.get_mut("ui/Cargo.toml").unwrap();
    *manifest = manifest.replace("\"1\"", "\"1.4.0\"");
    let loaded = load_with(&files, CATALOG).unwrap();
    assert_eq!(
        style(&loaded).crates[0].source,
        Source::Version("1.4.2".to_owned())
    );
    // A pin stays a pin, and a pin on another version is an old Cargo.lock.
    for (written, expected) in [
        ("=1.4.2", Ok("=1.4.2")),
        ("=1.4.0", Err("not in Cargo.lock")),
    ] {
        let mut files = repo();
        let manifest = files.0.get_mut("ui/Cargo.toml").unwrap();
        *manifest = manifest.replace("\"1\"", &format!("\"{written}\""));
        match (load_with(&files, CATALOG), expected) {
            (Ok(loaded), Ok(version)) => {
                let version = Source::Version(version.to_owned());
                assert_eq!(style(&loaded).crates[0].source, version);
            }
            (Err(error), Err(expected)) => assert!(error.contains(expected), "{error}"),
            (result, _) => panic!("{written}: {:?}", result.err()),
        }
    }
}

#[test]
fn the_kit_needs_the_newest_rust_of_its_crates() {
    let rust = |files: &Memory| load_with(files, CATALOG).unwrap().kit.rust;
    let mut files = repo();
    assert_eq!(rust(&files), "1.90");
    // Not as text, where 1.105 comes first.
    let own = "[package]\nname = \"own\"\nrust-version = \"1.105\"\n";
    files.0.insert("own/Cargo.toml".to_owned(), own.to_owned());
    assert_eq!(rust(&files), "1.105");
    // A crate below one of the kit's crates counts too.
    let own = "[package]\nname = \"own\"\nrust-version = \"1.90\"\n[dependencies]\ncore = { path = \"../deep\" }\n";
    files.0.insert("own/Cargo.toml".to_owned(), own.to_owned());
    let deep = "[package]\nname = \"deep\"\nrust-version = \"1.106\"\n";
    files
        .0
        .insert("deep/Cargo.toml".to_owned(), deep.to_owned());
    assert_eq!(rust(&files), "1.106");
    let own = "[package]\nname = \"own\"\n";
    files.0.insert("own/Cargo.toml".to_owned(), own.to_owned());
    let error = load_with(&files, CATALOG).err().unwrap();
    assert!(
        error.contains("own/Cargo.toml has no rust-version"),
        "{error}"
    );
}

#[test]
fn a_note_that_nobody_would_see_is_refused() {
    let faults = |note: &str, more: &str| {
        let text = format!("{more}\n{CATALOG}\n[[note]]\ntext = \"Bigger.\"\n{note}");
        let kits = [load_with(&repo(), &text).unwrap()];
        let catalog = catalog::Source::read(&text).unwrap();
        notes::disagreements(&catalog, &kits, "0.2.0").join("\n")
    };
    assert_eq!(faults("after = \"0.1.0\"\nitem = \"theme\"", ""), "");
    assert_eq!(
        faults(
            "after = \"0.2.0-rc.1\"\nitem = \"theme\"\nrenderer = \"k\"",
            ""
        ),
        ""
    );
    for (note, expected) in [
        (
            "after = \"0.1.0\"\nitem = \"buton\"",
            "a note on `buton` is for an item that no kit has",
        ),
        (
            "after = \"0.1.0\"\nitem = \"check_box\"",
            "a note on `check_box` is for an item that no kit has",
        ),
        (
            "after = \"v0.1\"\nitem = \"theme\"",
            "after = \"v0.1\". Write a version like 0.1.0",
        ),
        (
            "after = \"0.1\"\nitem = \"theme\"",
            "after = \"0.1\". Write a version like 0.1.0",
        ),
        (
            "after = \"0.3.0\"\nitem = \"theme\"",
            "after = \"0.3.0\", but Leno is at 0.2.0",
        ),
        (
            "after = \"0.1.0\"\nitem = \"theme\"\nrenderer = \"g\"",
            "names the renderer `g`",
        ),
    ] {
        let found = faults(note, "");
        assert!(found.contains(expected), "{note}: {found}");
    }
    // An item that is gone keeps its note.
    let gone = "after = \"0.1.0\"\nitem = \"pill\"";
    assert_eq!(faults(gone, "removed = [\"pill\"]"), "");
    let found = faults(gone, "removed = [\"pill\", \"theme\"]");
    assert!(
        found.contains("`theme` is in `removed`, but every kit has it"),
        "{found}"
    );
}

#[test]
fn code_that_breaks_in_an_app_is_refused() {
    for (code, expected) in [
        ("use crate::theme::SIZE;", "line 3 uses `crate::`"),
        ("use super::super::x;", "uses `super::super`"),
        ("use super::*;", "uses `super::*`"),
        ("use super::CheckBox;", "Name the file it comes from"),
        ("mod inner { fn x() {} }", "has a module `inner` inside"),
        ("fn x() { mod inner {} }", "has a module `inner` inside"),
        (
            "const X: &str = include_str!(\"x\");",
            "uses `include_str!`",
        ),
        ("const X: &str = env!(\"X\");", "uses `env!`"),
        ("#[cfg(test)]\nfn x() {}", "has test code"),
        ("#[cfg(any(test, unix))]\nfn x() {}", "has test code"),
        ("/// See [`kit_ui::CheckBox`].\nfn x() {}", "uses `kit_ui`"),
        ("fn x( {", "cannot parse"),
    ] {
        let mut files = repo();
        append(&mut files, "theme", code);
        let error = load_with(&files, CATALOG).err().unwrap();
        assert!(error.starts_with("k/theme.rs: "), "{error}");
        assert!(error.contains(expected), "{code}: {error}");
    }
    let mut files = repo();
    // A crate whose name ends in `crate`, and an ordinary use of the word.
    append(
        &mut files,
        "theme",
        "fn x() { my_crate::y(environment!()) }\npub(crate) fn z() {}\n",
    );
    load_with(&files, CATALOG).unwrap();
}

#[test]
fn files_lib_and_catalog_must_agree() {
    let refused = |change: &dyn Fn(&mut Memory), catalog: &str, expected: &str| {
        let mut files = repo();
        change(&mut files);
        let error = load_with(&files, catalog).err().unwrap();
        assert!(error.contains(expected), "{error}");
    };
    let lib = format!("{KITS}/k/lib.rs");
    let extra = format!(
        "{CATALOG}\n[[component]]\nname = \"gone\"\ntitle = \"\"\ncategory = \"\"\nicon = \"\"\ndescription = \"\"\nkeys = []\n"
    );
    refused(
        &|_| {},
        &extra,
        "k/gone.rs: is in catalog.toml but does not exist",
    );
    refused(
        &|files| {
            let text = LIB.replace("mod choice", "pub mod choice");
            files.0.insert(lib.clone(), text);
        },
        CATALOG,
        "k/choice.rs: is public but not in catalog.toml",
    );
    refused(
        &|files| {
            let text = files.0.get_mut("ui/docs/examples/check-box.md").unwrap();
            text.push_str("```rust\nuse kit_ui::{check_box, primitives};\n```\n");
        },
        CATALOG,
        "check-box.md uses `kit_ui::primitives`, which no app has",
    );
    refused(
        &|files| put(files, "loose", ""),
        CATALOG,
        "k/loose.rs: is not in lib.rs",
    );
    refused(
        &|files| {
            files
                .0
                .insert(format!("{KITS}/k/choice.rs"), "fn x() {}\n".to_owned());
        },
        CATALOG,
        "k/choice.rs: has no line `// SPDX-License-Identifier: ..`",
    );
}

/// Compares a changed kit with the first one.
fn breaks(change: impl Fn(&mut Memory), catalog: &str) -> Vec<String> {
    breaks_from(repo(), change, catalog)
}

fn breaks_from(old: Memory, change: impl Fn(&mut Memory), catalog: &str) -> Vec<String> {
    let mut files = old.clone();
    let mut old = old;
    let before = load_with(&old, CATALOG).unwrap();
    old.0
        .insert(format!("{KITS}/k.json"), kit::json(&before.kit).unwrap());
    change(&mut files);
    let now = load_with(&files, catalog).unwrap();
    let notes = catalog::Source::read(catalog).unwrap().notes;
    breaking::missing_notes(&old, &now, &notes, "v0.1.0").unwrap()
}

#[test]
fn a_breaking_change_needs_a_note() {
    let change = |files: &mut Memory| {
        put(
            files,
            "theme",
            "pub const SIZE: big::Large = big::Large(1);\n",
        );
    };
    let found = breaks(change, CATALOG);
    assert_eq!(
        found,
        ["k/theme: `SIZE` was `big :: Size`, is `big :: Large`"]
    );
    let note = "\n[[note]]\nafter = \"0.1.0\"\nitem = \"theme\"\ntext = \"Bigger.\"\n";
    let nothing = Vec::<String>::new();
    assert_eq!(breaks(change, &format!("{CATALOG}{note}")), nothing);
    let old = note.replace("0.1.0", "0.0.9");
    assert_eq!(breaks(change, &format!("{CATALOG}{old}")).len(), 1);
}

#[test]
fn only_breaking_changes_are_reported() {
    let quiet = breaks(
        |files| {
            put(
                files,
                "check_box",
                "use super::controls::Controls;\n/// New words.\n#[derive(Clone)]\npub struct CheckBox;\npub fn check(all: Controls) { all.mark() }\npub fn more() {}\n",
            );
        },
        CATALOG,
    );
    assert_eq!(quiet, Vec::<String>::new());
    let loud = breaks(
        |files| {
            put(
                files,
                "check_box",
                "use super::controls::Controls;\npub struct Box;\npub fn check(c: &Controls) { c.mark() }\n",
            );
            files
                .0
                .insert(format!("{KITS}/k/lib.rs"), LIB.replace("CheckBox", "Box"));
            let page = "```rust\nuse kit_ui::Box;\n```\n".to_owned();
            files
                .0
                .insert("ui/docs/examples/check-box.md".to_owned(), page);
            // Private, so no app can name it.
            put(files, "controls", "pub struct Controls { pub mark: u8 }\n");
        },
        CATALOG,
    );
    assert_eq!(
        loud,
        [
            "k/check-box: `CheckBox` is gone",
            "k/check-box: `check` was `fn check (_ : Controls)`, is `fn check (_ : & Controls)`",
            "k/check-box: `ui::CheckBox` is gone",
        ]
    );
}

#[test]
fn a_new_field_breaks_a_struct_that_apps_build() {
    let field = |before: &str, after: &str| {
        let mut old = repo();
        append(&mut old, "theme", before);
        breaks_from(
            old,
            |files| {
                put(
                    files,
                    "theme",
                    "pub const SIZE: big::Size = big::Size(1);\n",
                );
                append(files, "theme", after);
            },
            CATALOG,
        )
    };
    let nothing = Vec::<String>::new();
    assert_eq!(
        field(
            "pub struct Colors { pub ink: u8 }",
            "pub struct Colors { pub ink: u8, pub edge: u8 }"
        ),
        ["k/theme: `Colors` was `struct { ink }`, is `struct { edge, ink }`"]
    );
    assert_eq!(
        field(
            "pub struct Pair(pub u8);",
            "pub struct Pair(pub u8, pub u8);"
        ),
        ["k/theme: `Pair` was `struct (0)`, is `struct (0, 1)`"]
    );
    // Order means nothing with names. A private field already keeps apps from building it.
    assert_eq!(
        field(
            "pub struct A { pub a: u8, pub b: u8 }",
            "pub struct A { pub b: u8, pub a: u8 }"
        ),
        nothing
    );
    assert_eq!(
        field(
            "pub struct A { a: u8 }",
            "pub struct A { a: u8, pub b: u8 }"
        ),
        nothing
    );
}

fn real() -> Registry {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    Registry::open(Disk(root)).unwrap()
}

fn releases(registry: &Registry, version: &str) -> Vec<Release> {
    let catalog = registry.catalog.json();
    let release = |loaded: &Loaded| {
        let code = |file: &str| Some(loaded.sources[file.trim_end_matches(".rs")].text.as_str());
        loaded.kit.release(&catalog, version, code).unwrap()
    };
    registry.kits.iter().map(release).collect()
}

#[test]
fn the_generated_files_are_up_to_date() {
    real().check().unwrap();
}

/// A wrong source shows up here, and not after a release.
#[test]
fn a_new_app_gets_the_expected_crates() {
    for release in releases(&real(), "1.2.3") {
        let needs = release
            .items
            .iter()
            .map(|item| (item.name.clone(), item.needs.iter().cloned().collect()));
        let needs = needs.collect();
        let installed = closure(["select", "spinner", "tabs", "style", "theme"], &needs);
        let items = release
            .items
            .iter()
            .filter(|item| installed.contains(&item.name));
        let found = apps::dependencies(items.flat_map(|item| &item.crates), &BTreeMap::new());
        let expected = match release.index.renderer.as_str() {
            "gpui" => include_str!("expected/gpui.toml"),
            "rune" => include_str!("expected/rune.toml"),
            other => panic!("no expected Cargo.toml for {other}"),
        };
        assert_eq!(found, expected, "{}", release.index.renderer);
    }
}

fn schema(name: &str) -> jsonschema::Validator {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join(format!("schema/{name}-1.json"))).unwrap();
    let schema: Value = serde_json::from_str(&text).unwrap();
    assert!(jsonschema::meta::is_valid(&schema));
    jsonschema::validator_for(&schema).unwrap()
}

#[test]
fn published_json_matches_the_schemas() {
    let (item, index) = (schema("item"), schema("index"));
    let mut registry = real();
    registry.catalog.notes.push(super::super::item::Note {
        after: "0.1.0".to_owned(),
        item: "select".to_owned(),
        renderer: Some("rune".to_owned()),
        text: "`width` takes pixels.".to_owned(),
    });
    for release in releases(&registry, "0.2.0-rc.1") {
        let value = serde_json::to_value(&release.index).unwrap();
        index.validate(&value).unwrap();
        for entry in &release.items {
            let value = serde_json::to_value(entry).unwrap();
            item.validate(&value).unwrap();
        }
    }
}

#[test]
fn the_schema_refuses_bad_items() {
    let validator = schema("item");
    let release = releases(&real(), "0.1.0").remove(0);
    let good = release
        .items
        .iter()
        .find(|i| i.kind == Kind::Component)
        .unwrap();
    let good = serde_json::to_value(good).unwrap();
    assert!(validator.is_valid(&good));
    let paths = [
        "../x.rs",
        "/x.rs",
        "a/b.rs",
        "mod.rs",
        "build.rs",
        "Button.rs",
        "Cargo.toml",
    ];
    let paths = paths.map(|path| ("/files/0/path", json!(path)));
    let crates = [
        json!({ "name": "a" }),
        json!({ "name": "a", "path": "../a" }),
        json!({ "name": "a", "version": "*" }),
        json!({ "name": "a", "version": "{version}" }),
        json!({ "name": "a", "git": "http://x.y/a", "tag": "v1" }),
        json!({ "name": "a", "git": "https://x.y/a", "version": "1.0.0" }),
        json!({ "name": "--config", "version": "1.0.0" }),
    ];
    let crates = crates.map(|krate| ("/crates/0", krate));
    let others = [
        ("/schema", json!(2)),
        ("/name", json!("../x")),
        ("/category", Value::Null),
        ("/files/0/module/exports", json!(["x; fn y() {}"])),
    ];
    for (at, value) in paths.into_iter().chain(crates).chain(others) {
        let mut bad = good.clone();
        *bad.pointer_mut(at).unwrap() = value.clone();
        assert!(!validator.is_valid(&bad), "{at} {value}");
    }
}
