//! Writes a plan: stage everything, check that nothing moved, rename, undo on an error.
//! A marker file stands beside `Cargo.toml` while files are renamed. If a run is cut off,
//! the next one finds it, names the files and changes nothing.

use std::path::{Component, Path, PathBuf};
use std::{fs, io};

use crate::failure::{Failure, Result, plain};
use crate::plan::Write;

pub const MARKER: &str = ".leno-unfinished";
/// The code when a path is taken by one in other letters.
pub const LETTER_CASE: &str = "letter_case";

/// `path` must be plain. No existing part of it below `root` may be a link, or differ from
/// what is there only by letter case, which macOS and Windows treat as the same file.
pub fn safe(root: &Path, path: &str) -> Result<PathBuf> {
    let relative = Path::new(path);
    let refuse = |why: String| Failure::new("unsafe_path", plain(&why));
    let normal = |part: Component| matches!(part, Component::Normal(_));
    if path.is_empty() || path.contains('\\') || !relative.components().all(normal) {
        return Err(refuse(format!(
            "`{path}` is not a path inside this package"
        )));
    }
    let mut at = root.to_owned();
    for part in relative.components() {
        let name = part.as_os_str();
        for entry in fs::read_dir(&at).into_iter().flatten().flatten() {
            let found = entry.file_name();
            let same =
                found.to_string_lossy().to_lowercase() == name.to_string_lossy().to_lowercase();
            if same && found != name {
                let why = format!(
                    "{} exists, and `{path}` differs from it only in letter case",
                    at.join(found).display()
                );
                return Err(Failure::new(LETTER_CASE, plain(&why)));
            }
        }
        at.push(name);
        if fs::symlink_metadata(&at).is_ok_and(|meta| meta.file_type().is_symlink()) {
            return Err(refuse(format!(
                "{} is a link. Leno does not write through links",
                at.display()
            )));
        }
    }
    Ok(at)
}

/// `None`: there is no such file.
pub fn read(root: &Path, path: &str) -> Result<Option<Vec<u8>>> {
    let full = safe(root, path)?;
    contents(&full).map_err(|error| {
        Failure::new(
            "cannot_read",
            format!("cannot read {}: {error}", full.display()),
        )
    })
}

fn contents(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Before the name of each file in the marker, right before it is changed.
const BEGUN: &str = "writing ";

/// Stops when an earlier run was cut off. The hints never tell to reset a file: it may hold
/// work that Git has no copy of.
pub fn unfinished(package: &Path) -> Result<()> {
    let Ok(Some(text)) = contents(&package.join(MARKER)) else {
        return Ok(());
    };
    let text = plain(&String::from_utf8_lossy(&text));
    let begun: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix(BEGUN))
        .collect();
    let failure = Failure::new(
        "unfinished_run",
        "an earlier leno run was cut off, or another one is writing now",
    );
    if begun.is_empty() {
        return Err(failure
            .hint("If it was cut off, it had changed nothing yet")
            .hint(format!(
                "Delete {MARKER} and any files named .*.leno-*, then run leno again"
            )));
    }
    let mut hints = vec!["It had begun to change these files:".to_owned()];
    hints.extend(
        text.lines()
            .filter(|line| {
                begun
                    .iter()
                    .any(|path| line.ends_with(&format!("  {path}")))
            })
            .map(|line| format!("  {line}")),
    );
    hints.extend([
        "See what it did:  git diff, and git status for new files".to_owned(),
        "Your own changes may be in the same files. Look before you reset one".to_owned(),
        format!("Then delete {MARKER} and any files named .*.leno-*, and run leno again"),
    ]);
    Err(Failure { hints, ..failure })
}

/// Undoes itself unless `keep` is called.
struct Undo<'a> {
    package: &'a Path,
    folders: Vec<PathBuf>,
    staged: Vec<Option<PathBuf>>,
    written: Vec<(PathBuf, &'a Write)>,
    marker: Option<fs::File>,
}

