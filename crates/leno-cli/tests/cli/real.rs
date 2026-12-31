//! The bundled components in a real app, against the crates of this checkout.
//! Slow, so ask for it: `cargo test -p leno-cli --test cli real -- --ignored --test-threads 1`

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

struct Real(PathBuf);

/// Removes the app, also after a failure.
impl Drop for Real {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Real {
    fn leno(&self, args: &str) -> String {
        let output = Command::new(self.0.join("target/leno"))
            .args(args.split_whitespace())
            .current_dir(&self.0)
            .env_remove("LENO_REGISTRY")
            .output()
            .unwrap();
        assert!(output.status.success(), "leno {args}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn cargo(&self, args: &str) {
        // This repo's target folder already has the dependencies, so nothing big is left
        // behind. Never the network: the crates of this checkout are not published.
        let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("..");
        let output = Command::new(env!("CARGO"))
            .args(args.split_whitespace())
            .current_dir(&self.0)
            .env("CARGO_NET_OFFLINE", "true")
            .env("CARGO_TARGET_DIR", target)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "cargo {args}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

/// `library`: the module is public there, which wakes up more lints.
fn compiles(renderer: &str, library: bool) {
    let dir = std::env::temp_dir().join(format!("leno-cli-real-{renderer}-{library}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    // A copy, because `cargo registry` builds a file of the same name without the components.
    fs::create_dir_all(dir.join("target")).unwrap();
    fs::copy(env!("CARGO_BIN_EXE_leno"), dir.join("target/leno")).unwrap();
    let app = Real(dir.canonicalize().unwrap());
    let write = |path: &str, text: &str| fs::write(app.0.join(path), text).unwrap();
    let read = |path: &str| fs::read_to_string(app.0.join(path)).unwrap();
    // A strict app, except for what the components do not promise.
    let lints = "\n[lints.rust]\nunused = \"deny\"\nmissing_docs = \"deny\"\nunreachable_pub = \"deny\"\n\n[lints.clippy]\nall = { level = \"deny\", priority = -1 }\npedantic = { level = \"deny\", priority = -1 }\nunwrap_used = \"deny\"\nallow_attributes = \"deny\"\n";
    write(
        "Cargo.toml",
        &format!(
            "[package]\nname = \"real-app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n{lints}\n[workspace]\n"
        ),
    );
    let main = if library { "src/lib.rs" } else { "src/main.rs" };
    write(
        main,
        if library {
            "//! Components.\n"
        } else {
            "//! An app.\n\nfn main() {}\n"
        },
    );

    app.leno(&format!("init --renderer {renderer}"));
    app.leno("add button select combobox");

    // The CLI writes sources that are not public yet. Point them here.
    let crates = repo().join("crates");
    let at = |name: &str| format!("{{ path = {:?} }}", crates.join(name));
    let manifest = read("Cargo.toml");
    let line = manifest
        .lines()
        .find(|line| line.starts_with("leno-rune = "));
    let manifest = line.map_or_else(
        || manifest.clone(),
        |line| manifest.replace(line, &format!("leno-rune = {}", at("leno-rune"))),
    );
    let mut patch = format!("\n[patch.crates-io]\nleno-theme = {}\n", at("leno-theme"));
    if renderer == "gpui" {
        patch.push_str("leno-gpui = ");
        patch.push_str(&at("leno-gpui"));
        patch.push('\n');
    }
    write("Cargo.toml", &(manifest + &patch));
    fs::copy(repo().join("Cargo.lock"), app.0.join("Cargo.lock")).unwrap();

    app.cargo("clippy --all-targets");
    app.cargo("check");
    app.cargo("fmt --check");

    // All of them together: no two may export the same name.
    let list: serde_json::Value = serde_json::from_str(&app.leno("list --json")).unwrap();
    let missing: Vec<_> = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["installed"] == false)
        .map(|item| item["name"].as_str().unwrap())
        .collect();
    assert!(missing.len() > 35);
    app.leno(&format!("add {}", missing.join(" ")));
    app.cargo("clippy --all-targets");
    app.cargo("fmt --check");
}

#[test]
#[ignore = "builds the renderer"]
fn gpui() {
    compiles("gpui", false);
    compiles("gpui", true);
}

#[test]
#[ignore = "builds the renderer"]
fn rune() {
    compiles("rune", false);
    compiles("rune", true);
}
