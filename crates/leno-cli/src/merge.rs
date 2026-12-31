//! Three-way merge of one copied file. Knows about rustfmt and line endings.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use similar::{ConflictStyle, TextMerge};

#[derive(Debug, PartialEq, Eq)]
pub enum Merged {
    /// The user never changed it, or only its format.
    Replaced(String),
    /// Nothing new, or the change is there already.
    Unchanged,
    Clean(String),
    /// The lines where the conflicts start.
    Conflict(String, Vec<usize>),
}

/// The names in the conflict marks.
#[derive(Clone, Copy)]
pub struct Labels<'a> {
    pub base: &'a str,
    pub theirs: &'a str,
}

/// Through stdin, so that rustfmt finds the user's `rustfmt.toml` above `dir`.
/// `None`: there is no rustfmt, or the text does not parse.
fn rustfmt(text: &str, dir: &Path) -> Option<String> {
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2024", "--emit", "stdout"])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take()?;
    let owned = text.to_owned();
    let writer = std::thread::spawn(move || stdin.write_all(owned.as_bytes()));
    let output = child.wait_with_output().ok()?;
    writer.join().ok()?.ok()?;
    if output.status.success() {
        String::from_utf8(output.stdout).ok()
    } else {
        None
    }
}

pub fn has_marks(text: &str) -> bool {
    let line = |mark: &str| text.lines().any(|line| line.starts_with(mark));
    line("<<<<<<< ") && line(">>>>>>> ")
}

pub fn three_way(
    base: &str,
    local: &str,
    theirs: &str,
    dir: Option<&Path>,
    labels: Labels,
) -> Merged {
    let windows = local.contains("\r\n");
    let back = |text: String| {
        if windows {
            text.replace('\n', "\r\n")
        } else {
            text
        }
    };
    match unix(base, &local.replace("\r\n", "\n"), theirs, dir, labels) {
        Merged::Replaced(text) => Merged::Replaced(back(text)),
        Merged::Clean(text) => Merged::Clean(back(text)),
        Merged::Conflict(text, lines) => Merged::Conflict(back(text), lines),
        Merged::Unchanged => Merged::Unchanged,
    }
}

/// Both originals in the user's own format, if their file is in it.
fn formatted(
    base: &str,
    local: &str,
    theirs: &str,
    dir: Option<&Path>,
) -> Option<(String, String)> {
    let dir = dir?;
    if rustfmt(local, dir)? != local {
        return None;
    }
    Some((rustfmt(base, dir)?, rustfmt(theirs, dir)?))
}

fn unix(base: &str, local: &str, theirs: &str, dir: Option<&Path>, labels: Labels) -> Merged {
    if local == theirs || base == theirs {
        return Merged::Unchanged;
    }
    if local == base {
        return Merged::Replaced(theirs.to_owned());
    }
    let (base, theirs) =
        formatted(base, local, theirs, dir).unwrap_or_else(|| (base.to_owned(), theirs.to_owned()));
    if local == theirs {
        return Merged::Unchanged;
    }
    if local == base {
        return Merged::Replaced(theirs);
    }
    let mut merge = TextMerge::from_lines(base.as_str(), local, theirs.as_str());
    merge
        .conflict_style(ConflictStyle::Diff3)
        .labels(labels.base, "yours", labels.theirs);
    let conflicts = merge.conflict_count();
    let text = merge.to_string();
    if conflicts > 0 {
        let starts = text
            .lines()
            .enumerate()
            .filter(|(_, line)| line.starts_with("<<<<<<< yours"));
        let lines = starts.map(|(index, _)| index + 1).collect();
        Merged::Conflict(text, lines)
    } else if text == local {
        Merged::Unchanged
    } else {
        Merged::Clean(text)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::test::folder;

    const LABELS: Labels = Labels {
        base: "button 0.1.0",
        theirs: "button 0.2.0",
    };
    const BASE: &str =
        "pub fn a() {\n    let height = 28;\n    draw(height);\n}\n\npub fn b() {\n    old();\n}\n";

    fn merge(local: &str, theirs: &str, dir: Option<&Path>) -> Merged {
        three_way(BASE, local, theirs, dir, LABELS)
    }

    #[test]
    fn separate_edits_merge_and_a_second_run_does_nothing() {
        let new = BASE.replace("old()", "new()");
        assert_eq!(merge(BASE, &new, None), Merged::Replaced(new.clone()));
        let Merged::Clean(text) = merge(&BASE.replace("28", "26"), &new, None) else {
            panic!()
        };
        assert!(text.contains("26") && text.contains("new()"));
        assert_eq!(merge(&text, &new, None), Merged::Unchanged);
    }

    #[test]
    fn a_conflict_shows_all_three() {
        let merged = merge(&BASE.replace("28", "26"), &BASE.replace("28", "32"), None);
        let Merged::Conflict(text, lines) = merged else {
            panic!()
        };
        assert_eq!(lines, [2]);
        assert!(text.contains("<<<<<<< yours\n    let height = 26;\n||||||| button 0.1.0\n    let height = 28;\n=======\n    let height = 32;\n>>>>>>> button 0.2.0\n"));
        assert!(has_marks(&text));
    }

    #[test]
    fn the_users_format_is_not_an_edit() {
        let dir = folder("fmt");
        fs::write(dir.join("rustfmt.toml"), "hard_tabs = true\n").unwrap();
        let new = BASE.replace("old()", "new()");
        let mine = rustfmt(BASE, &dir).unwrap();
        assert_ne!(mine, BASE);
        assert_eq!(
            merge(&mine, &new, Some(&dir)),
            Merged::Replaced(rustfmt(&new, &dir).unwrap())
        );
        let edited = mine.replace("28", "26");
        assert!(
            matches!(merge(&edited, &new, Some(&dir)), Merged::Clean(text) if text.contains("\tlet height = 26;") && text.contains("\tnew();"))
        );
    }

    #[test]
    fn windows_line_endings_stay() {
        let mine = BASE.replace("28", "26").replace('\n', "\r\n");
        let Merged::Clean(text) = merge(&mine, &BASE.replace("old()", "new()"), None) else {
            panic!()
        };
        assert!(!text.replace("\r\n", "").contains('\n'));
        assert_eq!(
            merge(&BASE.replace('\n', "\r\n"), "x\n", None),
            Merged::Replaced("x\r\n".to_owned())
        );
    }
}
