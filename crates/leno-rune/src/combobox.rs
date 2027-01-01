//! A text field that filters a list of options. Focus stays in the text while
//! the arrow keys move through the list and, with several choices, the chips.
//!
//! Key the box around the text `{id}-box`. A [`popup`] with the [`list`] opens
//! under it.

use leno::behavior::async_options::NEAR_OPTIONS;
use leno::behavior::chips;
use leno::behavior::listbox::{Filtered, Pointer};
use leno::behavior::roving::Nav;
use leno::pattern::combobox::{Combobox, Event, Focus, Form, List};
use rune::{AutoComplete, El, HasPopup, Key as RuneKey, KeyEvent, TextEdit, Tx, TxHandler};

pub use leno::behavior::filter::{Item, Matching, Row};
pub use leno::pattern::combobox::{Input, Key};

use crate::async_options::{AsyncOptions, Link, News, Notice, RETRY};
use crate::listbox::{self, Look, Mode, plain};
use crate::scroll_area::ScrollArea;

#[cfg(test)]
mod tests;

/// The choice, the text and the open list. Options have string keys.
#[derive(Clone, Debug)]
pub struct Model {
    core: Combobox<String>,
    chosen: Vec<String>,
    /// The labels of the chosen options, for when a server leaves them out.
    names: Vec<(String, String)>,
    edit: TextEdit,
    chip: Option<usize>,
    /// A tap that the editor takes first, before all of its text is selected.
    tapped: bool,
    free: bool,
    external: bool,
    pointer: Pointer,
    area: ScrollArea,
    link: Link,
}

