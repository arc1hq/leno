//! `init`, `add`, `list` and `diff` in many kinds of apps.

use serde_json::Value;

use super::support::{App, Session, manifest, valid};

const GPUI: &str = "gpui = \"0.3.0\"\n";

#[test]
fn a_new_app() {
    let app = App::cargo_new("new", "");
    let mut session = Session::default();
    session.run(&app, "init");
    session.run(&app, "init --renderer gpui --dry-run");
    assert!(!app.has("src/ui"));
    session.run(&app, "init --renderer gpui");
    for path in ["Cargo.toml", "src/main.rs", "src/ui/mod.rs"] {
        session.show(&app, path);
    }
    session.run(&app, "init");
    session.run(&app, "add button");
    session.run(&app, "add button");
    session.run(&app, "add select button-group");
    session.show(&app, "leno.lock");
    app.edit("src/ui/button.rs", "28", "26");
    app.edit("src/ui/theme.rs", "size: 1", "size: 2");
    session.run(&app, "add button");
    session.run(&app, "list");
    session.run(&app, "diff");
    session.run(&app, "diff button");
    session.run(&app, "diff select");
    session.run(&app, "add button --overwrite");
    session.run(&app, "diff");
    session.check("new-app");
    let lock = toml_edit::de::from_str(&app.read("leno.lock")).unwrap();
    valid("lock", &lock);
}

#[test]
fn the_same_in_json() {
    let app = App::cargo_new("json", GPUI);
    let mut session = Session::default();
    session.run(&app, "add button --json");
    session.run(&app, "add buton --json");
    app.write("src/ui/select.rs", "mine\n");
    session.run(&app, "add select --json");
    session.run(&app, "list --json");
    app.edit("src/ui/button.rs", "28", "26");
    session.run(&app, "diff --json");
    session.check("json");
    for args in ["list --json", "diff --json", "diff button --json"] {
        valid("output", &app.leno(args).json());
    }
}

#[test]
fn an_app_with_a_renderer() {
    let app = App::cargo_new(
        "existing",
        "gpui = { version = \"0.3.1\", features = [\"mine\"] } # keep\n",
    );
    let mut session = Session::default();
    session.run(&app, "init");
    session.show(&app, "Cargo.toml");
    session.check("existing-app");
}

#[test]
fn rune_from_git() {
    let app = App::cargo_new("rune", "");
    app.ok("init --renderer rune");
    app.ok("add button");
    let mut session = Session::default();
    session.show(&app, "Cargo.toml");
    session.check("rune");
    // The scripting language of that name is no renderer.
    let app = App::cargo_new("rune-script", "rune = \"0.14\"\n");
    app.stops("init", 4, "which_renderer");
    app.stops("init --renderer rune", 1, "crate_name_taken");
}

#[test]
fn add_before_init() {
    let app = App::cargo_new("first", GPUI);
    let report = app.ok("add button");
    assert!(app.read("src/main.rs").starts_with("mod ui;"));
    assert_eq!(report["items"][0]["added"], true);
    let app = App::cargo_new("first-none", "");
    let report = app.stops("add button", 4, "which_renderer");
    assert_eq!(
        report["questions"][0]["answers"][0]["run"],
        "leno add button --renderer gpui --json"
    );
    app.ok("add button --renderer gpui");
    let app = App::cargo_new(
        "first-both",
        &format!("{GPUI}leno-rune = {{ git = \"https://example.com/leno\", tag = \"v0.1.0\" }}\n"),
    );
    app.stops("add button", 4, "which_renderer");
    app.stops("init", 4, "which_renderer");
}

#[test]
fn a_ui_module_that_is_not_ours() {
    let cases: [(&str, &[(&str, &str)]); 3] = [
        (
            "ui-file",
            &[
                ("src/ui.rs", "pub fn mine() {}\n"),
                ("src/main.rs", "mod ui;\nfn main() {}\n"),
            ],
        ),
        (
            "ui-folder",
            &[
                ("src/ui/mod.rs", "mod theme;\n"),
                ("src/ui/theme.rs", "// mine\n"),
            ],
        ),
        ("ui-inline", &[("src/main.rs", "mod ui {}\nfn main() {}\n")]),
    ];
    for (name, files) in cases {
        let app = App::cargo_new(name, GPUI);
        for (path, text) in files {
            app.write(path, text);
        }
        for command in ["init", "add button"] {
            let report = app.stops(command, 4, "folder_taken");
            assert_eq!(
                report["questions"][0]["answers"][0]["flag"],
                "--path src/leno_ui"
            );
        }
        app.ok("init --path src/leno_ui");
        assert!(app.read("src/main.rs").contains("mod leno_ui;"));
        app.ok("add button");
        assert!(app.has("src/leno_ui/button.rs"));
    }
}

