//! Files from a dialog, a drop or the clipboard. Keep a [`FileInput`] in the
//! view and call [`FileInput::bind`] on every render. The app keeps the files and
//! uploads them. Bind the parts with the [`Shown`] it returns.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    path::PathBuf,
    rc::Rc,
    sync::Arc,
};

use gpui::{
    App, ClickEvent, ClipboardEntry, Div, DragMoveEvent, ExternalPaths, FocusHandle, Image,
    KeyDownEvent, PathPromptOptions, Role, SharedString, Stateful, Window, accesskit::Live, div,
    prelude::*,
};
pub use leno::pattern::files::{File, Fit, Reason, Rules, format_size};

use crate::{Status, choices};

/// Where the contents of a file are.
#[derive(Clone, Debug)]
pub enum Source {
    Path(PathBuf),
    /// A pasted image that is in no file.
    Image(Arc<Image>),
}

/// A file someone chose.
#[derive(Clone, Debug)]
pub struct Picked {
    pub name: SharedString,
    /// In bytes.
    pub size: u64,
    pub source: Source,
}

/// A file the rules refuse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub name: SharedString,
    pub reason: Reason,
    /// The reason in English, with the limit it broke.
    pub words: SharedString,
}

/// What came of one dialog, drop or paste.
#[derive(Clone, Debug, Default)]
pub struct Chosen {
    /// Without [`Rules::multiple`] this is at most one file, which replaces the old one.
    pub files: Vec<Picked>,
    /// Show why in an error or a toast, which also tells a screen reader.
    pub refused: Vec<Refused>,
}

/// What a file input shows now.
#[derive(Clone, Debug, Default)]
pub struct Options<'a> {
    pub rules: Rules,
    /// One key for each file the app holds, in order. Keys are unique.
    pub files: &'a [SharedString],
    pub disabled: bool,
    /// Gets focus when the last file is removed, and when a pointer presses a button of
    /// a file. The default is the button that opens the dialog after the last file, and
    /// the pressed button or the next file otherwise.
    pub home: Option<FocusHandle>,
}

#[derive(Clone)]
struct Row {
    key: SharedString,
    /// Groups the focus in the row.
    scope: FocusHandle,
    remove: FocusHandle,
}

struct State {
    rules: RefCell<Rules>,
    rows: RefCell<Vec<Row>>,
    /// The files with a button that removes them.
    removable: RefCell<Vec<SharedString>>,
    home: RefCell<Option<FocusHandle>>,
    disabled: Cell<bool>,
    choose: FocusHandle,
    /// Whether the files over the area fit.
    over: Cell<Option<Fit>>,
    /// Files to announce at the next render, which shows whether the app took them.
    offered: RefCell<Vec<SharedString>>,
    said: RefCell<(usize, Option<SharedString>)>,
}

/// A clonable handle to the focus and the drag of one file input.
#[derive(Clone)]
pub struct FileInput(Rc<State>);

type Send = Rc<dyn Fn(&Chosen, &mut Window, &mut App)>;

/// A file or a pasted image before the rules see it.
struct Found {
    name: String,
    size: Option<u64>,
    media_type: &'static str,
    source: Source,
}

impl Found {
    fn path(path: &std::path::Path) -> Self {
        let name = path.file_name().unwrap_or(path.as_os_str());
        // A folder has a length too, which says nothing about its files.
        let file = std::fs::metadata(path)
            .ok()
            .filter(std::fs::Metadata::is_file);
        Self {
            name: name.to_string_lossy().into_owned(),
            size: file.map(|file| file.len()),
            media_type: "",
            source: Source::Path(path.to_owned()),
        }
    }

    fn image(image: &Image) -> Self {
        Self {
            name: format!("Pasted image.{}", image.format.extension()),
            size: u64::try_from(image.bytes.len()).ok(),
            media_type: image.format.mime_type(),
            source: Source::Image(Arc::new(image.clone())),
        }
    }

    fn described(&self) -> File<'_> {
        File {
            name: &self.name,
            size: self.size,
            media_type: self.media_type,
        }
    }
}

impl FileInput {
    pub fn new(cx: &App) -> Self {
        Self(Rc::new(State {
            rules: RefCell::default(),
            rows: RefCell::default(),
            removable: RefCell::default(),
            disabled: Cell::default(),
            home: RefCell::default(),
            choose: cx.focus_handle(),
            over: Cell::default(),
            offered: RefCell::default(),
            said: RefCell::default(),
        }))
    }