impl Model {
    /// One choice, whose label fills the field.
    pub fn single(chosen: Option<String>, rows: &[Row<'_, String>]) -> Self {
        let mut model = Self::new(Combobox::new(Form::Field, Mode::Single), false);
        model.set(chosen.into_iter().collect(), rows);
        model
    }

    /// Any number of choices, shown as chips before the text.
    pub fn multiple(chosen: Vec<String>) -> Self {
        let mut model = Self::new(Combobox::new(Form::Field, Mode::Multiple), false);
        model.chosen = chosen;
        model
    }

    /// Any text. The options only suggest.
    pub fn free(text: impl Into<String>) -> Self {
        let text = text.into();
        let core = Combobox::new(Form::Field, Mode::Single)
            .free_text()
            .with_text(text.as_str());
        let mut model = Self::new(core, true);
        model.write(&text);
        model
    }

    fn new(core: Combobox<String>, free: bool) -> Self {
        Self {
            core,
            chosen: Vec::new(),
            names: Vec::new(),
            edit: TextEdit::new(""),
            chip: None,
            tapped: false,
            free,
            external: false,
            pointer: Pointer::default(),
            area: ScrollArea::new(),
            link: Link::default(),
        }
    }

    /// Load the options from `source`, which then follows the text and loads more
    /// as the end comes near. Call this from the app's poll hook. When it returns
    /// true, send [`Input::RowsChanged`] with rows built from the source.
    pub fn poll<T: Send + 'static, E: Send + 'static>(
        &mut self,
        source: &mut AsyncOptions<T, E>,
        tx: &mut Tx,
    ) -> bool {
        if !self.external {
            self.external = true;
            self.core = self.core.clone().matching(Matching::External);
        }
        let query = self.core.query();
        let open = self.core.is_open();
        self.link.poll(open, query, &self.area, source, tx)
    }

    /// Whether the options come from a source.
    pub fn loads(&self) -> bool {
        self.link.loads
    }

    /// What an open list shows besides its options.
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

    /// The rows with the option that loads a failed list again.
    fn listed<'a>(&self, rows: &[Row<'a, String>]) -> Vec<Row<'a, String>> {
        let retry = Item::new(RETRY.to_owned(), "Try again");
        self.link.notice.rows(rows.to_vec(), retry)
    }

    fn retries(&self, input: &Input<String>) -> bool {
        self.is_open()
            && self.link.loads
            && match input {
                Input::List(listbox::Input::Press(key)) => key == RETRY,
                Input::List(listbox::Input::Activate) | Input::Key(Key::Return) => {
                    self.highlight().is_some_and(|key| key == RETRY)
                }
                Input::List(_)
                | Input::Key(_)
                | Input::Edit(_)
                | Input::InputPress
                | Input::TriggerPress
                | Input::Rest(_)
                | Input::Chips(_)
                | Input::ClearPress
                | Input::OutsidePress
                | Input::FocusOut
                | Input::RowsChanged
                | Input::Value => false,
            }
    }

    /// Where the list is scrolled, for its viewport and bars.
    pub fn area(&self) -> &ScrollArea {
        &self.area
    }

    /// Use [`Matching::External`] for rows that a server matched and ordered,
    /// and send [`Input::RowsChanged`] when they arrive.
    #[must_use]
    pub fn matching(mut self, matching: Matching) -> Self {
        self.external = matching == Matching::External;
        self.core = self.core.matching(matching);
        self
    }

    pub fn chosen(&self) -> &[String] {
        &self.chosen
    }

    pub fn is_chosen(&self, key: &str) -> bool {
        self.chosen.iter().any(|chosen| chosen == key)
    }

    /// Replace the choice. In a field with one choice its label becomes the text.
    pub fn set(&mut self, chosen: Vec<String>, rows: &[Row<'_, String>]) {
        self.chosen = chosen;
        self.remember(rows);
        let label = self.settled(rows).to_owned();
        self.adopt(&label);
    }

    /// The label of a chosen option. With [`Matching::External`] it outlasts rows
    /// that leave the option out.
    pub fn label<'a>(&'a self, key: &str, rows: &[Row<'a, String>]) -> Option<&'a str> {
        let kept = || self.names.iter().find(|(k, _)| k == key);
        label(key, rows).or_else(|| kept().filter(|_| self.external).map(|(_, name)| &**name))
    }

    fn settled<'a>(&'a self, rows: &[Row<'a, String>]) -> &'a str {
        let key = self.chosen.first();
        key.and_then(|key| self.label(key, rows))
            .unwrap_or_default()
    }

    fn remember(&mut self, rows: &[Row<'_, String>]) {
        let named = |key: &String| Some((key.clone(), self.label(key, rows)?.to_owned()));
        self.names = self.chosen.iter().filter_map(named).collect();
    }

    /// Replace free text and close the list.
    pub fn set_text(&mut self, text: &str) {
        self.adopt(text);
    }

    fn adopt(&mut self, text: &str) {
        self.chip = None;
        let list = List {
            rows: &[],
            chosen: &self.chosen,
            label: text,
        };
        self.core.on(Input::OutsidePress, &list);
        self.core.on(Input::Value, &list);
        let text = self.core.text().to_owned();
        self.write(&text);
    }

    pub fn mode(&self) -> Mode {
        self.core.mode()
    }

    pub fn text(&self) -> &str {
        self.core.text()
    }

    pub fn edit(&self) -> &TextEdit {
        &self.edit
    }

    pub fn is_open(&self) -> bool {
        self.core.is_open()
    }

    /// Close without a change, as when the field is disabled.
    pub fn close(&mut self, rows: &[Row<'_, String>], tx: &mut Tx) {
        self.on("", Input::OutsidePress, rows, tx);
    }

    pub fn highlight(&self) -> Option<&String> {
        self.core.highlight()
    }

    /// The chip that the arrow keys reached.
    pub fn chip(&self) -> Option<usize> {
        self.chip.filter(|at| *at < self.chosen.len())
    }

    pub fn shows_clear(&self) -> bool {
        self.core.shows_clear(&self.chosen)
    }

    /// The rows to draw, best match first, with the headings of their groups.
    /// A list that could not load has an option with the key [`RETRY`].
    pub fn shown<'a>(&self, rows: &[Row<'a, String>]) -> Filtered<'a, String> {
        self.core.shown(&self.listed(rows))
    }

    /// Apply an input to the field with this `id`. Returns true when the choice
    /// changed or, with free text, when the text did.
    pub fn on(
        &mut self,
        id: &str,
        input: Input<String>,
        rows: &[Row<'_, String>],
        tx: &mut Tx,
    ) -> bool {
        // Rows that come late can name the choice of a closed field.
        let input = if input == Input::RowsChanged && !self.is_open() {
            Input::Value
        } else {
            input
        };
        let input = if self.retries(&input) {
            self.link.retry = true;
            // The retry goes away, so the highlight waits at the last option for more.
            match last_but_retry(rows).filter(|_| self.link.notice == Notice::FailedMore) {
                Some(key) => Input::List(listbox::Input::Light(key)),
                None => return false,
            }
        } else {
            input
        };
        let before = if self.free {
            vec![self.core.text().to_owned()]
        } else {
            self.chosen.clone()
        };
        if !matches!(input, Input::Chips(_) | Input::List(_) | Input::Rest(_)) {
            self.chip = None;
        }
        self.remember(rows);
        let label = if self.free {
            self.core.text().to_owned()
        } else {
            self.settled(rows).to_owned()
        };
        let listed = self.listed(rows);
        let list = List {
            rows: &listed,
            chosen: &self.chosen,
            label: &label,
        };
        for event in self.core.on(input, &list) {
            self.take(id, event, tx);
        }
        self.link.near = self.link.loads
            && self.highlight().is_some_and(|key| {
                let rows = self.core.rows(&listed);
                let at = rows.position(key);
                at.is_some_and(|at| rows.len() - at <= NEAR_OPTIONS + 1)
            });
        self.remember(rows);
        if self.free {
            before.first().map(String::as_str) != Some(self.core.text())
        } else {
            before != self.chosen
        }
    }

    fn take(&mut self, id: &str, event: Event<String>, tx: &mut Tx) {
        match event {
            Event::Pick(key) => match self.mode() {
                Mode::Single if self.free => {}
                Mode::Single => self.chosen = vec![key],
                Mode::Multiple => self.chosen.push(key),
            },
            Event::Unpick(key) => self.chosen.retain(|chosen| *chosen != key),
            Event::Clear => self.chosen.clear(),
            Event::Text(text) => self.write(&text),
            Event::Focus(Focus::Input) => {
                self.chip = None;
                tx.focus(id, false);
            }
            Event::Focus(Focus::Chip(at)) => self.chip = Some(at),
            Event::Show(target) => listbox::reveal_headed(id, &target, tx),
            Event::Open | Event::Close(_) | Event::Commit(_) | Event::Pass => {}
        }
    }

    fn write(&mut self, text: &str) {
        if self.edit.text != text {
            self.edit.replace_text(text);
        }
        self.edit.set_caret(text.len());
    }

    fn at_start(&self) -> bool {
        self.edit.range() == (0, 0)
    }

    /// Whether the chips run from the right. Rune does not say so in the keys of
    /// a text field.
    fn right_to_left(&self, id: &str) -> bool {
        let layout = |key: &str| rune::memo::window_layout(key);
        let Some(first) = self.chosen.first() else {
            return false;
        };
        layout(&chip_key(id, first))
            .zip(layout(&format!("{id}-box")))
            .is_some_and(|([x, _, w, _], [left, _, width, _])| left + width - (x + w) < x - left)
    }

    fn key(&self, event: &KeyEvent, right_to_left: bool, drawn: bool) -> Route {
        if self.edit.is_composing() {
            return Route::Editor(None);
        }
        let arrow = match (&event.key, right_to_left) {
            (RuneKey::Left, true) => RuneKey::Right,
            (RuneKey::Right, true) => RuneKey::Left,
            (key, _) => key.clone(),
        };
        if let Some(at) = self.chip()
            && let Some((key, taken)) = chip_input(&arrow, event)
        {
            let input = Input::Chips(chips::Input::Chip(at, key));
            return if taken {
                Route::Taken(input)
            } else {
                Route::Editor(Some(input))
            };
        }
        if self.is_open() && !drawn && plain(event) {
            // Nothing shows, so the key also does what it would without a list.
            if arrow == RuneKey::Escape {
                return Route::Editor(Some(Input::OutsidePress));
            }
            if arrow == RuneKey::Enter {
                return Route::Editor(Some(Input::Key(Key::Return)));
            }
        }
        self.field_key(&arrow, event)
    }

    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "leave unrelated keys to the editor"
    )]
    fn field_key(&self, arrow: &RuneKey, event: &KeyEvent) -> Route {
        let open = self.is_open();
        let bare = plain(event) && !event.mods.shift;
        let chips = self.mode() == Mode::Multiple && !self.chosen.is_empty();
        match arrow {
            RuneKey::Left if bare && chips && self.at_start() => {
                Route::Taken(Input::Chips(chips::Input::Left { at_start: true }))
            }
            RuneKey::Backspace if chips && plain(event) && self.edit.text.is_empty() => {
                Route::Taken(Input::Chips(chips::Input::Backspace { empty: true }))
            }
            RuneKey::Enter if open && plain(event) => Route::Taken(Input::Key(Key::Return)),
            RuneKey::Escape if bare && (open || self.chip().is_some() || self.is_searching()) => {
                Route::Taken(Input::Key(Key::Escape))
            }
            RuneKey::Tab if open => Route::Editor(Some(Input::Key(Key::Tab))),
            _ => match listbox::text_navigation(event) {
                Some(nav) if open || matches!(nav, Nav::Next | Nav::Previous) => {
                    Route::Taken(Input::List(listbox::Input::Nav(nav)))
                }
                Some(_) | None => Route::Editor(None),
            },
        }
    }

    /// Whether the text is only a search, which leaving the field drops.
    pub fn is_searching(&self) -> bool {
        !self.free && self.chosen.is_empty() && !self.text().is_empty()
    }
}