pub fn apply(package: &Path, writes: &[Write]) -> Result<()> {
    apply_until(package, writes, None)
}

/// `cut` stops after that many renames and leaves everything as a killed process would.
fn apply_until(package: &Path, writes: &[Write], cut: Option<usize>) -> Result<()> {
    if writes.is_empty() {
        return Ok(());
    }
    let mut undo = Undo {
        package,
        folders: Vec::new(),
        staged: Vec::new(),
        written: Vec::new(),
        marker: None,
    };
    let result = undo.run(writes, cut);
    if result.is_err() && !undo.revert() {
        return result.map_err(|error| {
            error.hint(format!(
                "Some files could not be put back. They are listed in {MARKER}"
            ))
        });
    }
    result
}

impl<'a> Undo<'a> {
    fn run(&mut self, writes: &'a [Write], cut: Option<usize>) -> Result<()> {
        self.mark(writes)?;
        for write in writes {
            let path = safe(&write.root, &write.path)?;
            self.folders(&path).map_err(|error| failed(&path, &error))?;
            let staged = match &write.after {
                Some(bytes) => Some(stage(&path, bytes).map_err(|error| failed(&path, &error))?),
                None => None,
            };
            self.staged.push(staged);
        }
        for write in writes {
            if read(&write.root, &write.path)? != write.before {
                return Err(Failure::new(
                    "changed_meanwhile",
                    format!(
                        "{} changed while leno was working. Nothing was written",
                        write.shown
                    ),
                )
                .hint("Run the command again"));
            }
        }
        for (index, write) in writes.iter().enumerate() {
            if cut == Some(index) {
                return Ok(());
            }
            let path = safe(&write.root, &write.path)?;
            self.begin(write, index == 0)
                .map_err(|error| failed(&path, &error))?;
            let done = match self.staged.get(index).and_then(Option::as_ref) {
                Some(staged) => rename(staged, &path),
                None => fs::remove_file(&path),
            };
            done.map_err(|error| failed(&path, &error))?;
            self.written.push((path, write));
        }
        // Everything is in place. A marker that cannot be deleted must not undo it.
        let _ = fs::remove_file(self.package.join(MARKER));
        Ok(())
    }

    fn folders(&mut self, path: &Path) -> io::Result<()> {
        let missing: Vec<_> = path
            .ancestors()
            .skip(1)
            .take_while(|folder| !folder.exists())
            .collect();
        for folder in missing.into_iter().rev() {
            fs::create_dir(folder)?;
            self.folders.push(folder.to_owned());
        }
        Ok(())
    }

    /// `create_new` also keeps out a second leno.
    fn mark(&mut self, writes: &[Write]) -> Result<()> {
        use io::Write as _;
        let path = self.package.join(MARKER);
        let mut list = String::new();
        for write in writes {
            let verb = match (&write.before, &write.after) {
                (None, _) => "create",
                (_, None) => "delete",
                (Some(_), Some(_)) => "edit  ",
            };
            list += &[verb, "  ", &write.shown, "\n"].concat();
        }
        let mut file = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                return unfinished(self.package);
            }
            Err(error) => return Err(failed(&path, &error)),
        };
        let written = file
            .write_all(list.as_bytes())
            .and_then(|()| file.sync_all());
        self.marker = Some(file);
        written.map_err(|error| failed(&path, &error))
    }

    /// Says so in the marker before a file changes. The first line must also survive a power cut.
    fn begin(&mut self, write: &Write, first: bool) -> io::Result<()> {
        use io::Write as _;
        let Some(marker) = &mut self.marker else {
            return Ok(());
        };
        marker.write_all([BEGUN, &write.shown, "\n"].concat().as_bytes())?;
        if first { marker.sync_all() } else { Ok(()) }
    }

    /// False when a file could not be put back.
    fn revert(&self) -> bool {
        for staged in self.staged.iter().skip(self.written.len()).flatten() {
            let _ = fs::remove_file(staged);
        }
        let mut clean = true;
        for (path, write) in self.written.iter().rev() {
            let back = match &write.before {
                Some(bytes) => stage(path, bytes).and_then(|staged| rename(&staged, path)),
                None => fs::remove_file(path),
            };
            clean &= back.is_ok();
        }
        for folder in self.folders.iter().rev() {
            let _ = fs::remove_dir(folder);
        }
        // Left behind when a file could not be put back, so that the next run says so.
        if self.marker.is_some() && clean {
            let _ = fs::remove_file(self.package.join(MARKER));
        }
        clean
    }
}