#[test]
fn a_theme_of_the_users_own() {
    let app = App::cargo_new("own-theme", GPUI);
    app.write("src/theme.rs", "// mine\n");
    app.write("src/main.rs", "mod theme;\n\nfn main() {}\n");
    app.ok("init");
    assert_eq!(app.read("src/theme.rs"), "// mine\n");
    assert_eq!(
        app.read("src/main.rs"),
        "mod theme;\nmod ui;\n\nfn main() {}\n"
    );
}

#[test]
fn libraries() {
    let app = App::new(
        "lib",
        &[
            ("Cargo.toml", &manifest("my-lib", GPUI)),
            ("src/lib.rs", "//! Mine.\n"),
        ],
    );
    app.ok("init");
    assert_eq!(app.read("src/lib.rs"), "//! Mine.\n\npub mod ui;\n");
    let app = App::cargo_new("lib-and-main", GPUI);
    app.write("src/lib.rs", "");
    let report = app.ok("init");
    assert_eq!(app.read("src/lib.rs"), "pub mod ui;\n");
    assert_eq!(app.read("src/main.rs"), "fn main() {}\n");
    assert!(
        report["messages"][0]
            .as_str()
            .unwrap()
            .contains("my_app::ui"),
        "{report}"
    );
}

#[test]
fn a_folder_that_no_mod_line_reaches() {
    let app = App::cargo_new("far", GPUI);
    let report = app.ok("init --path src/view/ui");
    assert_eq!(app.read("src/main.rs"), "fn main() {}\n");
    assert!(
        report["messages"][0]
            .as_str()
            .unwrap()
            .contains("#[path = \"view/ui/mod.rs\"]"),
        "{report}"
    );
    let app = App::cargo_new("unreadable", GPUI);
    app.write("src/main.rs", "fn main( {\n");
    let report = app.ok("init");
    assert_eq!(app.read("src/main.rs"), "fn main( {\n");
    assert!(
        report["messages"][0].as_str().unwrap().contains("mod ui;"),
        "{report}"
    );
}

#[test]
fn an_old_edition() {
    let app = App::cargo_new("edition", GPUI);
    app.edit("Cargo.toml", "2024", "2021");
    let mut session = Session::default();
    session.run(&app, "init");
    session.check("edition");
    app.stops("add button", 1, "old_edition");
}

#[test]
fn an_old_rust_version_is_a_warning() {
    let app = App::cargo_new("rust-version", GPUI);
    app.edit(
        "Cargo.toml",
        "edition =",
        "rust-version = \"1.86\"\nedition =",
    );
    let report = app.ok("init");
    assert!(
        report["messages"][0]
            .as_str()
            .unwrap()
            .contains("need 1.89"),
        "{report}"
    );
}

const WORKSPACE: &str = "[workspace]\nresolver = \"3\"\nmembers = [\"apps/*\"]\n\n[workspace.dependencies]\n# Shared.\ngpui = \"0.3.0\"\n";

fn workspace(name: &str) -> App {
    let member = |name: &str| manifest(name, "gpui.workspace = true\n");
    App::new(
        name,
        &[
            ("Cargo.toml", WORKSPACE),
            ("apps/a/Cargo.toml", &member("a")),
            ("apps/a/src/main.rs", "fn main() {}\n"),
            ("apps/b/Cargo.toml", &member("b")),
            ("apps/b/src/main.rs", "fn main() {}\n"),
        ],
    )
}

#[test]
fn a_virtual_workspace() {
    let app = workspace("virtual");
    let output = app
        .leno_in("apps/a/src", "add button --dry-run --json")
        .json();
    assert_eq!(output["actions"][0]["path"], "ui/button.rs");
    let root = |action: &Value| action["path"] == "../../../Cargo.toml";
    assert!(
        output["actions"].as_array().unwrap().iter().any(root),
        "{output}"
    );
    let mut session = Session::default();
    session.run(&app, "init");
    session.run(&app, "init -p nope");
    session.run(&app, "init -p a");
    // Only one package uses Leno now, so there is nothing to choose.
    session.run(&app, "add button");
    session.show(&app, "Cargo.toml");
    session.show(&app, "apps/a/Cargo.toml");
    session.check("workspace");
    app.ok("add select -p a");
}

