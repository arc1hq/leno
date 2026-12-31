use super::*;
use crate::registry::item::When;

const LENO: &str = "https://example.com/leno";

fn source(name: &str, source: Source) -> Crate {
    Crate {
        name: name.to_owned(),
        package: None,
        source,
        features: Vec::new(),
        default_features: true,
        when: When::Always,
    }
}

fn version(name: &str, version: &str) -> Crate {
    source(name, Source::Version(version.to_owned()))
}

fn tag(name: &str, tag: &str) -> Crate {
    source(
        name,
        Source::Tag {
            git: LENO.to_owned(),
            tag: tag.to_owned(),
        },
    )
}

fn rev(name: &str, rev: &str) -> Crate {
    source(
        name,
        Source::Rev {
            git: "https://example.com/rune.git".to_owned(),
            rev: rev.to_owned(),
        },
    )
}

fn with(krate: Crate, features: &[&str]) -> Crate {
    Crate {
        features: features.iter().map(|&name| name.to_owned()).collect(),
        ..krate
    }
}

struct Case<'a> {
    toml: &'a str,
    krate: Crate,
    base: Option<Crate>,
    locked: &'a [&'a str],
}

/// `toml` holds the lines of `[dependencies]`.
fn run(case: &Case) -> std::result::Result<(String, Change), &'static str> {
    let head = "[dependencies]\n";
    let mut manifests = Manifests::new(&format!("{head}{}\n", case.toml), None).unwrap();
    let locked: Vec<_> = case
        .locked
        .iter()
        .map(|text| Version::parse(text).unwrap())
        .collect();
    let need = Need {
        krate: &case.krate,
        base: case.base.as_ref(),
        locked: &locked,
        leno: "0.1.0",
    };
    let change = manifests.require(need).map_err(|failure| failure.code)?;
    let text = manifests.member();
    text.parse::<DocumentMut>().unwrap();
    Ok((
        text.strip_prefix(head).unwrap().trim_end().to_owned(),
        change,
    ))
}

fn add(toml: &str, krate: Crate) -> std::result::Result<String, &'static str> {
    run(&Case {
        toml,
        krate,
        base: None,
        locked: &[],
    })
    .map(|(text, _)| text)
}

fn update(toml: &str, base: Crate, krate: Crate) -> std::result::Result<String, &'static str> {
    run(&Case {
        toml,
        krate,
        base: Some(base),
        locked: &[],
    })
    .map(|(text, _)| text)
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "it reads like the results it is compared with"
)]
fn ok(text: &str) -> std::result::Result<String, &'static str> {
    Ok(text.to_owned())
}

#[test]
fn a_new_entry_is_sorted_and_comments_stay() {
    let before = "[package]\nname = \"a\" # x\n\n[dependencies]\n# why\nanyhow = \"1\"   # keep\nserde = { version = \"1\", features = [ \"derive\" ] }\n\n[profile.dev]\ndebug = 0\n";
    let mut manifests = Manifests::new(before, None).unwrap();
    let krate = version("gpui", "0.3.0");
    let need = Need {
        krate: &krate,
        base: None,
        locked: &[],
        leno: "0.1.0",
    };
    assert_eq!(
        manifests.require(need).unwrap().text.as_deref(),
        Some("+ gpui 0.3.0")
    );
    assert_eq!(
        manifests.member(),
        before.replace("serde =", "gpui = \"0.3.0\"\nserde =")
    );
    assert_eq!(manifests.require(need).unwrap(), Change::default());
}

#[test]
fn every_source_can_be_written() {
    assert_eq!(
        add("", version("leno-theme", "=0.1.0")),
        ok("leno-theme = \"=0.1.0\"")
    );
    assert_eq!(
        add("", tag("leno-rune", "v0.1.0")),
        ok("leno-rune = { git = \"https://example.com/leno\", tag = \"v0.1.0\" }")
    );
    let rune = Crate {
        default_features: false,
        ..with(rev("rune", "abc"), &["x11"])
    };
    assert_eq!(
        add("", rune),
        ok(
            "rune = { git = \"https://example.com/rune.git\", rev = \"abc\", default-features = false, features = [\"x11\"] }"
        )
    );
    let renamed = Crate {
        package: Some("rune-ui".to_owned()),
        ..version("rune", "=0.0.0-dev.12")
    };
    assert_eq!(
        add("", renamed),
        ok("rune = { package = \"rune-ui\", version = \"=0.0.0-dev.12\" }")
    );
}

