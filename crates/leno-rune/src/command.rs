//! A searchable list of commands. Focus stays in the field, and Return runs
//! the lit command. Keep a [`Model`] for a list in the page or a [`Palette`]
//! for one that opens over it.

use leno::Reason;
use leno::behavior::async_options::NEAR_OPTIONS;
use leno::behavior::listbox::{Filtered, Pointer};
use leno::pattern::command::{Command, Event};
use rune::{El, Icon, Key, TextEdit, Transition, Tx, TxHandler};

pub use leno::behavior::filter::{Matching, Row};
pub use leno::pattern::command::Input;

use crate::async_options::{AsyncOptions, Link, News, Notice, RETRY};
use crate::combobox::last_but_retry;
use crate::listbox::{self, Look, plain};
use crate::popup::Popup;
use crate::scroll_area::ScrollArea;

#[cfg(test)]
mod tests;

/// A command and what its row shows. Keywords match a search without being drawn.
#[must_use]
#[derive(Clone, Debug)]
pub struct Item<'a> {
    pub key: String,
    pub label: &'a str,
    pub keywords: &'a str,
    pub keys: &'a [&'a str],
    pub icon: Option<&'static Icon>,
    pub group: Option<usize>,
    pub enabled: bool,
}

impl<'a> Item<'a> {
    pub fn new(key: impl Into<String>, label: &'a str) -> Self {
        Self {
            key: key.into(),
            label,
            keywords: "",
            keys: &[],
            icon: None,
            group: None,
            enabled: true,
        }
    }

    pub fn keywords(mut self, words: &'a str) -> Self {
        self.keywords = words;
        self
    }

    /// Show a shortcut. The app binds the keys.
    pub fn keys(mut self, keys: &'a [&'a str]) -> Self {
        self.keys = keys;
        self
    }

    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Items of one group follow each other under its heading.
    pub fn group(mut self, group: usize) -> Self {
        self.group = Some(group);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    fn row(&self) -> Row<'a, String> {
        Row::Item(listbox::Item {
            key: self.key.clone(),
            label: self.label,
            search: (!self.keywords.is_empty()).then_some(self.keywords),
            enabled: self.enabled,
            group: self.group,
        })
    }
}

fn rows<'a>(items: &[Item<'a>]) -> Vec<Row<'a, String>> {
    let mut rows = Vec::with_capacity(items.len());
    let mut group = None;
    for item in items {
        if item.group != group {
            rows.extend(item.group.map(Row::Label));
            group = item.group;
        }
        rows.push(item.row());
    }
    rows
}

/// The search text and the lit command.
#[derive(Clone, Debug)]
pub struct Model {
    core: Command<String>,
    edit: TextEdit,
    pointer: Pointer,
    area: ScrollArea,
    link: Link,
}

impl Default for Model {
    fn default() -> Self {
        Self::new()
    }
}

impl Model {
    pub fn new() -> Self {
        Self {
            core: Command::new(),
            edit: TextEdit::new(""),
            pointer: Pointer::default(),
            area: ScrollArea::new(),
            link: Link::default(),
        }
    }

    /// Load the commands from `source`, which then follows the text and loads
    /// more as the end comes near. Call this from the app's poll hook. When it
    /// returns true, send [`Input::RowsChanged`] with items built from the source.
    /// A [`Palette`] has its own.
    pub fn poll<T: Send + 'static, E: Send + 'static>(
        &mut self,
        source: &mut AsyncOptions<T, E>,
        tx: &mut Tx,
    ) -> bool {
        self.advance(true, source, tx)
    }

    fn advance<T: Send + 'static, E: Send + 'static>(
        &mut self,
        open: bool,
        source: &mut AsyncOptions<T, E>,
        tx: &mut Tx,
    ) -> bool {
        if !self.link.loads {
            self.core = self.core.clone().matching(Matching::External);
        }
        let query = self.core.text();
        self.link.poll(open, query, &self.area, source, tx)
    }

    /// Whether the commands come from a source.
    pub fn loads(&self) -> bool {
        self.link.loads
    }

    /// What the list shows besides its commands.
    pub fn notice(&self) -> Notice {
        self.link.notice
    }

    /// What to announce with [`announcement`](crate::async_options::announcement).
    pub fn news(&self) -> Option<(u64, News)> {
        self.link.news
    }