enum Route {
    Taken(Input<String>),
    /// The editor or the window handles the key after the model hears of it.
    Editor(Option<Input<String>>),
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated keys to the editor"
)]
fn chip_input(arrow: &RuneKey, event: &KeyEvent) -> Option<(chips::Key, bool)> {
    if !plain(event) {
        return None;
    }
    let taken = |key| Some((key, true));
    match arrow {
        RuneKey::Left => taken(chips::Key::Left),
        RuneKey::Right => taken(chips::Key::Right),
        RuneKey::Backspace => taken(chips::Key::Backspace),
        RuneKey::Delete => taken(chips::Key::Delete),
        RuneKey::Enter => taken(chips::Key::Return),
        RuneKey::Up => taken(chips::Key::Up),
        RuneKey::Down => taken(chips::Key::Down),
        RuneKey::Text(text) if text == " " => taken(chips::Key::Space),
        RuneKey::Text(_) => Some((chips::Key::Type, false)),
        _ => None,
    }
}

fn label<'a>(key: &str, rows: &[Row<'a, String>]) -> Option<&'a str> {
    rows.iter().find_map(|row| match row {
        Row::Item(item) if item.key == key => Some(item.label),
        Row::Item(_) | Row::Label(_) | Row::Separator => None,
    })
}

