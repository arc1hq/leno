//! Small apps, a small registry with two versions, and a way to run `leno` in them.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub const BLESS: &str = "LENO_BLESS";

pub struct App {
    pub dir: PathBuf,
    registry: PathBuf,
}

pub struct Output {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Output {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.stdout)
            .unwrap_or_else(|error| panic!("{error}: {}{}", self.stdout, self.stderr))
    }

    pub fn text(&self) -> String {
        format!("{}{}", self.stdout, self.stderr)
    }
}

type Tree = BTreeMap<String, Vec<u8>>;

/// Removes the app, except after a failure, when somebody may want to look at it.
impl Drop for App {
    fn drop(&mut self) {
        if !std::thread::panicking()
            && let Some(root) = self.registry.parent()
        {
            let _ = fs::remove_dir_all(root);
        }
    }
}

impl App {
    /// `files` are paths and texts. Outside this repo, so that no `Cargo.toml` is above.
    pub fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let root = std::env::temp_dir()
            .join("leno-cli-apps")
            .join(format!("{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dir = root.join("app");
        fs::create_dir_all(&dir).unwrap();
        let app = Self {
            // macOS keeps its temporary folder behind a link. On Windows this would give a
            // `\\?\` path, which is no folder that anyone works in.
            dir: if cfg!(windows) {
                dir
            } else {
                dir.canonicalize().unwrap()
            },
            registry: root.join("registry"),
        };
        app.publish("0.1.0");
        for (path, text) in files {
            app.write(path, text);
        }
        app
    }

    /// An app as `cargo new` makes it, with more lines for `[dependencies]`.
    pub fn cargo_new(name: &str, dependencies: &str) -> Self {
        Self::new(
            name,
            &[
                ("Cargo.toml", &manifest("my-app", dependencies)),
                ("src/main.rs", "fn main() {}\n"),
            ],
        )
    }

    /// Set up for GPUI, with `button`.
    pub fn with_button(name: &str) -> Self {
        let app = Self::cargo_new(name, "gpui = \"0.3.0\"\n");
        app.ok("add button");
        app
    }

    pub fn write(&self, path: &str, text: &str) {
        let path = self.dir.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    pub fn read(&self, path: &str) -> String {
        fs::read_to_string(self.dir.join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
    }

    pub fn edit(&self, path: &str, from: &str, to: &str) {
        let text = self.read(path);
        assert!(text.contains(from), "{path} lacks {from}: {text}");
        self.write(path, &text.replace(from, to));
    }

    pub fn has(&self, path: &str) -> bool {
        self.dir.join(path).exists()
    }

    pub fn publish(&self, version: &str) {
        for renderer in ["gpui", "rune"] {
            registry::write(
                &self.registry.join(version).join(renderer),
                version,
                renderer,
            );
        }
    }

    pub fn withdraw(&self, version: &str) {
        fs::remove_dir_all(self.registry.join(version)).unwrap();
    }

    fn command(&self, below: &str, args: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_leno"));
        command
            .args(args.split_whitespace())
            .current_dir(self.dir.join(below))
            .env("LENO_REGISTRY", &self.registry)
            .env_remove("CARGO_TARGET_DIR")
            .stdin(Stdio::null());
        command
    }

    pub fn leno_in(&self, below: &str, args: &str) -> Output {
        let output = self.command(below, args).output().unwrap();
        let text = |bytes| String::from_utf8(bytes).unwrap();
        Output {
            code: output.status.code().unwrap(),
            stdout: text(output.stdout),
            stderr: text(output.stderr),
        }
    }

    pub fn leno(&self, args: &str) -> Output {
        self.leno_in("", args)
    }

    /// Runs a command that writes, first dry and then for real. Both must say the same,
    /// and what they say must be what changed.
    pub fn changes(&self, args: &str, code: i32) -> Value {
        let before = self.tree();
        let dry = self.leno(&format!("{args} --dry-run --json"));
        assert_eq!(dry.code, code, "{}", dry.text());
        assert_eq!(self.tree(), before, "a dry run wrote something");
        let real = self.leno(&format!("{args} --json"));
        assert_eq!(real.code, code, "{}", real.text());
        let (mut dry, real) = (dry.json(), real.json());
        dry.as_object_mut().unwrap().remove("dry_run");
        assert_eq!(dry, real);
        valid("output", &real);

        let after = self.tree();
        let mut changed: Vec<&str> = after
            .iter()
            .filter(|(path, text)| before.get(*path) != Some(text))
            .map(|(path, _)| path.as_str())
            .collect();
        changed.extend(
            before
                .keys()
                .filter(|path| !after.contains_key(*path))
                .map(String::as_str),
        );
        changed.sort_unstable();
        let mut said: Vec<&str> = real["actions"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|action| action["action"] != "keep")
            .map(|action| action["path"].as_str().unwrap())
            .collect();
        said.sort_unstable();
        assert_eq!(said, changed);
        real
    }

    pub fn ok(&self, args: &str) -> Value {
        self.changes(args, 0)
    }

    /// The command must stop with this code and leave every file as it is.
    pub fn stops(&self, args: &str, exit: i32, code: &str) -> Value {
        let before = self.tree();
        let output = self.leno(&format!("{args} --json"));
        assert_eq!(output.code, exit, "{}", output.text());
        assert_eq!(self.tree(), before, "{args} changed something");
        let report = output.json();
        valid("output", &report);
        assert_eq!(report["exit_code"], exit);
        let found = report["questions"][0]["code"]
            .as_str()
            .or_else(|| report["error"]["code"].as_str());
        assert_eq!(found, Some(code), "{report}");
        report
    }

    pub fn git(&self, args: &[&str]) {
        let status = Command::new("git")
            .args([
                "-c",
                "user.name=a",
                "-c",
                "user.email=a@example.com",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(&self.dir)
            .stdout(Stdio::null())
            .status();
        assert!(status.unwrap().success());
    }

    pub fn commit(&self) {
        self.git(&["init", "-q"]);
        self.git(&["add", "-A"]);
        self.git(&["commit", "-qm", "all"]);
    }

    pub fn tree(&self) -> Tree {
        let mut tree = Tree::new();
        let mut open = vec![self.dir.clone()];
        while let Some(folder) = open.pop() {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() && !path.is_symlink() && !path.ends_with(".git") {
                    open.push(path);
                } else if path.is_file() {
                    let name = path
                        .strip_prefix(&self.dir)
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .replace('\\', "/");
                    tree.insert(name, fs::read(&path).unwrap());
                }
            }
        }
        tree
    }
}

pub fn manifest(name: &str, dependencies: &str) -> String {
    format!(
        "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\n{dependencies}"
    )
}

/// Checks a document against `schema/<name>-1.json`.
pub fn valid(name: &str, value: &Value) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("schema/{name}-1.json"));
    let schema: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let errors: Vec<_> = validator
        .iter_errors(value)
        .map(|error| error.to_string())
        .collect();
    assert!(errors.is_empty(), "{errors:#?}\n{value:#}");
}

/// A session, compared with `tests/expected/<name>.txt`. `LENO_BLESS=1` writes that file.
#[derive(Default)]
pub struct Session(String);

impl Session {
    pub fn run(&mut self, app: &App, args: &str) {
        let output = app.leno(args);
        let _ = write!(self.0, "$ leno {args}\n{}", output.text());
        if output.code != 0 {
            let _ = writeln!(self.0, "[exit {}]", output.code);
        }
        self.0.push('\n');
    }

    pub fn show(&mut self, app: &App, path: &str) {
        let _ = writeln!(self.0, "$ cat {path}\n{}", app.read(path));
    }

    pub fn check(&self, name: &str) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/expected/{name}.txt"));
        if std::env::var_os(BLESS).is_some() {
            fs::write(&path, &self.0).unwrap();
        }
        let expected = fs::read_to_string(&path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        assert_eq!(
            self.0, expected,
            "{name} differs. Run again with {BLESS}=1 and read the change"
        );
    }
}

fn hash(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

mod registry {
    use super::*;

    struct Piece {
        name: &'static str,
        kind: &'static str,
        needs: &'static [&'static str],
        exports: &'static [&'static str],
        code: String,
    }

    fn button(height: u32, tail: &str) -> String {
        format!(
            "use super::style::Theme;\n\npub fn button(theme: &Theme) -> u32 {{\n    let height = {height};\n    theme.size + height\n}}\n\npub fn label() -> &'static str {{\n    \"{tail}\"\n}}\n"
        )
    }

    /// 0.2.0 changes `button` and `controls`, gives `select` a new helper and drops `ticker`.
    fn pieces(version: &str) -> Vec<Piece> {
        let new = version != "0.1.0";
        let piece = |name, kind, needs, exports, code: &str| Piece {
            name,
            kind,
            needs,
            exports,
            code: code.to_owned(),
        };
        let mut pieces = vec![
            piece(
                "style",
                "base",
                &["theme"],
                &["Theme"],
                "pub struct Theme {\n    pub size: u32,\n}\n",
            ),
            piece(
                "theme",
                "base",
                &["style"],
                &["theme"],
                "pub fn theme() -> super::style::Theme {\n    super::style::Theme { size: 1 }\n}\n",
            ),
            piece(
                "controls",
                "helper",
                &["style"],
                &["Controls"],
                if new {
                    "pub struct Controls;\n\npub struct Status;\n"
                } else {
                    "pub struct Controls;\n"
                },
            ),
            Piece {
                name: "button",
                kind: "component",
                needs: &["controls", "style", "theme"],
                exports: if new {
                    &["button", "label"]
                } else {
                    &["button"]
                },
                code: if new {
                    button(32, "new")
                } else {
                    button(28, "old")
                },
            },
            piece(
                "button-group",
                "component",
                &["button"],
                &[],
                "pub fn group() {}\n",
            ),
            piece(
                "select",
                "component",
                if new { &["row", "style"] } else { &["style"] },
                &["Select"],
                if new {
                    "pub struct Select(super::row::Row);\n"
                } else {
                    "pub struct Select;\n"
                },
            ),
        ];
        pieces.push(if new {
            piece("row", "helper", &[], &["Row"], "pub struct Row;\n")
        } else {
            piece(
                "ticker",
                "component",
                &["style"],
                &[],
                "pub fn ticker() {}\n",
            )
        });
        pieces
    }

    fn crates(version: &str, renderer: &str, name: &str) -> Value {
        let gpui = if version == "0.1.0" { "0.3.0" } else { "0.4.0" };
        let rune = if version == "0.1.0" {
            "61d168cd43dfa68c2396da70f32c6c43adcbeb22"
        } else {
            "71d168cd43dfa68c2396da70f32c6c43adcbeb22"
        };
        let theme = json!({ "name": "leno-theme", "version": format!("={version}") });
        match (renderer, name) {
            ("gpui", "style") => json!([
                { "name": "gpui", "version": gpui, "default_features": false },
                { "name": "gpui_platform", "version": gpui, "features": ["x11"], "when": "new-app" },
                theme,
            ]),
            ("gpui", "button") => json!([{ "name": "leno-gpui", "version": version }]),
            ("rune", "style") => json!([
                { "name": "rune", "git": "https://example.com/rune.git", "rev": rune, "default_features": false },
                { "name": "rune", "git": "https://example.com/rune.git", "rev": rune, "default_features": false, "features": ["x11"], "when": "new-app" },
                theme,
            ]),
            ("rune", "button") => {
                json!([{ "name": "leno-rune", "git": "https://example.com/leno", "tag": format!("v{version}") }])
            }
            _ => json!([]),
        }
    }

    pub fn write(folder: &Path, version: &str, renderer: &str) {
        fs::create_dir_all(folder).unwrap();
        let mut index = Vec::new();
        let mut pieces = pieces(version);
        pieces.sort_by_key(|piece| piece.name);
        for piece in pieces {
            let path = format!("{}.rs", piece.name.replace('-', "_"));
            let public = piece.kind != "helper";
            let mut module = json!({ "public": public });
            if !piece.exports.is_empty() {
                module["exports"] = json!(piece.exports);
            }
            let facts = |mut item: Value| {
                if piece.kind == "component" {
                    item["title"] = json!(piece.name);
                    item["description"] = json!(format!("What {} does.", piece.name));
                    item["category"] = json!("Forms");
                    item["docs"] = json!(format!(
                        "https://leno.rs/components/{renderer}/{}",
                        piece.name
                    ));
                }
                item
            };
            let (needs, crates) = (piece.needs, crates(version, renderer, piece.name));
            let file = json!({ "path": path, "sha256": hash(&piece.code), "module": module });
            let mut full = file.clone();
            full["content"] = json!(piece.code);
            let item = facts(json!({
                "schema": 1, "cli": "0.1.0", "version": version, "renderer": renderer, "name": piece.name,
                "kind": piece.kind, "edition": "2024", "rust": "1.89", "license": "MIT-0",
                "needs": needs, "crates": crates, "files": [full],
            }));
            valid("item", &item);
            let text = item.to_string();
            fs::write(folder.join(format!("{}.json", piece.name)), &text).unwrap();
            index.push(facts(json!({ "name": piece.name, "kind": piece.kind, "needs": needs, "crates": crates, "sha256": hash(&text), "files": [file] })));
        }
        let notes = if version == "0.1.0" {
            json!([])
        } else {
            json!([{ "after": "0.1.0", "item": "button", "text": "`button` is taller." }])
        };
        let index = json!({ "schema": 1, "cli": "0.1.0", "version": version, "renderer": renderer, "items": index, "notes": notes });
        valid("index", &index);
        fs::write(folder.join("index.json"), index.to_string()).unwrap();
    }
}