#[test]
fn versions_of_other_crates() {
    let lock = |locked: &[&str]| {
        run(&Case {
            toml: "g = \"0.3\" # c",
            krate: version("g", "0.3.2"),
            base: None,
            locked,
        })
        .map(|(text, _)| text)
    };
    assert_eq!(lock(&["0.3.4"]), ok("g = \"0.3\" # c"));
    assert_eq!(lock(&["0.3.0"]), ok("g = \"0.3.2\" # c"));
    assert_eq!(lock(&["0.2.9"]), ok("g = \"0.3.2\" # c"));
    assert_eq!(
        add("g = \"0.3.9\"", version("g", "0.3.2")),
        ok("g = \"0.3.9\"")
    );
    assert_eq!(
        add("g = \">=0.3, <0.5\"", version("g", "0.3.2")),
        ok("g = \">=0.3, <0.5\"")
    );
    assert_eq!(add("g = \"*\"", version("g", "0.3.2")), ok("g = \"*\""));
    for clash in ["0.2", "0.4", "=0.3.0", "~0.2", "1"] {
        assert_eq!(
            add(&format!("g = \"{clash}\""), version("g", "0.3.2")),
            Err("crate_conflict"),
            "{clash}"
        );
    }
    assert_eq!(
        add("g = { git = \"https://x.dev/g\" }", version("g", "0.3.2")),
        Err("crate_source")
    );
    assert_eq!(
        add("g = { path = \"../g\" }", version("g", "0.3.2")),
        ok("g = { path = \"../g\" }")
    );
}

#[test]
fn an_update_moves_other_crates_that_followed_leno() {
    let (old, new) = (version("g", "0.3.0"), version("g", "0.4.0"));
    for have in ["0.3.0", "0.3", "0.3.7"] {
        assert_eq!(
            update(&format!("g = \"{have}\""), old.clone(), new.clone()),
            ok("g = \"0.4.0\""),
            "{have}"
        );
    }
    assert_eq!(
        update("g = \"0.4.1\"", old.clone(), new.clone()),
        ok("g = \"0.4.1\"")
    );
    assert_eq!(
        update("g = \"0.2\"", old.clone(), new.clone()),
        Err("crate_conflict")
    );
    assert_eq!(update("g = \"=0.3.0\"", old, new), Err("crate_conflict"));
    // A pinned one moves from exactly what Leno wrote.
    let dev = |n: u8| version("rune", &format!("=0.0.0-dev.{n}"));
    assert_eq!(
        update("rune = \"=0.0.0-dev.11\"", dev(11), dev(12)),
        ok("rune = \"=0.0.0-dev.12\"")
    );
    assert_eq!(
        update("rune = \"=0.0.0-dev.10\"", dev(11), dev(12)),
        Err("crate_conflict")
    );
    assert_eq!(
        update("rune = \"=0.0.0-dev.12\"", dev(11), dev(12)),
        ok("rune = \"=0.0.0-dev.12\"")
    );
}

/// The cases that stopped the prototype.
#[test]
fn an_update_never_asks_about_its_own_crates() {
    let (old, new) = (version("leno-gpui", "0.1.0"), version("leno-gpui", "0.2.0"));
    for have in ["0.1.0", "0.1.3", "0.1", "^0.1.2"] {
        assert_eq!(
            update(
                &format!("leno-gpui = \"{have}\" # c"),
                old.clone(),
                new.clone()
            ),
            ok("leno-gpui = \"0.2.0\" # c"),
            "{have}"
        );
    }
    assert_eq!(
        update("leno-gpui = \"=0.1.0\"", old.clone(), new.clone()),
        ok("leno-gpui = \"=0.2.0\"")
    );
    for have in ["0.2.0", "0.2", "0.2.4"] {
        let line = format!("leno-gpui = \"{have}\"");
        assert_eq!(update(&line, old.clone(), new.clone()), ok(&line));
    }
    assert_eq!(
        update("leno-gpui = \"0.3.0\"", old, new),
        Err("crates_newer")
    );
    let theme = |v: &str| version("leno-theme", v);
    for have in ["=0.1.0", "0.1.0", "=0.1.4"] {
        assert_eq!(
            update(
                &format!("leno-theme = \"{have}\""),
                theme("=0.1.0"),
                theme("=0.2.0")
            ),
            ok("leno-theme = \"=0.2.0\""),
            "{have}"
        );
    }
}

