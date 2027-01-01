//! `init` and `add`. `add` in a new package does the steps of `init` first, in the same plan.

use serde_json::json;

use super::files::{self, Crates, Modules, stem, untouched};
use super::setup::{self, Setup};
use super::{Env, closure, finish};
use crate::cli::{self, Command};
use crate::failure::{Answer, Failure, Question, Result, plain};
use crate::lock::{self, Lock, LockedItem};
use crate::output::{Report, list, title};
use crate::plan::{Action, Plan, Verb};
use crate::project::Project;
use crate::registry::item::{Index, IndexFile, IndexItem, Item, Kind, When};

pub struct Request {
    pub items: Vec<String>,
    pub overwrite: bool,
    pub setup: cli::Setup,
    pub dry_run: bool,
}

pub fn init(env: &Env, options: &cli::Setup, dry_run: bool) -> Result<Report> {
    let project = env.project()?;
    let setup = setup::find(env, &project, options)?;
    let index = env.registry.index(&setup.version, &setup.renderer)?;
    let base = index
        .items
        .iter()
        .filter(|item| item.kind == Kind::Base)
        .map(|item| item.name.clone())
        .collect::<Vec<_>>();
    let work = Work {
        env,
        project: &project,
        setup: &setup,
        index: &index,
        named: &[],
        overwrite: false,
    };
    let mut plan = Plan::default();
    work.plan(&base, true, &mut plan)?;
    let (name, leno) = (title(&setup.renderer), &setup.version);
    let mut report = Report::new("init");
    report.renderer = Some(setup.renderer.clone());
    report.to = Some(setup.version.clone());
    if setup.fresh {
        if options.renderer.is_none() && !setup.new_app {
            report.head = format!("Found {name} in {}.", project.name);
        }
        let next = format!("leno add button{}", env.package_flag());
        report.done = format!("Leno {leno} is set up for {name}.\n\nNext: {next}");
        report.next = vec![next];
    } else if plan.writes.is_empty() {
        report.done = format!(
            "{} already uses Leno {leno} ({name}, {}). Nothing to do.",
            project.name, setup.path
        );
    } else {
        report.done = format!("Leno {leno} is complete again.");
    }
    finish(&project, plan, dry_run, report)
}

pub fn add(env: &Env, request: &Request) -> Result<Report> {
    let project = env.project()?;
    let setup = setup::find(env, &project, &request.setup)?;
    let index = env.registry.index(&setup.version, &setup.renderer)?;
    let named = names(env, &index, &request.items)?;
    let mut wanted = named.clone();
    if setup.fresh {
        let base = index
            .items
            .iter()
            .filter(|item| item.kind == Kind::Base && !named.contains(&item.name));
        wanted.extend(base.map(|item| item.name.clone()));
    }
    let work = Work {
        env,
        project: &project,
        setup: &setup,
        index: &index,
        named: &named,
        overwrite: request.overwrite,
    };
    let mut plan = Plan::default();
    work.plan(&wanted, setup.fresh, &mut plan)?;
    let report = work.report(&plan)?;
    finish(&project, plan, request.dry_run, report)
}

/// Item names as the registry has them, or an error with near ones.
fn names(env: &Env, index: &Index, typed: &[String]) -> Result<Vec<String>> {
    let mut names = Vec::new();
    let mut unknown = Vec::new();
    for typed in typed {
        if typed.starts_with('@') || typed.contains("://") {
            return Err(Failure::new(
                "other_registry",
                "components from other registries need a newer leno",
            ));
        }
        if let Some((name, _)) = typed.split_once('@') {
            return Err(Failure::new(
                "one_version",
                "an app has one Leno version, for all its components",
            )
            .hint(format!("leno add {}", plain(name))));
        }
        let name = slug(typed);
        if index.item(&name).is_none() {
            unknown.push(typed);
        } else if !names.contains(&name) {
            names.push(name);
        }
    }
    let Some(first) = unknown.first() else {
        return Ok(names);
    };
    let quoted: Vec<_> = unknown
        .iter()
        .map(|name| format!("\"{}\"", plain(name)))
        .collect();
    let quoted: Vec<_> = quoted.iter().map(String::as_str).collect();
    let mut failure = Failure::new(
        "unknown_item",
        format!(
            "no item called {} in Leno {} for {}",
            list(&quoted).replace(" and ", " or "),
            index.version,
            title(&index.renderer)
        ),
    );
    let latest = env.registry.latest();
    if index.version != latest {
        let newer = env.registry.index(latest, &index.renderer)?;
        if unknown.iter().all(|name| newer.item(&slug(name)).is_some()) {
            return Err(failure.hint(format!(
                "Leno {latest} has it. Move the app there:  leno update{}",
                env.package_flag()
            )));
        }
    }
    let components: Vec<_> = index
        .items
        .iter()
        .filter(|item| item.kind == Kind::Component)
        .map(|item| item.name.as_str())
        .collect();
    for name in &unknown {
        let near = near::names(name, &components);
        if !near.is_empty() {
            let of = if unknown.len() > 1 {
                format!(" for \"{}\"", plain(name))
            } else {
                String::new()
            };
            failure = failure.hint(format!(
                "Did you mean {}{of}?",
                list(&near).replace(" and ", " or ")
            ));
        }
    }
    if failure.hints.is_empty() || first.len() < 2 {
        failure = failure.hint("See them all:  leno list");
    }
    Err(failure)
}

