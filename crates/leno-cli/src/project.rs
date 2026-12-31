//! The user's package: where it is, what it uses and what Leno wrote there.

use std::path::{Component, Path, PathBuf};
use std::process::Command;

use semver::Version;
use serde::Deserialize;
use similar::{ChangeTag, TextDiff};

use crate::apply;
use crate::failure::{Answer, Failure, Question, Result, plain};
use crate::lock::{self, Lock};
use crate::manifest::Manifests;
use crate::plan::Write;
use crate::source;

pub const MANIFEST: &str = "Cargo.toml";

/// `[package.metadata.leno]`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub renderer: String,
    pub path: String,
}

pub struct Project {
    pub name: String,
    pub dir: PathBuf,
    /// The folder of the workspace's `Cargo.toml`. Often `dir`.
    pub workspace: PathBuf,
    /// Where the user is.
    cwd: PathBuf,
    pub edition: String,
    pub rust: Option<String>,
    /// `lib.rs`, else `main.rs`, below `dir`.
    pub root: Option<Root>,
    pub binary: bool,
    /// Renderers among the dependencies.
    pub renderers: Vec<&'static str>,
    pub settings: Option<Settings>,
    pub lock: Option<Lock>,
    /// Other packages of the workspace with a `leno.lock`.
    pub others: Vec<Other>,
    pub warnings: Vec<String>,
}

pub struct Other {
    pub name: String,
    /// `None` if its lock cannot be read.
    pub version: Option<Version>,
}

#[derive(Clone)]
pub struct Root {
    pub path: String,
    /// The name of the library as code writes it, if this is one.
    pub library: Option<String>,
}

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
    workspace_members: Vec<String>,
    workspace_root: PathBuf,
}

#[derive(Deserialize)]
struct Package {
    id: String,
    name: String,
    manifest_path: PathBuf,
    edition: String,
    rust_version: Option<String>,
    dependencies: Vec<Dependency>,
    targets: Vec<Target>,
    metadata: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct Dependency {
    name: String,
    kind: Option<String>,
    source: Option<String>,
}

#[derive(Deserialize)]
struct Target {
    name: String,
    kind: Vec<String>,
    src_path: PathBuf,
}

impl Package {
    fn dir(&self) -> &Path {
        self.manifest_path.parent().unwrap_or(Path::new("/"))
    }

    fn leno(&self) -> Option<&serde_json::Value> {
        self.metadata.as_ref()?.get("leno")
    }

    fn renderers(&self) -> Vec<&'static str> {
        let uses = |test: fn(&Dependency) -> bool| {
            self.dependencies
                .iter()
                .any(|dep| dep.kind.is_none() && test(dep))
        };
        // `rune` on crates.io is a scripting language.
        let registry = |dep: &Dependency| {
            dep.source
                .as_deref()
                .is_some_and(|source| source.starts_with("registry+"))
        };
        let mut found = Vec::new();
        if uses(|dep| dep.name == "gpui" || dep.name == "leno-gpui") {
            found.push("gpui");
        }
        if uses(|dep| dep.name == "leno-rune" || dep.name == "rune-ui")
            || self
                .dependencies
                .iter()
                .any(|dep| dep.kind.is_none() && dep.name == "rune" && !registry(dep))
        {
            found.push("rune");
        }
        found
    }

    fn root(&self) -> Option<Root> {
        let of = |kinds: &'static [&str]| {
            self.targets.iter().filter(move |target| {
                target
                    .kind
                    .iter()
                    .any(|kind| kinds.contains(&kind.as_str()))
            })
        };
        let library = of(&["lib", "rlib", "cdylib", "dylib", "staticlib", "proc-macro"]).next();
        let main = self.dir().join("src").join("main.rs");
        let mut binaries = of(&["bin"]);
        let binary = binaries
            .clone()
            .find(|target| target.src_path == main)
            .or_else(|| {
                let first = binaries.next()?;
                binaries.next().is_none().then_some(first)
            });
        let target = library.or(binary)?;
        Some(Root {
            path: below(self.dir(), &target.src_path)?,
            library: library.map(|target| target.name.replace('-', "_")),
        })
    }
}

