//! Which renderer, which folder and which version. Asks at most once per package.

use std::process::Command;

use semver::Version;

use super::Env;
use crate::apply::LETTER_CASE;
use crate::cli;
use crate::failure::{Answer, Failure, Question, Result};
use crate::modrs::{self, Found};
use crate::output::title;
use crate::project::{self, Project, text};
use crate::source;

pub struct Setup {
    pub renderer: String,
    pub path: String,
    pub version: String,
    /// The package whose version this one takes, if it is not the latest.
    pub like: Option<String>,
    /// Leno was not here before.
    pub fresh: bool,
    /// The package did not use the renderer either.
    pub new_app: bool,
}

pub fn find(env: &Env, project: &Project, wanted: &cli::Setup) -> Result<Setup> {
    let path = wanted.path.as_deref().map(project::folder).transpose()?;
    if let Some((settings, lock)) = project.installed()? {
        let differs = |what: &str, have: &str, flag: &str| {
            Failure::new(
                "already_set_up",
                format!("{} already uses {what} {have}", project.name),
            )
            .hint(format!("Run it again without {flag}"))
        };
        if wanted
            .renderer
            .as_ref()
            .is_some_and(|renderer| *renderer != settings.renderer)
        {
            return Err(differs("the renderer", &settings.renderer, "--renderer"));
        }
        if path.is_some_and(|path| path != settings.path) {
            return Err(differs("the folder", &settings.path, "--path"));
        }
        return Ok(Setup {
            renderer: settings.renderer.clone(),
            path: settings.path.clone(),
            version: lock.version.clone(),
            like: None,
            fresh: false,
            new_app: false,
        });
    }
    let settings = project.settings.as_ref();
    let renderer = wanted
        .renderer
        .clone()
        .or_else(|| settings.map(|settings| settings.renderer.clone()));
    let renderer = match (renderer, project.renderers.as_slice()) {
        (Some(renderer), _) => renderer,
        (None, [only]) => (*only).to_owned(),
        (None, found) => ask_renderer(env, project, found)?,
    };
    edition(project)?;
    let path = path
        .or_else(|| settings.map(|settings| settings.path.clone()))
        .unwrap_or_else(|| "src/ui".to_owned());
    let path = match taken(project, &path)? {
        Some(why) => ask_folder(env, project, &path, &why)?,
        None => path,
    };
    let (version, like) = version(env, project, &renderer);
    Ok(Setup {
        new_app: project.binary && !project.renderers.contains(&renderer.as_str()),
        renderer,
        path,
        version,
        like,
        fresh: true,
    })
}

/// Packages of a workspace often share the versions of Leno's crates, so a new one starts where
/// the others are, if this leno has those files.
fn version(env: &Env, project: &Project, renderer: &str) -> (String, Option<String>) {
    let latest = env.registry.latest();
    let used = project
        .others
        .iter()
        .filter_map(|other| Some((other.version.as_ref()?, &other.name)))
        .max();
    if let Some((version, name)) = used
        && let version = version.to_string()
        && version != latest
        && env.registry.index(&version, renderer).is_ok()
    {
        return (version, Some(name.clone()));
    }
    (latest.to_owned(), None)
}

/// The copied files use `let` chains and other parts of edition 2024.
fn edition(project: &Project) -> Result<()> {
    if project
        .edition
        .parse::<u32>()
        .is_ok_and(|edition| edition >= 2024)
    {
        return Ok(());
    }
    Err(Failure::new(
        "old_edition",
        format!(
            "copied files need Rust edition 2024, and {} uses {}",
            project.name, project.edition
        ),
    )
    .hint("Update the app:  cargo fix --edition, then set edition = \"2024\"")
    .hint("Or a new crate:  cargo new --lib ui, then cd ui and leno init"))
}

