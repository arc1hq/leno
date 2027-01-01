//! Files from a dialog, a drop or the clipboard. Keep a [`FileInput`] in app state and
//! call [`FileInput::bind`] in the view. The app keeps the files and uploads them. Bind
//! the parts with the [`Shown`] it returns.

#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leno::pattern::files;
use rune::{
    Chord, ClipboardContent, El, FileDialogOptions, FileHandle, Key, KeyEvent, LiveRegion, Mods, Tx,
};

pub use leno::pattern::files::{File, Fit, Reason, Rules, format_size};

use crate::button::{self, Status};
use crate::errand;

/// A file the rules refuse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub name: String,
    pub reason: Reason,
    /// The reason in English, with the limit it broke.
    pub words: String,
}

/// What came of one dialog, drop or paste.
#[derive(Clone, Debug, Default)]
pub struct Chosen {
    /// Without [`Rules::multiple`] this is at most one file, which replaces the old one.
    pub files: Vec<FileHandle>,
    /// Show why in an error or a toast, which also tells a screen reader.
    pub refused: Vec<Refused>,
}

/// What a file input shows now.
#[derive(Clone, Debug, Default)]
pub struct Options<'a> {
    pub rules: Rules,
    /// One key for each file the app holds, in order. Keys are unique.
    pub files: &'a [String],
    pub disabled: bool,
    /// The key that gets focus when the last file is removed, and when a pointer presses
    /// a button of a file. The default is the button that opens the dialog after the
    /// last file, and the pressed button or the next file otherwise.
    pub home: Option<&'a str>,
}

/// What the view found out and only a handler can do.
#[derive(Debug, Default)]
struct Errand {
    focus: Option<String>,
    say: Option<String>,
}

#[derive(Debug)]
struct State {
    key: String,
    rules: RefCell<Rules>,
    files: RefCell<Vec<String>>,
    /// The files with a button that removes them.
    removable: RefCell<Vec<String>>,
    home: RefCell<Option<String>>,
    disabled: Cell<bool>,
    /// The file that contains focus.
    holding: RefCell<Option<String>>,
    /// Whether the files over the area fit.
    over: Cell<Option<Fit>>,
    /// Files to announce in the next view, which shows whether the app took them.
    offered: RefCell<Vec<String>>,
    errand: RefCell<Errand>,
    errands: Cell<usize>,
}

/// The focus and the drag of one file input. Clones share the same input.
#[derive(Clone, Debug)]
pub struct FileInput(Rc<State>);

type Send<S> = Rc<dyn Fn(&mut S, Chosen, &mut Tx)>;

/// The size of a file. A folder has a length too, which says nothing about its files.
fn size(file: &FileHandle) -> Option<u64> {
    let folder = file.path().is_some_and(std::path::Path::is_dir);
    if folder { None } else { file.size() }
}

fn described(files: &[FileHandle]) -> Vec<File<'_>> {
    files
        .iter()
        .map(|file| File {
            name: file.name(),
            size: size(file),
            media_type: file.mime().unwrap_or_default(),
        })
        .collect()
}

impl FileInput {
    /// `key` must be unique in the window.
    pub fn new(key: impl Into<String>) -> Self {
        Self(Rc::new(State {
            key: key.into(),
            rules: RefCell::default(),
            files: RefCell::default(),
            removable: RefCell::default(),
            home: RefCell::default(),
            disabled: Cell::default(),
            holding: RefCell::default(),
            over: Cell::default(),
            offered: RefCell::default(),
            errand: RefCell::default(),
            errands: Cell::default(),
        }))
    }

    /// Whether the files being dragged over the area fit. `None` without a drag.
    ///
    /// A browser tells the files only when they are dropped: until then they all fit.
    pub fn dragged(&self) -> Option<Fit> {
        self.0.over.get()
    }

    pub fn key(&self) -> &str {
        &self.0.key
    }