/// `src/main.rs`, with `/` on every system.
fn below(dir: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(dir).ok()?;
    let parts: Option<Vec<_>> = relative
        .components()
        .map(|part| part.as_os_str().to_str())
        .collect();
    Some(parts?.join("/"))
}

/// Where `to` is, seen from `from`.
fn relative(from: &Path, to: &Path) -> String {
    let (from, to): (Vec<Component>, Vec<Component>) =
        (from.components().collect(), to.components().collect());
    let same = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let up = from.iter().skip(same).map(|_| "..".to_owned());
    let down = to
        .iter()
        .skip(same)
        .map(|part| part.as_os_str().to_string_lossy().into_owned());
    up.chain(down).collect::<Vec<_>>().join("/")
}

/// Below the package, with `/`, without hidden folders and never `src` itself.
pub fn folder(path: &str) -> Result<String> {
    // In these, Cargo builds each file as a program.
    const TARGETS: [&str; 4] = ["src/bin", "examples", "tests", "benches"];
    let trimmed = path.trim_end_matches('/');
    let trimmed = trimmed.strip_prefix("./").unwrap_or(trimmed);
    let part = |part: &str| {
        part.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    };
    if trimmed == "src" || TARGETS.contains(&trimmed) || !trimmed.split('/').all(part) {
        return Err(Failure::new(
            "invalid_path",
            format!("`{}` cannot hold the components", plain(path)),
        )
        .hint("Use a folder of its own inside the package, such as src/ui"));
    }
    Ok(trimmed.to_owned())
}

/// `None`: no `Cargo.toml` here or above.
/// `with` gives the command with a package.
pub fn find(
    cwd: &Path,
    name: Option<&str>,
    with: &dyn Fn(&str) -> String,
) -> Result<Option<Project>> {
    let Some(manifest) = cwd
        .ancestors()
        .map(|dir| dir.join(MANIFEST))
        .find(|path| path.is_file())
    else {
        return Ok(None);
    };
    let metadata = metadata(&manifest)?;
    let members: Vec<&Package> = metadata
        .packages
        .iter()
        .filter(|package| metadata.workspace_members.contains(&package.id))
        .collect();
    let package = choose(&members, &manifest, name, with)?;
    project(package, &members, &metadata.workspace_root, cwd).map(Some)
}

pub fn none() -> Failure {
    Failure::new("no_package", "no Cargo.toml here or above")
        .hint("Start an app first: cargo new my-app")
}

fn metadata(manifest: &Path) -> Result<Metadata> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args([
            "metadata",
            "--no-deps",
            "--offline",
            "--format-version",
            "1",
            "--manifest-path",
        ])
        .arg(manifest)
        .output()
        .map_err(|error| {
            Failure::new("no_cargo", format!("cannot run cargo: {error}"))
                .hint("Install Rust: https://rustup.rs")
        })?;
    if !output.status.success() {
        let text = plain(&String::from_utf8_lossy(&output.stderr));
        let text = text.trim().trim_start_matches("error: ").to_owned();
        return Err(Failure::new(
            "invalid_manifest",
            format!(
                "cargo cannot read this project\n  {}",
                text.replace('\n', "\n  ")
            ),
        ));
    }
    serde_json::from_slice(&output.stdout).map_err(|error| {
        Failure::new(
            "invalid_manifest",
            format!("cargo describes this project in an unknown way: {error}"),
        )
    })
}

