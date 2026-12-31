//! Puts crates and settings into `Cargo.toml` and keeps its comments and layout.

mod fit;

use semver::Version;
use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, TableLike, Value};

use crate::failure::{Failure, Result};
use crate::registry::item::{Crate, Source};

use fit::{Decision, Have};

/// Leno's own crates. Their version follows the copied files, so it is never a question.
const OWN: [&str; 4] = ["leno", "leno-gpui", "leno-rune", "leno-theme"];

/// One package's `Cargo.toml`, and that of its workspace if it is another file.
pub struct Manifests {
    member: DocumentMut,
    root: Option<DocumentMut>,
}

/// What the entry should satisfy, and what is known about it.
#[derive(Clone, Copy)]
pub struct Need<'a> {
    pub krate: &'a Crate,
    /// What the last Leno version asked for. Set by `update`.
    pub base: Option<&'a Crate>,
    /// Versions of the package in `Cargo.lock`.
    pub locked: &'a [Version],
    /// The Leno version whose files are, or will be, in the app.
    pub leno: &'a str,
}

impl Need<'_> {
    fn own(&self) -> bool {
        OWN.contains(&self.krate.name.as_str())
    }

    fn package(&self) -> &str {
        package(self.krate)
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Change {
    /// For the printed list. `None`: the files are as they were.
    pub text: Option<String>,
    /// True when the entry of the workspace changed, which other packages share.
    pub shared: bool,
    pub note: Option<String>,
}

pub fn package(krate: &Crate) -> &str {
    krate.package.as_deref().unwrap_or(&krate.name)
}

fn text<'a>(item: &'a Item, key: &str) -> Option<&'a str> {
    item.as_table_like()?.get(key)?.as_str()
}

fn dependencies(doc: &DocumentMut) -> Option<&dyn TableLike> {
    doc.get("dependencies")?.as_table_like()
}

fn shared(doc: &DocumentMut) -> Option<&dyn TableLike> {
    doc.get("workspace")?.get("dependencies")?.as_table_like()
}

fn inherits(item: &Item) -> bool {
    item.as_table_like()
        .and_then(|table| table.get("workspace")?.as_bool())
        == Some(true)
}

fn parse(text: &str, file: &str) -> Result<DocumentMut> {
    text.parse().map_err(|error| {
        Failure::new(
            "invalid_manifest",
            format!("{file} is not valid TOML: {error}"),
        )
    })
}

impl Manifests {
    pub fn new(member: &str, root: Option<&str>) -> Result<Self> {
        Ok(Self {
            member: parse(member, "Cargo.toml")?,
            root: root
                .map(|text| parse(text, "the workspace's Cargo.toml"))
                .transpose()?,
        })
    }

    pub fn member(&self) -> String {
        self.member.to_string()
    }

    pub fn root(&self) -> Option<String> {
        self.root.as_ref().map(ToString::to_string)
    }

    fn workspace(&self) -> Option<&dyn TableLike> {
        shared(self.root.as_ref().unwrap_or(&self.member))
    }

    fn workspace_mut(&mut self) -> &mut DocumentMut {
        self.root.as_mut().unwrap_or(&mut self.member)
    }

    /// The entry with its source, wherever that is written.
    fn source<'a>(&'a self, name: &str, item: &'a Item) -> Result<&'a Item> {
        if !inherits(item) {
            return Ok(item);
        }
        self.workspace()
            .and_then(|table| table.get(name))
            .ok_or_else(|| {
                Failure::new(
                    "invalid_manifest",
                    format!("{name} says `workspace = true`, but the workspace does not list it"),
                )
            })
    }

    pub fn has(&self, name: &str) -> bool {
        dependencies(&self.member).is_some_and(|table| table.contains_key(name))
    }

    /// Does the package take the version of this crate from the workspace?
    pub fn shares(&self, name: &str) -> bool {
        dependencies(&self.member)
            .and_then(|table| table.get(name))
            .is_some_and(inherits)
    }

