//! The crates a kit uses, as an app has to write them.

use std::collections::BTreeMap;

use semver::{BuildMetadata, Version, VersionReq};
use serde::Deserialize;

use super::super::item::{Crate, Source, When};
use super::super::kit::VERSION;
use super::files::Files;
use super::source::Set;

#[derive(Clone, Deserialize)]
#[serde(from = "Written")]
pub struct Dependency(Table);

#[derive(Deserialize)]
#[serde(untagged)]
enum Written {
    Version(String),
    Table(Table),
}

impl From<Written> for Dependency {
    fn from(written: Written) -> Self {
        Self(match written {
            Written::Version(version) => Table {
                version: Some(version),
                ..Table::default()
            },
            Written::Table(table) => table,
        })
    }
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Table {
    #[serde(default)]
    workspace: bool,
    version: Option<String>,
    path: Option<String>,
    git: Option<String>,
    tag: Option<String>,
    rev: Option<String>,
    package: Option<String>,
    #[serde(default)]
    features: Vec<String>,
    default_features: Option<bool>,
}

pub type Dependencies = BTreeMap<String, Dependency>;

/// A kit's `[dependencies]`, resolved.
pub struct Manifest {
    pub package: String,
    crates: Vec<Crate>,
    new_app: Vec<Crate>,
}

/// The root Cargo.toml and Cargo.lock.
pub struct Workspace {
    pub version: String,
    pub edition: String,
    rust: Option<String>,
    dependencies: Dependencies,
    locks: Locks,
}

/// A Cargo.lock: what was compiled and tested.
pub struct Locks {
    path: String,
    packages: Vec<Locked>,
}

#[derive(Deserialize)]
struct Locked {
    name: String,
    version: String,
    source: Option<String>,
    /// `name`, or `name version` when there are several.
    #[serde(default)]
    dependencies: Vec<String>,
}

impl Locks {
    pub fn read(path: &str, text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Lock {
            package: Vec<Locked>,
        }
        let Lock { package } = parse(path, text)?;
        Ok(Self {
            path: path.to_owned(),
            packages: package,
        })
    }

    fn named<'a>(&'a self, name: &str) -> impl Iterator<Item = &'a Locked> {
        self.packages
            .iter()
            .filter(move |locked| locked.name == name)
    }

    /// The version that was tested for a requirement. A pin stays a pin.
    fn tested(&self, name: &str, wanted: &str) -> Result<String, String> {
        let requirement =
            VersionReq::parse(wanted).map_err(|error| format!("`{name}` {wanted}: {error}"))?;
        let mut matching = self.named(name).filter_map(|locked| {
            let version = Version::parse(&locked.version).ok()?;
            requirement.matches(&version).then_some(version)
        });
        match (matching.next(), matching.next()) {
            (Some(mut version), None) => {
                version.build = BuildMetadata::EMPTY;
                let pin = if wanted.starts_with('=') { "=" } else { "" };
                Ok(format!("{pin}{version}"))
            }
            (Some(_), Some(_)) => Err(format!(
                "{} has several `{name}` {wanted}. Write a narrower version",
                self.path
            )),
            (None, _) => Err(format!("`{name}` {wanted} is not in {}", self.path)),
        }
    }

    /// Says how this app differs from what the registry would give a new one.
    fn differs(&self, krate: &Crate) -> Option<String> {
        let name = krate.package.as_ref().unwrap_or(&krate.name);
        let found: Vec<_> = self.named(name).map(Locked::version).collect();
        let shipped = shipped(krate);
        (!found.contains(&shipped)).then(|| {
            let found = if found.is_empty() {
                "nothing".to_owned()
            } else {
                found.join(" and ")
            };
            format!(
                "`{name}` is {shipped} in the kit, but {} has {found}",
                self.path
            )
        })
    }

    /// A window crate that brings its own version of a kit's crate does not fit it.
    fn clashes(&self, window: &Crate, kit: &[Crate]) -> Vec<String> {
        let name = window.package.as_ref().unwrap_or(&window.name);
        let shipped = shipped(window);
        let mut own = self.named(name).filter(|l| l.version() == shipped);
        let dependencies = own.next().map_or(&[][..], |locked| &locked.dependencies);
        let pairs = dependencies.iter().filter_map(|dependency| {
            let (other, version) = dependency.split_once(' ')?;
            let version = version.split(' ').next()?;
            let is_other = |k: &&Crate| k.package.as_ref().unwrap_or(&k.name) == other;
            let Source::Version(mine) = &kit.iter().find(is_other)?.source else {
                return None;
            };
            let mine = mine.trim_start_matches('=');
            (mine != version).then(|| {
                format!("`{name}` {shipped} uses `{other}` {version}, but the kit uses {mine}")
            })
        });
        pairs.collect()
    }
}