fn failed(path: &Path, error: &io::Error) -> Failure {
    Failure::new(
        "cannot_write",
        format!("cannot write {}: {error}", path.display()),
    )
}

/// Beside its target, with normal permissions or those the target has.
fn stage(path: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    use io::Write as _;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let staged = path.with_file_name(format!(".{name}.leno-{}", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&staged)?;
    let written = (|| {
        file.write_all(bytes)?;
        if let Ok(meta) = fs::metadata(path) {
            file.set_permissions(meta.permissions())?;
        }
        file.sync_all()
    })();
    if let Err(error) = written {
        let _ = fs::remove_file(&staged);
        return Err(error);
    }
    Ok(staged)
}

/// Editors on Windows hold files open for a moment.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let mut tries = if cfg!(windows) { 5 } else { 0 };
    loop {
        match fs::rename(from, to) {
            Err(error) if tries > 0 && error.kind() == io::ErrorKind::PermissionDenied => {
                tries -= 1;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            done => return done,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test::folder;

    fn write(root: &Path, path: &str, before: Option<&str>, after: Option<&str>) -> Write {
        Write {
            root: root.to_owned(),
            path: path.to_owned(),
            shown: path.to_owned(),
            before: before.map(|text| text.as_bytes().to_vec()),
            after: after.map(|text| text.as_bytes().to_vec()),
        }
    }

    fn count(folder: &Path) -> usize {
        fs::read_dir(folder).unwrap().count()
    }

    #[test]
    fn an_error_puts_everything_back() {
        let dir = folder("undo");
        fs::write(dir.join("a.rs"), "old").unwrap();
        // The last write cannot land: a folder stands in its place.
        fs::create_dir(dir.join("leno.lock")).unwrap();
        let writes = [
            write(&dir, "a.rs", Some("old"), Some("new")),
            write(&dir, "src/ui/b.rs", None, Some("b")),
            write(&dir, "leno.lock", None, Some("l")),
        ];
        // Windows refuses one step earlier, when the new file takes over the permissions.
        let code = apply(&dir, &writes).unwrap_err().code;
        assert!(["cannot_read", "cannot_write"].contains(&code), "{code}");
        assert_eq!(fs::read_to_string(dir.join("a.rs")).unwrap(), "old");
        assert_eq!(count(&dir), 2);
    }

    #[cfg(unix)]
    #[test]
    fn an_error_between_renames_puts_everything_back() {
        use std::os::unix::fs::PermissionsExt;
        let dir = folder("undo-rename");
        fs::write(dir.join("a.rs"), "old").unwrap();
        fs::create_dir(dir.join("closed")).unwrap();
        fs::write(dir.join("closed/gone.rs"), "x").unwrap();
        // Deleting needs no staging, so this fails only after the first rename.
        fs::set_permissions(dir.join("closed"), fs::Permissions::from_mode(0o555)).unwrap();
        let writes = [
            write(&dir, "a.rs", Some("old"), Some("new")),
            write(&dir, "b.rs", None, Some("b")),
            write(&dir, "closed/gone.rs", Some("x"), None),
        ];
        let error = apply(&dir, &writes).unwrap_err();
        fs::set_permissions(dir.join("closed"), fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(error.code, "cannot_write");
        assert_eq!(fs::read_to_string(dir.join("a.rs")).unwrap(), "old");
        assert_eq!(count(&dir), 2);
    }

    #[test]
    fn a_change_since_planning_stops_it() {
        let dir = folder("moved");
        fs::write(dir.join("a.rs"), "mine").unwrap();
        let writes = [
            write(&dir, "b.rs", None, Some("b")),
            write(&dir, "a.rs", Some("old"), Some("new")),
        ];
        assert_eq!(apply(&dir, &writes).unwrap_err().code, "changed_meanwhile");
        assert_eq!(fs::read_to_string(dir.join("a.rs")).unwrap(), "mine");
        assert_eq!(count(&dir), 1);
    }

    #[test]
    fn a_cut_off_run_is_named_and_never_finished() {
        let dir = folder("cut");
        fs::write(dir.join("a.rs"), "old").unwrap();
        fs::write(dir.join("b.rs"), "old").unwrap();
        let writes = [
            write(&dir, "a.rs", Some("old"), Some("new")),
            write(&dir, "b.rs", Some("old"), Some("new")),
        ];
        apply_until(&dir, &writes, Some(1)).unwrap();
        fs::write(dir.join("b.rs"), "three days of work").unwrap();
        let hints = unfinished(&dir).unwrap_err().hints.join("\n");
        assert!(hints.contains("  edit    a.rs"), "{hints}");
        assert!(hints.contains("git diff"), "{hints}");
        assert!(
            !hints.contains("b.rs") && !hints.contains("checkout"),
            "{hints}"
        );
        assert_eq!(apply(&dir, &writes).unwrap_err().code, "unfinished_run");
        assert_eq!(
            fs::read_to_string(dir.join("b.rs")).unwrap(),
            "three days of work"
        );
    }

    #[test]
    fn a_run_cut_off_before_its_first_change_says_so() {
        let dir = folder("cut-early");
        fs::write(dir.join("a.rs"), "old").unwrap();
        apply_until(
            &dir,
            &[write(&dir, "a.rs", Some("old"), Some("new"))],
            Some(0),
        )
        .unwrap();
        let hints = unfinished(&dir).unwrap_err().hints.join("\n");
        assert!(hints.contains("changed nothing"), "{hints}");
        assert!(!hints.contains("a.rs"), "{hints}");
    }

    #[cfg(unix)]
    #[test]
    fn nothing_leads_out_of_the_folder() {
        let (dir, out) = (folder("safe"), folder("outside"));
        std::os::unix::fs::symlink(&out, dir.join("link")).unwrap();
        fs::write(dir.join("Button.rs"), "").unwrap();
        assert!(safe(&dir, "ui/select.rs").is_ok());
        for bad in [
            "../x.rs",
            "/etc/x",
            "link/x.rs",
            "link",
            "button.rs",
            "",
            "ui/../../x",
            "./x",
            "a\\b",
        ] {
            assert!(safe(&dir, bad).is_err(), "{bad}");
        }
        assert!(apply(&dir, &[write(&dir, "link/x.rs", None, Some("x"))]).is_err());
        assert_eq!(count(&out), 0);
    }

    #[cfg(unix)]
    #[test]
    fn permissions_stay_and_new_files_are_normal() {
        use std::os::unix::fs::PermissionsExt;
        let dir = folder("mode");
        fs::write(dir.join("a"), "1").unwrap();
        fs::set_permissions(dir.join("a"), fs::Permissions::from_mode(0o755)).unwrap();
        apply(
            &dir,
            &[
                write(&dir, "a", Some("1"), Some("2")),
                write(&dir, "n", None, Some("2")),
            ],
        )
        .unwrap();
        let mode = |name: &str| fs::metadata(dir.join(name)).unwrap().permissions().mode();
        assert_eq!(mode("a") & 0o777, 0o755);
        assert_ne!(mode("n") & 0o044, 0);
    }
}
