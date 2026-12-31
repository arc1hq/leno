//! Reads one kit and finds what each file needs.

use std::collections::{BTreeMap, BTreeSet};

use super::super::item::{Kind, Module};
use super::super::kit::{Kit, KitItem};
use super::catalog;
use super::files::{Files, KITS};
use super::manifest::{Locks, Manifest, Workspace};
use super::source::{Names, Set, Source};

/// Installed by `init`.
pub const BASE: [&str; 2] = ["style", "theme"];
/// Files of the kit's crate that nobody copies.
const OWN: [&str; 3] = ["examples", "lib", "tests"];

pub struct Loaded {
    pub kit: Kit,
    pub sources: BTreeMap<String, Source>,
    /// The first documented example of each component.
    pub examples: BTreeMap<String, String>,
    /// Needs that no path shows, for people to check.
    pub hidden: Vec<String>,
    /// Cargo.lock of the kit's example app.
    pub lock: String,
}

struct Loader<'a> {
    renderer: &'a str,
    catalog: &'a catalog::Source,
    modules: BTreeMap<String, Module>,
    sources: BTreeMap<String, Source>,
    faults: Vec<String>,
}

pub fn load(
    files: &impl Files,
    workspace: &Workspace,
    catalog: &catalog::Source,
    renderer: &str,
    facts: &catalog::KitSource,
) -> Result<Loaded, String> {
    let path = format!("{}/Cargo.lock", facts.app);
    let lock = files.read(&path)?;
    let app = Locks::read(&path, &lock)?;
    let manifest = files.read(&format!("{}/Cargo.toml", facts.folder))?;
    let manifest = Manifest::read(&manifest, workspace, &catalog.crates, &facts.new_app, &app)?;
    let rust = workspace.rust(files, &facts.folder)?;
    let folder = format!("{KITS}/{renderer}");
    let root = files.read(&format!("{folder}/lib.rs"))?;
    let mut loader = Loader {
        renderer,
        catalog,
        modules: BTreeMap::new(),
        sources: BTreeMap::new(),
        faults: Vec::new(),
    };
    loader.root(&root)?;
    loader.files(files, &folder, &manifest.library())?;
    loader.names();
    if !loader.faults.is_empty() {
        return Err(loader.faults.join("\n"));
    }
    let (needs, hidden) = loader.needs();
    let examples = loader.examples(files, &facts.folder, &manifest.library())?;
    if !loader.faults.is_empty() {
        return Err(loader.faults.join("\n"));
    }
    let mut items: Vec<_> = loader
        .sources
        .iter()
        .map(|(file, source)| {
            let name = slug(file);
            let mut crates = manifest.used(&source.names.roots);
            if file == "style" {
                crates.extend(manifest.new_app().iter().cloned());
            }
            KitItem {
                kind: loader.kind(file),
                license: source.license.clone().unwrap_or_default(),
                file: format!("{file}.rs"),
                module: loader.modules.get(file).cloned().unwrap_or_default(),
                needs: needs
                    .get(file)
                    .into_iter()
                    .flatten()
                    .map(|n| slug(n))
                    .collect(),
                example: examples.get(file).map_or_else(Default::default, |code| {
                    loader.example(code, &manifest.library(), file, &needs)
                }),
                crates,
                name,
            }
        })
        .collect();
    items.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Loaded {
        kit: Kit {
            renderer: renderer.to_owned(),
            edition: workspace.edition.clone(),
            rust,
            items,
        },
        sources: loader.sources,
        examples: examples
            .into_iter()
            .map(|(file, code)| (file, code.replace(&manifest.library(), "crate::ui")))
            .collect(),
        hidden,
        lock,
    })
}