    /// Copied files name a crate by its key, and Cargo refuses the same crate under two keys.
    fn renamed(&self, need: Need) -> Result<()> {
        let of = |table: &'_ dyn TableLike| {
            ["dependencies", "dev-dependencies", "build-dependencies"]
                .iter()
                .filter_map(|kind| table.get(kind)?.as_table_like())
                .flat_map(TableLike::iter)
                .map(|(key, item)| (key.to_owned(), item.clone()))
                .collect::<Vec<_>>()
        };
        // Cargo minds in any table.
        let targets = self.member.get("target").and_then(Item::as_table_like);
        let entries = targets
            .into_iter()
            .flat_map(TableLike::iter)
            .filter_map(|(_, target)| target.as_table_like())
            .flat_map(of)
            .chain(of(self.member.as_table()));
        for (key, item) in entries {
            let source = self.source(&key, &item)?;
            if key != need.krate.name && text(source, "package") == Some(need.package()) {
                return Err(Failure::new(
                    "crate_renamed",
                    format!(
                        "Cargo.toml calls {} `{key}`, and the copied files call it `{}`",
                        need.package(),
                        need.krate.name
                    ),
                )
                .hint(format!(
                    "Rename the dependency `{key}` to `{}`",
                    need.krate.name
                )));
            }
        }
        Ok(())
    }

    /// Makes one crate available to the copied files.
    pub fn require(&mut self, need: Need) -> Result<Change> {
        self.renamed(need)?;
        let name = need.krate.name.as_str();
        if let Some(item) = dependencies(&self.member).and_then(|table| table.get(name)) {
            let mut item = item.clone();
            let change = self.fit(&mut item, need)?;
            if let Some(slot) = self
                .member
                .get_mut("dependencies")
                .and_then(|table| table.get_mut(name))
            {
                *slot = item;
            }
            return Ok(change);
        }
        if let Some(item) = self.only_for_targets(name) {
            return self.widen(item, need);
        }
        let krate = need.krate;
        let label = label(&krate.source);
        if self.inherit(name) {
            let mut change = Change {
                text: Some(format!("+ {name} {label}")),
                ..Change::default()
            };
            let bare = Crate {
                features: Vec::new(),
                ..krate.clone()
            };
            let listed = self.workspace().and_then(|table| table.get(name)).cloned();
            if let Some(mut listed) = listed {
                let fitted = existing(
                    &mut listed,
                    Need {
                        krate: &bare,
                        ..need
                    },
                )?;
                change.shared = fitted.text.is_some();
                change.note = fitted.note;
                change.text = fitted.text.or(change.text);
                self.share(name, listed);
            } else {
                self.share(name, fresh(&bare));
            }
            put(&mut self.member, &["dependencies"], name, inherited(krate));
            return Ok(change);
        }
        put(&mut self.member, &["dependencies"], name, fresh(krate));
        Ok(Change {
            text: Some(format!("+ {name} {label}")),
            ..Change::default()
        })
    }

    /// Fits an entry of the package, or the one it inherits.
    fn fit(&mut self, item: &mut Item, need: Need) -> Result<Change> {
        if !inherits(item) {
            return existing(item, need);
        }
        let name = need.krate.name.as_str();
        let bare = Crate {
            features: Vec::new(),
            ..need.krate.clone()
        };
        let mut source = self.source(name, item)?.clone();
        let mut change = existing(
            &mut source,
            Need {
                krate: &bare,
                ..need
            },
        )?;
        change.shared = change.text.is_some();
        let has = |feature: &String| features_of(&source).any(|found| found == *feature);
        let missing: Vec<_> = need
            .krate
            .features
            .iter()
            .filter(|feature| !has(feature))
            .cloned()
            .collect();
        self.share(name, source);
        if let Some(added) = add_features(item, &missing) {
            change.text.get_or_insert(format!("{name} + {added}"));
        }
        Ok(change)
    }

    fn share(&mut self, name: &str, item: Item) {
        put(
            self.workspace_mut(),
            &["workspace", "dependencies"],
            name,
            item,
        );
    }

    /// Inherit if the workspace lists the crate, or if most of this package's dependencies do.
    fn inherit(&self, name: &str) -> bool {
        let Some(workspace) = self.workspace() else {
            return false;
        };
        let (mut all, mut inherited) = (0, 0);
        for (_, item) in dependencies(&self.member)
            .into_iter()
            .flat_map(TableLike::iter)
        {
            all += 1;
            inherited += usize::from(inherits(item));
        }
        workspace.contains_key(name) || (all > 0 && inherited * 2 >= all)
    }

    /// An entry that exists only below `[target.'cfg(..)'.dependencies]`.
    fn only_for_targets(&self, name: &str) -> Option<Item> {
        self.member
            .get("target")?
            .as_table_like()?
            .iter()
            .find_map(|(_, target)| target.get("dependencies")?.get(name).cloned())
    }

    /// The same source for every target.
    fn widen(&mut self, mut item: Item, need: Need) -> Result<Change> {
        let name = need.krate.name.as_str();
        let before = item.to_string();
        let mut change = self.fit(&mut item, need)?;
        if before != item.to_string() || change.shared {
            return Err(Failure::new(
                "crate_conflict",
                format!(
                    "{name} is listed only for some targets, and not as the copied files need it"
                ),
            )
            .hint(format!(
                "Move {name} to [dependencies]: {name} = {}",
                value(&fresh(need.krate))
            )));
        }
        if let Some(table) = item.as_table_like_mut() {
            table.remove("optional");
        }
        if let Some(value) = item.as_value_mut() {
            value.decor_mut().clear();
        }
        put(&mut self.member, &["dependencies"], name, item);
        change.text = Some(format!("+ {name}"));
        change.note = Some(format!(
            "{name} was listed only for some targets. The copied files need it for all of them."
        ));
        Ok(change)
    }

    /// Writes `[package.metadata.leno]` right below `[package]`.
    pub fn settings(&mut self, renderer: &str, path: &str) -> Result<()> {
        let broken = || {
            Failure::new(
                "invalid_manifest",
                "[package.metadata] in Cargo.toml is not a table",
            )
        };
        let after = self
            .member
            .get("package")
            .and_then(Item::as_table)
            .and_then(Table::position);
        let package = self
            .member
            .get_mut("package")
            .and_then(Item::as_table_like_mut)
            .ok_or_else(broken)?;
        let mut implicit = Table::new();
        implicit.set_implicit(true);
        let metadata = package.entry("metadata").or_insert(Item::Table(implicit));
        if let Some(inline) = metadata.as_inline_table_mut() {
            let mut table = InlineTable::new();
            table.insert("renderer", renderer.into());
            table.insert("path", path.into());
            inline.insert("leno", table.into());
            return Ok(());
        }
        let metadata = metadata.as_table_mut().ok_or_else(broken)?;
        if let Some(have) = metadata.get_mut("leno").and_then(Item::as_table_like_mut) {
            for (key, text) in [("renderer", renderer), ("path", path)] {
                let mut value = Value::from(text);
                if let Some(old) = have.get(key).and_then(Item::as_value) {
                    value.decor_mut().clone_from(old.decor());
                }
                have.insert(key, Item::Value(value));
            }
            return Ok(());
        }
        let mut table = Table::new();
        table.insert("renderer", toml_edit::value(renderer));
        table.insert("path", toml_edit::value(path));
        metadata.insert("leno", Item::Table(table));
        if let Some(after) = after {
            make_room(self.member.as_item_mut(), after);
            if let Some(table) = self.member["package"]["metadata"]["leno"].as_table_mut() {
                table.set_position(Some(after + 1));
                table.decor_mut().set_prefix("\n");
            }
        }
        Ok(())
    }
}