struct Work<'a> {
    env: &'a Env,
    project: &'a Project,
    setup: &'a Setup,
    index: &'a Index,
    /// What the user typed. Empty for `init`.
    named: &'a [String],
    overwrite: bool,
}

/// What is at the place of a file.
#[derive(Clone, Copy, PartialEq, Eq)]
enum There {
    Nothing,
    Original,
    /// From Leno, then changed.
    Edited,
    /// Not from Leno.
    Foreign,
}

struct Place<'a> {
    item: &'a IndexItem,
    file: &'a IndexFile,
    path: String,
    before: Option<Vec<u8>>,
    there: There,
    needed_by: Option<String>,
}

impl Work<'_> {
    fn plan(&self, wanted: &[String], root: bool, plan: &mut Plan) -> Result<()> {
        let items = closure(self.index, wanted)?;
        let places = self.places(&items)?;
        let foreign: Vec<_> = places
            .iter()
            .filter(|place| place.there == There::Foreign && !self.replaces(place.item))
            .collect();
        self.env.asker.ask(self.questions(&places, &foreign))?;

        if let Some(name) = &self.setup.like {
            plan.say(format!(
                "{name} uses Leno {}, so {} does too.",
                self.setup.version, self.project.name
            ));
        }
        let mut modules = Modules::open(self.project, &self.setup.path, plan)?;
        for place in &places {
            let written = self.file(place, plan)?;
            let known = self
                .project
                .lock
                .as_ref()
                .is_some_and(|lock| lock.item(&place.item.name).is_some());
            if let Some(module) = place.file.module.as_ref().filter(|_| written || !known) {
                modules.add(stem(&place.file.path), module, known, plan)?;
            }
        }
        modules.save(plan);
        if root {
            files::root(self.project, self.setup, plan)?;
        }
        let first = self.setup.new_app;
        let wanted = files::crates(items.iter().map(|(item, _)| *item), |krate| {
            first || krate.when == When::Always
        });
        let crates = Crates {
            wanted: &wanted,
            base: None,
            leno: &self.setup.version,
        };
        files::manifest(self.project, &crates, Some(self.setup), plan)?;
        self.lock(&items, plan)?;
        self.warn(items.first().map(|(item, _)| *item), plan)
    }

    fn warn(&self, item: Option<&IndexItem>, plan: &mut Plan) -> Result<()> {
        if plan.writes.is_empty() {
            return Ok(());
        }
        let Some(item) = item else {
            return Ok(());
        };
        let item = self.env.registry.item(self.index, &item.name)?;
        for text in item
            .rust
            .iter()
            .flat_map(|rust| setup::rust(self.project, rust))
        {
            plan.say(text);
        }
        Ok(())
    }

    fn places<'b>(&self, items: &[(&'b IndexItem, Option<String>)]) -> Result<Vec<Place<'b>>> {
        let mut places = Vec::new();
        for (item, needed_by) in items {
            for file in &item.files {
                let path = format!("{}/{}", self.setup.path, file.path);
                files::no_folder(self.project, &self.setup.path, &file.path)?;
                let before = self.project.read(&path)?;
                let known = self
                    .project
                    .lock
                    .as_ref()
                    .is_some_and(|lock| lock.file(&file.path).is_some());
                let there = match &before {
                    None => There::Nothing,
                    Some(bytes) if untouched(bytes, &file.sha256) => There::Original,
                    Some(_) if known => There::Edited,
                    Some(_) => There::Foreign,
                };
                places.push(Place {
                    item,
                    file,
                    path,
                    before,
                    there,
                    needed_by: needed_by.clone(),
                });
            }
        }
        Ok(places)
    }

    fn replaces(&self, item: &IndexItem) -> bool {
        self.overwrite && self.named.contains(&item.name)
    }

    /// One command answers them all. It names every foreign item, and leaves out those the
    /// user edited: they are here already, and `--overwrite` would replace them too.
    fn questions(&self, places: &[Place], foreign: &[&Place]) -> Vec<Question> {
        let is_foreign = |name: &String| foreign.iter().any(|place| place.item.name == *name);
        let edited = |name: &String| {
            places
                .iter()
                .any(|place| place.item.name == *name && place.there == There::Edited)
        };
        let mut names: Vec<String> = self
            .named
            .iter()
            .filter(|name| self.overwrite || is_foreign(name) || !edited(name))
            .cloned()
            .collect();
        for place in foreign {
            if !names.contains(&place.item.name) {
                names.push(place.item.name.clone());
            }
        }
        let run = self.env.with(|cli| {
            // Also after `init`, which has no `--overwrite`.
            if let Command::Init { setup, dry_run } | Command::Add { setup, dry_run, .. } =
                cli.command.clone()
            {
                cli.command = Command::Add {
                    items: names,
                    overwrite: true,
                    setup,
                    dry_run,
                };
            }
        });
        foreign
            .iter()
            .map(|place| {
                let shown = self.project.shown(&place.path);
                let name = &place.item.name;
                Question {
                    code: "file_not_from_leno",
                    text: format!("{shown} exists and did not come from Leno"),
                    path: Some(shown),
                    answers: vec![Answer {
                        flag: if self.named.contains(name) {
                            "--overwrite".to_owned()
                        } else {
                            format!("{name} --overwrite")
                        },
                        effect: "Replace it".to_owned(),
                        run: run.clone(),
                    }],
                }
            })
            .collect()
    }

    /// Returns whether the file is written.
    fn file(&self, place: &Place, plan: &mut Plan) -> Result<bool> {
        let write = match place.there {
            There::Nothing | There::Foreign => true,
            There::Edited => self.replaces(place.item),
            There::Original => false,
        };
        if !write {
            return Ok(false);
        }
        let item = self.env.registry.item(self.index, &place.item.name)?;
        let content = content(&item, &place.file.path)?;
        let detail = match (&place.there, &place.needed_by) {
            (There::Edited, _) => "your edits are gone".to_owned(),
            (There::Foreign, _) => "was not from Leno".to_owned(),
            (There::Nothing | There::Original, _) if place.item.name == "theme" => {
                "your colors and sizes".to_owned()
            }
            (There::Nothing | There::Original, Some(by)) if place.item.kind != Kind::Base => {
                format!("needed by {by}")
            }
            (There::Nothing | There::Original, _) => String::new(),
        };
        let verb = if place.before.is_some() {
            Verb::Replace
        } else {
            Verb::Create
        };
        let action = Action::new(verb, self.project.shown(&place.path))
            .item(&place.item.name)
            .detail(detail);
        plan.write(
            self.project
                .write(&place.path, place.before.clone(), content),
            action,
        );
        Ok(true)
    }

    fn lock(&self, items: &[(&IndexItem, Option<String>)], plan: &mut Plan) -> Result<()> {
        let before = self.project.read(lock::FILE)?;
        let new = Lock::new(&self.setup.renderer, &self.setup.version);
        let lock = self.project.lock.as_ref().unwrap_or(&new);
        let mut all = lock.items.clone();
        for (item, _) in items {
            let named = self.named.contains(&item.name);
            match all.iter_mut().find(|have| have.name == item.name) {
                Some(have) => have.requested |= named,
                None => all.push(LockedItem::new(item, named)),
            }
        }
        let verb = if before.is_some() {
            Verb::Edit
        } else {
            Verb::Create
        };
        let text = lock.with(&self.setup.version, &all)?;
        plan.write(
            self.project.write(lock::FILE, before, text),
            Action::new(verb, self.project.shown(lock::FILE)),
        );
        Ok(())
    }

    fn report(&self, plan: &Plan) -> Result<Report> {
        let leno = &self.setup.version;
        let mut report = Report::new("add");
        report.renderer = Some(self.setup.renderer.clone());
        report.to = Some(leno.clone());
        if leno != self.env.registry.latest() && !self.setup.fresh {
            report.head = format!("Using Leno {leno}, the version of this app.");
        }
        let written = |name: &String| {
            plan.actions
                .iter()
                .any(|action| action.item.as_ref() == Some(name))
        };
        let (mut added, mut here) = (Vec::new(), Vec::new());
        for name in self.named {
            let known = self
                .project
                .lock
                .as_ref()
                .is_some_and(|lock| lock.item(name).is_some());
            let new = written(name) || !known;
            report.items.push(json!({
                "name": name,
                "added": new,
                "docs": self.index.item(name).and_then(|item| item.docs.as_deref()),
            }));
            if new {
                added.push(name.as_str());
            } else {
                here.push(name);
            }
        }
        let mut done = Vec::new();
        for name in here {
            done.push(self.already(name)?);
        }
        let docs = |name: &str| self.index.item(name).and_then(|item| item.docs.clone());
        match added.as_slice() {
            [] => {}
            [only] => {
                let docs =
                    docs(only).map_or_else(Default::default, |docs| format!(" Docs: {docs}"));
                done.push(format!("Added {only} {leno}.{docs}"));
            }
            many => {
                done.push(format!("Added {} {leno}. Docs:", list(many)));
                done.extend(
                    many.iter()
                        .filter_map(|name| docs(name))
                        .map(|docs| format!("  {docs}")),
                );
            }
        }
        report.done = done.join("\n");
        Ok(report)
    }

    fn already(&self, name: &String) -> Result<String> {
        let mut text = format!("{name} {} is already here.", self.setup.version);
        for file in self
            .index
            .item(name)
            .into_iter()
            .flat_map(|item| &item.files)
        {
            let path = format!("{}/{}", self.setup.path, file.path);
            if self
                .project
                .read(&path)?
                .is_some_and(|bytes| !untouched(&bytes, &file.sha256))
            {
                let shown = self.project.shown(&path);
                let package = self.env.package_flag();
                text = format!(
                    "{text} You edited {shown}.\nSee your edits:  leno diff {name}{package}\nStart over:      leno add {name}{package} --overwrite"
                );
            }
        }
        Ok(text)
    }
}

