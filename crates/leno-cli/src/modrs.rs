//! Adds lines to `mod.rs`, `main.rs` or `lib.rs`. `syn` finds positions. The text is never reprinted.

use std::collections::BTreeSet;

use syn::spanned::Spanned;
use syn::{Attribute, File, Ident, Item, ItemMod, ItemUse, UseTree, Visibility};

use crate::registry::MOD_HEADER as HEADER;
use crate::registry::item::Module;

/// `HEADER` as earlier versions wrote it. `update` replaces an unchanged one.
const EARLIER: &[&str] = &[];

type Span = (usize, usize);

fn parse(text: &str) -> Result<File, String> {
    syn::parse_file(text).map_err(|error| format!("it does not read as Rust: {error}"))
}

/// First and last line, from 1.
fn span(item: &impl Spanned) -> Span {
    let span = item.span();
    (span.start().line, span.end().line)
}

fn modules(file: &File) -> impl Iterator<Item = &ItemMod> {
    file.items.iter().filter_map(|item| {
        if let Item::Mod(module) = item {
            Some(module)
        } else {
            None
        }
    })
}

fn uses(file: &File) -> impl Iterator<Item = &ItemUse> {
    file.items.iter().filter_map(|item| {
        if let Item::Use(found) = item {
            Some(found)
        } else {
            None
        }
    })
}