/// Moves every table behind `after` one place down.
fn make_room(item: &mut Item, after: isize) {
    let shift = |table: &mut Table| {
        if let Some(position) = table.position().filter(|position| *position > after) {
            table.set_position(Some(position + 1));
        }
        for (_, item) in table.iter_mut() {
            make_room(item, after);
        }
    };
    if let Some(table) = item.as_table_mut() {
        shift(table);
    } else if let Some(tables) = item.as_array_of_tables_mut() {
        tables.iter_mut().for_each(shift);
    }
}

/// `0.3.0`, `v0.1.0` or a short revision.
pub fn label(source: &Source) -> String {
    match source {
        Source::Version(version) => version.trim_start_matches('=').to_owned(),
        Source::Tag { tag, .. } => tag.clone(),
        Source::Rev { rev, .. } => rev.chars().take(8).collect(),
    }
}

/// One entry as it would stand after `name =`.
fn value(item: &Item) -> String {
    item.to_string().trim().to_owned()
}

fn existing(item: &mut Item, need: Need) -> Result<Change> {
    let have = Have::read(item, &need.krate.name);
    let name = need.krate.name.as_str();
    let mut change = Change::default();
    match fit::decide(&have, need)? {
        Decision::Keep(note) => change.note = note,
        Decision::Write(source) => {
            let before = have.label();
            write(item, &source);
            change.text = Some(format!("{name} {before} -> {}", label(&source)));
        }
    }
    if have.path.is_none()
        && let Some(added) = add_features(item, &need.krate.features)
    {
        change.text = Some(change.text.map_or_else(
            || format!("{name} + {added}"),
            |text| format!("{text} + {added}"),
        ));
    }
    if text(item, "optional").is_none()
        && item
            .as_table_like()
            .and_then(|table| table.get("optional")?.as_bool())
            == Some(true)
    {
        change.note = Some(format!(
            "{name} is optional here, and the copied files always need it."
        ));
    }
    Ok(change)
}