impl Loader<'_> {
    fn fault(&mut self, file: &str, text: &str) {
        self.faults
            .push(format!("{}/{file}: {text}", self.renderer));
    }

    /// The kit's `lib.rs` says which files exist, which are public and what each exports.
    fn root(&mut self, text: &str) -> Result<(), String> {
        let file =
            syn::parse_file(text).map_err(|error| format!("{}/lib.rs: {error}", self.renderer))?;
        for item in file.items {
            if let syn::Item::Mod(item) = item {
                let name = item.ident.to_string();
                if item.content.is_none() && !OWN.contains(&name.as_str()) {
                    let public = matches!(item.vis, syn::Visibility::Public(_));
                    let exports = Vec::new();
                    self.modules.insert(name, Module { public, exports });
                }
            } else if let syn::Item::Use(item) = item
                && matches!(item.vis, syn::Visibility::Public(_))
                && let syn::UseTree::Path(path) = item.tree
            {
                let name = path.ident.to_string();
                let Some(module) = self.modules.get_mut(&name) else {
                    continue;
                };
                if !exports(&path.tree, &mut module.exports) {
                    self.fault(
                        "lib.rs",
                        &format!("exports of `{name}` must be plain names"),
                    );
                }
            }
        }
        Ok(())
    }

    fn files(&mut self, files: &impl Files, folder: &str, kit: &str) -> Result<(), String> {
        let mut found = Set::new();
        for path in files.list(folder)? {
            let Some(name) = path.strip_suffix(".rs") else {
                self.fault(&path, "is not a .rs file. A kit is one flat folder");
                continue;
            };
            if OWN.contains(&name) {
                continue;
            }
            found.insert(name.to_owned());
            if !self.modules.contains_key(name) {
                self.fault(&path, "is not in lib.rs");
            }
            match Source::read(files.read(&format!("{folder}/{path}"))?, kit) {
                Ok(source) => {
                    for fault in &source.faults {
                        self.fault(&path, fault);
                    }
                    self.sources.insert(name.to_owned(), source);
                }
                Err(error) => self.fault(&path, &error),
            }
        }
        for name in self.modules.keys().cloned().collect::<Vec<_>>() {
            if !found.contains(&name) {
                self.fault("lib.rs", &format!("names `{name}`, which has no file"));
            }
        }
        Ok(())
    }

    fn kind(&self, file: &str) -> Kind {
        if BASE.contains(&file) {
            Kind::Base
        } else if self.catalog.has(&slug(file)) {
            Kind::Component
        } else {
            Kind::Helper
        }
    }

    /// Files, the catalog and `super::` paths must agree.
    fn names(&mut self) {
        for component in &self.catalog.components {
            let file = module(&component.name);
            match self.modules.get(&file) {
                None => self.fault(
                    &format!("{file}.rs"),
                    "is in catalog.toml but does not exist",
                ),
                Some(module) if !module.public => {
                    self.fault(
                        "lib.rs",
                        &format!("must make the component `{file}` public"),
                    );
                }
                Some(_) => {}
            }
        }
        for name in BASE {
            if !self.modules.contains_key(name) {
                self.fault(&format!("{name}.rs"), "is missing");
            }
        }
        for (file, module) in self.modules.clone() {
            let listed = self.catalog.public_helpers.contains(&file);
            if self.kind(&file) == Kind::Helper && module.public && !listed {
                self.fault(
                    &format!("{file}.rs"),
                    "is public but not in catalog.toml. Add a [[component]], or name it in public-helpers",
                );
            }
        }
        let mut unknown = Vec::new();
        for (file, source) in &self.sources {
            for name in &source.names.kit {
                if !self.sources.contains_key(name) {
                    unknown.push((format!("{file}.rs"), name.clone()));
                }
            }
        }
        for (file, name) in unknown {
            self.fault(
                &file,
                &format!("uses `super::{name}`. Name the file it comes from"),
            );
        }
    }

    fn needs(&self) -> (BTreeMap<String, Set>, Vec<String>) {
        let mut hidden = Vec::new();
        let needs = self.sources.iter().map(|(file, source)| {
            let mut needs = source.names.kit.clone();
            for (other, why) in self.implied(&source.names, &source.defines) {
                if other != *file && !needs.contains(&other) {
                    hidden.push(format!("{}/{file} needs {other}: {why}", self.renderer));
                    needs.insert(other);
                }
            }
            let also = self.catalog.also.get(&slug(file));
            needs.extend(also.into_iter().flatten().map(|name| module(name)));
            needs.remove(file);
            (file.clone(), needs)
        });
        (needs.collect(), hidden)
    }

    /// An impl in a third file leaves no path to it. For `impl Type`, look for a call to one of
    /// its methods next to the name of the type. A trait may be used without any name, as in
    /// `x.into()`, so there the type is enough.
    fn implied(&self, names: &Names, defines: &Set) -> Vec<(String, String)> {
        let mut found = Vec::new();
        for (other, source) in &self.sources {
            for added in &source.adds {
                let ty = &added.ty;
                let known = |name: &String| {
                    names.idents.contains(name)
                        && self.sources.values().any(|s| s.defines.contains(name))
                };
                let calls: Vec<_> = added.methods.intersection(&names.calls).cloned().collect();
                let why = if let Some(of) = &added.of {
                    let quiet = defines.contains(ty) && calls.is_empty();
                    // Users of a trait that is defined next to its impl name it or a function there.
                    if source.defines.contains(of) || !(known(ty) && !quiet || known(of)) {
                        continue;
                    }
                    format!("impl {of} for {ty}")
                } else if known(ty) && !calls.is_empty() {
                    format!("{ty}::{}", calls.join(", "))
                } else {
                    continue;
                };
                found.push((other.clone(), why));
            }
        }
        found
    }

    /// The first example of each component. No example may use what an app does not have.
    fn examples(
        &mut self,
        files: &impl Files,
        folder: &str,
        kit: &str,
    ) -> Result<BTreeMap<String, String>, String> {
        let mut examples = BTreeMap::new();
        for component in &self.catalog.components {
            let path = format!("{folder}/docs/examples/{}.md", component.name);
            let text = files.read(&path)?;
            let blocks = blocks(&text);
            if blocks.is_empty() {
                self.faults.push(format!("{path} has no Rust example"));
            }
            for code in &blocks {
                let mut names = Names::default();
                match code.parse() {
                    Ok(tokens) => names.scan(tokens, kit),
                    Err(error) => self.faults.push(format!("{path}: {error}")),
                }
                for name in &names.kit {
                    if !self.is_public(name) {
                        self.faults
                            .push(format!("{path} uses `{kit}::{name}`, which no app has"));
                    }
                }
            }
            if let Some(code) = blocks.into_iter().next() {
                examples.insert(module(&component.name), code);
            }
        }
        Ok(examples)
    }

    fn is_public(&self, name: &String) -> bool {
        self.modules.get(name).is_some_and(|module| module.public)
            || self.modules.values().any(|m| m.exports.contains(name))
    }

    /// The components an example uses besides its own.
    fn example(
        &self,
        code: &str,
        kit: &str,
        file: &str,
        needs: &BTreeMap<String, Set>,
    ) -> Vec<String> {
        let mut names = Names::default();
        if let Ok(tokens) = code.parse() {
            names.scan(tokens, kit);
        }
        let mut used: Set = self
            .modules
            .iter()
            .filter(|(name, module)| {
                names.kit.contains(*name)
                    || module.exports.iter().any(|name| names.kit.contains(name))
            })
            .map(|(name, _)| name.clone())
            .collect();
        let implied = self.implied(&names, &BTreeSet::new());
        used.extend(implied.into_iter().map(|(name, _)| name));
        let have = closure([file].into_iter().chain(BASE), needs);
        let more: Set = used.difference(&have).cloned().collect();
        // `button` brings `controls`, so naming `button` is enough.
        let brought = |name: &String| {
            let mut others = more.iter().filter(|other| *other != name);
            others.any(|other| closure([other.as_str()], needs).contains(name))
        };
        more.iter()
            .filter(|name| !brought(name))
            .map(|name| slug(name))
            .collect()
    }
}