    /// The key of the button that opens the dialog, to move focus to it.
    pub fn choose_key(&self) -> String {
        format!("{}-choose", self.0.key)
    }

    /// The key of the button that removes a file.
    pub fn remove_key(&self, file: &str) -> String {
        format!("{}-remove-{file}", self.0.key)
    }

    /// Take what the app shows now. `on_choose` gets the files that fit and the ones
    /// that do not. A dialog closed without a choice calls nothing.
    pub fn bind<S: 'static>(
        &self,
        options: Options<'_>,
        on_choose: impl Fn(&mut S, Chosen, &mut Tx) + 'static,
    ) -> Shown<S> {
        let state = &self.0;
        state.rules.replace(options.rules);
        state.disabled.set(options.disabled);
        if options.disabled {
            state.over.take();
        }
        self.keep_files(options.files, options.home);
        state.home.replace(options.home.map(ToOwned::to_owned));
        Shown {
            input: self.clone(),
            send: Rc::new(on_choose),
        }
    }

    /// Focus in a removed file goes to its neighbor.
    fn keep_files(&self, files: &[String], home: Option<&str>) {
        let state = &self.0;
        let before = state.files.replace(files.to_vec());
        let removable = !state.removable.take().is_empty();
        let mut holding = state.holding.borrow_mut();
        let lost = holding.take_if(|key| !files.contains(key));
        let focus = lost.map(|lost| {
            let at = before.iter().position(|key| *key == lost);
            let next = at.and_then(|at| files.get(at)).or(files.last());
            match next.filter(|_| removable) {
                Some(key) => self.remove_key(key),
                None => home.map_or_else(|| self.choose_key(), ToOwned::to_owned),
            }
        });
        let took = files.len() > before.len() || before.iter().any(|key| !files.contains(key));
        let say = self.words(took);
        if focus.is_some() || say.is_some() {
            state.errands.set(state.errands.get() + 1);
            state.errand.replace(Errand { focus, say });
        }
    }

    /// Someone who writes with files beside the text presses a button and writes on.
    fn goes_home(&self, tx: &mut Tx) -> bool {
        let home = self.0.home.borrow().clone();
        let Some(home) = home.filter(|_| tx.press_clicks() > 0) else {
            return false;
        };
        self.0.holding.take();
        tx.focus(home, tx.focus_visible());
        true
    }

    fn words(&self, took: bool) -> Option<String> {
        match self.0.offered.take().as_slice() {
            [name] if took => Some(format!("{name} added")),
            files @ [_, _, ..] if took => Some(format!("{} files added", files.len())),
            _ => None,
        }
    }

    fn fit(&self, tx: &Tx) -> Fit {
        let Some(paths) = tx.drag_paths() else {
            return Fit::All;
        };
        let files: Vec<_> = paths.iter().map(FileHandle::from_path).collect();
        let held = self.0.files.borrow().len();
        self.0.rules.borrow().fit(&described(&files), held)
    }

    /// Split what came in by the rules the app has now.
    fn sort(&self, files: Vec<FileHandle>) -> Chosen {
        let rules = self.0.rules.borrow();
        let checked = rules.check(&described(&files), self.0.files.borrow().len());
        let mut chosen = Chosen::default();
        for (file, checked) in files.into_iter().zip(checked) {
            match checked {
                Ok(()) => chosen.files.push(file),
                Err(reason) => chosen.refused.push(Refused {
                    name: file.name().to_owned(),
                    reason,
                    words: rules.explain(reason),
                }),
            }
        }
        chosen
    }

    /// A system dialog filters by extension, so a type without a known one turns the
    /// filter off.
    fn dialog(&self) -> FileDialogOptions {
        let rules = self.0.rules.borrow();
        let types = rules.accepted_types();
        let mut filter = Vec::new();
        for accepted in types {
            let known = files::extensions(accepted);
            if known.is_empty() {
                return FileDialogOptions::new();
            }
            if !accepted.starts_with('.') {
                filter.push(accepted.as_str());
            }
            filter.extend(known);
        }
        if filter.is_empty() {
            return FileDialogOptions::new();
        }
        FileDialogOptions::new().filter("Accepted files", &filter)
    }
}

