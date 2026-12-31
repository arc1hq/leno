//! `leno list`: what is here, and what there is.

use std::fmt::Write as _;

use serde_json::json;

use super::Env;
use super::files::untouched;
use crate::failure::Result;
use crate::lock::LockedItem;
use crate::output::{Report, Status, list, title};
use crate::project::Project;
use crate::registry::item::{Index, IndexItem, Kind};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum State {
    Same,
    Edited,
    Missing,
}

impl State {
    fn note(self) -> &'static str {
        match self {
            Self::Same => "",
            Self::Edited => "edited",
            Self::Missing => "file missing",
        }
    }
}

pub fn state(project: &Project, folder: &str, item: &LockedItem) -> Result<State> {
    let mut state = State::Same;
    for file in &item.files {
        match project.read(&format!("{folder}/{}", file.path))? {
            None => return Ok(State::Missing),
            Some(bytes) if !untouched(&bytes, &file.sha256) => state = State::Edited,
            Some(_) => {}
        }
    }
    Ok(state)
}

pub fn run(env: &Env) -> Result<Report> {
    let project = env.find()?;
    let mut report = Report::new("list");
    report.status = Status::Done;
    let set_up = match &project {
        Some(project) => {
            report.package = Some(project.name.clone());
            report.messages.clone_from(&project.warnings);
            project
                .installed()?
                .map(|(settings, lock)| (project, settings, lock))
        }
        None => None,
    };
    let Some((project, settings, lock)) = set_up else {
        let found = project
            .as_ref()
            .and_then(|project| project.renderers.first())
            .copied();
        let index = env
            .registry
            .index(env.registry.latest(), found.unwrap_or("gpui"))?;
        report.renderer = found.map(str::to_owned);
        report.to = Some(index.version.clone());
        report.head = format!(
            "Leno {}, not set up here. Start with: leno init",
            index.version
        );
        report.done = available(&index, &[], &mut report.items);
        return Ok(report);
    };
    report.renderer = Some(settings.renderer.clone());
    report.to = Some(lock.version.clone());
    report.head = format!(
        "Leno {}, {}, {}",
        lock.version,
        title(&settings.renderer),
        project.shown(&settings.path)
    );
    let mut text = String::new();
    let mut others = Vec::new();
    for item in &lock.items {
        let state = state(project, &settings.path, item)?;
        report.items.push(json!({
            "name": item.name,
            "installed": true,
            "requested": item.requested,
            "edited": state == State::Edited,
            "missing": state == State::Missing,
        }));
        if item.requested {
            let _ = writeln!(
                text,
                "{}",
                format!("  {:19}{}", item.name, state.note()).trim_end()
            );
        } else if state == State::Same {
            others.push(item.name.clone());
        } else {
            others.push(format!("{} ({})", item.name, state.note()));
        }
    }
    let others: Vec<_> = others.iter().map(String::as_str).collect();
    let _ = writeln!(text, "  with them: {}", others.join(", "));
    report.done = format!("Installed\n{text}");
    // An older app can still list what it has.
    match env.registry.index(&lock.version, &settings.renderer) {
        Ok(index) => {
            let installed: Vec<_> = lock
                .items
                .iter()
                .filter(|item| item.requested)
                .map(|item| item.name.as_str())
                .collect();
            let more = available(&index, &installed, &mut report.items);
            report.done = format!("{}\n{more}", report.done);
        }
        Err(failure) => report.messages.push(format!(
            "The other components are unknown: {}.",
            failure.message
        )),
    }
    Ok(report)
}

/// The components by category, in the order the categories first appear.
fn available(index: &Index, installed: &[&str], json: &mut Vec<serde_json::Value>) -> String {
    let left: Vec<&IndexItem> = index
        .items
        .iter()
        .filter(|item| item.kind == Kind::Component && !installed.contains(&item.name.as_str()))
        .collect();
    let mut categories: Vec<&str> = left
        .iter()
        .filter_map(|item| item.category.as_deref())
        .collect();
    categories.sort_unstable();
    categories.dedup();
    let mut text = String::new();
    for category in categories {
        let _ = writeln!(text, "{category}");
        for item in left
            .iter()
            .filter(|item| item.category.as_deref() == Some(category))
        {
            let _ = writeln!(
                text,
                "  {:19}{}",
                item.name,
                item.description.as_deref().unwrap_or_default()
            );
        }
        text.push('\n');
    }
    for item in &left {
        let known = |have: &&mut serde_json::Value| {
            have.get("name").and_then(|name| name.as_str()) == Some(&item.name)
        };
        let facts = json!({ "title": item.title, "category": item.category, "description": item.description, "docs": item.docs });
        if let Some(serde_json::Value::Object(have)) = json.iter_mut().find(known) {
            if let serde_json::Value::Object(facts) = facts {
                have.extend(facts);
            }
            continue;
        }
        let mut entry = json!({ "name": item.name, "installed": false });
        if let (Some(entry), serde_json::Value::Object(facts)) = (entry.as_object_mut(), facts) {
            entry.extend(facts);
        }
        json.push(entry);
    }
    if text.is_empty() {
        format!("You have all {}.", list(&["components"]))
    } else {
        text
    }
}