fn write(item: &mut Item, source: &Source) {
    let (version, git, tag, rev) = match source {
        Source::Version(version) => (Some(version), None, None, None),
        Source::Tag { git, tag } => (None, Some(git), Some(tag), None),
        Source::Rev { git, rev } => (None, Some(git), None, Some(rev)),
    };
    if let (true, Some(version)) = (item.is_str(), version) {
        set(item, version);
        return;
    }
    if item.is_str() {
        *item = Item::Value(InlineTable::new().into());
    }
    let Some(table) = item.as_table_like_mut() else {
        return;
    };
    for (key, wanted) in [
        ("version", version),
        ("git", git),
        ("tag", tag),
        ("rev", rev),
        ("branch", None),
    ] {
        match (wanted, table.get_mut(key)) {
            (Some(wanted), Some(slot)) => set(slot, wanted),
            (Some(wanted), None) => {
                table.insert(key, toml_edit::value(wanted));
            }
            (None, _) => {
                table.remove(key);
            }
        }
    }
}

/// A new string with the old one's spaces and comments.
fn set(item: &mut Item, text: &str) {
    let decor = item.as_value().map(|value| value.decor().clone());
    *item = toml_edit::value(text);
    if let (Some(value), Some(decor)) = (item.as_value_mut(), decor) {
        *value.decor_mut() = decor;
    }
}

fn features_of(item: &Item) -> impl Iterator<Item = String> {
    let list = item
        .as_table_like()
        .and_then(|table| table.get("features")?.as_array());
    list.into_iter()
        .flatten()
        .filter_map(|value| value.as_str().map(str::to_owned))
}

/// Returns what was missing. Never removes one.
fn add_features(item: &mut Item, wanted: &[String]) -> Option<String> {
    let found: Vec<_> = features_of(item).collect();
    let missing: Vec<_> = wanted
        .iter()
        .filter(|feature| !found.contains(feature))
        .map(String::as_str)
        .collect();
    if missing.is_empty() {
        return None;
    }
    if let Some(version) = item.as_str().map(str::to_owned) {
        let decor = item.as_value().map(|value| value.decor().clone());
        let mut table = InlineTable::new();
        table.insert("version", version.into());
        let mut value = Value::InlineTable(table);
        if let Some(decor) = decor {
            *value.decor_mut() = decor;
        }
        *item = Item::Value(value);
    }
    let table = item.as_table_like_mut()?;
    let list = table
        .entry("features")
        .or_insert(toml_edit::value(Array::new()))
        .as_array_mut()?;
    for feature in &missing {
        push(list, feature);
    }
    Some(missing.join(", "))
}