impl Locked {
    /// The commit of a crate from Git, else the version.
    fn version(&self) -> &str {
        let commit = self.source.as_ref().and_then(|s| s.split_once('#'));
        commit.map_or(&self.version, |(_, commit)| commit)
    }
}

fn shipped(krate: &Crate) -> &str {
    match &krate.source {
        Source::Version(version) => version.trim_start_matches('='),
        Source::Tag { tag, .. } => tag,
        Source::Rev { rev, .. } => rev,
    }
}

impl Workspace {
    pub fn read(manifest: &str, lock: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Root {
            workspace: Inner,
        }
        #[derive(Deserialize)]
        struct Inner {
            package: Package,
            dependencies: Dependencies,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "kebab-case")]
        struct Package {
            version: String,
            edition: String,
            rust_version: Option<String>,
        }
        let root: Root = parse("Cargo.toml", manifest)?;
        Ok(Self {
            version: root.workspace.package.version,
            edition: root.workspace.package.edition,
            rust: root.workspace.package.rust_version,
            dependencies: root.workspace.dependencies,
            locks: Locks::read("Cargo.lock", lock)?,
        })
    }

    /// The crates of this repo and their folders.
    pub fn paths(&self) -> impl Iterator<Item = (&str, &str)> {
        self.dependencies
            .iter()
            .filter_map(|(name, dependency)| Some((name.as_str(), dependency.0.path.as_deref()?)))
    }

    /// The newest `rust-version` of the crate in `folder` and of this repo's crates below it.
    pub fn rust(&self, files: &impl Files, folder: &str) -> Result<String, String> {
        let mut seen = Set::new();
        let mut todo = vec![folder.to_owned()];
        let mut newest = (Vec::new(), String::new());
        while let Some(folder) = todo.pop() {
            if !seen.insert(folder.clone()) {
                continue;
            }
            let path = format!("{folder}/Cargo.toml");
            let manifest: Below = parse(&path, &files.read(&path)?)?;
            let rust = match manifest.package.rust_version {
                Some(Inherited::Own(rust)) => Some(rust),
                Some(Inherited::Workspace {}) => self.rust.clone(),
                None => None,
            };
            let rust = rust.ok_or_else(|| format!("{path} has no rust-version"))?;
            let parts: Result<Vec<u32>, _> = rust.split('.').map(str::parse).collect();
            let parts = parts.map_err(|_| format!("{path}: `{rust}` is not a version of Rust"))?;
            newest = newest.max((parts, rust));
            for (name, dependency) in &manifest.dependencies {
                if let Some(path) = &dependency.0.path {
                    todo.push(join(&folder, path));
                } else if dependency.0.workspace
                    && let Some((_, path)) = self.paths().find(|(own, _)| own == name)
                {
                    todo.push(path.to_owned());
                }
            }
        }
        Ok(newest.1)
    }

    fn resolve(
        &self,
        name: &str,
        table: &Table,
        own: &Dependencies,
        locks: &Locks,
    ) -> Result<Crate, String> {
        let mut full = table.clone();
        let sourceless = table.version.is_none() && table.git.is_none() && table.path.is_none();
        if table.workspace || sourceless {
            let shared = self
                .dependencies
                .get(name)
                .ok_or_else(|| format!("crate `{name}` is not in [workspace.dependencies]"))?;
            full = shared.0.clone();
            full.features.extend(table.features.iter().cloned());
            full.default_features = table.default_features.or(full.default_features);
        }
        if full.path.is_some() {
            let public = own.get(name).ok_or_else(|| {
                format!("crate `{name}` is a folder of this repo. Say in [crates] of catalog.toml where apps get it")
            })?;
            let features = std::mem::take(&mut full.features);
            let default_features = full.default_features;
            full = public.0.clone();
            full.features.extend(features);
            full.default_features = full.default_features.or(default_features);
        }
        full.features.sort();
        full.features.dedup();
        Ok(Crate {
            name: name.to_owned(),
            source: source(name, &full, locks)?,
            package: full.package,
            features: full.features,
            default_features: full.default_features.unwrap_or(true),
            when: When::Always,
        })
    }
}