/// The last option to highlight, apart from the one that retries.
pub(crate) fn last_but_retry(rows: &[Row<'_, String>]) -> Option<String> {
    rows.iter().rev().find_map(|row| match row {
        Row::Item(item) if item.enabled && item.key != RETRY => Some(item.key.clone()),
        Row::Item(_) | Row::Label(_) | Row::Separator => None,
    })
}

/// The key to give the chip of a chosen option.
pub fn chip_key(id: &str, key: &str) -> String {
    format!("{id}-chip-{key}")
}

/// Bind a `text_input` over [`Model::edit`]. A press opens the list unless the
/// text is free. `drawn` says whether an open list has anything to show. While it
/// does not, Escape and Return reach what is around the field too.
pub fn control<S: 'static>(
    element: El,
    id: &str,
    model: &Model,
    drawn: bool,
    get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
    send: impl Fn(&mut S, Input<String>, &mut Tx) + Clone + 'static,
) -> El {
    let (edit, change, keys) = (get.clone(), get.clone(), get.clone());
    let (free, replaces) = (model.free, !model.free && model.mode() == Mode::Single);
    let target = id.to_owned();
    let right_to_left = model.right_to_left(id);
    let tapped = get.clone();
    let (typed, press, focus) = (send.clone(), send.clone(), send.clone());
    let element = match model.chip().and_then(|at| model.chosen.get(at)) {
        Some(key) => element.active_descendant(chip_key(id, key)),
        None if model.is_open() && drawn => listbox::active(element, id, model.core.active()),
        None => element,
    };
    element
        .key(id)
        .single_line()
        .role("combobox")
        .has_popup(HasPopup::Listbox)
        .auto_complete(AutoComplete::List)
        .autofill(rune::Autofill::Off)
        .select_all_on_focus(replaces)
        .controls(format!("{id}-list"))
        .expanded(model.is_open() && drawn)
        .on_edit(rune::edit_access(move |s: &mut S| &mut edit(s).edit))
        .chain_on_input_change_handler(TxHandler::new(move |s: &mut S, tx| {
            let edit = &change(s).edit;
            if !edit.is_composing() {
                let text = edit.text.clone();
                typed(s, Input::Edit(text), tx);
            }
        }))
        .on_input_press(move |s: &mut S, at, tx| {
            let model = get(s);
            let opens = !free && !model.is_open();
            let mut claims = opens && replaces;
            if claims {
                claims = !listbox::taps_again(&mut model.edit, at);
                model.tapped = !claims && !model.edit.text.is_empty();
                if claims {
                    model.edit.set_selection(0, model.edit.text.len());
                    tx.focus(&target, false);
                }
            }
            if opens {
                press(s, Input::InputPress, tx);
            }
            claims
        })
        .chain_on_input_selection_handler(TxHandler::new(move |s: &mut S, _| {
            let model = tapped(s);
            if std::mem::take(&mut model.tapped) {
                model.edit.set_selection(0, model.edit.text.len());
            }
        }))
        .chain_on_focus_change(move |s: &mut S, inside, tx| {
            if !inside {
                focus(s, Input::FocusOut, tx);
            }
        })
        .chain_on_input_key(move |s: &mut S, event, tx| {
            let (input, taken) = match keys(s).key(event, right_to_left, drawn) {
                Route::Taken(input) => (Some(input), true),
                Route::Editor(input) => (input, false),
            };
            if let Some(input) = input
                && (!tx.key_repeat() || repeats(&input))
            {
                send(s, input, tx);
            }
            taken
        })
}