    /// Whether the files being dragged over the area fit. `None` without a drag.
    pub fn dragged(&self) -> Option<Fit> {
        self.0.over.get()
    }

    /// The focus of the button that opens the dialog.
    pub fn focus_handle(&self) -> FocusHandle {
        self.0.choose.clone()
    }

    /// Take what the app shows now. `on_choose` gets the files that fit and the ones
    /// that do not. A dialog closed without a choice calls nothing.
    pub fn bind(
        &self,
        options: Options<'_>,
        on_choose: impl Fn(&Chosen, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Shown {
        let state = &self.0;
        state.rules.replace(options.rules);
        state.disabled.set(options.disabled);
        // The drag can end in another window, which tells nothing here.
        if options.disabled || !cx.has_active_drag() {
            state.over.take();
        }
        let home = options.home.as_ref().unwrap_or(&state.choose);
        self.keep_rows(options.files, home, window, cx);
        state.home.replace(options.home);
        Shown {
            input: self.clone(),
            send: Rc::new(on_choose),
        }
    }

    /// Keep each file's focus by its key. Focus in a removed row goes to its neighbor.
    fn keep_rows(
        &self,
        files: &[SharedString],
        home: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) {
        let mut before: HashMap<_, _> = self
            .0
            .rows
            .take()
            .into_iter()
            .enumerate()
            .map(|(at, row)| (row.key.clone(), (at, row)))
            .collect();
        let held = before.len();
        let removable = !self.0.removable.take().is_empty();
        let rows: Vec<Row> = files
            .iter()
            .map(|key| match before.remove(key) {
                Some((_, row)) => row,
                None => Row {
                    key: key.clone(),
                    scope: cx.focus_handle(),
                    remove: cx.focus_handle().tab_stop(true),
                },
            })
            .collect();
        let lost = before
            .values()
            .find(|(_, row)| row.scope.contains_focused(window, cx))
            .map(|(at, _)| *at);
        if let Some(at) = lost {
            let next = rows.get(at).or(rows.last()).filter(|_| removable);
            let next = next.map(|row| &row.remove);
            next.unwrap_or(home).focus(window, cx);
        }
        let took = rows.len() > held || !before.is_empty();
        self.announce(took);
        self.0.rows.replace(rows);
    }

    /// Someone who writes with files beside the text presses a button and writes on.
    fn goes_home(&self, event: &ClickEvent, window: &mut Window, cx: &mut App) -> bool {
        let home = self.0.home.borrow().clone();
        let Some(home) = home.filter(|_| !event.is_keyboard()) else {
            return false;
        };
        home.focus(window, cx);
        true
    }

    fn announce(&self, took: bool) {
        let words = match self.0.offered.take().as_slice() {
            [name] if took => format!("{name} added"),
            files @ [_, _, ..] if took => format!("{} files added", files.len()),
            _ => return,
        };
        self.say(words);
    }

    /// Speak at the next render.
    pub(crate) fn say(&self, words: impl Into<SharedString>) {
        self.0
            .said
            .replace_with(|(at, _)| (*at + 1, Some(words.into())));
    }

    fn row(&self, key: &str) -> Option<Row> {
        let rows = self.0.rows.borrow();
        rows.iter().find(|row| row.key == key).cloned()
    }

    fn fit(&self, paths: &ExternalPaths) -> Fit {
        let found: Vec<Found> = paths.paths().iter().map(|path| Found::path(path)).collect();
        let files: Vec<File<'_>> = found.iter().map(Found::described).collect();
        let held = self.0.rows.borrow().len();
        self.0.rules.borrow().fit(&files, held)
    }

    /// Split what came in by the rules the app has now.
    fn sort(&self, found: Vec<Found>) -> Chosen {
        let rules = self.0.rules.borrow();
        let held = self.0.rows.borrow().len();
        let checked = {
            let files: Vec<File<'_>> = found.iter().map(Found::described).collect();
            rules.check(&files, held)
        };
        let mut chosen = Chosen::default();
        for (found, checked) in found.into_iter().zip(checked) {
            let name = found.name.into();
            match checked {
                Ok(()) => chosen.files.push(Picked {
                    name,
                    size: found.size.unwrap_or_default(),
                    source: found.source,
                }),
                Err(reason) => chosen.refused.push(Refused {
                    name,
                    reason,
                    words: rules.explain(reason).into(),
                }),
            }
        }
        chosen
    }
}

/// The bindings for one render.
#[derive(Clone)]
#[must_use]
pub struct Shown {
    input: FileInput,
    send: Send,
}

impl Shown {
    /// Bind the element around everything else. Give it an ID and the name of the field.
    /// It takes pasted files while focus is inside.
    pub fn field(&self, element: Stateful<Div>) -> Stateful<Div> {
        let keys = self.clone();
        element
            .role(Role::Group)
            .children(self.voice())
            .on_key_down(move |event, window, cx| keys.paste(event, false, window, cx))
    }

    /// Bind the element that takes drops. A click opens the dialog, as the button from
    /// [`Shown::choose`] inside it does.
    pub fn area(&self, element: Stateful<Div>) -> Stateful<Div> {
        if self.input.0.disabled.get() {
            return element;
        }
        let clicks = self.clone();
        self.drops(element)
            .on_click(move |_, window, cx| clicks.browse(window, cx))
    }

    /// Bind an element that takes drops and keeps its clicks, such as the box around a
    /// text field.
    pub fn drops(&self, element: Stateful<Div>) -> Stateful<Div> {
        if self.input.0.disabled.get() {
            return element;
        }
        let (drags, drops, leaves) = (self.clone(), self.clone(), self.clone());
        element
            .on_drag_move(move |event: &DragMoveEvent<ExternalPaths>, window, cx| {
                drags.dragged(event, window, cx);
            })
            .on_file_drop_exit(move |_, window, _| {
                leaves.input.0.over.take();
                window.refresh();
            })
            .on_drop(move |paths: &ExternalPaths, window, cx| {
                drops.input.0.over.take();
                let found = paths.paths().iter().map(|path| Found::path(path));
                drops.offer(found.collect(), window, cx);
            })
    }

    /// Bind an element around a text field inside [`Shown::field`]. Copied files come
    /// here instead of into the text, and so does an image without text.
    pub fn text(&self, element: Stateful<Div>) -> Stateful<Div> {
        if self.input.0.disabled.get() {
            return element;
        }
        let keys = self.clone();
        element.capture_key_down(move |event, window, cx| keys.paste(event, true, window, cx))
    }

    /// Bind the button that opens the dialog. Give it an ID and an accessible name.
    pub fn choose(&self, element: Stateful<Div>) -> Stateful<Div> {
        let (shown, status) = (self.clone(), self.status());
        choices::button(element, status, move |_, window, cx| {
            // The area around it would open a second one.
            cx.stop_propagation();
            shown.browse(window, cx);
        })
        .track_focus(
            &self
                .input
                .0
                .choose
                .clone()
                .tab_stop(status == Status::Enabled),
        )
    }

    /// Bind the element around the files. Give it an ID and an accessible name.
    pub fn list(&self, element: Stateful<Div>) -> Stateful<Div> {
        element.role(Role::List)
    }

    /// Bind one file of [`Options::files`]. Give it an ID and the name of the file.
    /// Delete and Backspace remove it while focus is inside.
    pub fn item(
        &self,
        element: Stateful<Div>,
        key: &str,
        on_remove: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let element = element.role(Role::ListItem);
        let Some(row) = self.input.row(key) else {
            return element;
        };
        let element = element.track_focus(&row.scope);
        if self.input.0.disabled.get() {
            return element;
        }
        element.on_key_down(move |event, window, cx| {
            let stroke = &event.keystroke;
            if matches!(stroke.key.as_str(), "delete" | "backspace")
                && !stroke.modifiers.modified()
                && !crate::held::is_held(event, cx)
            {
                window.prevent_default();
                cx.stop_propagation();
                on_remove(window, cx);
            }
        })
    }

    /// Bind the button that removes a file. Name it after the file.
    pub fn remove(
        &self,
        element: Stateful<Div>,
        key: &str,
        on_remove: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let status = self.status();
        let input = self.input.clone();
        let element = choices::button(element, status, move |event, window, cx| {
            input.goes_home(event, window, cx);
            on_remove(window, cx);
        });
        match self.input.row(key) {
            Some(row) if status == Status::Enabled => {
                self.input.0.removable.borrow_mut().push(row.key);
                element.track_focus(&row.remove)
            }
            Some(_) | None => element,
        }
    }

    /// Bind the button that tries a failed file again. Name it after the file. It may go
    /// away when pressed: focus moves to the button that removes the file, or
    /// without one to where it goes after the last file.
    pub fn retry(
        &self,
        element: Stateful<Div>,
        key: &str,
        on_retry: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let (row, input) = (self.input.row(key), self.input.clone());
        choices::button(element, self.status(), move |event, window, cx| {
            if !input.goes_home(event, window, cx)
                && let Some(row) = &row
                && row.scope.contains_focused(window, cx)
            {
                let state = &input.0;
                if state.removable.borrow().contains(&row.key) {
                    row.remove.focus(window, cx);
                } else {
                    let home = state.home.borrow().clone();
                    home.unwrap_or(state.choose.clone()).focus(window, cx);
                }
            }
            on_retry(window, cx);
        })
    }

    fn status(&self) -> Status {
        if self.input.0.disabled.get() {
            Status::Disabled
        } else {
            Status::Enabled
        }
    }

    fn dragged(&self, event: &DragMoveEvent<ExternalPaths>, window: &mut Window, cx: &App) {
        let over = &self.input.0.over;
        let inside = event.bounds.contains(&event.event.position);
        if inside == over.get().is_some() {
            return;
        }
        // Read the files once, as they come in.
        over.set(inside.then(|| self.input.fit(event.drag(cx))));
        window.refresh();
    }

    fn browse(&self, window: &mut Window, cx: &mut App) {
        let multiple = self.input.0.rules.borrow().is_multiple();
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple,
            prompt: None,
        });
        let shown = self.clone();
        window
            .spawn(cx, async move |cx| {
                // No dialog, or one closed without a choice, leaves everything as it was.
                if let Ok(Ok(Some(paths))) = answer.await {
                    let found = paths.iter().map(|path| Found::path(path)).collect();
                    cx.update(|window, cx| shown.offer(found, window, cx)).ok();
                }
            })
            .detach();
    }