fn choose<'a>(
    members: &[&'a Package],
    manifest: &Path,
    name: Option<&str>,
    with: &dyn Fn(&str) -> String,
) -> Result<&'a Package> {
    let names = || {
        members
            .iter()
            .map(|package| package.name.as_str())
            .collect::<Vec<_>>()
    };
    if let Some(name) = name {
        return members
            .iter()
            .find(|package| package.name == name)
            .copied()
            .ok_or_else(|| {
                Failure::new(
                    "unknown_package",
                    format!("this workspace has no package `{}`", plain(name)),
                )
                .hint(format!("It has: {}", names().join(", ")))
            });
    }
    if let Some(package) = members
        .iter()
        .find(|package| package.manifest_path == manifest)
    {
        return Ok(package);
    }
    let mut set_up = members.iter().filter(|package| package.leno().is_some());
    match (members, set_up.next(), set_up.next()) {
        ([only], ..) | (_, Some(only), None) => Ok(only),
        ([], ..) => Err(Failure::new("no_package", "this workspace has no packages")),
        _ => Err(Failure::unanswered(vec![Question {
            code: "which_package",
            text: format!("this workspace has {} packages. Choose one", members.len()),
            path: None,
            answers: names()
                .into_iter()
                .map(|name| Answer {
                    flag: format!("--package {name}"),
                    effect: format!("Use {name}"),
                    run: with(name),
                })
                .collect(),
        }])),
    }
}

fn settings(package: &Package, warnings: &mut Vec<String>) -> Result<Option<Settings>> {
    let Some(found) = package.leno() else {
        return Ok(None);
    };
    let invalid = |what: &str| {
        Failure::new(
            "invalid_settings",
            format!("[package.metadata.leno] in Cargo.toml {what}"),
        )
    };
    let table = found.as_object().ok_or_else(|| invalid("is not a table"))?;
    let get = |key: &str| match table.get(key) {
        Some(serde_json::Value::String(text)) => Ok(text.clone()),
        Some(_) => Err(invalid(&format!("has a `{key}` that is not text"))),
        None => Err(invalid(&format!("has no `{key}`"))),
    };
    for key in table.keys() {
        if key == "registries" {
            warnings.push("Other registries need a newer leno. This one ignores them.".to_owned());
        } else if !["renderer", "path"].contains(&key.as_str()) {
            warnings.push(format!(
                "Cargo.toml has the unknown setting `{}` for Leno.",
                plain(key)
            ));
        }
    }
    let renderer = get("renderer")?;
    if !source::renderers().contains(&renderer.as_str()) {
        return Err(
            invalid(&format!("asks for the renderer `{}`", plain(&renderer)))
                .hint(format!("Leno has {}", source::renderers().join(" and "))),
        );
    }
    Ok(Some(Settings {
        renderer,
        path: folder(&get("path")?)?,
    }))
}

/// Of the `leno.lock` in another package.
fn version(dir: &Path) -> Option<Version> {
    let text = apply::read(dir, lock::FILE).ok()??;
    let lock = Lock::parse(std::str::from_utf8(&text).ok()?).ok()?;
    Version::parse(&lock.version).ok()
}

fn project(
    package: &Package,
    members: &[&Package],
    workspace: &Path,
    cwd: &Path,
) -> Result<Project> {
    let dir = package.dir().to_owned();
    let mut warnings = Vec::new();
    let settings = settings(package, &mut warnings)?;
    let lock = match apply::read(&dir, lock::FILE)? {
        Some(bytes) => {
            let shown = relative(cwd, &dir.join(lock::FILE));
            let lock = Lock::parse(&text(bytes, &shown)?).map_err(|mut failure| {
                for hint in &mut failure.hints {
                    *hint = hint.replace(lock::FILE, &shown);
                }
                failure
            });
            Some(lock?)
        }
        None => None,
    };
    Ok(Project {
        name: package.name.clone(),
        workspace: workspace.to_owned(),
        cwd: cwd.to_owned(),
        edition: package.edition.clone(),
        rust: package.rust_version.clone(),
        root: package.root(),
        binary: package
            .targets
            .iter()
            .any(|target| target.kind.iter().any(|kind| kind == "bin")),
        renderers: package.renderers(),
        settings,
        lock,
        others: members
            .iter()
            .filter(|other| other.id != package.id && other.dir().join(lock::FILE).exists())
            .map(|other| Other {
                name: other.name.clone(),
                version: version(other.dir()),
            })
            .collect(),
        warnings,
        dir,
    })
}