fn source(name: &str, table: &Table, locks: &Locks) -> Result<Source, String> {
    match (&table.version, &table.git, &table.tag, &table.rev) {
        // A crate of this repo.
        (Some(version), None, None, None) if version.contains(VERSION) => {
            Ok(Source::Version(version.clone()))
        }
        (Some(version), None, None, None) => {
            let package = table.package.as_deref().unwrap_or(name);
            Ok(Source::Version(locks.tested(package, version)?))
        }
        (None, Some(git), Some(tag), None) => Ok(Source::Tag {
            git: git.clone(),
            tag: tag.clone(),
        }),
        (None, Some(git), None, Some(rev)) => Ok(Source::Rev {
            git: git.clone(),
            rev: rev.clone(),
        }),
        _ => Err(format!(
            "crate `{name}` needs a version, or git with a tag or rev"
        )),
    }
}

/// `a/b` and `../c` make `a/c`.
fn join(folder: &str, path: &str) -> String {
    let mut parts: Vec<_> = folder.split('/').collect();
    for part in path.split('/') {
        match part {
            "." | "" => {}
            ".." => drop(parts.pop()),
            part => parts.push(part),
        }
    }
    parts.join("/")
}

#[derive(Deserialize)]
struct Below {
    package: BelowPackage,
    #[serde(default)]
    dependencies: Dependencies,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct BelowPackage {
    rust_version: Option<Inherited>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Inherited {
    Own(String),
    /// `rust-version.workspace = true`
    Workspace {},
}

impl Manifest {
    pub fn read(
        text: &str,
        workspace: &Workspace,
        own: &Dependencies,
        new_app: &Dependencies,
        app: &Locks,
    ) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Root {
            package: Package,
            dependencies: Dependencies,
        }
        #[derive(Deserialize)]
        struct Package {
            name: String,
        }
        let root: Root = parse("Cargo.toml", text)?;
        let resolve = |table: &Dependencies, locks: &Locks| {
            table
                .iter()
                .map(|(name, dependency)| workspace.resolve(name, &dependency.0, own, locks))
                .collect::<Result<Vec<_>, _>>()
        };
        let crates = resolve(&root.dependencies, &workspace.locks)?;
        // The root Cargo.lock has no window crates.
        let mut new_app = resolve(new_app, app)?;
        for krate in &mut new_app {
            krate.when = When::NewApp;
        }
        let public = crates.iter().chain(&new_app);
        let public = public.filter(|krate| !own.contains_key(&krate.name));
        let mut faults: Vec<_> = public.filter_map(|krate| app.differs(krate)).collect();
        faults.extend(
            new_app
                .iter()
                .flat_map(|window| app.clashes(window, &crates)),
        );
        if !faults.is_empty() {
            return Err(faults.join("\n"));
        }
        Ok(Self {
            package: root.package.name,
            crates,
            new_app,
        })
    }

    /// The kit crate's name in Rust.
    pub fn library(&self) -> String {
        self.package.replace('-', "_")
    }

    /// Those named by the first segments of paths.
    pub fn used(&self, roots: &Set) -> Vec<Crate> {
        self.crates
            .iter()
            .filter(|krate| roots.contains(&krate.name.replace('-', "_")))
            .cloned()
            .collect()
    }

    pub fn new_app(&self) -> &[Crate] {
        &self.new_app
    }
}

fn parse<T: serde::de::DeserializeOwned>(file: &str, text: &str) -> Result<T, String> {
    toml::from_str(text).map_err(|error| format!("{file}: {error}"))
}
