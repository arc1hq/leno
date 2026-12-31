//! `leno update`: three-way merge of every installed item. Hidden until the second release,
//! because the first one has nothing to update to.

use std::path::Path;
use std::process::Command;

use semver::Version;

use super::files::{self, Crates, Modules, stem, untouched};
use super::{Env, add, closure, finish};
use crate::failure::{Failure, Result};
use crate::lock::{self, Lock, LockedFile, LockedItem};
use crate::merge::{self, Labels, Merged};
use crate::modrs::{self, Exports};
use crate::output::{Report, title};
use crate::plan::{Action, Plan, Verb};
use crate::project::{Project, Settings, text};
use crate::registry::item::{Index, IndexFile, IndexItem};

struct Work<'a> {
    env: &'a Env,
    project: &'a Project,
    settings: &'a Settings,
    lock: &'a Lock,
    index: &'a Index,
    allow_dirty: bool,
}

pub fn run(env: &Env, allow_dirty: bool, dry_run: bool) -> Result<Report> {
    let project = env.project()?;
    let (settings, lock) = project.installed()?.ok_or_else(|| {
        Failure::new(
            "not_set_up",
            format!("{} does not use Leno yet", project.name),
        )
        .hint("Set it up:  leno init")
    })?;
    let latest = env.registry.latest();
    let mut report = Report::new("update");
    report.renderer = Some(settings.renderer.clone());
    report.from = Some(lock.version.clone());
    report.to = Some(latest.to_owned());
    match (Version::parse(&lock.version), Version::parse(latest)) {
        (Ok(from), Ok(to)) if from > to => {
            return Err(Failure::new(
                "cli_too_old",
                format!("{} uses Leno {from}, and this leno has {to}", project.name),
            )
            .hint("Install a newer leno-cli"));
        }
        (Ok(from), Ok(to)) if from == to => {
            report.done = format!(
                "{} uses Leno {from}, the newest this leno has. Nothing to update.",
                project.name
            );
            return finish(&project, Plan::default(), dry_run, report);
        }
        _ => {}
    }
    let index = env.registry.index(latest, &settings.renderer)?;
    let work = Work {
        env,
        project: &project,
        settings,
        lock,
        index: &index,
        allow_dirty,
    };
    let mut plan = Plan::default();
    let conflicts = work.plan(&mut plan)?;
    report.head = format!(
        "Leno {} -> {latest}, {}",
        lock.version,
        title(&settings.renderer)
    );
    if conflicts == 0 {
        report.done.push_str("Updated. Next: cargo check");
        report.next = vec!["cargo check".to_owned()];
    } else {
        let places = if conflicts == 1 {
            "1 conflict".to_owned()
        } else {
            format!("{conflicts} conflicts")
        };
        report.done = format!(
            "Updated, with {places} to resolve.\n1. Open each file above and choose at its <<<<<<< marks.\n2. cargo check"
        );
        let marked = plan
            .actions
            .iter()
            .filter(|action| action.verb == Verb::Conflict);
        report.next = marked
            .map(|action| format!("Resolve the conflicts in {}", action.path))
            .collect();
        report.next.push("cargo check".to_owned());
    }
    finish(&project, plan, dry_run, report)
}

/// A file before and after the update. Either side may be absent.
struct Pair<'a> {
    item: &'a IndexItem,
    new: &'a IndexFile,
    old: Option<&'a LockedFile>,
    path: String,
    mine: Option<Vec<u8>>,
}