/// Bind the box around the text, so that a press beside the text acts on it too.
pub fn around<S: 'static>(
    element: El,
    id: &str,
    model: &Model,
    send: impl Fn(&mut S, Input<String>, &mut Tx) + 'static,
) -> El {
    let target = id.to_owned();
    let opens = !model.free && !model.is_open();
    element.on_background_press(TxHandler::new(move |s: &mut S, tx| {
        tx.focus(&target, false);
        if opens {
            send(s, Input::InputPress, tx);
        }
    }))
}

/// Holding a key moves through rows and chips, and does nothing else twice.
fn repeats(input: &Input<String>) -> bool {
    match input {
        Input::List(input) => matches!(input, listbox::Input::Nav(_)),
        Input::Chips(chips::Input::Chip(_, key)) => {
            matches!(key, chips::Key::Left | chips::Key::Right | chips::Key::Type)
        }
        Input::Chips(_)
        | Input::Edit(_)
        | Input::Key(_)
        | Input::InputPress
        | Input::TriggerPress
        | Input::Rest(_)
        | Input::ClearPress
        | Input::OutsidePress
        | Input::FocusOut
        | Input::RowsChanged
        | Input::Value => false,
    }
}

/// A press that keeps focus in the text and sends `input`: the chevron with
/// [`Input::TriggerPress`], a clear button with [`Input::ClearPress`] or a
/// chip's button with [`remove`].
pub fn action<S: 'static>(
    element: El,
    id: &str,
    input: Input<String>,
    send: impl Fn(&mut S, Input<String>, &mut Tx) + 'static,
) -> El {
    let target = id.to_owned();
    crate::button::button(
        element.preserve_focus_on_press(true),
        move |s: &mut S, tx| {
            tx.focus(&target, false);
            send(s, input.clone(), tx);
        },
    )
}

/// The input that takes out the chip at `at`.
pub fn remove(at: usize) -> Input<String> {
    Input::Chips(chips::Input::Remove(at))
}

/// Bind the options, inside a [`popup`].
pub fn list<S: 'static>(
    element: El,
    id: &str,
    model: &Model,
    send: impl Fn(&mut S, Input<String>, &mut Tx) + 'static,
) -> El {
    let list = listbox::list(element, id, model.mode());
    // Free text keeps a row lit only while the pointer or a key is on it.
    if model.free {
        listbox::leaves(list, move |s, event, tx| {
            if let listbox::Event::Input(input, _) = event {
                send(s, Input::List(input), tx);
            }
        })
    } else {
        list
    }
}

/// Anchor the frame around the [`list`] to the box keyed `{id}-box`. It opens
/// below, or above where that has more room, and keeps its side while the list
/// changes. Mount it only while open.
pub fn popup(element: El, id: &str, gap: f32) -> El {
    let key = format!("{id}-popup");
    let side = rune::memo::anchor_placement(&key).map_or(rune::Side::Bottom, |(side, _)| side);
    let frame = element
        .key(key)
        .anchored_fit(format!("{id}-box"), side, rune::Align::Start, gap);
    crate::overlay::surface(id, listbox::frame(frame))
}

/// An option of the list. Only a moving pointer lights it.
pub fn item<S: 'static>(
    element: El,
    id: &str,
    row: &Item<'_, String>,
    model: &Model,
    get: impl Fn(&mut S) -> &mut Model + 'static,
    send: impl Fn(&mut S, Input<String>, &mut Tx) + Clone + 'static,
) -> El {
    let look = Look {
        lit: model.highlight() == Some(&row.key),
        chosen: model.is_chosen(&row.key),
    };
    let press = send.clone();
    listbox::moving(
        element,
        id,
        row,
        look,
        move |s, key, at, tx| {
            if get(s).pointer.report(at) {
                send(s, Input::List(listbox::Input::Point(key.clone())), tx);
                send(s, Input::Rest(key), tx);
            }
        },
        move |s, key, tx| press(s, Input::List(listbox::Input::Press(key)), tx),
    )
}
