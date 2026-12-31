//! Does an existing `Cargo.toml` entry satisfy the copied files?

use semver::{Comparator, Op, Version, VersionReq};
use toml_edit::Item;

use super::{Need, label, text};
use crate::failure::{Failure, Result};
use crate::registry::item::{Crate, Source};

/// The parts of an entry that say where the crate comes from.
#[derive(Debug, Default)]
pub struct Have {
    pub package: String,
    pub version: Option<String>,
    pub git: Option<String>,
    pub tag: Option<String>,
    pub rev: Option<String>,
    pub branch: Option<String>,
    pub path: Option<String>,
}

#[derive(Debug)]
pub enum Decision {
    /// It fits, perhaps with something to tell the user.
    Keep(Option<String>),
    Write(Source),
}

impl Have {
    pub fn read(item: &Item, name: &str) -> Self {
        let get = |key| text(item, key).map(str::to_owned);
        Self {
            package: get("package").unwrap_or_else(|| name.to_owned()),
            version: item.as_str().map(str::to_owned).or_else(|| get("version")),
            git: get("git"),
            tag: get("tag"),
            rev: get("rev"),
            branch: get("branch"),
            path: get("path"),
        }
    }

    pub fn label(&self) -> String {
        let git = self
            .tag
            .clone()
            .or_else(|| self.rev.as_ref().map(|rev| rev.chars().take(8).collect()));
        git.or_else(|| self.branch.clone())
            .or_else(|| {
                let version = self.version.as_ref()?;
                Some(version.trim_start_matches('=').to_owned())
            })
            .unwrap_or_else(|| "any version".to_owned())
    }

    fn is(&self, source: &Source) -> bool {
        match source {
            Source::Version(version) => {
                self.git.is_none() && self.version.as_ref() == Some(version)
            }
            Source::Tag { git, tag } => self.from(git) && self.tag.as_ref() == Some(tag),
            Source::Rev { git, rev } => self.from(git) && self.rev.as_ref() == Some(rev),
        }
    }

    fn from(&self, git: &str) -> bool {
        fn plain(git: &str) -> String {
            git.trim_end_matches('/')
                .trim_end_matches(".git")
                .to_lowercase()
        }
        self.git
            .as_deref()
            .is_some_and(|have| plain(have) == plain(git))
    }
}

pub fn decide(have: &Have, need: Need) -> Result<Decision> {
    let name = need.krate.name.as_str();
    if have.package != need.package() {
        return Err(taken(name, &format!("the crate {}", have.package)));
    }
    if have.path.is_some() {
        return Ok(Decision::Keep(Some(format!(
            "{name} comes from a local folder. Leno leaves it alone."
        ))));
    }
    if have.is(&need.krate.source) {
        return Ok(Decision::Keep(None));
    }
    let write = || Ok(Decision::Write(need.krate.source.clone()));
    if need
        .base
        .is_some_and(|base| have.is(&base.source) && !have.is_newer(need))
    {
        return write();
    }
    match (&need.krate.source, &have.git) {
        (Source::Version(wanted), None) => {
            version(have.version.as_deref().unwrap_or("*"), wanted, need)
        }
        (Source::Version(_), Some(_)) => Err(from_git(have, need)),
        (Source::Tag { .. } | Source::Rev { .. }, None) if need.own() => {
            Err(other_source(have, need))
        }
        (Source::Tag { .. } | Source::Rev { .. }, None) => Err(taken(
            name,
            &format!("the {name} {} from crates.io", have.label()),
        )),
        (Source::Tag { git, .. }, Some(_)) if need.own() && have.from(git) => match &have.tag {
            Some(_) if have.is_newer(need) => Err(newer(have, need)),
            Some(_) => write(),
            None => Ok(Decision::Keep(Some(format!(
                "{name} follows {}. Leno leaves it alone, and expects {}.",
                have.label(),
                label(&need.krate.source)
            )))),
        },
        (Source::Tag { .. } | Source::Rev { .. }, Some(_)) => Err(other_source(have, need)),
    }
}

impl Have {
    /// For Leno's own crates: does the entry name a later release than the files need?
    fn is_newer(&self, need: Need) -> bool {
        let tag = |tag: &str| Version::parse(tag.trim_start_matches('v')).ok();
        match (&need.krate.source, &self.tag) {
            (Source::Tag { tag: wanted, .. }, Some(have)) => tag(have) > tag(wanted),
            _ => false,
        }
    }
}

fn low(part: &Comparator) -> Version {
    Version {
        pre: part.pre.clone(),
        ..Version::new(part.major, part.minor.unwrap_or(0), part.patch.unwrap_or(0))
    }
}

/// Would Cargo take one for the other?
fn same_line(a: &Version, b: &Version) -> bool {
    if a.major > 0 || b.major > 0 {
        a.major == b.major
    } else if a.minor > 0 || b.minor > 0 {
        a.minor == b.minor
    } else {
        a.patch == b.patch
    }
}