impl Work<'_> {
    fn plan(&self, plan: &mut Plan) -> Result<usize> {
        let (stay, gone): (Vec<_>, Vec<_>) = self
            .lock
            .items
            .iter()
            .partition(|item| self.index.item(&item.name).is_some());
        for item in gone {
            plan.say(format!(
                "{} is no longer part of Leno. Its file stays, and is yours now.",
                item.name
            ));
        }
        let mut names = Vec::new();
        for item in stay {
            if self.deleted(item)? {
                plan.say(format!(
                    "You deleted {}. Leno no longer follows it.",
                    item.name
                ));
            } else {
                names.push(item.name.clone());
            }
        }
        let mut items = closure(self.index, &names)?;
        items.sort_by(|(a, _), (b, _)| a.name.cmp(&b.name));
        let pairs = self.pairs(&items)?;
        self.ready(&pairs)?;

        let mut conflicts = 0;
        let mut modules = Modules::open(self.project, &self.settings.path, plan)?;
        modules.text = modrs::header(&modules.text);
        for pair in &pairs {
            conflicts += self.file(pair, plan)?;
            Self::module(pair, &mut modules, plan)?;
        }
        modules.save(plan);
        self.crates(&items, plan)?;
        self.save(&items, plan)?;
        self.notes(&items, plan);
        Ok(conflicts)
    }

    /// The user deleted all its files, and nothing else needs it.
    fn deleted(&self, item: &LockedItem) -> Result<bool> {
        for file in &item.files {
            if self.project.read(&self.path(&file.path))?.is_some() {
                return Ok(false);
            }
        }
        let needs =
            |other: &LockedItem| other.name != item.name && other.needs.contains(&item.name);
        Ok(!item.files.is_empty() && !self.lock.items.iter().any(needs))
    }

    fn path(&self, file: &str) -> String {
        format!("{}/{file}", self.settings.path)
    }

    fn pairs<'b>(&'b self, items: &[(&'b IndexItem, Option<String>)]) -> Result<Vec<Pair<'b>>> {
        let mut pairs = Vec::new();
        for (item, _) in items {
            for new in &item.files {
                let path = self.path(&new.path);
                pairs.push(Pair {
                    item,
                    new,
                    old: self.lock.file(&new.path),
                    mine: self.project.read(&path)?,
                    path,
                });
            }
        }
        Ok(pairs)
    }

    /// Everything that must stop the update before anything is planned.
    fn ready(&self, pairs: &[Pair]) -> Result<()> {
        for pair in pairs {
            if pair.old.is_none() {
                files::no_folder(self.project, &self.settings.path, &pair.new.path)?;
            }
            let Some(mine) = &pair.mine else {
                continue;
            };
            let shown = self.project.shown(&pair.path);
            if std::str::from_utf8(mine).is_ok_and(merge::has_marks) {
                return Err(Failure::new(
                    "conflict_marks",
                    format!("{shown} still has conflict marks from the last update"),
                )
                .hint("Choose at each <<<<<<< mark first"));
            }
            let Some(old) = pair.old else {
                if !untouched(mine, &pair.new.sha256) {
                    return Err(Failure::new(
                        "file_not_from_leno",
                        format!("{shown} did not come from Leno, and the new version brings a file of that name"),
                    )
                    .hint("Rename yours, then run leno update again"));
                }
                continue;
            };
            let merges = !untouched(mine, &old.sha256)
                && !untouched(mine, &pair.new.sha256)
                && old.sha256 != pair.new.sha256;
            if merges && !self.allow_dirty && !committed(&self.project.dir, &pair.path) {
                return Err(Failure::new("uncommitted", format!("{shown} has changes that Git has no copy of, and update would merge into it"))
                    .hint(format!("Commit it first, or run: leno update{} --allow-dirty", self.env.package_flag())));
            }
        }
        Ok(())
    }

    /// Returns the number of conflicts.
    fn file(&self, pair: &Pair, plan: &mut Plan) -> Result<usize> {
        let shown = self.project.shown(&pair.path);
        let action = |verb| Action::new(verb, shown.clone()).item(&pair.item.name);
        let theirs = || {
            add::content(
                &self.env.registry.item(self.index, &pair.item.name)?,
                &pair.new.path,
            )
        };
        let Some(mine) = pair.mine.clone() else {
            if pair.old.is_some() {
                plan.say(format!(
                    "{shown} is missing, and others need it. Get it back: leno add {}",
                    pair.item.name
                ));
            } else {
                plan.write(
                    self.project.write(&pair.path, None, theirs()?),
                    action(Verb::Create).detail("new"),
                );
            }
            return Ok(0);
        };
        let Some(old) = pair.old.filter(|_| !untouched(&mine, &pair.new.sha256)) else {
            return Ok(0);
        };
        let edited = !untouched(&mine, &old.sha256);
        if old.sha256 == pair.new.sha256 {
            if edited {
                plan.keep(action(Verb::Keep).detail("yours, and nothing new"));
            }
            return Ok(0);
        }
        let (mine, theirs) = (text(mine, &shown)?, theirs()?);
        // An untouched file needs no original, so it moves even when that version cannot be had.
        let base = if edited {
            self.original(pair)?
        } else {
            mine.replace("\r\n", "\n")
        };
        let (old_name, new_name) = (
            format!("{} {}", pair.item.name, self.lock.version),
            format!("{} {}", pair.item.name, self.index.version),
        );
        let labels = Labels {
            base: &old_name,
            theirs: &new_name,
        };
        let folder = self.project.dir.join(&self.settings.path);
        let (after, action, conflicts) =
            match merge::three_way(&base, &mine, &theirs, Some(&folder), labels) {
                Merged::Unchanged => {
                    plan.keep(action(Verb::Keep).detail("has the changes already"));
                    return Ok(0);
                }
                Merged::Replaced(after) => (after, action(Verb::Replace), 0),
                Merged::Clean(after) => (after, action(Verb::Merge).detail("your edits kept"), 0),
                Merged::Conflict(after, lines) => {
                    let count = lines.len();
                    let detail = if count == 1 {
                        "1 place".to_owned()
                    } else {
                        format!("{count} places")
                    };
                    (
                        after,
                        Action {
                            lines,
                            ..action(Verb::Conflict).detail(detail)
                        },
                        count,
                    )
                }
            };
        plan.write(
            self.project
                .write(&pair.path, Some(mine.into_bytes()), after),
            action,
        );
        Ok(conflicts)
    }

    fn original(&self, pair: &Pair) -> Result<String> {
        let get = || {
            let index = self
                .env
                .registry
                .index(&self.lock.version, &self.lock.renderer)?;
            let content = add::content(
                &self.env.registry.item(&index, &pair.item.name)?,
                &pair.new.path,
            )?;
            let right = pair
                .old
                .is_some_and(|old| untouched(content.as_bytes(), &old.sha256));
            if right {
                Ok(content)
            } else {
                Err(Failure::new(
                    "invalid_registry",
                    format!("{} is not the file leno.lock describes", pair.new.path),
                ))
            }
        };
        get().map_err(|failure| Failure {
            message: format!(
                "merging your edits in {} needs its original: {}",
                self.project.shown(&pair.path),
                failure.message
            ),
            ..failure
        })
    }

    fn module(pair: &Pair, modules: &mut Modules, plan: &mut Plan) -> Result<()> {
        let name = stem(&pair.new.path);
        let Some(new) = &pair.new.module else {
            return Ok(());
        };
        let Some(old) = pair.old else {
            return modules.add(name, new, false, plan);
        };
        let before = old
            .module
            .as_ref()
            .map_or_else(Default::default, |module| module.exports.as_slice());
        if before == new.exports {
            return Ok(());
        }
        let moved = modrs::move_exports(&modules.text, name, before, &new.exports);
        match moved.map_err(|why| modules.unreadable(name, new, &why))? {
            Exports::Same(text) | Exports::Changed(text) => modules.text = text,
            Exports::Edited(names) if names.is_empty() => {}
            Exports::Edited(names) => {
                plan.say(format!(
                    "Your `pub use {name}::..` line stays. New there: {}.",
                    names.join(", ")
                ));
            }
        }
        Ok(())
    }

    fn crates(&self, items: &[(&IndexItem, Option<String>)], plan: &mut Plan) -> Result<()> {
        let base = files::merge(self.lock.items.iter().flat_map(|item| &item.crates));
        let manifests = self.project.manifests()?;
        let wanted = files::crates(items.iter().map(|(item, _)| *item), |krate| {
            // The crates of a new app move with the rest if they are still there.
            krate.when == crate::registry::item::When::Always || manifests.edit.has(&krate.name)
        });
        let crates = Crates {
            wanted: &wanted,
            base: Some(&base),
            leno: &self.index.version,
        };
        files::manifest(self.project, &crates, None, plan)
    }

    fn save(&self, items: &[(&IndexItem, Option<String>)], plan: &mut Plan) -> Result<()> {
        let requested = |name: &str| self.lock.item(name).is_some_and(|item| item.requested);
        let items: Vec<_> = items
            .iter()
            .map(|(item, _)| LockedItem::new(item, requested(&item.name)))
            .collect();
        let text = self.lock.with(&self.index.version, &items)?;
        let write = self
            .project
            .write(lock::FILE, self.project.read(lock::FILE)?, text);
        plan.write(
            write,
            Action::new(Verb::Edit, self.project.shown(lock::FILE)),
        );
        Ok(())
    }

    /// Breaking changes since the app's version.
    fn notes(&self, items: &[(&IndexItem, Option<String>)], plan: &mut Plan) {
        let from = Version::parse(&self.lock.version).ok();
        for note in &self.index.notes {
            let crossed = Version::parse(&note.after).ok() >= from;
            if crossed
                && note.is_for(&self.settings.renderer)
                && items.iter().any(|(item, _)| item.name == note.item)
            {
                plan.say(format!("{}: {}", note.item, note.text));
            }
        }
    }
}

/// Does Git have this exact file?
fn committed(dir: &Path, path: &str) -> bool {
    let git = |args: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .arg("--")
            .arg(path)
            .output()
            .ok()
            .filter(|output| output.status.success())
    };
    git(&["ls-files", "--error-unmatch"]).is_some()
        && git(&["status", "--porcelain"]).is_some_and(|output| output.stdout.is_empty())
}