pub fn content(item: &Item, path: &str) -> Result<String> {
    item.files
        .iter()
        .find(|file| file.path == path)
        .map(|file| file.content.clone())
        .ok_or_else(|| {
            Failure::new(
                "invalid_registry",
                format!("{} has no file {path}", item.name),
            )
        })
}

pub use near::slug;

mod near {
    /// `ButtonGroup` and `button_group` are `button-group`.
    pub fn slug(typed: &str) -> String {
        let mut slug = String::new();
        let mut lower = false;
        for c in typed.chars() {
            if c.is_ascii_uppercase() && lower {
                slug.push('-');
            }
            lower = c.is_ascii_lowercase() || c.is_ascii_digit();
            slug.push(if c == '_' || c == ' ' {
                '-'
            } else {
                c.to_ascii_lowercase()
            });
        }
        slug.trim_end_matches(".rs").to_owned()
    }

    /// At most three names, the nearest first.
    pub fn names<'a>(typed: &str, all: &[&'a str]) -> Vec<&'a str> {
        let typed = slug(typed);
        let mut near: Vec<(usize, &str)> = all
            .iter()
            .filter_map(|name| {
                let distance = distance(&typed, name);
                let part =
                    typed.len() > 2 && (name.contains(typed.as_str()) || typed.contains(name));
                (part || distance <= typed.len().div_ceil(4).min(3)).then_some((distance, *name))
            })
            .collect();
        near.sort_unstable();
        near.into_iter().take(3).map(|(_, name)| name).collect()
    }

    /// How many letters to add, remove, change or swap with the next.
    fn distance(a: &str, b: &str) -> usize {
        let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
        let mut rows = vec![(0..=b.len()).collect::<Vec<_>>()];
        for i in 1..=a.len() {
            let mut row = vec![i];
            for j in 1..=b.len() {
                let same = usize::from(a[i - 1] != b[j - 1]);
                let mut best = (rows[i - 1][j] + 1)
                    .min(row[j - 1] + 1)
                    .min(rows[i - 1][j - 1] + same);
                if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                    best = best.min(rows[i - 2][j - 2] + 1);
                }
                row.push(best);
            }
            rows.push(row);
        }
        rows[a.len()][b.len()]
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn typos_find_their_name() {
            let all = [
                "button",
                "button-group",
                "select",
                "separator",
                "dropdown",
                "dialog",
                "alert-dialog",
                "tabs",
            ];
            for (typed, name) in [
                ("buton", "button"),
                ("slect", "select"),
                ("dropdown-menu", "dropdown"),
                ("tab", "tabs"),
                ("sepaartor", "separator"),
            ] {
                assert_eq!(names(typed, &all).first(), Some(&name), "{typed}");
            }
            assert_eq!(names("chart", &all), [""; 0]);
            assert_eq!(slug("ButtonGroup"), "button-group");
            assert_eq!(slug("button_group.rs"), "button-group");
        }
    }
}