/// `"0.3"`, `"^0.3.1"` or `"=0.3.1"`. Anything else is the user's own rule.
fn simple(req: &VersionReq) -> Option<(Op, Version)> {
    match req.comparators.as_slice() {
        [part] if part.op == Op::Caret || (part.op == Op::Exact && part.patch.is_some()) => {
            Some((part.op, low(part)))
        }
        _ => None,
    }
}

fn version(have: &str, wanted: &str, need: Need) -> Result<Decision> {
    let entry = Have {
        version: Some(have.to_owned()),
        ..Have::default()
    };
    let pinned = wanted.starts_with('=');
    let (Ok(req), Ok(want)) = (
        VersionReq::parse(have),
        Version::parse(wanted.trim_start_matches('=')),
    ) else {
        return Err(conflict(&entry, need));
    };
    let Some((op, low)) = simple(&req) else {
        return if req.matches(&want) {
            Ok(Decision::Keep(None))
        } else {
            Err(conflict(&entry, need))
        };
    };
    let keep = Ok(Decision::Keep(None));
    let write = |exact: bool| {
        let equals = if exact { "=" } else { "" };
        Ok(Decision::Write(Source::Version(format!("{equals}{want}"))))
    };
    if need.own() {
        if low > want {
            return if !pinned && same_line(&low, &want) {
                keep
            } else {
                Err(newer(&entry, need))
            };
        }
        // An update moves every entry. `add` leaves one that already allows the version.
        let enough = req.matches(&want)
            && (need.base.is_none() || low == want)
            && !behind(&req, &want, need.locked);
        return if enough {
            keep
        } else {
            write(pinned || op == Op::Exact)
        };
    }
    if op == Op::Exact || pinned {
        return if req.matches(&want) {
            keep
        } else {
            Err(conflict(&entry, need))
        };
    }
    if same_line(&low, &want) {
        let locked = need
            .locked
            .iter()
            .filter(|version| req.matches(version))
            .max();
        return if low >= want || locked.is_some_and(|version| *version >= want) {
            keep
        } else {
            write(false)
        };
    }
    let followed = need
        .base
        .and_then(base_version)
        .is_some_and(|base| same_line(&base, &low));
    if followed && low < want {
        write(false)
    } else {
        Err(conflict(&entry, need))
    }
}

/// `Cargo.lock` holds the crate back below what the files need.
fn behind(req: &VersionReq, want: &Version, locked: &[Version]) -> bool {
    locked
        .iter()
        .filter(|version| req.matches(version))
        .max()
        .is_some_and(|version| version < want)
}

fn base_version(base: &Crate) -> Option<Version> {
    match &base.source {
        Source::Version(version) => Version::parse(version.trim_start_matches('=')).ok(),
        Source::Tag { .. } | Source::Rev { .. } => None,
    }
}

fn taken(name: &str, what: &str) -> Failure {
    Failure::new("crate_name_taken", format!("`{name}` in Cargo.toml already means {what}"))
        .hint(format!("The copied files need the name `{name}` for another crate. Rename yours: other = {{ package = \"{name}\", .. }}"))
}

fn newer(have: &Have, need: Need) -> Failure {
    let name = &need.krate.name;
    let message = format!(
        "Cargo.toml has {name} {}, newer than Leno {}",
        have.label(),
        need.leno
    );
    let failure = Failure::new("crates_newer", message);
    if need.base.is_some() {
        failure.hint("Install a newer leno-cli, then run: leno update")
    } else {
        failure
            .hint(format!(
                "Move the copied files too:  leno update, with leno-cli {} or newer",
                have.label()
            ))
            .hint(format!(
                "Or go back:                {name} = {}",
                super::value(&super::fresh(need.krate))
            ))
    }
}

fn conflict(have: &Have, need: Need) -> Failure {
    let name = &need.krate.name;
    let wanted = label(&need.krate.source);
    Failure::new(
        "crate_conflict",
        format!(
            "Cargo.toml has {name} {}, and Leno {} needs {wanted}",
            have.label(),
            need.leno
        ),
    )
    .hint(format!(
        "Change it to: {name} = {}",
        super::value(&super::fresh(need.krate))
    ))
}

fn from_git(have: &Have, need: Need) -> Failure {
    let name = &need.krate.name;
    let git = have.git.as_deref().unwrap_or_default();
    Failure::new(
        "crate_source",
        format!(
            "{name} comes from {git}, and Leno needs {name} {} from crates.io",
            label(&need.krate.source)
        ),
    )
    .hint("Two copies of a crate have types that do not fit each other")
    .hint(format!(
        "Change it to: {name} = {}",
        super::value(&super::fresh(need.krate))
    ))
}

fn other_source(have: &Have, need: Need) -> Failure {
    let name = &need.krate.name;
    Failure::new(
        "crate_source",
        format!(
            "{name} is at {}, and Leno {} is built on {}",
            have.label(),
            need.leno,
            label(&need.krate.source)
        ),
    )
    .hint("Two copies of a crate have types that do not fit each other")
    .hint(format!(
        "Change it to: {name} = {}",
        super::value(&super::fresh(need.krate))
    ))
}