    /// Draw this after the last of `count` rows, so that a source loads more once
    /// it comes near.
    pub fn tail(&self, id: &str, count: usize) -> Option<El> {
        self.link
            .loads
            .then(|| self.link.tail(id, count, &self.area))
    }

    /// The rows with the command that loads a failed list again.
    fn rows<'a>(&self, items: &[Item<'a>]) -> Vec<Row<'a, String>> {
        let retry = listbox::Item::new(RETRY.to_owned(), "Try again");
        self.link.notice.rows(rows(items), retry)
    }

    fn retries(&self, input: &Input<String>, rows: &[Row<'_, String>]) -> bool {
        self.link.loads
            && match input {
                Input::Press(key) => key == RETRY,
                Input::Return => self.core.highlight(rows).is_some_and(|key| key == RETRY),
                Input::Edit(_)
                | Input::Nav(_)
                | Input::Point(_)
                | Input::Escape
                | Input::Back
                | Input::RowsChanged
                | Input::Reset => false,
            }
    }

    /// Where the list is scrolled, for its viewport and bars.
    pub fn area(&self) -> &ScrollArea {
        &self.area
    }

    /// Use [`Matching::External`] for commands that a server matched and
    /// ordered, and send [`Input::RowsChanged`] when they arrive.
    #[must_use]
    pub fn matching(mut self, matching: Matching) -> Self {
        self.core = self.core.matching(matching);
        self
    }

    pub fn edit(&self) -> &TextEdit {
        &self.edit
    }

    pub fn highlight(&self, items: &[Item<'_>]) -> Option<String> {
        self.core.highlight(&self.rows(items))
    }

    /// The lit command among rows from [`Model::shown`], without matching again.
    pub fn highlight_in(&self, shown: &Filtered<'_, String>) -> Option<String> {
        self.core.highlight_in(shown)
    }

    /// The matching rows, best first, with the headings of their groups. A list
    /// that could not load has a row with the key [`RETRY`].
    pub fn shown<'a>(&self, items: &[Item<'a>]) -> Filtered<'a, String> {
        self.core.shown(&self.rows(items))
    }

    /// Apply an input to the field with this `id`. Returns the command to run.
    ///
    /// Backspace in an empty field sends [`Input::Back`]. It changes nothing
    /// here. Handle it to leave a nested page.
    pub fn on(
        &mut self,
        id: &str,
        input: Input<String>,
        items: &[Item<'_>],
        tx: &mut Tx,
    ) -> Option<String> {
        let mut run = None;
        let rows = self.rows(items);
        let input = if self.retries(&input, &rows) {
            self.link.retry = true;
            // The retry goes away, so the highlight waits at the last command for more.
            Input::Point(last_but_retry(&rows)?)
        } else {
            input
        };
        for event in self.core.on(input, &rows) {
            match event {
                Event::Run(key) => run = Some(key),
                Event::Show(target) => listbox::reveal_headed(id, &target, tx),
                Event::Text(text) => {
                    self.edit.replace_text(text.as_str());
                    self.edit.set_caret(text.len());
                }
                Event::Back | Event::Close => {}
            }
        }
        if self.link.loads {
            let rows = self.core.shown(&rows).collection();
            let at = self.core.highlight(&self.rows(items));
            let at = at.and_then(|key| rows.position(&key));
            self.link.near = at.is_some_and(|at| rows.len() - at <= NEAR_OPTIONS + 1);
        }
        run
    }
}

/// A command list in a dialog near the top of the window. It opens and closes
/// without motion, starts empty each time and closes when a command runs.
#[derive(Clone, Debug)]
pub struct Palette {
    id: String,
    popup: Popup,
    model: Model,
}