/// The bindings for one view.
#[must_use]
pub struct Shown<S> {
    input: FileInput,
    send: Send<S>,
}

impl<S> Clone for Shown<S> {
    fn clone(&self) -> Self {
        Self {
            input: self.input.clone(),
            send: self.send.clone(),
        }
    }
}

impl<S: 'static> Shown<S> {
    /// Bind the element around everything else. Give it the name of the field. It takes
    /// pasted files while focus is inside.
    pub fn field(&self, element: El) -> El {
        let (keys, input) = (self.clone(), self.input.clone());
        let state = &self.input.0;
        element
            .key(state.key.clone())
            .role("group")
            .on_key(move |_: &mut S, event, tx| keys.paste(event, tx))
            .child(errand::run(&state.key, state.errands.get(), move |tx| {
                let Errand { focus, say } = input.0.errand.take();
                if let Some(key) = focus {
                    tx.focus(key, tx.focus_visible());
                }
                if let Some(words) = say {
                    tx.announce(words, LiveRegion::Polite);
                }
            }))
    }

    /// Bind the element that takes drops. A click opens the dialog, as the button from
    /// [`Shown::choose`] inside it does.
    pub fn area(&self, element: El) -> El {
        if self.input.0.disabled.get() {
            return element;
        }
        let clicks = self.clone();
        self.drops(element)
            // The button is the one for the keyboard.
            .focusable(false)
            .on_press(move |_: &mut S, tx: &mut Tx| clicks.browse(tx))
    }

    /// Bind an element that takes drops and keeps its presses, such as the box around a
    /// text field.
    pub fn drops(&self, element: El) -> El {
        if self.input.0.disabled.get() {
            return element;
        }
        let (over, drops) = (self.input.clone(), self.clone());
        element
            .on_drop_hover(move |_: &mut S, inside, tx| {
                over.0.over.set(inside.then(|| over.fit(tx)));
            })
            .on_drop_file_handles(move |s: &mut S, files, tx| {
                drops.input.0.over.take();
                drops.offer(s, files.to_vec(), tx);
            })
    }

    /// Bind a `text_input` inside [`Shown::field`]. Copied files come here instead of
    /// into the text, and so does an image without text. It takes the place of another
    /// `on_input_paste`.
    pub fn text(&self, element: El) -> El {
        if self.input.0.disabled.get() {
            return element;
        }
        let shown = self.clone();
        element.on_input_paste(move |s: &mut S, content, tx| {
            let files = if content.files().is_empty() && !content.text().is_empty() {
                Vec::new()
            } else {
                pasted(content)
            };
            let takes = !files.is_empty();
            if takes {
                shown.offer(s, files, tx);
            }
            takes
        })
    }

    /// Bind the button that opens the dialog. Give it an accessible name.
    pub fn choose(&self, element: El) -> El {
        let shown = self.clone();
        let element = element.key(self.input.choose_key());
        button::bind(element, self.status(), move |_: &mut S, tx| {
            shown.browse(tx);
        })
    }

    /// Bind the element around the files. Give it an accessible name.
    pub fn list(&self, element: El) -> El {
        element.role("list")
    }

    /// Bind one file of [`Options::files`]. Give it the name of the file. Delete and
    /// Backspace remove it while focus is inside.
    pub fn item(
        &self,
        element: El,
        key: &str,
        on_remove: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        let (input, file) = (self.input.clone(), key.to_owned());
        let element = element
            .key(self.item_key(key))
            .role("listitem")
            .on_focus_within_change(move |_: &mut S, inside, tx| {
                let mut holding = input.0.holding.borrow_mut();
                if inside {
                    *holding = Some(file.clone());
                } else {
                    holding.take_if(|key| *key == file);
                }
                tx.live_only();
            });
        if self.input.0.disabled.get() {
            return element;
        }
        element.on_key(move |s: &mut S, event, tx| {
            let removes = matches!(event.key, Key::Delete | Key::Backspace);
            let removes = removes && event.mods == Mods::NONE;
            if removes && !tx.key_repeat() {
                on_remove(s, tx);
            }
            removes
        })
    }

    /// Bind the button that removes a file. Name it after the file.
    pub fn remove(
        &self,
        element: El,
        key: &str,
        on_remove: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        let element = element.key(self.input.remove_key(key));
        let removable = &self.input.0.removable;
        removable.borrow_mut().push(key.to_owned());
        let input = self.input.clone();
        button::bind(element, self.status(), move |s: &mut S, tx| {
            input.goes_home(tx);
            on_remove(s, tx);
        })
    }

    /// Bind the button that tries a failed file again. Name it after the file. It may go
    /// away when pressed: focus moves to the button that removes the file, or
    /// without one to where it goes after the last file.
    pub fn retry(
        &self,
        element: El,
        key: &str,
        on_retry: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        let (item, file) = (self.item_key(key), key.to_owned());
        let element = element.key(format!("{}-retry-{key}", self.input.0.key));
        let input = self.input.clone();
        button::bind(element, self.status(), move |s: &mut S, tx| {
            if !input.goes_home(tx) && tx.focus_within(&item) {
                let state = &input.0;
                let key = if state.removable.borrow().contains(&file) {
                    input.remove_key(&file)
                } else {
                    let home = state.home.borrow().clone();
                    home.unwrap_or_else(|| input.choose_key())
                };
                tx.focus(key, tx.focus_visible());
            }
            on_retry(s, tx);
        })
    }

    fn item_key(&self, file: &str) -> String {
        format!("{}-file-{file}", self.input.0.key)
    }

    fn status(&self) -> Status {
        if self.input.0.disabled.get() {
            Status::Disabled
        } else {
            Status::Enabled
        }
    }

    fn browse(&self, tx: &mut Tx) {
        let (options, shown) = (self.input.dialog(), self.clone());
        // No dialog, or one closed without a choice, leaves everything as it was.
        if self.input.0.rules.borrow().is_multiple() {
            tx.pick_files(options, move |s: &mut S, answer, tx| {
                shown.offer(s, answer.ok().flatten().unwrap_or_default(), tx);
            });
        } else {
            tx.pick_file(options, move |s: &mut S, answer, tx| {
                shown.offer(s, answer.ok().flatten().into_iter().collect(), tx);
            });
        }
        tx.live_only();
    }

    fn paste(&self, event: &KeyEvent, tx: &mut Tx) -> bool {
        let paste = Chord::parse("mod+v").is_ok_and(|paste| paste.matches_tx(event, tx));
        if paste && !self.input.0.disabled.get() {
            let shown = self.clone();
            tx.read_clipboard(move |s: &mut S, content, tx| shown.offer(s, pasted(content), tx));
            tx.live_only();
        }
        paste
    }

    fn offer(&self, s: &mut S, files: Vec<FileHandle>, tx: &mut Tx) {
        // A dialog can stay open while the input is disabled.
        if files.is_empty() || self.input.0.disabled.get() {
            tx.live_only();
            return;
        }
        let chosen = self.input.sort(files);
        let names = chosen.files.iter().map(|file| file.name().to_owned());
        self.input.0.offered.replace(names.collect());
        (self.send)(s, chosen, tx);
    }
}

/// The files on the clipboard, or else its image. A copied file often brings its icon along.
fn pasted(content: &ClipboardContent) -> Vec<FileHandle> {
    if !content.files().is_empty() {
        return content.files().iter().map(FileHandle::from_path).collect();
    }
    let image = content.image().map(|image| {
        FileHandle::from_bytes("Pasted image.png", image.png().to_vec()).with_mime("image/png")
    });
    image.into_iter().collect()
}
