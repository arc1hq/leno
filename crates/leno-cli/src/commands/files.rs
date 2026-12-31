//! The files that several items share: `mod.rs`, the crate root and `Cargo.toml`.

use semver::Version;

use super::setup::{Setup, split};
use crate::failure::{Failure, Result};
use crate::manifest::{Need, package};
use crate::modrs::{self, Found};
use crate::plan::{Action, Plan, Verb};
use crate::project::{Project, text};
use crate::registry::MOD_HEADER;
use crate::registry::item::{Crate, IndexItem, Module, When};
use crate::registry::kit::sha256;

/// Is this the original, apart from the line endings Git may have changed?
pub fn untouched(bytes: &[u8], hash: &str) -> bool {
    std::str::from_utf8(bytes)
        .is_ok_and(|text| sha256(text) == hash || sha256(&text.replace("\r\n", "\n")) == hash)
}

/// `button` of `button.rs`.
pub fn stem(path: &str) -> &str {
    path.split_once('.').map_or(path, |(stem, _)| stem)
}

fn module_taken(why: &str, name: &str) -> Failure {
    Failure::new(
        "module_taken",
        format!("{why}, and Leno needs that name for {name}"),
    )
    .hint("Rename yours, then run the command again")
}

/// `select/mod.rs` and `select.rs` are the same module, and Rust refuses both.
pub fn no_folder(project: &Project, folder: &str, file: &str) -> Result<()> {
    let name = stem(file);
    let path = format!("{folder}/{name}/mod.rs");
    if project.dir.join(&path).exists() {
        return Err(module_taken(
            &format!("{} exists", project.shown(&path)),
            name,
        ));
    }
    Ok(())
}

/// The component folder's `mod.rs`.
pub struct Modules<'a> {
    project: &'a Project,
    path: String,
    before: Option<Vec<u8>>,
    pub text: String,
    count: usize,
}

impl<'a> Modules<'a> {
    /// Without a `mod.rs`, it starts with what `leno.lock` knows and the folder still has.
    pub fn open(project: &'a Project, folder: &str, plan: &mut Plan) -> Result<Self> {
        let path = format!("{folder}/mod.rs");
        let before = project.read(&path)?;
        let text = before.clone().map(|bytes| text(bytes, &path)).transpose()?;
        let text = text.filter(|text| !text.trim().is_empty());
        let lost = text.is_none();
        let mut modules = Self {
            project,
            path,
            before,
            text: text.unwrap_or_else(|| MOD_HEADER.to_owned()),
            count: 0,
        };
        let known = project.lock.iter().flat_map(|lock| &lock.items);
        for file in known.flat_map(|item| &item.files).filter(|_| lost) {
            if let Some(module) = &file.module
                && project.read(&format!("{folder}/{}", file.path))?.is_some()
            {
                modules.add(stem(&file.path), module, true, plan)?;
            }
        }
        Ok(modules)
    }

    /// A `mod.rs` that cannot be read as Rust stops the command and says what to write.
    pub fn unreadable(&self, name: &str, module: &Module, why: &str) -> Failure {
        let mut failure = Failure::new(
            "cannot_edit",
            format!(
                "cannot add `{name}` to {}: {why}",
                self.project.shown(&self.path)
            ),
        )
        .hint("Fix the file, or add these lines and run the command again:");
        for line in modrs::lines(name, module) {
            failure = failure.hint(format!("  {line}"));
        }
        failure
    }

    /// `known`: Leno wrote this module before, so what the user did to its line stays.
    pub fn add(&mut self, name: &str, module: &Module, known: bool, plan: &mut Plan) -> Result<()> {
        let edited = modrs::module(&self.text, name).and_then(|found| {
            if found == Found::Taken || (found == Found::Special && !known) {
                return Ok(None);
            }
            let text = modrs::add_module(&self.text, name, module.public)?;
            modrs::add_exports(&text, name, &module.exports).map(Some)
        });
        let edited = edited.map_err(|why| self.unreadable(name, module, &why))?;
        let Some((text, clash)) = edited else {
            let shown = self.project.shown(&self.path);
            return Err(module_taken(
                &format!("{shown} has a `{name}` of its own"),
                name,
            ));
        };
        if text != self.text {
            self.count += 1;
        }
        self.text = text;
        for export in clash {
            plan.say(format!(
                "`{export}` already means something else in {}. Leno's is {name}::{export}.",
                self.project.shown(&self.path)
            ));
        }
        Ok(())
    }

    pub fn save(self, plan: &mut Plan) {
        let verb = if self.before.is_some() {
            Verb::Edit
        } else {
            Verb::Create
        };
        let action = Action::new(verb, self.project.shown(&self.path));
        let detail = match self.count {
            0 => String::new(),
            1 => "1 module".to_owned(),
            count => format!("{count} modules"),
        };
        let action = if verb == Verb::Edit {
            action.detail(detail)
        } else {
            action
        };
        plan.write(
            self.project.write(&self.path, self.before, self.text),
            action,
        );
    }
}