#[test]
fn a_file_that_is_not_ours() {
    let app = App::with_button("foreign");
    app.write("src/ui/select.rs", "mine\n");
    let mut session = Session::default();
    session.run(&app, "add select");
    session.check("foreign");
    app.stops("add select --no-input", 4, "file_not_from_leno");
    app.ok("add select --overwrite");
    assert!(app.read("src/ui/select.rs").contains("struct Select"));
    // A helper has to be named: `--overwrite` alone means the components on the line.
    let app = App::cargo_new("foreign-helper", GPUI);
    app.ok("init");
    app.write("src/ui/controls.rs", "mine\n");
    let report = app.stops("add button --overwrite", 4, "file_not_from_leno");
    assert_eq!(
        report["questions"][0]["answers"][0]["run"],
        "leno add button controls --overwrite --json"
    );
    app.ok("add button controls --overwrite");
    // A folder module has the same name in Rust.
    let app = App::with_button("foreign-folder");
    app.write("src/ui/select/mod.rs", "// mine\n");
    app.stops("add select", 1, "module_taken");
}

#[test]
fn overwrite_replaces_only_what_was_named() {
    let app = App::with_button("overwrite");
    app.edit("src/ui/button.rs", "28", "26");
    app.edit("src/ui/theme.rs", "size: 1", "size: 2");
    app.ok("add button --overwrite");
    assert!(app.read("src/ui/button.rs").contains("28"));
    assert!(app.read("src/ui/theme.rs").contains("size: 2"));
}

#[test]
fn deleted_files_come_back_and_removed_exports_do_not() {
    let app = App::with_button("restore");
    std::fs::remove_file(app.dir.join("src/ui/controls.rs")).unwrap();
    app.edit("src/ui/mod.rs", "pub use button::button;\n", "");
    app.ok("add button-group");
    assert!(app.has("src/ui/controls.rs"));
    assert!(!app.read("src/ui/mod.rs").contains("use button"));
    std::fs::remove_file(app.dir.join("src/ui/theme.rs")).unwrap();
    assert_eq!(app.ok("init")["actions"][0]["path"], "src/ui/theme.rs");
}

#[test]
fn windows_line_endings() {
    let app = App::cargo_new("crlf", GPUI);
    for path in ["src/main.rs", "Cargo.toml"] {
        app.write(path, &app.read(path).replace('\n', "\r\n"));
    }
    app.ok("add button");
    assert_eq!(app.read("src/main.rs"), "mod ui;\r\n\r\nfn main() {}\r\n");
    // Git may turn copied files into CRLF. That is no edit.
    for path in ["src/ui/button.rs", "src/ui/mod.rs", "leno.lock"] {
        app.write(path, &app.read(path).replace('\n', "\r\n"));
    }
    assert_eq!(app.leno("diff --json").json()["status"], "nothing");
    app.ok("add select");
    for path in ["src/ui/mod.rs", "Cargo.toml", "leno.lock"] {
        let text = app.read(path);
        assert!(!text.replace("\r\n", "").contains('\n'), "{path}: {text:?}");
    }
}

#[cfg(unix)]
#[test]
fn links_and_dots_never_lead_outside() {
    use std::os::unix::fs::symlink;
    let app = App::with_button("links");
    let outside = app.dir.join("../outside");
    std::fs::create_dir_all(&outside).unwrap();
    for bad in [
        "../outside",
        "/tmp/x",
        "src/../../outside",
        ".cargo",
        "src",
        "a/.git",
    ] {
        let app = App::cargo_new("dots", GPUI);
        app.stops(&format!("init --path {bad}"), 1, "invalid_path");
    }
    let settings = app.read("Cargo.toml");
    app.edit("Cargo.toml", "path = \"src/ui\"", "path = \"../outside\"");
    app.stops("add select", 1, "invalid_path");
    app.write("Cargo.toml", &settings);
    app.edit("leno.lock", "\"button.rs\"", "\"../../../outside/x.rs\"");
    app.stops("add select", 1, "invalid_lock");

    // A linked file, folder, parent, manifest or lock.
    for path in [
        "src/ui/select.rs",
        "src/ui",
        "src",
        "Cargo.toml",
        "leno.lock",
        "src/ui/mod.rs",
    ] {
        let app = App::with_button("linked");
        let (real, place) = (outside.join("target"), app.dir.join(path));
        let _ = std::fs::remove_dir_all(&real);
        let _ = std::fs::remove_file(&real);
        if place.exists() {
            std::fs::rename(&place, &real).unwrap();
        } else {
            std::fs::write(&real, "outside\n").unwrap();
        }
        symlink(&real, &place).unwrap();
        app.stops("add select", 1, "unsafe_path");
    }
}

