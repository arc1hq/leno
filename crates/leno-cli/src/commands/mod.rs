//! Each command returns a report. The ones that write also build a `Plan` first.

mod add;
mod diff;
mod files;
mod list;
mod setup;
mod update;

use std::path::PathBuf;

use crate::ask::Asker;
use crate::cli::{self, Cli, Command};
use crate::failure::{Failure, Result};
use crate::output::{Report, Status};
use crate::plan::Plan;
use crate::project::{self, Project};
use crate::registry::item::Index;
use crate::source::{self, Registry};
use crate::{apply, plan};

/// What every command starts from.
struct Env {
    registry: Box<dyn Registry>,
    cwd: PathBuf,
    asker: Asker,
    /// What was typed. An answer to a question is this with one thing more.
    cli: Cli,
}

pub fn run(cli: Cli) -> Result<Report> {
    let command = cli.command.clone();
    let env = Env {
        registry: source::open()?,
        cwd: here()?,
        asker: Asker::new(!cli.common.json && !cli.common.no_input),
        cli,
    };
    match command {
        Command::Init { setup, dry_run } => add::init(&env, &setup, dry_run),
        Command::Add {
            items,
            overwrite,
            setup,
            dry_run,
        } => add::add(
            &env,
            &add::Request {
                items,
                overwrite,
                setup,
                dry_run,
            },
        ),
        Command::List => list::run(&env),
        Command::Diff { items } => diff::run(&env, &items),
        Command::Update {
            allow_dirty,
            dry_run,
        } => update::run(&env, allow_dirty, dry_run),
    }
}

/// Without links, as Cargo prints paths. Windows would add `\\?\`.
fn here() -> Result<PathBuf> {
    let cwd = std::env::current_dir().and_then(|cwd| {
        if cfg!(windows) {
            Ok(cwd)
        } else {
            cwd.canonicalize()
        }
    });
    cwd.map_err(|error| Failure::new("cannot_read", format!("cannot read this folder: {error}")))
}

impl Env {
    fn find(&self) -> Result<Option<Project>> {
        let package = |name: &str| self.with(|cli| cli.common.package = Some(name.to_owned()));
        project::find(&self.cwd, self.cli.common.package.as_deref(), &package)
    }

    /// For commands that write.
    fn project(&self) -> Result<Project> {
        let project = self.find()?.ok_or_else(project::none)?;
        apply::unfinished(&project.dir)?;
        Ok(project)
    }

    /// The whole command after a change.
    fn with(&self, change: impl FnOnce(&mut Cli)) -> String {
        let mut cli = self.cli.clone();
        change(&mut cli);
        cli.line()
    }

    fn with_setup(&self, change: impl FnOnce(&mut cli::Setup)) -> String {
        self.with(|cli| {
            if let Some(setup) = cli.command.setup_mut() {
                change(setup);
            }
        })
    }

    /// For other commands about the same package.
    fn package_flag(&self) -> String {
        self.cli
            .common
            .package
            .as_ref()
            .map_or_else(Default::default, |name| format!(" -p {name}"))
    }
}

/// The items `names` and all they need, by name, each with the item that brought it.
fn closure<'a>(
    index: &'a Index,
    names: &[String],
) -> Result<Vec<(&'a crate::registry::item::IndexItem, Option<String>)>> {
    let mut found: Vec<(&crate::registry::item::IndexItem, Option<String>)> = Vec::new();
    let mut open: Vec<(String, Option<String>)> = names
        .iter()
        .rev()
        .map(|name| (name.clone(), None))
        .collect();
    let mut brought = Vec::new();
    while let Some((name, by)) = open.pop() {
        if found
            .iter()
            .chain(&brought)
            .any(|(item, _)| item.name == name)
        {
            continue;
        }
        let item = index.item(&name).ok_or_else(|| {
            Failure::new(
                "invalid_registry",
                format!(
                    "Leno {} lacks `{name}`, which `{}` needs",
                    index.version,
                    by.clone().unwrap_or_default()
                ),
            )
        })?;
        open.extend(
            item.needs
                .iter()
                .map(|need| (need.clone(), Some(name.clone()))),
        );
        if names.contains(&name) {
            &mut found
        } else {
            &mut brought
        }
        .push((item, by));
    }
    brought.sort_by(|(a, _), (b, _)| a.name.cmp(&b.name));
    found.extend(brought);
    Ok(found)
}

/// Writes the plan unless it is a dry run, and fills the report from it either way.
fn finish(project: &Project, plan: Plan, dry_run: bool, mut report: Report) -> Result<Report> {
    if !dry_run {
        apply::apply(&project.dir, &plan.writes)?;
    }
    report.dry_run = dry_run;
    report.package = Some(project.name.clone());
    if !plan.writes.is_empty() && report.status == Status::Nothing {
        report.status = Status::Done;
    }
    let conflict = |action: &plan::Action| action.verb == plan::Verb::Conflict;
    if plan.actions.iter().any(conflict) {
        report.status = Status::Attention;
        report.exit_code = 3;
    }
    report.actions = plan.actions;
    report.messages = project
        .warnings
        .iter()
        .cloned()
        .chain(plan.messages)
        .collect();
    Ok(report)
}