/// `button` in `pub use button::{Button, ButtonKind};`
fn origin(item: &ItemUse) -> Option<String> {
    match (&item.vis, &item.tree) {
        (Visibility::Public(_) | Visibility::Restricted(_), UseTree::Path(path)) => {
            Some(path.ident.to_string())
        }
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    No,
    /// `mod name;`
    File,
    /// `mod name;` that `#[path]` or `#[cfg]` changes: another file, or not always there.
    Special,
    /// `mod name { .. }`, or another item that keeps a module from having this name.
    Taken,
}

pub fn module(text: &str, name: &str) -> Result<Found, String> {
    Ok(find(&parse(text)?, name))
}

fn find(file: &File, name: &str) -> Found {
    let changes = |attr: &Attribute| {
        ["path", "cfg", "cfg_attr"]
            .iter()
            .any(|name| attr.path().is_ident(name))
    };
    if let Some(module) = modules(file).find(|module| module.ident == name) {
        return if module.content.is_some() {
            Found::Taken
        } else if module.attrs.iter().any(changes) {
            Found::Special
        } else {
            Found::File
        };
    }
    // `pub use button::button;` needs the module, and takes nothing from it.
    let own = |item: &&ItemUse| !matches!(&item.tree, UseTree::Path(path) if path.ident == name);
    let used = uses(file)
        .filter(own)
        .any(|item| brought(&item.tree, "").iter().any(|found| found == name));
    if used
        || file
            .items
            .iter()
            .filter_map(types)
            .any(|found| *found == name)
    {
        Found::Taken
    } else {
        Found::No
    }
}

/// The name of an item that shares its names with modules. Functions and constants do not.
fn types(item: &Item) -> Option<&Ident> {
    if let Item::Struct(item) = item {
        Some(&item.ident)
    } else if let Item::Enum(item) = item {
        Some(&item.ident)
    } else if let Item::Union(item) = item {
        Some(&item.ident)
    } else if let Item::Trait(item) = item {
        Some(&item.ident)
    } else if let Item::Type(item) = item {
        Some(&item.ident)
    } else if let Item::ExternCrate(item) = item {
        Some(item.rename.as_ref().map_or(&item.ident, |(_, name)| name))
    } else {
        None
    }
}

/// The names that a `use` brings in. `parent` is what `self` stands for.
fn brought(tree: &UseTree, parent: &str) -> Vec<String> {
    match tree {
        UseTree::Path(path) => brought(&path.tree, &path.ident.to_string()),
        UseTree::Name(name) if name.ident == "self" => vec![parent.to_owned()],
        UseTree::Name(name) => vec![name.ident.to_string()],
        UseTree::Rename(rename) => vec![rename.rename.to_string()],
        UseTree::Glob(_) => Vec::new(),
        UseTree::Group(group) => group
            .items
            .iter()
            .flat_map(|tree| brought(tree, parent))
            .collect(),
    }
}

/// Can `mod <name>;` be written?
pub fn is_name(name: &str) -> bool {
    syn::parse_str::<syn::Ident>(name).is_ok()
}

fn eol(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

/// Puts `line` before line number `at`, counted from 0.
fn insert(text: &str, at: usize, line: &str, apart: bool) -> String {
    let eol = eol(text);
    let (mark, body) = text
        .strip_prefix('\u{feff}')
        .map_or(("", text), |body| ("\u{feff}", body));
    let lines: Vec<&str> = body.split_inclusive('\n').collect();
    let (above, below) = lines.split_at(at.min(lines.len()));
    let mut out = mark.to_owned();
    out.extend(above.iter().copied());
    if above.last().is_some_and(|last| !last.ends_with('\n')) {
        out.push_str(eol);
    }
    let blank = |line: Option<&&str>| line.is_none_or(|line| line.trim().is_empty());
    if apart && !blank(above.last()) {
        out.push_str(eol);
    }
    out.push_str(&line.replace('\n', eol));
    out.push_str(eol);
    if apart && !blank(below.first()) {
        out.push_str(eol);
    }
    out.extend(below.iter().copied());
    out
}

/// Before the first larger name of the group, else after its last. rustfmt wants this order.
fn place(text: &str, group: &[(String, Span)], name: &str) -> Option<usize> {
    let lines: Vec<&str> = text.lines().collect();
    // Comment lines that touch an item belong to it.
    let comment = |line: &&str| {
        let line = line.trim_start();
        line.starts_with("//") && !line.starts_with("//!")
    };
    let above = |start: usize| {
        let lines = lines.iter().take(start - 1).rev();
        start - 1 - lines.take_while(|line| comment(line)).count()
    };
    group
        .iter()
        .find(|(found, _)| found.as_str() > name)
        .map(|(_, (start, _))| above(*start))
        .or_else(|| group.last().map(|(_, (_, end))| *end))
}

/// The first run of `mod x;` lines without a gap of other items.
fn group(file: &File) -> Vec<(String, Span)> {
    let name = |item: &Item| {
        if let Item::Mod(module) = item
            && module.content.is_none()
        {
            return Some((module.ident.to_string(), span(module)));
        }
        None
    };
    file.items
        .iter()
        .map(name)
        .skip_while(Option::is_none)
        .map_while(|found| found)
        .collect()
}

/// Below the inner attributes and docs, or below a license comment that stands apart.
fn top(text: &str, file: &File) -> usize {
    if let Some(end) = file.attrs.iter().map(|attr| span(attr).1).max() {
        return end;
    }
    let comments = text
        .lines()
        .take_while(|line| line.starts_with("//") || line.starts_with("#!"))
        .count();
    if text
        .lines()
        .nth(comments)
        .is_none_or(|line| line.trim().is_empty())
    {
        comments
    } else {
        0
    }
}

/// Positions are whole lines, so a line can land inside a function or a comment. The result is
/// right only if it has one more item, and that is the new one.
fn checked(before: &File, after: String, new: impl Fn(&Item) -> bool) -> Result<String, String> {
    let count = |file: &File| {
        (
            file.items.len(),
            file.items.iter().filter(|i| new(i)).count(),
        )
    };
    let (all, ours) = count(before);
    if parse(&after).is_ok_and(|file| count(&file) == (all + 1, ours + 1)) {
        Ok(after)
    } else {
        Err("it has no safe place for a new line".to_owned())
    }
}

/// Adds `mod name;` unless a module of that name is there.
pub fn add_module(text: &str, name: &str, public: bool) -> Result<String, String> {
    let file = parse(text)?;
    match find(&file, name) {
        Found::No => {}
        Found::File | Found::Special => return Ok(text.to_owned()),
        Found::Taken => return Err(format!("it has a `{name}` of its own")),
    }
    let line = format!("{}mod {name};", if public { "pub " } else { "" });
    let after = match place(text, &group(&file), name) {
        Some(at) => insert(text, at, &line, false),
        None => insert(text, top(text, &file), &line, true),
    };
    checked(
        &file,
        after,
        |item| matches!(item, Item::Mod(module) if module.ident == name),
    )
}

/// Adds `pub use name::{..};` unless something of `name` is exported already.
/// Returns the names left out because `mod.rs` has another meaning for them.
pub fn add_exports(
    text: &str,
    name: &str,
    exports: &[String],
) -> Result<(String, Vec<String>), String> {
    let file = parse(text)?;
    if exports.is_empty() || uses(&file).any(|item| origin(item).as_deref() == Some(name)) {
        return Ok((text.to_owned(), Vec::new()));
    }
    let taken = names(&file);
    let (clash, free): (Vec<_>, Vec<_>) = exports
        .iter()
        .cloned()
        .partition(|export| taken.contains(export));
    if free.is_empty() {
        return Ok((text.to_owned(), clash));
    }
    Ok((insert_exports(text, &file, name, &free)?, clash))
}

fn insert_exports(
    text: &str,
    file: &File,
    name: &str,
    exports: &[String],
) -> Result<String, String> {
    let group: Vec<_> = uses(file)
        .filter_map(|item| origin(item).map(|found| (found, span(item))))
        .collect();
    let line = export_line(name, exports);
    let after = match place(text, &group, name) {
        Some(at) => insert(text, at, &line, false),
        None => insert(text, text.lines().count(), &line, true),
    };
    checked(
        file,
        after,
        |item| matches!(item, Item::Use(found) if origin(found).as_deref() == Some(name)),
    )
}

#[derive(Debug, PartialEq, Eq)]
pub enum Exports {
    Same(String),
    Changed(String),
    /// The user changed the line. These names are new.
    Edited(Vec<String>),
}

/// Moves an export line from `old` to `new`. An edited one stays.
pub fn move_exports(
    text: &str,
    name: &str,
    old: &[String],
    new: &[String],
) -> Result<Exports, String> {
    let file = parse(text)?;
    let ours: Vec<_> = uses(&file)
        .filter(|item| origin(item).as_deref() == Some(name))
        .collect();
    let found: BTreeSet<String> = ours.iter().flat_map(|item| leaves(&item.tree)).collect();
    let set = |names: &[String]| names.iter().cloned().collect::<BTreeSet<_>>();
    if found == set(new) {
        return Ok(Exports::Same(text.to_owned()));
    }
    if found != set(old) || !ours.iter().all(|item| alone(text, item)) {
        return Ok(Exports::Edited(
            new.iter()
                .filter(|name| !old.contains(name))
                .cloned()
                .collect(),
        ));
    }
    let gone: Vec<Span> = ours.iter().map(|item| span(*item)).collect();
    let text: String = text
        .split_inclusive('\n')
        .enumerate()
        .filter(|(index, _)| {
            !gone
                .iter()
                .any(|(start, end)| (*start..=*end).contains(&(index + 1)))
        })
        .map(|(_, line)| line)
        .collect();
    if new.is_empty() {
        return Ok(Exports::Changed(text));
    }
    let file = parse(&text)?;
    insert_exports(&text, &file, name, new).map(Exports::Changed)
}

/// Is this what Leno wrote, `pub use ..;` with its lines to itself?
fn alone(text: &str, item: &ItemUse) -> bool {
    let (start, end) = (item.span().start(), item.span().end());
    let line = |number: usize| text.lines().nth(number - 1).unwrap_or_default();
    item.attrs.is_empty()
        && matches!(item.vis, Visibility::Public(_))
        && line(start.line)
            .chars()
            .take(start.column)
            .all(char::is_whitespace)
        && line(end.line)
            .chars()
            .skip(end.column)
            .all(char::is_whitespace)
}

/// `Button`, or `Button as B`.
fn leaves(tree: &UseTree) -> Vec<String> {
    match tree {
        UseTree::Path(path) => leaves(&path.tree),
        UseTree::Name(name) => vec![name.ident.to_string()],
        UseTree::Rename(rename) => vec![format!("{} as {}", rename.ident, rename.rename)],
        UseTree::Glob(_) => vec!["*".to_owned()],
        UseTree::Group(group) => group.items.iter().flat_map(leaves).collect(),
    }
}

/// Every name the file itself gives a meaning, as far as it can be seen.
fn names(file: &File) -> BTreeSet<String> {
    let imported = uses(file).flat_map(|item| brought(&item.tree, ""));
    let defined = file.items.iter().filter_map(|item| {
        let ident = if let Item::Fn(item) = item {
            &item.sig.ident
        } else if let Item::Const(item) = item {
            &item.ident
        } else if let Item::Static(item) = item {
            &item.ident
        } else {
            types(item)?
        };
        Some(ident.to_string())
    });
    imported.chain(defined).collect()
}

/// As rustfmt writes it.
pub fn export_line(name: &str, exports: &[String]) -> String {
    if let [only] = exports {
        return format!("pub use {name}::{only};");
    }
    let line = format!("pub use {name}::{{{}}};", exports.join(", "));
    if line.len() <= 100 {
        return line;
    }
    let mut out = format!("pub use {name}::{{");
    let mut width = usize::MAX;
    for export in exports {
        if width.saturating_add(export.len() + 2) > 100 {
            out.push_str("\n    ");
            width = 4;
        } else {
            out.push(' ');
            width += 1;
        }
        out.push_str(export);
        out.push(',');
        width += export.len() + 1;
    }
    out.push_str("\n};");
    out
}

/// The current header in place of an earlier, unchanged one.
pub fn header(text: &str) -> String {
    let lf = text.replace("\r\n", "\n");
    EARLIER
        .iter()
        .find_map(|earlier| lf.strip_prefix(earlier))
        .map_or_else(
            || text.to_owned(),
            |rest| format!("{HEADER}{rest}").replace('\n', eol(text)),
        )
}

/// The lines for a file, for someone who has to write them.
pub fn lines(name: &str, module: &Module) -> Vec<String> {
    let mut lines = vec![format!(
        "{}mod {name};",
        if module.public { "pub " } else { "" }
    )];
    if !module.exports.is_empty() {
        lines.push(export_line(name, &module.exports));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODS: &str = "//! UI.\n#![allow(dead_code)]\n\npub mod button; // mine\nmod style;\npub mod theme;\n\npub use button::{Button, ButtonKind};\npub use theme::theme;\n";

    fn list(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.to_owned()).collect()
    }

    fn add(text: &str, name: &str, exports: &[&str]) -> String {
        add_exports(&add_module(text, name, true).unwrap(), name, &list(exports))
            .unwrap()
            .0
    }

    #[test]
    fn lines_land_in_order_and_twice_is_once() {
        let once = add(MODS, "select", &["Select"]);
        assert_eq!(
            once,
            "//! UI.\n#![allow(dead_code)]\n\npub mod button; // mine\npub mod select;\nmod style;\npub mod theme;\n\npub use button::{Button, ButtonKind};\npub use select::Select;\npub use theme::theme;\n"
        );
        assert_eq!(add(&once, "select", &["Select"]), once);
    }

    #[test]
    fn a_new_file_grows_from_the_header() {
        let text = add(&add(HEADER, "style", &["Theme", "ring"]), "button", &[]);
        assert_eq!(
            text,
            format!(
                "{HEADER}\npub mod button;\npub mod style;\n\npub use style::{{Theme, ring}};\n"
            )
        );
    }

    #[test]
    fn the_crate_root() {
        let ui = |text: &str| add_module(text, "ui", false).unwrap();
        assert_eq!(ui("fn main() {}\n"), "mod ui;\n\nfn main() {}\n");
        assert_eq!(
            ui("//! App.\n#![warn(x)]\n\nuse a::b;\n"),
            "//! App.\n#![warn(x)]\n\nmod ui;\n\nuse a::b;\n"
        );
        assert_eq!(
            ui("mod app;\n\nfn main() {}\n"),
            "mod app;\nmod ui;\n\nfn main() {}\n"
        );
        assert_eq!(
            ui("// License\n\nfn main() {}\n"),
            "// License\n\nmod ui;\n\nfn main() {}\n"
        );
        assert_eq!(
            ui("// Starts.\nfn main() {}\n"),
            "mod ui;\n\n// Starts.\nfn main() {}\n"
        );
        assert_eq!(
            ui("\u{feff}fn main() {}\n"),
            "\u{feff}mod ui;\n\nfn main() {}\n"
        );
        assert_eq!(ui("fn main() {}\r\n"), "mod ui;\r\n\r\nfn main() {}\r\n");
        assert_eq!(ui(""), "mod ui;\n");
        // Tests at the bottom are not the place for it.
        assert_eq!(
            ui("mod app;\n\nfn main() {}\n\n#[cfg(test)]\nmod tests {}\n"),
            "mod app;\nmod ui;\n\nfn main() {}\n\n#[cfg(test)]\nmod tests {}\n"
        );
        assert!(add_module("fn main( {", "ui", false).is_err());
    }

    #[test]
    fn a_comment_stays_with_its_item() {
        let ui = |text: &str| add_module(text, "ui", false).unwrap();
        assert_eq!(
            ui("mod app;\n// Screens.\n// All.\nmod views;\n"),
            "mod app;\nmod ui;\n// Screens.\n// All.\nmod views;\n"
        );
        assert_eq!(
            ui("//! App.\nmod views;\n"),
            "//! App.\nmod ui;\nmod views;\n"
        );
    }

    #[test]
    fn a_line_never_lands_inside_something() {
        for text in [
            "mod app; fn main() {\n}\n",
            "#![allow(unused)] /* text\nmore */\nfn main() {}\n",
            "use std::fmt as ui;\n",
        ] {
            assert!(add_module(text, "ui", false).is_err(), "{text}");
        }
        let text = "mod a;\npub use a::A; mod own {\n}\n";
        assert!(add_exports(text, "b", &list(&["B"])).is_err());
    }

    #[test]
    fn mixed_line_endings_are_not_touched() {
        let text = add_module("mod app;\r\nfn a() {}\nfn b() {}\r\n", "ui", false).unwrap();
        assert_eq!(text, "mod app;\r\nmod ui;\r\nfn a() {}\nfn b() {}\r\n");
    }

    #[test]
    fn what_a_module_is() {
        assert_eq!(module("mod ui;", "ui"), Ok(Found::File));
        assert_eq!(module("mod uix; fn ui() {}", "ui"), Ok(Found::No));
        assert_eq!(module("#[cfg(test)]\nmod ui;", "ui"), Ok(Found::Special));
        for text in [
            "mod ui {}",
            "use a as ui;",
            "use a::ui::{self};",
            "enum ui {}",
        ] {
            assert_eq!(module(text, "ui"), Ok(Found::Taken), "{text}");
        }
        // The user may have deleted Leno's `mod` line and kept this one.
        assert_eq!(module("pub use button::button;", "button"), Ok(Found::No));
        assert!(is_name("ui") && !is_name("my-ui") && !is_name("type"));
    }

    #[test]
    fn a_name_the_user_took_is_left_out() {
        let text = "mod mine;\n\npub use mine::{Pick as Select, Other};\n";
        let (text, clash) = add_exports(text, "select", &list(&["Select", "SelectEvent"])).unwrap();
        assert_eq!(clash, ["Select"]);
        assert!(
            text.ends_with(
                "pub use mine::{Pick as Select, Other};\npub use select::SelectEvent;\n"
            )
        );
    }

    #[test]
    fn exports_move_unless_edited() {
        let (old, new) = (list(&["Button", "ButtonKind"]), list(&["Button", "Kind"]));
        let Exports::Changed(text) = move_exports(MODS, "button", &old, &new).unwrap() else {
            panic!()
        };
        assert_eq!(text, MODS.replace("ButtonKind", "Kind"));
        // Order and layout are not edits.
        let shuffled = MODS.replace("{Button, ButtonKind}", "{\n    ButtonKind, Button,\n}");
        let Exports::Changed(text) = move_exports(&shuffled, "button", &old, &new).unwrap() else {
            panic!()
        };
        assert_eq!(text, MODS.replace("ButtonKind", "Kind"));
        let edited = MODS.replace("ButtonKind}", "ButtonKind as K}");
        assert_eq!(
            move_exports(&edited, "button", &old, &new).unwrap(),
            Exports::Edited(list(&["Kind"]))
        );
        // Neither are lines that hold more than Leno wrote.
        for line in [
            "pub(crate) use button::{Button, ButtonKind};",
            "pub use button::{Button, ButtonKind}; pub use mine::Thing;",
            "pub use button::{Button, ButtonKind}; // why",
            "#[cfg(unix)]\npub use button::{Button, ButtonKind};",
        ] {
            let edited = MODS.replace("pub use button::{Button, ButtonKind};", line);
            assert_eq!(
                move_exports(&edited, "button", &old, &new).unwrap(),
                Exports::Edited(list(&["Kind"])),
                "{line}"
            );
        }
    }

    #[test]
    fn long_exports_wrap() {
        let names: Vec<String> = (0..14)
            .map(|index| format!("Component{index:02}"))
            .collect();
        let text = export_line("a", &names);
        assert!(
            text.lines().count() == 4 && text.lines().all(|line| line.len() <= 100),
            "{text}"
        );
    }
}
