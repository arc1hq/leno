//! Reads the repo, now or as it was at a tag.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const KITS: &str = "crates/leno-cli/kits";
/// The releases before this one, each in `<version>.json`.
pub const OLD: &str = "crates/leno-cli/kits/old";

pub trait Files {
    fn read(&self, path: &str) -> Result<String, String>;
    /// File names, sorted. A folder ends with `/`.
    fn list(&self, folder: &str) -> Result<Vec<String>, String>;
}

pub struct Disk(pub PathBuf);

impl Disk {
    /// The repo around the current folder.
    pub fn find() -> Result<Self, String> {
        let here = std::env::current_dir().map_err(|error| error.to_string())?;
        here.ancestors()
            .find(|folder| folder.join(KITS).join("catalog.toml").is_file())
            .map(|root| Self(root.to_owned()))
            .ok_or_else(|| format!("no {KITS}/catalog.toml here or above"))
    }
}

impl Files for Disk {
    fn read(&self, path: &str) -> Result<String, String> {
        let text = fs::read_to_string(self.0.join(path)).map_err(|e| format!("{path}: {e}"))?;
        if text.contains('\r') {
            return Err(format!("{path}: has Windows line endings"));
        }
        Ok(text)
    }

    fn list(&self, folder: &str) -> Result<Vec<String>, String> {
        let fail = |error: std::io::Error| format!("{folder}: {error}");
        let mut names = Vec::new();
        for entry in fs::read_dir(self.0.join(folder)).map_err(fail)? {
            let entry = entry.map_err(fail)?;
            let mut name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            if entry.file_type().map_err(fail)?.is_dir() {
                name.push('/');
            }
            names.push(name);
        }
        names.sort();
        Ok(names)
    }
}

pub struct Tag<'a> {
    pub root: &'a Path,
    pub name: &'a str,
}

impl Tag<'_> {
    fn git(&self, args: &[&str]) -> Result<String, String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(self.root)
            .args(args)
            .output()
            .map_err(|error| format!("git: {error}"))?;
        if output.status.success() {
            String::from_utf8(output.stdout).map_err(|error| error.to_string())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
        }
    }

    pub fn exists(&self) -> bool {
        let name = format!("refs/tags/{}^{{commit}}", self.name);
        self.git(&["rev-parse", "--verify", "--quiet", &name])
            .is_ok()
    }
}

/// The tags of this repo. None in a download without Git.
pub fn tags(root: &Path) -> Vec<String> {
    let list = Tag { root, name: "" }.git(&["tag", "--list"]);
    let list = list.unwrap_or_default();
    list.lines().map(ToOwned::to_owned).collect()
}

impl Files for Tag<'_> {
    fn read(&self, path: &str) -> Result<String, String> {
        self.git(&["show", &format!("refs/tags/{}:{path}", self.name)])
    }

    fn list(&self, folder: &str) -> Result<Vec<String>, String> {
        let tag = format!("refs/tags/{}", self.name);
        let folder = format!("{folder}/");
        let list = self.git(&["ls-tree", "--name-only", &tag, &folder])?;
        Ok(list
            .lines()
            .filter_map(|line| line.strip_prefix(&folder))
            .map(ToOwned::to_owned)
            .collect())
    }
}