#[test]
fn add_never_mixes_leno_versions() {
    let own = version("leno-gpui", "0.1.0");
    assert_eq!(
        add("leno-gpui = \"0.1.6\"", own.clone()),
        ok("leno-gpui = \"0.1.6\"")
    );
    assert_eq!(
        add("leno-gpui = \"0.2.0\"", own.clone()),
        Err("crates_newer")
    );
    assert_eq!(
        add("leno-gpui = \"0.0.3\"", own),
        ok("leno-gpui = \"0.1.0\"")
    );
    let theme = version("leno-theme", "=0.1.0");
    assert_eq!(
        add("leno-theme = \"0.1.0\"", theme.clone()),
        ok("leno-theme = \"0.1.0\"")
    );
    assert_eq!(add("leno-theme = \"=0.1.3\"", theme), Err("crates_newer"));
}

#[test]
fn git_tags_of_leno_rune() {
    let line = |tag: &str| format!("leno-rune = {{ git = \"{LENO}\", tag = \"{tag}\" }}");
    let (old, new) = (tag("leno-rune", "v0.1.0"), tag("leno-rune", "v0.2.0"));
    assert_eq!(
        update(&line("v0.1.0"), old.clone(), new.clone()),
        Ok(line("v0.2.0"))
    );
    assert_eq!(
        update(&line("v0.1.5"), old.clone(), new.clone()),
        Ok(line("v0.2.0"))
    );
    assert_eq!(
        update(&line("v0.3.0"), old.clone(), new.clone()),
        Err("crates_newer")
    );
    assert_eq!(add(&line("v0.2.0"), old.clone()), Err("crates_newer"));
    // The same address, written another way.
    let other = line("v0.1.0").replace("leno\"", "leno.git\"");
    assert_eq!(add(&other, old.clone()), Ok(other));
    // A branch is the user's choice.
    let branch = format!("leno-rune = {{ git = \"{LENO}\", branch = \"main\" }}");
    let (text, change) = run(&Case {
        toml: &branch,
        krate: new,
        base: Some(old.clone()),
        locked: &[],
    })
    .unwrap();
    assert_eq!(text, branch);
    assert!(change.note.unwrap().contains("follows main"));
    // The later move to crates.io.
    assert_eq!(
        update(&line("v0.1.0"), old.clone(), version("leno-rune", "0.2.0")),
        ok("leno-rune = { version = \"0.2.0\" }")
    );
    assert_eq!(add("leno-rune = \"0.1.0\"", old), Err("crate_source"));
}

#[test]
fn a_moved_tag_keeps_comments_and_features() {
    let before = "[dependencies.leno-rune]\ngit = \"https://example.com/leno\"\ntag = \"v0.1.0\" # pin\nfeatures = [\"mine\"]\n";
    let mut manifests = Manifests::new(before, None).unwrap();
    let (old, new) = (tag("leno-rune", "v0.1.0"), tag("leno-rune", "v0.2.0"));
    let need = Need {
        krate: &new,
        base: Some(&old),
        locked: &[],
        leno: "0.2.0",
    };
    assert_eq!(
        manifests.require(need).unwrap().text.as_deref(),
        Some("leno-rune v0.1.0 -> v0.2.0")
    );
    assert_eq!(manifests.member(), before.replace("v0.1.0", "v0.2.0"));
}

#[test]
fn revisions_of_the_renderer() {
    let line =
        |rev: &str| format!("rune = {{ git = \"https://example.com/rune.git\", rev = \"{rev}\" }}");
    assert_eq!(add(&line("abc"), rev("rune", "abc")), Ok(line("abc")));
    assert_eq!(add(&line("old"), rev("rune", "abc")), Err("crate_source"));
    assert_eq!(
        update(&line("old"), rev("rune", "old"), rev("rune", "abc")),
        Ok(line("abc"))
    );
}