/// Warns when `rust-version` or the installed Rust is older than the files need.
pub fn rust(project: &Project, needed: &str) -> Vec<String> {
    let parse = |text: &str| {
        let parts = text.split('.').count();
        Version::parse(&(text.to_owned() + &".0".repeat(3_usize.saturating_sub(parts)))).ok()
    };
    let old = |have: &str| {
        parse(have)
            .zip(parse(needed))
            .is_some_and(|(have, needed)| have < needed)
    };
    let mut warnings = Vec::new();
    if let Some(have) = project.rust.as_deref().filter(|have| old(have)) {
        warnings.push(format!(
            "Cargo.toml says rust-version = \"{have}\", and the copied files need {needed}."
        ));
    }
    // In the project, where a toolchain file may choose another one.
    let output = Command::new("rustc")
        .arg("--version")
        .current_dir(&project.dir)
        .output()
        .ok();
    let text = output.map_or_else(Default::default, |output| {
        String::from_utf8_lossy(&output.stdout).into_owned()
    });
    if let Some(have) = text.split_whitespace().nth(1).filter(|have| old(have)) {
        warnings.push(format!(
            "The copied files need Rust {needed}, and this is {have}. Run: rustup update"
        ));
    }
    warnings
}

fn ask_renderer(env: &Env, project: &Project, found: &[&str]) -> Result<String> {
    let all = source::renderers();
    let why = if found.is_empty() {
        "uses neither GPUI nor Rune yet"
    } else {
        "uses both GPUI and Rune"
    };
    let question = Question {
        code: "which_renderer",
        text: format!("{} {why}. Choose what draws the components", project.name),
        path: None,
        answers: all
            .iter()
            .map(|renderer| Answer {
                flag: format!("--renderer {renderer}"),
                effect: format!("Use {}", title(renderer)),
                run: env.with_setup(|setup| setup.renderer = Some((*renderer).to_owned())),
            })
            .collect(),
    };
    let answers = env.asker.ask(vec![question])?;
    Ok(answers
        .first()
        .and_then(|index| all.get(*index))
        .copied()
        .unwrap_or_default()
        .to_owned())
}

/// The name of the module, and the folder it is in.
pub fn split(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

/// Why the components cannot go to `path`.
fn taken(project: &Project, path: &str) -> Result<Option<String>> {
    let exists = |path: &str| {
        Some(format!(
            "{} exists and is not from Leno",
            project.shown(path)
        ))
    };
    let file = format!("{path}.rs");
    let found = project
        .read(&file)
        .and_then(|found| Ok((found, crate::apply::safe(&project.dir, path)?)));
    let folder = match found {
        Ok((Some(_), _)) => return Ok(exists(&file)),
        Ok((None, folder)) => folder,
        Err(failure) if failure.code == LETTER_CASE => {
            let shown = project.shown(path);
            return Ok(Some(format!(
                "{shown} exists in other upper and lower case"
            )));
        }
        Err(failure) => return Err(failure),
    };
    if folder.is_file()
        || std::fs::read_dir(&folder).is_ok_and(|mut entries| entries.next().is_some())
    {
        return Ok(exists(path));
    }
    let Some(root) = &project.root else {
        return Ok(None);
    };
    let (parent, name) = split(path);
    if parent != split(&root.path).0 {
        return Ok(None);
    }
    let source = project
        .read(&root.path)?
        .map(|bytes| text(bytes, &root.path))
        .transpose()?
        .unwrap_or_default();
    // An unreadable file is no reason to stop. `files::root` prints the line for it.
    Ok(match modrs::module(&source, name) {
        Ok(Found::Special | Found::Taken) => Some(format!(
            "{} has a `{name}` of its own",
            project.shown(&root.path)
        )),
        Ok(Found::No | Found::File) | Err(_) => None,
    })
}

fn ask_folder(env: &Env, project: &Project, path: &str, why: &str) -> Result<String> {
    let (parent, _) = split(path);
    let parent = if parent.is_empty() {
        String::new()
    } else {
        format!("{parent}/")
    };
    let mut free = None;
    for name in ["leno_ui", "leno_components", "leno_ui_2"] {
        let folder = format!("{parent}{name}");
        if taken(project, &folder)?.is_none() {
            free = Some(folder);
            break;
        }
    }
    let folder = free.unwrap_or_else(|| "src/another_name".to_owned());
    env.asker.ask(vec![Question {
        code: "folder_taken",
        text: format!("{why}. The components need a folder of their own"),
        path: Some(project.shown(path)),
        answers: vec![Answer {
            flag: format!("--path {folder}"),
            effect: format!("Use {folder}"),
            run: env.with_setup(|setup| setup.path = Some(folder.clone())),
        }],
    }])?;
    Ok(folder)
}