#[test]
fn an_unfinished_run_is_reported() {
    let app = App::with_button("unfinished");
    app.write(".leno-unfinished", "edit    src/ui/button.rs\n");
    let mut session = Session::default();
    session.run(&app, "add select");
    app.write(
        ".leno-unfinished",
        "edit    src/ui/button.rs\nedit    src/main.rs\ncreate  leno.lock\nwriting src/ui/button.rs\n",
    );
    session.run(&app, "add select");
    session.check("unfinished");
    // Reading is fine.
    assert_eq!(app.leno("list").code, 0);
}

#[test]
fn a_lost_or_broken_lock() {
    let app = App::with_button("lock");
    let lock = app.read("leno.lock");
    std::fs::remove_file(app.dir.join("leno.lock")).unwrap();
    app.stops("add select", 1, "lock_missing");
    // The hint for a first setup that was cut off before it wrote the lock.
    std::fs::rename(app.dir.join("src/ui"), app.dir.join("away")).unwrap();
    app.ok("init");
    assert!(app.read("leno.lock").contains("style"));
    app.write("leno.lock", &format!("<<<<<<< HEAD\n{lock}"));
    app.stops("add select", 1, "invalid_lock");
    app.write("leno.lock", &lock.replace("schema = 1", "schema = 2"));
    app.stops("add select", 1, "cli_too_old");
    app.write(
        "leno.lock",
        &lock.replace("renderer = \"gpui\"", "renderer = \"rune\""),
    );
    app.stops("add select", 1, "renderer_changed");
    app.write("leno.lock", &lock);
    app.stops("init --renderer rune", 1, "already_set_up");
    app.stops("init --path src/other", 1, "already_set_up");
}

#[test]
fn what_cannot_be_added() {
    let app = App::with_button("cannot");
    let mut session = Session::default();
    for args in [
        "add buton",
        "add slect chart",
        "add @acme/chart",
        "add button@0.2.0",
        "add",
        "diff chart",
    ] {
        session.run(&app, args);
    }
    let empty = App::new("empty", &[]);
    let output = empty.leno("init");
    assert_eq!((output.code, output.stdout.as_str()), (1, ""));
    assert!(
        output
            .stderr
            .contains("Start an app first: cargo new my-app")
    );
    session.check("errors");
    app.ok("add ButtonGroup");
}

#[test]
fn a_bot_raised_the_crates() {
    let app = App::with_button("bot");
    app.edit(
        "Cargo.toml",
        "leno-gpui = \"0.1.0\"",
        "leno-gpui = \"0.1.4\"",
    );
    app.ok("add button-group");
    app.edit(
        "Cargo.toml",
        "leno-gpui = \"0.1.4\"",
        "leno-gpui = \"0.2.0\"",
    );
    let mut session = Session::default();
    session.run(&app, "add button");
    session.check("bot");
}

#[test]
fn an_app_older_than_the_cli() {
    let app = App::with_button("older");
    app.publish("0.2.0");
    let report = app.ok("add select");
    assert_eq!(report["to"], "0.1.0");
    assert_eq!(app.read("src/ui/select.rs"), "pub struct Select;\n");
    app.withdraw("0.1.0");
    let mut session = Session::default();
    session.run(&app, "add ticker");
    session.run(&app, "list");
    session.check("version-missing");
}

#[test]
fn the_version_line() {
    let app = App::new("version", &[]);
    let output = app.leno("--version");
    assert_eq!(
        output.stdout,
        format!("leno {}\n", env!("CARGO_PKG_VERSION"))
    );
}