#[test]
fn names_that_mean_something_else() {
    assert_eq!(
        add(
            "ui = { package = \"gpui\", version = \"0.3\" }",
            version("gpui", "0.3.0")
        ),
        Err("crate_renamed")
    );
    // `rune` on crates.io is a scripting language.
    assert_eq!(
        add("rune = \"0.14\"", rev("rune", "abc")),
        Err("crate_name_taken")
    );
    assert_eq!(
        add(
            "gpui = { package = \"other\", version = \"1\" }",
            version("gpui", "0.3.0")
        ),
        Err("crate_name_taken")
    );
}

#[test]
fn features_are_added_and_never_removed() {
    let need = with(version("g", "0.3.0"), &["b"]);
    assert_eq!(
        add("g = \"0.3.0\" # c", need.clone()),
        ok("g = { version = \"0.3.0\", features = [\"b\"] } # c")
    );
    assert_eq!(
        add(
            "g = { version = \"0.3.0\", features = [ \"a\" ] }",
            need.clone()
        ),
        ok("g = { version = \"0.3.0\", features = [ \"a\", \"b\" ] }")
    );
    assert_eq!(
        add(
            "g = { version = \"0.3.0\", features = [\"a\", \"c\"] }",
            need.clone()
        ),
        ok("g = { version = \"0.3.0\", features = [\"a\", \"c\", \"b\"] }")
    );
    assert_eq!(
        add(
            "g = { version = \"0.3.0\", features = [\n  \"a\",\n  \"c\",\n] }",
            need
        ),
        ok("g = { version = \"0.3.0\", features = [\n  \"a\",\n  \"c\",\n  \"b\",\n] }")
    );
}

#[test]
fn an_entry_for_some_targets_becomes_one_for_all() {
    let before =
        "[target.'cfg(unix)'.dependencies]\ng = { version = \"0.3.0\", features = [\"a\"] }\n";
    let mut manifests = Manifests::new(before, None).unwrap();
    let krate = version("g", "0.3.0");
    let need = Need {
        krate: &krate,
        base: None,
        locked: &[],
        leno: "0.1.0",
    };
    assert!(manifests.require(need).unwrap().note.is_some());
    assert_eq!(
        manifests.member(),
        format!("{before}\n[dependencies]\ng = {{ version = \"0.3.0\", features = [\"a\"] }}\n")
    );
}

const ROOT: &str = "[workspace]\nmembers = [\"app\"]\n\n[workspace.dependencies]\n# shared\nanyhow = \"1\"\nserde = \"1\"\n";

#[test]
fn a_workspace_that_shares_versions() {
    let member = "[dependencies]\nanyhow.workspace = true\nserde = { workspace = true }\n";
    let mut manifests = Manifests::new(member, Some(ROOT)).unwrap();
    let krate = with(version("gpui", "0.3.0"), &["x11"]);
    let need = |krate| Need {
        krate,
        base: None,
        locked: &[],
        leno: "0.1.0",
    };
    assert_eq!(
        manifests.require(need(&krate)).unwrap().text.as_deref(),
        Some("+ gpui 0.3.0")
    );
    assert_eq!(
        manifests.member(),
        member.replace(
            "serde",
            "gpui = { workspace = true, features = [\"x11\"] }\nserde"
        )
    );
    assert_eq!(
        manifests.root().unwrap(),
        ROOT.replace("serde", "gpui = \"0.3.0\"\nserde")
    );
    // Raising it edits the workspace, and says that others share it.
    let newer = version("gpui", "0.3.5");
    let change = manifests.require(need(&newer)).unwrap();
    assert!(change.shared);
    assert_eq!(
        manifests.root().unwrap(),
        ROOT.replace("serde", "gpui = \"0.3.5\"\nserde")
    );
}

