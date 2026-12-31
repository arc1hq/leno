//! `leno diff`: your own edits, against the originals of the app's Leno version.

use serde_json::json;
use similar::TextDiff;

use super::files::untouched;
use super::{Env, add};
use crate::failure::{Failure, Result, plain};
use crate::output::{Report, Status};
use crate::project::{self, text};

struct Edit {
    item: String,
    path: String,
    /// `None`: the file is gone.
    diff: Option<String>,
}

pub fn run(env: &Env, named: &[String]) -> Result<Report> {
    let project = env.find()?.ok_or_else(project::none)?;
    let (settings, lock) = project.installed()?.ok_or_else(|| {
        Failure::new(
            "not_set_up",
            format!("{} does not use Leno yet", project.name),
        )
        .hint("Set it up:  leno init")
    })?;
    let named: Vec<String> = named.iter().map(|name| add::slug(name)).collect();
    for name in &named {
        if lock.item(name).is_none() {
            return Err(
                Failure::new("not_installed", format!("{} is not installed", plain(name)))
                    .hint("See what is:  leno list"),
            );
        }
    }
    let mut edits = Vec::new();
    for item in lock
        .items
        .iter()
        .filter(|item| named.is_empty() || named.contains(&item.name))
    {
        for file in &item.files {
            let path = format!("{}/{}", settings.path, file.path);
            let shown = project.shown(&path);
            let diff = match project.read(&path)? {
                None => None,
                Some(bytes) if untouched(&bytes, &file.sha256) => continue,
                Some(bytes) => {
                    let index = env.registry.index(&lock.version, &lock.renderer)?;
                    let original =
                        add::content(&env.registry.item(&index, &item.name)?, &file.path)?;
                    let mine = text(bytes, &shown)?.replace("\r\n", "\n");
                    let diff = TextDiff::from_lines(original.as_str(), mine.as_str());
                    let mut unified = diff.unified_diff();
                    unified.header(&format!("{} {}", item.name, lock.version), &shown);
                    Some(unified.to_string())
                }
            };
            edits.push(Edit {
                item: item.name.clone(),
                path: shown,
                diff,
            });
        }
    }
    let mut report = Report::new("diff");
    report.package = Some(project.name.clone());
    report.renderer = Some(settings.renderer.clone());
    report.to = Some(lock.version.clone());
    report.messages.clone_from(&project.warnings);
    report.items = edits
        .iter()
        .map(|edit| json!({ "name": edit.item, "path": edit.path, "missing": edit.diff.is_none(), "diff": edit.diff }))
        .collect();
    if edits.is_empty() {
        report.done = if named.is_empty() {
            format!("You changed none of the files of Leno {}.", lock.version)
        } else {
            format!(
                "No edits in {}.",
                crate::output::list(&named.iter().map(String::as_str).collect::<Vec<_>>())
            )
        };
        return Ok(report);
    }
    report.status = Status::Done;
    report.done = if named.is_empty() {
        summary(&edits)
    } else {
        full(&edits)
    };
    Ok(report)
}

fn summary(edits: &[Edit]) -> String {
    let width = edits.iter().map(|edit| edit.path.len()).max().unwrap_or(0);
    let mut lines: Vec<String> = edits
        .iter()
        .map(|edit| {
            let what = match &edit.diff {
                None => "missing".to_owned(),
                Some(diff) => {
                    let count = |mark: char| {
                        diff.lines()
                            .skip(2)
                            .filter(|line| line.starts_with(mark))
                            .count()
                    };
                    format!("+{} -{}", count('+'), count('-'))
                }
            };
            format!("  {:width$}   {what}", edit.path)
        })
        .collect();
    let first = edits.iter().find(|edit| edit.diff.is_some());
    if let Some(edit) = first {
        lines.push(format!("\nSee one:  leno diff {}", edit.item));
    }
    lines.join("\n")
}

fn full(edits: &[Edit]) -> String {
    let part = |edit: &Edit| {
        edit.diff.clone().unwrap_or_else(|| {
            format!(
                "{} is missing. Get it back: leno add {}\n",
                edit.path, edit.item
            )
        })
    };
    // Escape codes in a file must not reach the terminal.
    plain(&edits.iter().map(part).collect::<Vec<_>>().join("\n"))
}