    /// `yields` leaves an image to the text that is copied with it.
    fn paste(&self, event: &KeyDownEvent, yields: bool, window: &mut Window, cx: &mut App) {
        let stroke = &event.keystroke;
        let paste = stroke.key == "v"
            && stroke.modifiers.secondary(cx)
            && stroke.modifiers.number_of_modifiers() == 1;
        if !paste || window.default_prevented() {
            return;
        }
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        let (mut found, mut text) = (Vec::new(), false);
        for entry in item.entries() {
            match entry {
                ClipboardEntry::ExternalPaths(paths) => {
                    found.extend(paths.paths().iter().map(|path| Found::path(path)));
                }
                ClipboardEntry::Image(image) => found.push(Found::image(image)),
                ClipboardEntry::String(_) => text = true,
            }
        }
        // A copied file often brings its icon along.
        if found
            .iter()
            .any(|found| matches!(found.source, Source::Path(_)))
        {
            found.retain(|found| matches!(found.source, Source::Path(_)));
        } else if yields && text {
            return;
        }
        if !found.is_empty() {
            window.prevent_default();
            cx.stop_propagation();
            self.offer(found, window, cx);
        }
    }

    fn offer(&self, found: Vec<Found>, window: &mut Window, cx: &mut App) {
        // A dialog can stay open while the input is disabled.
        if found.is_empty() || self.input.0.disabled.get() {
            return;
        }
        let chosen = self.input.sort(found);
        let names = chosen.files.iter().map(|file| file.name.clone());
        self.input.0.offered.replace(names.collect());
        window.refresh();
        (self.send)(&chosen, window, cx);
    }

    /// A node that a screen reader speaks when it appears.
    fn voice(&self) -> Option<impl IntoElement + use<>> {
        let (serial, words) = self.input.0.said.borrow().clone();
        let words = words?;
        let node = div()
            .id(("announcement", serial))
            .absolute()
            .role(Role::Status)
            .aria_label(words.clone())
            .aria_value(words)
            .a11y_synthetic_children(|tree| tree.parent_node().set_live(Live::Polite));
        Some(node)
    }
}