#[test]
fn a_workspace_that_shares_nothing() {
    let mut manifests = Manifests::new("[dependencies]\nlog = \"0.4\"\n", Some(ROOT)).unwrap();
    let krate = version("gpui", "0.3.0");
    let need = Need {
        krate: &krate,
        base: None,
        locked: &[],
        leno: "0.1.0",
    };
    manifests.require(need).unwrap();
    assert_eq!(
        manifests.member(),
        "[dependencies]\ngpui = \"0.3.0\"\nlog = \"0.4\"\n"
    );
    assert_eq!(manifests.root().unwrap(), ROOT);
}

#[test]
fn a_root_package_inherits_from_its_own_file() {
    let text = "[workspace.dependencies]\nleno-gpui = \"0.1.0\"\n\n[dependencies]\nleno-gpui.workspace = true\n";
    let mut manifests = Manifests::new(text, None).unwrap();
    let (old, new) = (version("leno-gpui", "0.1.0"), version("leno-gpui", "0.2.0"));
    let need = Need {
        krate: &new,
        base: Some(&old),
        locked: &[],
        leno: "0.2.0",
    };
    assert!(manifests.require(need).unwrap().shared);
    assert_eq!(manifests.member(), text.replace("0.1.0", "0.2.0"));
}

#[test]
fn a_workspace_entry_can_be_renamed_too() {
    let root = "[workspace.dependencies]\nui = { package = \"gpui\", version = \"0.3\" }\n";
    let mut manifests =
        Manifests::new("[dependencies]\nui.workspace = true\n", Some(root)).unwrap();
    let krate = version("gpui", "0.3.0");
    let need = Need {
        krate: &krate,
        base: None,
        locked: &[],
        leno: "0.1.0",
    };
    assert_eq!(manifests.require(need).unwrap_err().code, "crate_renamed");
}

#[test]
fn settings_go_below_the_package() {
    let set = |text: &str| {
        let mut manifests = Manifests::new(text, None).unwrap();
        manifests.settings("gpui", "src/ui").unwrap();
        manifests.member()
    };
    let table = "\n[package.metadata.leno]\nrenderer = \"gpui\"\npath = \"src/ui\"\n";
    let (package, rest) = (
        "[package]\nname = \"a\"\n",
        "\n# Mine.\n[dependencies]\nx = \"1\"\n\n[[bin]]\nname = \"b\"\n",
    );
    assert_eq!(
        set(&format!("{package}{rest}")),
        format!("{package}{table}{rest}")
    );
    let docs = "\n[package.metadata.docs.rs]\nall-features = true\n";
    assert_eq!(
        set(&format!("{package}{docs}{rest}")),
        format!("{package}{table}{docs}{rest}")
    );
    assert!(
        set("[package]\nname = \"a\"\nmetadata = { x = 1 }\n")
            .contains("leno = { renderer = \"gpui\", path = \"src/ui\" }")
    );
}

#[test]
fn dotted_keys_keep_their_order() {
    let lines = "gpui.version = \"0.3.0\"\ngpui.default-features = false\n";
    let krate = version("a", "0.1.0");
    let need = Need {
        krate: &krate,
        base: None,
        locked: &[],
        leno: "0.1.0",
    };
    let mut manifests = Manifests::new(&format!("[dependencies]\n{lines}"), None).unwrap();
    manifests.require(need).unwrap();
    assert_eq!(
        manifests.member(),
        format!("[dependencies]\na = \"0.1.0\"\n{lines}")
    );
    let member = "[dependencies]\ngpui.workspace = true\n";
    let root = format!("[workspace.dependencies]\n{lines}");
    let mut manifests = Manifests::new(member, Some(&root)).unwrap();
    manifests.require(need).unwrap();
    assert_eq!(
        manifests.root().unwrap(),
        format!("[workspace.dependencies]\na = \"0.1.0\"\n{lines}")
    );
}

/// Cargo refuses all of these.
#[test]
fn a_renamed_crate_in_any_table() {
    for table in [
        "target.'cfg(unix)'.dependencies",
        "target.'cfg(unix)'.dev-dependencies",
        "dev-dependencies",
        "build-dependencies",
    ] {
        let toml = format!("\n[{table}]\ng = {{ package = \"gpui\", version = \"0.3\" }}");
        assert_eq!(
            add(&toml, version("gpui", "0.3.0")),
            Err("crate_renamed"),
            "{table}"
        );
    }
}