/// `mod ui;` in `lib.rs` or `main.rs`, or a message with the line.
pub fn root(project: &Project, setup: &Setup, plan: &mut Plan) -> Result<()> {
    let (parent, name) = split(&setup.path);
    let Some(root) = &project.root else {
        plan.say(format!(
            "Leno found no main.rs or lib.rs. Add `mod {name};` where you want {}.",
            setup.path
        ));
        return Ok(());
    };
    let shown = project.shown(&root.path);
    let public = if root.library.is_some() { "pub " } else { "" };
    let line = format!("{public}mod {name};");
    let (folder, _) = split(&root.path);
    if parent != folder || !modrs::is_name(name) {
        let up = if folder.is_empty() {
            String::new()
        } else {
            "../".repeat(folder.split('/').count())
        };
        let path = setup
            .path
            .strip_prefix(&format!("{folder}/"))
            .map_or_else(|| format!("{up}{}", setup.path), str::to_owned);
        let name = if modrs::is_name(name) { name } else { "ui" };
        if setup.fresh {
            plan.say(format!(
                "Add this to {shown}:\n  #[path = \"{path}/mod.rs\"]\n  {public}mod {name};"
            ));
        }
        return Ok(());
    }
    let before = project.read(&root.path)?;
    let source = before
        .clone()
        .map(|bytes| text(bytes, &shown))
        .transpose()?
        .unwrap_or_default();
    match modrs::add_module(&source, name, root.library.is_some()) {
        Ok(after) => plan.write(
            project.write(&root.path, before, after),
            Action::new(Verb::Edit, shown).detail(&line),
        ),
        Err(why) => plan.say(format!(
            "Leno left {shown} alone: {why}.\nAdd this line to it:\n  {line}"
        )),
    }
    if let Some(library) = root
        .library
        .as_ref()
        .filter(|_| setup.fresh && project.binary)
    {
        plan.say(format!(
            "The components are in the library. main.rs reaches them as {library}::{name}."
        ));
    }
    Ok(())
}

/// Each crate once, with the features of all.
pub fn crates<'a>(
    items: impl IntoIterator<Item = &'a IndexItem>,
    wanted: impl Fn(&Crate) -> bool,
) -> Vec<Crate> {
    merge(
        items
            .into_iter()
            .flat_map(|item| &item.crates)
            .filter(|krate| wanted(krate)),
    )
}

pub fn merge<'a>(crates: impl IntoIterator<Item = &'a Crate>) -> Vec<Crate> {
    let mut all: Vec<Crate> = Vec::new();
    for krate in crates {
        let Some(have) = all.iter_mut().find(|have| have.name == krate.name) else {
            all.push(Crate {
                when: When::Always,
                ..krate.clone()
            });
            continue;
        };
        have.default_features |= krate.default_features;
        let missing: Vec<_> = krate
            .features
            .iter()
            .filter(|feature| !have.features.contains(feature))
            .cloned()
            .collect();
        have.features.extend(missing);
    }
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all
}

/// The crates as `Cargo.toml` should have them, and those of the last version if it is an update.
pub struct Crates<'a> {
    pub wanted: &'a [Crate],
    pub base: Option<&'a [Crate]>,
    pub leno: &'a str,
}

/// `shared` are versions that the workspace sets and this command would change. The files of
/// another package may need the old ones.
fn alone(project: &Project, shared: &[&str], leno: &str) -> Result<()> {
    let wanted = Version::parse(leno).ok();
    let others: Vec<_> = project
        .others
        .iter()
        .filter(|other| other.version.is_none() || other.version != wanted)
        .map(|other| other.name.as_str())
        .collect();
    if others.is_empty() {
        return Ok(());
    }
    let (names, others) = (shared.join(", "), others.join(", "));
    Err(Failure::new(
        "crate_shared",
        format!(
            "the workspace sets the version of {names} for all its packages, and {others} has files of another Leno than {leno}"
        ),
    )
    .hint(format!(
        "List them in the Cargo.toml of {} with versions of its own instead of `workspace = true`, then run leno again",
        project.name
    )))
}

pub fn manifest(
    project: &Project,
    crates: &Crates,
    setup: Option<&Setup>,
    plan: &mut Plan,
) -> Result<()> {
    let mut manifests = project.manifests()?;
    let locked = project.locked();
    let (mut added, mut changed, mut shared) = (Vec::new(), Vec::new(), Vec::new());
    for krate in crates.wanted {
        let versions = locked.versions(package(krate));
        let none = [];
        let base = crates
            .base
            .unwrap_or(&none)
            .iter()
            .find(|base| base.name == krate.name);
        let inherits = manifests.edit.shares(&krate.name);
        let change = manifests.edit.require(Need {
            krate,
            base: if crates.base.is_some() {
                base.or(Some(krate))
            } else {
                None
            },
            locked: &versions,
            leno: crates.leno,
        });
        let change = change.or_else(|failure| {
            // Its hint would raise the version for the others.
            if inherits && failure.code == "crate_conflict" {
                alone(project, &[&krate.name], crates.leno)?;
            }
            Err(failure)
        })?;
        if let Some(note) = change.note {
            plan.say(note);
        }
        if change.shared {
            shared.push(krate.name.as_str());
        }
        if let Some(text) = change.text {
            match text.strip_prefix("+ ") {
                Some(text) => added.push(text.to_owned()),
                None => changed.push(text),
            }
        }
    }
    if !shared.is_empty() {
        alone(project, &shared, crates.leno)?;
    }
    if let Some(setup) = setup.filter(|setup| setup.fresh)
        && project
            .settings
            .as_ref()
            .is_none_or(|have| (&have.renderer, &have.path) != (&setup.renderer, &setup.path))
    {
        manifests.edit.settings(&setup.renderer, &setup.path)?;
    }
    if !added.is_empty() {
        changed.insert(0, format!("+ {}", added.join(", ")));
    }
    let detail = changed.join(", ");
    let (member, root) = project.save(manifests);
    let mut detail = Some(detail);
    if let Some(root) = root
        && root.before != root.after
    {
        let action =
            Action::new(Verb::Edit, root.shown.clone()).detail(detail.take().unwrap_or_default());
        plan.write(root, action);
    }
    let action = Action::new(Verb::Edit, member.shown.clone()).detail(detail.unwrap_or_default());
    plan.write(member, action);
    Ok(())
}