/// Everything `start` brings, itself included.
pub fn closure<'a>(start: impl IntoIterator<Item = &'a str>, needs: &BTreeMap<String, Set>) -> Set {
    let mut seen = Set::new();
    let mut todo: Vec<String> = start.into_iter().map(ToOwned::to_owned).collect();
    while let Some(name) = todo.pop() {
        if !seen.contains(&name) {
            todo.extend(needs.get(&name).into_iter().flatten().cloned());
            seen.insert(name);
        }
    }
    seen
}

fn exports(tree: &syn::UseTree, names: &mut Vec<String>) -> bool {
    if let syn::UseTree::Name(name) = tree {
        names.push(name.ident.to_string());
        true
    } else if let syn::UseTree::Group(group) = tree {
        group.items.iter().all(|tree| exports(tree, names))
    } else {
        false
    }
}

/// The Rust code in a page, with the lines that rustdoc hides.
fn blocks(text: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut open: Option<Vec<&str>> = None;
    for line in text.lines() {
        if let Some(code) = &mut open {
            if line.starts_with("```") {
                blocks.push(code.join("\n"));
                open = None;
            } else if line == "#" {
                code.push("");
            } else {
                code.push(line.strip_prefix("# ").unwrap_or(line));
            }
        } else if line.starts_with("```rust") {
            open = Some(Vec::new());
        }
    }
    blocks
}

pub fn slug(file: &str) -> String {
    file.replace('_', "-")
}

pub fn module(name: &str) -> String {
    name.replace('-', "_")
}