pub fn text(bytes: Vec<u8>, name: &str) -> Result<String> {
    String::from_utf8(bytes)
        .map_err(|_| Failure::new("not_text", format!("{name} is not UTF-8 text")))
}

/// Editors of text here may write one kind of line ending and drop a byte-order mark. A line
/// that stays gets its own ending back, and a new one gets that of the line above.
fn same_endings(before: Option<&[u8]>, after: String) -> String {
    const MARK: char = '\u{feff}';
    let Some(before) = before.and_then(|bytes| std::str::from_utf8(bytes).ok()) else {
        return after;
    };
    if !before.contains("\r\n") && !before.starts_with(MARK) {
        return after;
    }
    let old: Vec<&str> = before
        .trim_start_matches(MARK)
        .split_inclusive('\n')
        .collect();
    let lf = |text: &str| text.trim_start_matches(MARK).replace("\r\n", "\n");
    let (plain, after) = (lf(before), lf(&after));
    let mut windows = old.first().is_some_and(|line| line.ends_with("\r\n"));
    let mut out = String::new();
    if before.starts_with(MARK) {
        out.push(MARK);
    }
    for change in TextDiff::from_lines(plain.as_str(), after.as_str()).iter_all_changes() {
        let kept = change.old_index().and_then(|index| old.get(index));
        if let Some(line) = kept.filter(|line| line.ends_with('\n')) {
            windows = line.ends_with("\r\n");
        }
        if change.tag() == ChangeTag::Delete {
            continue;
        }
        match change.value().strip_suffix('\n') {
            Some(line) if windows => out.extend([line, "\r\n"]),
            Some(_) | None => out.push_str(change.value()),
        }
    }
    out
}

impl Project {
    /// The file as the user would type it, seen from the current folder.
    pub fn shown(&self, path: &str) -> String {
        relative(&self.cwd, &self.dir.join(path))
    }

    pub fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
        apply::read(&self.dir, path)
    }

    pub fn write(&self, path: &str, before: Option<Vec<u8>>, after: String) -> Write {
        let after = Some(same_endings(before.as_deref(), after).into_bytes());
        Write {
            root: self.dir.clone(),
            path: path.to_owned(),
            shown: self.shown(path),
            before,
            after,
        }
    }

    fn alone(&self) -> bool {
        self.workspace == self.dir
    }

    pub fn manifests(&self) -> Result<OpenManifests> {
        let missing = || Failure::new("cannot_read", "Cargo.toml is gone");
        let member = self.read(MANIFEST)?.ok_or_else(missing)?;
        let root = if self.alone() {
            None
        } else {
            apply::read(&self.workspace, MANIFEST)?
        };
        let (member_text, root_text) = (
            text(member.clone(), MANIFEST)?,
            root.clone().map(|root| text(root, MANIFEST)).transpose()?,
        );
        Ok(OpenManifests {
            edit: Manifests::new(&member_text, root_text.as_deref())?,
            member,
            root,
        })
    }

    /// The writes for both files, the package's first.
    pub fn save(&self, manifests: OpenManifests) -> (Write, Option<Write>) {
        let root = manifests.edit.root().map(|after| Write {
            root: self.workspace.clone(),
            path: MANIFEST.to_owned(),
            shown: relative(&self.cwd, &self.workspace.join(MANIFEST)),
            after: Some(same_endings(manifests.root.as_deref(), after).into_bytes()),
            before: manifests.root,
        });
        (
            self.write(MANIFEST, Some(manifests.member), manifests.edit.member()),
            root,
        )
    }

    /// Every version of `package` in `Cargo.lock`.
    pub fn locked(&self) -> Locked {
        #[derive(Deserialize)]
        struct Package {
            name: String,
            version: Version,
        }
        #[derive(Default, Deserialize)]
        struct File {
            #[serde(default)]
            package: Vec<Package>,
        }
        let text = std::fs::read_to_string(self.workspace.join("Cargo.lock")).unwrap_or_default();
        let file: File = toml_edit::de::from_str(&text).unwrap_or_default();
        Locked(
            file.package
                .into_iter()
                .map(|package| (package.name, package.version))
                .collect(),
        )
    }

    /// Leno's marks: settings, a lock or both. An error if one is missing or they disagree.
    pub fn installed(&self) -> Result<Option<(&Settings, &Lock)>> {
        match (&self.settings, &self.lock) {
            (None, None) => Ok(None),
            (Some(settings), Some(lock)) if settings.renderer != lock.renderer => Err(Failure::new(
                "renderer_changed",
                format!("Cargo.toml says {}, and leno.lock says {}", settings.renderer, plain(&lock.renderer)),
            )
            .hint("The copied files belong to one renderer. Set it back in [package.metadata.leno]")),
            (Some(settings), Some(lock)) => Ok(Some((settings, lock))),
            (Some(settings), None) if !self.dir.join(&settings.path).exists() => Ok(None),
            (Some(settings), None) => {
                let (file, folder) = (self.shown(lock::FILE), self.shown(&settings.path));
                Err(Failure::new("lock_missing", format!("{file} is missing, and {folder} exists"))
                    .hint(format!("Restore it:  git checkout -- {file}"))
                    .hint(format!("If it was never committed, move {folder} away and run leno init")))
            }
            (None, Some(lock)) => Err(Failure::new("settings_missing", "leno.lock is here, but Cargo.toml has no settings for Leno")
                .hint("Add them, with the folder of the components:")
                .hint("  [package.metadata.leno]")
                .hint(format!("  renderer = \"{}\"", plain(&lock.renderer)))
                .hint("  path = \"src/ui\"")),
        }
    }
}

