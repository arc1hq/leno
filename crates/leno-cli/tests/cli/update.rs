//! `update` between two local versions. It proves that `leno.lock` holds enough.

use super::support::{App, Session, manifest, valid};

/// Set up with 0.1.0, committed, and 0.2.0 is out.
fn app(name: &str) -> App {
    let app = App::cargo_new(name, "gpui = \"0.3.0\"\n");
    app.ok("add button select ticker");
    app.commit();
    app.publish("0.2.0");
    app
}

#[test]
fn untouched_files_move() {
    let app = App::cargo_new("up-clean", "");
    app.ok("init --renderer gpui");
    app.ok("add button select ticker");
    app.publish("0.2.0");
    let mut session = Session::default();
    session.run(&app, "update --dry-run");
    session.run(&app, "update");
    for path in ["Cargo.toml", "src/ui/mod.rs", "leno.lock"] {
        session.show(&app, path);
    }
    session.run(&app, "update");
    session.check("update");
    valid(
        "lock",
        &toml_edit::de::from_str(&app.read("leno.lock")).unwrap(),
    );

    // The result is what a new app gets.
    let new = App::cargo_new("up-new", "");
    new.publish("0.2.0");
    new.ok("init --renderer gpui");
    new.ok("add button select");
    for path in [
        "src/ui/button.rs",
        "src/ui/select.rs",
        "src/ui/row.rs",
        "src/ui/controls.rs",
        "leno.lock",
        "Cargo.toml",
    ] {
        assert_eq!(app.read(path), new.read(path), "{path}");
    }
}

#[test]
fn rune_moves_its_tag_and_revision() {
    let app = App::cargo_new("up-rune", "");
    app.ok("add button --renderer rune");
    app.publish("0.2.0");
    app.ok("update");
    let text = app.read("Cargo.toml");
    assert!(
        text.contains("tag = \"v0.2.0\"")
            && text.contains("rev = \"71d1")
            && text.contains("\"=0.2.0\""),
        "{text}"
    );
}

#[test]
fn edits_are_merged() {
    let app = app("up-merge");
    // Another place than 0.2.0 changes.
    app.edit("src/ui/button.rs", "use super", "// Mine.\nuse super");
    app.stops("update", 1, "uncommitted");
    app.commit();
    app.edit("src/ui/theme.rs", "size: 1", "size: 9");
    let report = app.ok("update");
    let action = |path: &str| {
        report["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|action| action["path"] == path)
            .map(|action| action["action"].clone())
    };
    assert_eq!(action("src/ui/theme.rs"), Some("keep".into()));
    assert!(app.read("src/ui/theme.rs").contains("size: 9"));
    let text = app.read("src/ui/button.rs");
    assert!(
        text.contains("// Mine.") && text.contains("\"new\""),
        "{text}"
    );
    // The next update knows what the original was.
    assert!(app.leno("diff button").stdout.contains("+// Mine."));
}

#[test]
fn a_conflict_is_marked_and_must_be_resolved() {
    let app = app("up-conflict");
    app.edit("src/ui/button.rs", "28", "26");
    let report = app.changes("update --allow-dirty", 3);
    assert_eq!(report["status"], "attention");
    let mut session = Session::default();
    session.show(&app, "src/ui/button.rs");
    session.check("conflict");
    app.edit("leno.lock", "version = \"0.2.0\"", "version = \"0.1.0\"");
    app.stops("update --allow-dirty", 1, "conflict_marks");
}

#[test]
fn an_export_line_of_the_users_own_stays() {
    let app = app("up-exports");
    app.edit(
        "src/ui/mod.rs",
        "pub use button::button;",
        "pub use button::button as make;",
    );
    let report = app.ok("update");
    assert!(
        app.read("src/ui/mod.rs")
            .contains("pub use button::button as make;")
    );
    assert!(
        report["messages"].to_string().contains("New there: label"),
        "{report}"
    );
}

#[test]
fn entries_that_people_and_bots_changed() {
    for have in ["0.1.3", "0.1", "0.2.0"] {
        let app = app("up-bot");
        app.edit(
            "Cargo.toml",
            "leno-gpui = \"0.1.0\"",
            &format!("leno-gpui = \"{have}\" # mine"),
        );
        app.ok("update");
        assert!(
            app.read("Cargo.toml")
                .contains("leno-gpui = \"0.2.0\" # mine"),
            "{have}"
        );
    }
}

#[test]
fn an_old_version_that_cannot_be_had() {
    let app = app("up-offline");
    app.withdraw("0.1.0");
    // The lock alone is enough for untouched files, crates and exports.
    app.edit("src/ui/button.rs", "28", "26");
    let report = app.stops("update --allow-dirty", 1, "version_missing");
    assert!(
        report["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Leno 0.1.0"),
        "{report}"
    );
    app.edit("src/ui/button.rs", "26", "28");
    app.ok("update");
    assert!(
        app.read("src/ui/mod.rs")
            .contains("pub use button::{button, label};")
    );
}

#[test]
fn a_deleted_component_is_let_go() {
    let app = app("up-deleted");
    std::fs::remove_file(app.dir.join("src/ui/select.rs")).unwrap();
    app.edit("src/ui/mod.rs", "pub mod select;\n", "");
    app.edit("src/ui/mod.rs", "pub use select::Select;\n", "");
    app.ok("update");
    assert!(!app.has("src/ui/select.rs") && !app.read("leno.lock").contains("name = \"select\""));
}

#[test]
fn a_file_in_the_way_of_a_new_helper() {
    let app = app("up-foreign");
    app.write("src/ui/row.rs", "mine\n");
    app.stops("update", 1, "file_not_from_leno");
    // A folder module has the same name in Rust.
    std::fs::remove_file(app.dir.join("src/ui/row.rs")).unwrap();
    app.write("src/ui/row/mod.rs", "// mine\n");
    app.stops("update", 1, "module_taken");
}

#[test]
fn a_deleted_mod_rs_comes_back_whole() {
    let app = app("up-mods");
    std::fs::remove_file(app.dir.join("src/ui/mod.rs")).unwrap();
    app.ok("update");
    let text = app.read("src/ui/mod.rs");
    assert!(
        text.contains("pub mod select;") && text.contains("pub use button::{button, label};"),
        "{text}"
    );
}

#[test]
fn a_version_that_two_packages_share() {
    let member = |name: &str| {
        manifest(
            name,
            "leno-gpui.workspace = true\nleno-theme.workspace = true\n",
        )
    };
    let root = "[workspace]\nresolver = \"3\"\nmembers = [\"a\", \"b\"]\n\n[workspace.dependencies]\nleno-gpui = \"0.1.0\"\nleno-theme = \"=0.1.0\"\n";
    let app = App::new(
        "up-shared",
        &[
            ("Cargo.toml", root),
            ("a/Cargo.toml", &member("a")),
            ("a/src/main.rs", "fn main() {}\n"),
            ("b/Cargo.toml", &member("b")),
            ("b/src/main.rs", "fn main() {}\n"),
        ],
    );
    app.ok("add button -p a");
    app.ok("add button -p b");
    app.publish("0.2.0");
    let report = app.stops("update -p a", 1, "crate_shared");
    assert!(
        report["error"]["message"]
            .as_str()
            .unwrap()
            .contains("and b has files of another Leno"),
        "{report}"
    );
}

#[test]
fn the_cli_is_older_than_the_app() {
    let app = app("up-old-cli");
    app.ok("update");
    app.withdraw("0.2.0");
    app.stops("update", 1, "cli_too_old");
    app.stops("add ticker", 1, "version_missing");
}
