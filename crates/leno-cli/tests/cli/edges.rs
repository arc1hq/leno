//! Projects in shapes that led to wrong lines, lost text or wrong advice.

use serde_json::Value;

use super::support::{App, manifest};

const GPUI: &str = "gpui = \"0.3.0\"\n";

fn run(report: &Value) -> String {
    report["questions"][0]["answers"][0]["run"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn says(report: &Value, text: &str) {
    assert!(report.to_string().contains(text), "no `{text}`: {report:#}");
}

fn remove(app: &App, path: &str) {
    let path = app.dir.join(path);
    if path.is_dir() {
        std::fs::remove_dir_all(path).unwrap();
    } else {
        std::fs::remove_file(path).unwrap();
    }
}

/// Two packages below `apps/` that share their versions.
fn workspace(name: &str) -> App {
    let member = |name: &str| manifest(name, "gpui.workspace = true\n");
    App::new(
        name,
        &[
            (
                "Cargo.toml",
                "[workspace]\nresolver = \"3\"\nmembers = [\"apps/*\"]\n\n[workspace.dependencies]\ngpui = \"0.3.0\"\n",
            ),
            ("apps/a/Cargo.toml", &member("a")),
            ("apps/a/src/main.rs", "fn main() {}\n"),
            ("apps/b/Cargo.toml", &member("b")),
            ("apps/b/src/main.rs", "fn main() {}\n"),
        ],
    )
}

#[test]
fn an_answer_repeats_every_flag() {
    let app = App::cargo_new("line", "");
    app.write("src/ui/mine.rs", "// mine\n");
    // Following the answers leads to the end, and a dry run stays dry.
    let mut line = "leno add button --dry-run --json".to_owned();
    let before = app.tree();
    let mut steps = Vec::new();
    loop {
        let output = app.leno(line.strip_prefix("leno ").unwrap());
        if output.code == 0 {
            break;
        }
        assert_eq!(output.code, 4, "{}", output.text());
        line = run(&output.json());
        steps.push(line.clone());
        assert!(steps.len() < 5, "{steps:#?}");
    }
    assert_eq!(
        steps,
        [
            "leno add button --renderer gpui --dry-run --json",
            "leno add button --renderer gpui --path src/leno_ui --dry-run --json",
        ]
    );
    assert_eq!(app.tree(), before);

    let app = App::cargo_new("line-path", "");
    let report = app.leno("add button --overwrite --path src/view -p my-app --no-input");
    assert!(
        report.stderr.contains(
            "leno add button --overwrite --renderer gpui --path src/view -p my-app --no-input\n"
        ),
        "{}",
        report.stderr
    );
    let app = workspace("line-package");
    assert_eq!(
        run(&app.stops("init --path src/view", 4, "which_package")),
        "leno init --path src/view -p a --json"
    );
}

#[test]
fn an_answer_for_one_file_spares_the_edits_in_another() {
    let app = App::with_button("spare");
    app.edit("src/ui/button.rs", "28", "26");
    app.write("src/ui/select.rs", "mine\n");
    app.write("src/ui/ticker.rs", "mine\n");
    let report = app.stops(
        "add button select ticker button-group",
        4,
        "file_not_from_leno",
    );
    let line = run(&report);
    assert_eq!(
        line,
        "leno add select ticker button-group --overwrite --json"
    );
    app.ok(line.trim_start_matches("leno ").trim_end_matches(" --json"));
    assert!(app.read("src/ui/button.rs").contains("26"));
    assert!(app.read("src/ui/select.rs").contains("struct Select"));
}

#[test]
fn a_second_package_uses_the_version_of_the_first() {
    let app = workspace("second");
    app.ok("add button -p a");
    app.publish("0.2.0");
    let shared = app.read("Cargo.toml");
    let report = app.ok("init -p b");
    assert_eq!(report["to"], "0.1.0");
    says(&report, "a uses Leno 0.1.0");
    assert_eq!(app.read("Cargo.toml"), shared);
    assert_eq!(app.ok("add button -p b")["to"], "0.1.0");
    app.ok("add select -p a");
}

#[test]
fn a_second_package_never_moves_the_versions_of_the_first() {
    let app = workspace("second-newer");
    app.ok("add button -p a");
    app.publish("0.2.0");
    // This leno has no files of the version that `a` uses.
    app.withdraw("0.1.0");
    for command in ["init -p b", "add button -p b"] {
        let report = app.stops(command, 1, "crate_shared");
        says(&report, "and a has files of another Leno");
    }
    // Versions that nobody shares can differ.
    app.edit(
        "apps/b/Cargo.toml",
        "gpui.workspace = true\n",
        "gpui = \"0.4.0\"\nleno-gpui = \"0.2.0\"\nleno-theme = \"=0.2.0\"\n",
    );
    assert_eq!(app.ok("add button -p b")["to"], "0.2.0");
}

#[test]
fn a_ui_of_the_users_own_in_the_crate_root() {
    for (name, line) in [
        ("root-path", "#[path = \"screens/mod.rs\"]\nmod ui;\n"),
        ("root-cfg", "#[cfg(test)]\nmod ui;\n"),
        ("root-use", "use std::fmt as ui;\n"),
        ("root-self", "use egui::ui::{self, Ui};\n"),
        ("root-struct", "struct ui;\n"),
    ] {
        let app = App::cargo_new(name, GPUI);
        app.write("src/main.rs", &format!("{line}\nfn main() {{}}\n"));
        app.stops("init", 4, "folder_taken");
        app.ok("init --path src/leno_ui");
    }
    // A function and a module may have one name.
    let app = App::cargo_new("root-fn", GPUI);
    app.write("src/main.rs", "fn ui() {}\n\nfn main() {}\n");
    app.ok("init");
    assert!(app.read("src/main.rs").starts_with("mod ui;\n"));
}

#[test]
fn a_component_name_that_mod_rs_gives_another_meaning() {
    for (name, line) in [
        ("mods-path", "#[path = \"my_select.rs\"]\nmod select;\n"),
        ("mods-cfg", "#[cfg(test)]\nmod select;\n"),
        ("mods-inline", "mod select {}\n"),
        ("mods-use", "use std::fmt as select;\n"),
    ] {
        let app = App::with_button(name);
        app.write("src/ui/my_select.rs", "");
        let text = app.read("src/ui/mod.rs");
        app.write("src/ui/mod.rs", &format!("{text}\n{line}"));
        app.stops("add select", 1, "module_taken");
    }
    // What the user did to a module of Leno's stays, also when its file is written again.
    let app = App::with_button("mods-known");
    app.edit(
        "src/ui/mod.rs",
        "pub mod button;",
        "#[cfg(unix)]\npub mod button;",
    );
    app.edit("src/ui/button.rs", "28", "26");
    app.ok("add button --overwrite");
}

#[test]
fn a_line_with_no_safe_place_is_printed() {
    for (name, text) in [
        ("place-fn", "mod app; fn main() {\n}\n"),
        (
            "place-comment",
            "#![allow(unused)] /* text\nmore */\nfn main() {}\n",
        ),
    ] {
        let app = App::cargo_new(name, GPUI);
        app.write("src/app.rs", "");
        app.write("src/main.rs", text);
        let report = app.ok("init");
        assert_eq!(app.read("src/main.rs"), text);
        says(&report, "Add this line to it:\\n  mod ui;");
    }
    let app = App::with_button("place-mods");
    app.edit(
        "src/ui/mod.rs",
        "pub mod theme;\n",
        "pub mod theme; mod own {\n}\n",
    );
    let report = app.stops("add ticker", 1, "cannot_edit");
    says(&report, "pub mod ticker;");
}

#[test]
fn settings_follow_the_flags() {
    let app = App::with_button("settings");
    app.edit(
        "Cargo.toml",
        "path = \"src/ui\"\n",
        "path = \"src/ui\" # here\nregistries = {}\n",
    );
    remove(&app, "src/ui");
    remove(&app, "leno.lock");
    app.write("src/main.rs", "fn main() {}\n");
    app.ok("init --path src/other");
    let text = app.read("Cargo.toml");
    assert!(
        text.contains("path = \"src/other\" # here\nregistries = {}\n"),
        "{text}"
    );
    app.ok("add button");
    assert!(app.has("src/other/button.rs") && !app.has("src/ui"));
}

#[test]
fn a_deleted_mod_rs_comes_back_whole() {
    for (name, command) in [("mods-init", "init"), ("mods-add", "add button")] {
        let app = App::with_button(name);
        app.ok("add select");
        let text = app.read("src/ui/mod.rs");
        remove(&app, "src/ui/mod.rs");
        app.ok(command);
        assert_eq!(app.read("src/ui/mod.rs"), text);
        // A module without its file would not compile.
        remove(&app, "src/ui/mod.rs");
        remove(&app, "src/ui/select.rs");
        app.ok(command);
        assert!(!app.read("src/ui/mod.rs").contains("select"));
    }
}

#[test]
fn folders_that_cargo_reads() {
    let app = App::cargo_new("targets", GPUI);
    for folder in ["src/bin", "examples", "tests", "benches/"] {
        app.stops(&format!("init --path {folder}"), 1, "invalid_path");
    }
    app.ok("init --path examples/shared");
}

#[test]
fn the_name_of_the_library() {
    let app = App::cargo_new("lib-name", GPUI);
    app.edit(
        "Cargo.toml",
        "\n[dep",
        "\n[lib]\nname = \"corelib\"\n\n[dep",
    );
    app.write("src/lib.rs", "");
    says(&app.ok("init"), "corelib::ui");
}

#[test]
fn paths_are_seen_from_the_current_folder() {
    let app = workspace("paths");
    let from = |below: &str, args: &str| {
        let report = app
            .leno_in(below, &format!("{args} --dry-run --json"))
            .json();
        report["actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|action| action["path"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let other = from("apps/a", "init -p b");
    assert_eq!(other[0], "../b/src/ui/style.rs");
    assert!(other.contains(&"../../Cargo.toml".to_owned()), "{other:?}");
    let below = from("apps/a/src", "init");
    assert_eq!(below[0], "ui/style.rs");
    assert!(below.contains(&"main.rs".to_owned()), "{below:?}");
    assert!(below.contains(&"../Cargo.toml".to_owned()), "{below:?}");
}

#[test]
fn mixed_line_endings_and_a_byte_order_mark() {
    let app = App::cargo_new("mixed", "");
    app.write(
        "Cargo.toml",
        "\u{feff}[package]\r\nname = \"my-app\"\nversion = \"0.1.0\"\r\nedition = \"2024\"\n\n[dependencies]\r\ngpui = \"0.3.0\"\n",
    );
    app.ok("init");
    let text = app.read("Cargo.toml");
    let rest = text
        .replace(
            "\n[package.metadata.leno]\nrenderer = \"gpui\"\npath = \"src/ui\"\n",
            "",
        )
        .replace("leno-theme = \"=0.1.0\"\n", "");
    assert_eq!(
        rest,
        "\u{feff}[package]\r\nname = \"my-app\"\nversion = \"0.1.0\"\r\nedition = \"2024\"\n\n[dependencies]\r\ngpui = \"0.3.0\"\n"
    );
    assert_eq!(app.ok("init")["status"], "nothing");
}

/// Both sides added a component. What the hints say must lead out.
#[test]
fn a_lock_with_a_conflict() {
    let app = App::cargo_new("lock-conflict", GPUI);
    app.ok("init");
    app.commit();
    app.git(&["checkout", "-qb", "other"]);
    app.ok("add button-group");
    app.git(&["add", "-A"]);
    app.git(&["commit", "-qm", "other"]);
    app.git(&["checkout", "-q", "-"]);
    app.ok("add select");
    app.git(&["add", "-A"]);
    app.git(&["commit", "-qm", "mine"]);
    let merge = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=a",
            "-c",
            "user.email=a@example.com",
            "merge",
            "-q",
            "other",
        ])
        .current_dir(&app.dir)
        .output();
    assert!(!merge.unwrap().status.success());
    let report = app.stops("list", 1, "invalid_lock");
    let hints: Vec<_> = report["error"]["hint"].as_str().unwrap().lines().collect();
    let git = |hint: &str| {
        let command = hint.split_once("git ").unwrap().1;
        let output = std::process::Command::new("git")
            .args(command.split_whitespace())
            .current_dir(&app.dir)
            .output()
            .unwrap();
        assert!(output.status.success(), "{command}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    git(hints[0]);
    let theirs = git(hints[1]);
    let block = theirs
        .split("[[item]]")
        .find(|block| block.contains("name = \"button-group\""))
        .unwrap();
    let mine = app.read("leno.lock");
    app.write("leno.lock", &format!("{mine}\n[[item]]{block}"));
    assert_eq!(app.leno("list").code, 0, "{}", app.read("leno.lock"));

    // Git still calls the file unmerged. The advice for a broken one works even then.
    app.write("leno.lock", "schema =");
    let report = app.stops("list", 1, "invalid_lock");
    git(report["error"]["hint"].as_str().unwrap());
    assert_eq!(app.leno("list").code, 0);
}

#[test]
fn a_new_crate_for_an_old_edition() {
    let app = App::cargo_new("edition-crate", GPUI);
    app.edit("Cargo.toml", "2024", "2021");
    says(
        &app.stops("init", 1, "old_edition"),
        "cargo new --lib ui, then cd ui and leno init",
    );
    app.write("ui/Cargo.toml", &manifest("ui", GPUI));
    app.write("ui/src/lib.rs", "");
    assert_eq!(app.leno_in("ui", "init").code, 0);
}

#[test]
fn diff_takes_the_names_that_add_takes() {
    let app = App::with_button("diff-names");
    app.ok("add ButtonGroup");
    for name in ["ButtonGroup", "button_group", "button-group"] {
        assert_eq!(app.leno(&format!("diff {name}")).code, 0, "{name}");
    }
}

#[test]
fn a_ui_in_other_letters() {
    for (name, path) in [("case-folder", "src/UI/mod.rs"), ("case-file", "src/Ui.rs")] {
        let app = App::cargo_new(name, GPUI);
        app.write(path, "// mine\n");
        let line = run(&app.stops("init", 4, "folder_taken"));
        assert_eq!(line, "leno init --path src/leno_ui --json");
        app.ok("init --path src/leno_ui");
    }
}