impl Palette {
    /// Use the key of the command list.
    pub fn new(id: impl Into<String>) -> Self {
        let id = id.into();
        Self {
            popup: crate::dialog::new(format!("{id}-dialog"))
                .initial_focus(id.as_str())
                .transition(Transition::none()),
            id,
            model: Model::new(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    pub fn open(&mut self, tx: &mut Tx) {
        if !self.is_open() {
            self.model.on(&self.id, Input::Reset, &[], tx);
            self.popup.open(tx);
        }
    }

    pub fn close(&mut self, tx: &mut Tx) {
        self.popup.close(Reason::Imperative, tx);
    }

    /// Bind this to a shortcut such as Command-K.
    pub fn toggle(&mut self, tx: &mut Tx) {
        if self.is_open() {
            self.close(tx);
        } else {
            self.open(tx);
        }
    }

    /// Load the commands from `source` while the dialog is open. See [`Model::poll`].
    pub fn poll<T: Send + 'static, E: Send + 'static>(
        &mut self,
        source: &mut AsyncOptions<T, E>,
        tx: &mut Tx,
    ) -> bool {
        self.model.advance(self.popup.is_open(), source, tx)
    }

    pub fn model(&self) -> &Model {
        &self.model
    }

    pub fn model_mut(&mut self) -> &mut Model {
        &mut self.model
    }

    pub fn popup(&self) -> &Popup {
        &self.popup
    }

    pub fn popup_mut(&mut self) -> &mut Popup {
        &mut self.popup
    }

    /// Hang the dialog below `top`, a share of the window's height.
    pub fn surface<S: 'static>(
        &self,
        element: El,
        top: f32,
        get: impl Fn(&mut S) -> &mut Self + Clone + 'static,
    ) -> El {
        let popup = self.popup.clone().top(top);
        popup.surface(element, move |s: &mut S| &mut get(s).popup)
    }

    /// [`Self::surface`] that enters and leaves by `transition`.
    pub fn surface_with_transition<S: 'static>(
        &self,
        element: El,
        top: f32,
        transition: Transition,
        get: impl Fn(&mut S) -> &mut Self + Clone + 'static,
    ) -> El {
        let popup = self.popup.clone().top(top);
        popup.surface_with_transition(
            element,
            move |s: &mut S| &mut get(s).popup,
            Some(transition),
        )
    }

    /// Returns the command to run, after closing.
    pub fn on(&mut self, input: Input<String>, items: &[Item<'_>], tx: &mut Tx) -> Option<String> {
        let run = self.model.on(&self.id, input, items, tx);
        if run.is_some() {
            self.close(tx);
        }
        run
    }
}

/// Bind a `text_input` over [`Model::edit`]. Escape stays with the dialog or page.
pub fn field<S: 'static>(
    element: El,
    id: &str,
    highlight: Option<&String>,
    get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
    send: impl Fn(&mut S, Input<String>, &mut Tx) + Clone + 'static,
) -> El {
    let (edit, change, keys) = (get.clone(), get.clone(), get);
    let typed = send.clone();
    listbox::active(element, id, highlight)
        .key(id)
        .single_line()
        .role("combobox")
        .has_popup(rune::HasPopup::Listbox)
        .auto_complete(rune::AutoComplete::List)
        .autofill(rune::Autofill::Off)
        .controls(format!("{id}-list"))
        .expanded(true)
        .on_edit(rune::edit_access(move |s: &mut S| &mut edit(s).edit))
        .chain_on_input_change_handler(TxHandler::new(move |s: &mut S, tx| {
            let edit = &change(s).edit;
            if !edit.is_composing() {
                let text = edit.text.clone();
                typed(s, Input::Edit(text), tx);
            }
        }))
        .chain_on_input_key(move |s: &mut S, event, tx| {
            if keys(s).edit.is_composing() {
                return false;
            }
            if event.key == Key::Enter && plain(event) {
                if !tx.key_repeat() {
                    send(s, Input::Return, tx);
                }
                return true;
            }
            if event.key == Key::Backspace && plain(event) && keys(s).edit.text.is_empty() {
                if !tx.key_repeat() {
                    send(s, Input::Back, tx);
                }
                return true;
            }
            let Some(nav) = listbox::text_navigation(event) else {
                return false;
            };
            send(s, Input::Nav(nav), tx);
            true
        })
}

/// A command's row. Only a moving pointer lights it.
pub fn item<S: 'static>(
    element: El,
    id: &str,
    row: &listbox::Item<'_, String>,
    lit: bool,
    get: impl Fn(&mut S) -> &mut Model + 'static,
    send: impl Fn(&mut S, Input<String>, &mut Tx) + Clone + 'static,
) -> El {
    let look = Look { lit, chosen: false };
    let press = send.clone();
    listbox::moving(
        element,
        id,
        row,
        look,
        move |s, key, at, tx| {
            if get(s).pointer.report(at) {
                send(s, Input::Point(key), tx);
            }
        },
        move |s, key, tx| press(s, Input::Press(key), tx),
    )
}