/// Keeps one entry per line if the list was written that way.
fn push(list: &mut Array, text: &str) {
    let mut value = Value::from(text);
    let count = list.len();
    let Some(before) = count.checked_sub(1).and_then(|index| list.get_mut(index)) else {
        list.push(value);
        return;
    };
    let decor = before.decor().clone();
    let raw = |raw: Option<&toml_edit::RawString>| {
        raw.and_then(|raw| raw.as_str())
            .unwrap_or_default()
            .to_owned()
    };
    let (prefix, suffix) = (raw(decor.prefix()), raw(decor.suffix()));
    let lines = prefix.contains('\n');
    if !lines {
        // `[ "a" ]`: the space before the bracket belongs to the last entry.
        before.decor_mut().set_suffix("");
        value.decor_mut().set_suffix(suffix);
    }
    value.decor_mut().set_prefix(if lines || count > 1 {
        prefix
    } else {
        " ".to_owned()
    });
    list.push_formatted(value);
}

fn inherited(krate: &Crate) -> Item {
    let mut table = InlineTable::new();
    table.insert("workspace", true.into());
    if !krate.features.is_empty() {
        table.insert(
            "features",
            krate
                .features
                .iter()
                .map(String::as_str)
                .collect::<Array>()
                .into(),
        );
    }
    Item::Value(table.into())
}

fn fresh(krate: &Crate) -> Item {
    if let Source::Version(version) = &krate.source
        && krate.package.is_none()
        && krate.features.is_empty()
        && krate.default_features
    {
        return toml_edit::value(version);
    }
    let mut table = InlineTable::new();
    if let Some(package) = &krate.package {
        table.insert("package", package.into());
    }
    match &krate.source {
        Source::Version(version) => {
            table.insert("version", version.into());
        }
        Source::Tag { git, tag } => {
            table.insert("git", git.into());
            table.insert("tag", tag.into());
        }
        Source::Rev { git, rev } => {
            table.insert("git", git.into());
            table.insert("rev", rev.into());
        }
    }
    if !krate.default_features {
        table.insert("default-features", false.into());
    }
    if !krate.features.is_empty() {
        table.insert(
            "features",
            krate
                .features
                .iter()
                .map(String::as_str)
                .collect::<Array>()
                .into(),
        );
    }
    Item::Value(table.into())
}

/// Sets an entry. A new one goes in alphabetical place if the table is sorted.
fn put(doc: &mut DocumentMut, path: &[&str], name: &str, item: Item) {
    let mut at = doc.as_item_mut();
    for key in path {
        let Some(table) = at.as_table_like_mut() else {
            return;
        };
        at = table.entry(key).or_insert(toml_edit::table());
    }
    let Some(table) = at.as_table_like_mut() else {
        return;
    };
    if let Some(slot) = table.get_mut(name) {
        *slot = item;
        return;
    }
    let sorted = table
        .iter()
        .map(|(key, _)| key.to_owned())
        .collect::<Vec<_>>()
        .is_sorted();
    let after: Vec<_> = table
        .iter()
        .map(|(key, _)| key.to_owned())
        .filter(|key| sorted && key.as_str() > name)
        .collect();
    table.insert(name, item);
    let Some(table) = at.as_table_mut().filter(|_| sorted) else {
        return;
    };
    table.set_implicit(false);
    // Sorting would also reach into dotted keys such as `gpui.version`.
    for key in after {
        if let Some((key, item)) = table.remove_entry(&key) {
            table.insert_formatted(&key, item);
        }
    }
}

#[cfg(test)]
mod tests;