pub struct OpenManifests {
    pub edit: Manifests,
    member: Vec<u8>,
    root: Option<Vec<u8>>,
}

pub struct Locked(Vec<(String, Version)>);

impl Locked {
    pub fn versions(&self, package: &str) -> Vec<Version> {
        self.0
            .iter()
            .filter(|(name, _)| name == package)
            .map(|(_, version)| version.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders() {
        for (path, clean) in [
            ("src/ui", "src/ui"),
            ("./src/my-ui/", "src/my-ui"),
            ("ui", "ui"),
        ] {
            assert_eq!(folder(path).unwrap(), clean);
        }
        for bad in [
            "",
            ".",
            "..",
            "src",
            "src/",
            "../ui",
            "src/../..",
            "/ui",
            "src//ui",
            ".cargo",
            "src/.ui",
            "a\\b",
            "C:/x",
            "src/ü",
        ] {
            assert!(folder(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn paths_between_folders() {
        let from = |a: &str, b: &str| relative(Path::new(a), Path::new(b));
        assert_eq!(from("/w", "/w"), "");
        assert_eq!(from("/w", "/w/apps/a"), "apps/a");
        assert_eq!(from("/w/apps/a", "/w"), "../..");
        assert_eq!(from("/w/apps/a/src", "/w/apps/b/x.rs"), "../../b/x.rs");
    }

    #[test]
    fn line_endings_stay() {
        let same =
            |before: &str, after: &str| same_endings(Some(before.as_bytes()), after.to_owned());
        assert_eq!(same("a\r\nb\nc\r\n", "a\nb\nc\n"), "a\r\nb\nc\r\n");
        assert_eq!(same("a\r\nb\nc", "a\nx\nb\ny\nc"), "a\r\nx\r\nb\ny\nc");
        assert_eq!(same("a\r\nb\r\n", "x\ny\n"), "x\r\ny\r\n");
        assert_eq!(same("\u{feff}a\n", "a\nb\n"), "\u{feff}a\nb\n");
        assert_eq!(same("\u{feff}a\n", "\u{feff}a\n"), "\u{feff}a\n");
        assert_eq!(same("a\n", "a\nb\n"), "a\nb\n");
    }
}
