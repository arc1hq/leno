// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#[cfg(test)]
mod tests;

pub use crate::behavior::chips::Focus;
use crate::behavior::chips::{self, Effect as Chips};
use crate::behavior::choice::Mode;
use crate::behavior::collection::Collection;
use crate::behavior::filter::{AutoHighlight, Filter, Matching, Row, exact};
use crate::behavior::listbox::{self, Effect, Filtered, Listbox, Reveal, reveal};
use crate::behavior::popup::Reason;
use crate::behavior::roving::Nav;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    #[default]
    Field,
    Popup,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Entry {
    #[default]
    ListOnly,
    FreeText,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Return,
    Escape,
    Tab,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input<K> {
    Edit(String),
    Key(Key),
    List(listbox::Input<K>),
    InputPress,
    TriggerPress,
    Rest(K),
    Chips(chips::Input),
    ClearPress,
    OutsidePress,
    FocusOut,
    RowsChanged,
    Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event<K> {
    Open,
    Close(Reason),
    Pick(K),
    Unpick(K),
    Clear,
    Commit(String),
    Text(String),
    Focus(Focus),
    Show(Reveal<K>),
    Pass,
}

#[derive(Clone, Copy, Debug)]
pub struct List<'a, K> {
    pub rows: &'a [Row<'a, K>],
    pub chosen: &'a [K],
    pub label: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opening {
    Press,
    Typed,
    First,
    Last,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Combobox<K> {
    form: Form,
    mode: Mode,
    entry: Entry,
    matching: Matching,
    open: bool,
    filter: Filter,
    text: String,
    list: Listbox<K>,
    rested: Option<K>,
    /// Someone moved the highlight since the text last changed.
    moved: bool,
}

impl<K: Clone + PartialEq> Combobox<K> {
    pub fn new(form: Form, mode: Mode) -> Self {
        Self {
            form,
            mode,
            entry: Entry::ListOnly,
            matching: Matching::default(),
            open: false,
            filter: Filter::new(Matching::default(), AutoHighlight::On),
            text: String::new(),
            list: Listbox::looping(),
            rested: None,
            moved: false,
        }
    }

    #[must_use]
    pub fn free_text(mut self) -> Self {
        self.entry = Entry::FreeText;
        self.filter = Filter::new(self.matching, self.auto());
        self.list = self.listbox();
        self
    }

    #[must_use]
    pub fn matching(mut self, matching: Matching) -> Self {
        self.matching = matching;
        self.filter = Filter::new(matching, self.auto());
        self
    }

    fn auto(&self) -> AutoHighlight {
        match self.entry {
            Entry::ListOnly => AutoHighlight::On,
            Entry::FreeText => AutoHighlight::Off,
        }
    }

    fn listbox(&self) -> Listbox<K> {
        match self.entry {
            Entry::ListOnly => Listbox::looping(),
            Entry::FreeText => Listbox::stopping(),
        }
    }

    pub fn form(&self) -> Form {
        self.form
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn query(&self) -> &str {
        self.filter.query()
    }

    pub fn highlight(&self) -> Option<&K> {
        self.list.held()
    }

    pub fn lit(&self) -> Option<&K> {
        self.list.held().filter(|_| !self.list.pointed())
    }

    pub fn hover_lights(&self) -> bool {
        self.list.pointed() || (self.list.held().is_none() && !self.filter.typing())
    }

    pub fn active(&self) -> Option<&K> {
        if self.list.pointed() {
            self.rested
                .as_ref()
                .filter(|key| Some(*key) == self.highlight())
        } else {
            self.list.held()
        }
    }

    /// The rows to draw, best match first.
    pub fn shown<'a>(&self, rows: &[Row<'a, K>]) -> Filtered<'a, K> {
        self.filter.shown(rows)
    }

    /// The options of [`Combobox::shown`] in the order of the arrow keys.
    pub fn rows<'a>(&self, rows: &[Row<'a, K>]) -> Collection<'a, K> {
        self.filter.rows(rows)
    }

    pub fn shows_clear(&self, chosen: &[K]) -> bool {
        match self.form {
            Form::Field => !chosen.is_empty() || !self.text.is_empty(),
            Form::Popup => !self.text.is_empty(),
        }
    }

    pub fn on(&mut self, input: Input<K>, list: &List<'_, K>) -> Vec<Event<K>> {
        match input {
            Input::Edit(text) => self.edit(text, list),
            Input::Key(key) => self.key(key, list),
            Input::List(input) => self.listed(input, list),
            Input::InputPress if self.form == Form::Field && !self.open => {
                self.start_shown(Opening::Press, list)
            }
            Input::TriggerPress if self.open => self.close(Reason::TriggerPress, None, list),
            Input::TriggerPress => self.start_shown(Opening::Press, list),
            Input::Rest(key) if self.open => {
                if self.list.pointed() && self.list.held() == Some(&key) {
                    self.rested = Some(key);
                }
                Vec::new()
            }
            Input::Chips(input) if self.mode == Mode::Multiple => self.chips(input, list),
            Input::Chips(_) => vec![Event::Pass],
            Input::ClearPress => {
                let mut events = Vec::new();
                if self.form == Form::Field && !list.chosen.is_empty() {
                    events.push(Event::Clear);
                }
                self.filter.set_typing(self.open);
                events.extend(self.empty_text(list));
                if self.form == Form::Field {
                    events.push(Event::Focus(Focus::Input));
                }
                events
            }
            Input::OutsidePress => self.close(Reason::OutsidePress, None, list),
            Input::FocusOut if self.open => self.close(Reason::FocusOut, None, list),
            Input::FocusOut => {
                let mut events = self.kept(list);
                events.extend(self.settle(None, list));
                events
            }
            Input::Value if !self.open => {
                let adopts = self.form == Form::Field
                    && self.mode == Mode::Single
                    && self.entry == Entry::FreeText;
                self.settle(adopts.then_some(list.label), list)
            }
            Input::RowsChanged if self.open => {
                let held = self.list.held();
                let rows = self.rows(list.rows);
                if self.moved && held.is_some_and(|key| rows.reaches(key).is_some()) {
                    return Vec::new();
                }
                let next = self.automatic(list);
                if next.as_ref() == held {
                    return Vec::new();
                }
                self.light(next);
                vec![self.revealed(list)]
            }
            Input::InputPress | Input::Rest(_) | Input::Value | Input::RowsChanged => Vec::new(),
        }
    }

    fn edit(&mut self, text: String, list: &List<'_, K>) -> Vec<Event<K>> {
        if text == self.text {
            return Vec::new();
        }
        self.text = text;
        let mut events = Vec::new();
        let field = self.form == Form::Field;
        if field && self.mode == Mode::Single && self.text.is_empty() && !list.chosen.is_empty() {
            events.push(Event::Clear);
        }
        if field && !self.open && !self.text.trim().is_empty() {
            events.extend(self.start(Opening::Typed, list));
        }
        if self.open {
            self.filter.set_typing(true);
            events.extend(self.sift(list));
        }
        events
    }

    /// Match the rows against the text again and go to the best one.
    fn sift(&mut self, list: &List<'_, K>) -> Option<Event<K>> {
        // An open list may show every row beside the text it opened with.
        if !self.filter.retype(&self.text) && !self.text.is_empty() {
            return None;
        }
        self.light(self.automatic(list));
        Some(self.revealed(list))
    }

    fn light(&mut self, key: Option<K>) {
        self.list.hold(key);
        self.moved = false;
    }

    /// The row to light when nobody has moved the highlight.
    fn automatic(&self, list: &List<'_, K>) -> Option<K> {
        if !self.filter.blank() {
            return self.filter.first_if_auto(list.rows);
        }
        let emptied = self.form == Form::Field && self.filter.typing();
        let chosen = || {
            list.rows.iter().find_map(|row| match row {
                Row::Item(item) if item.enabled && list.chosen.contains(&item.key) => {
                    Some(item.key.clone())
                }
                Row::Item(_) | Row::Label(_) | Row::Separator => None,
            })
        };
        match self.entry {
            Entry::ListOnly | Entry::FreeText if emptied => None,
            Entry::ListOnly => chosen().or_else(|| self.filter.first(list.rows)),
            Entry::FreeText => chosen(),
        }
    }

    fn revealed(&self, list: &List<'_, K>) -> Event<K> {
        let rows = self.rows(list.rows);
        let row = self.list.held().and_then(|key| rows.reaches(key));
        let shown = row.and_then(|at| reveal(&rows, at));
        Event::Show(shown.unwrap_or(Reveal::Start))
    }

    fn key(&mut self, key: Key, list: &List<'_, K>) -> Vec<Event<K>> {
        let field = self.form == Form::Field;
        match key {
            Key::Escape if self.open => self.close(Reason::EscapeKey, None, list),
            Key::Escape
                if field
                    && self.entry == Entry::ListOnly
                    && list.chosen.is_empty()
                    && !self.text.is_empty() =>
            {
                self.empty_text(list)
            }
            Key::Return if self.open => self.listed(listbox::Input::Activate, list),
            Key::Return if field && self.commits() => self.commit(list),
            Key::Tab if self.open => {
                let mut events = self.close(Reason::FocusOut, None, list);
                events.push(Event::Pass);
                events
            }
            Key::Return if field => {
                let mut events = self.kept(list);
                events.push(Event::Pass);
                events
            }
            Key::Return | Key::Escape | Key::Tab => vec![Event::Pass],
        }
    }

    fn listed(&mut self, input: listbox::Input<K>, list: &List<'_, K>) -> Vec<Event<K>> {
        if !self.open {
            return match input {
                listbox::Input::Nav(Nav::Next) => self.start_shown(Opening::First, list),
                listbox::Input::Nav(Nav::Previous) => self.start_shown(Opening::Last, list),
                listbox::Input::Nav(_)
                | listbox::Input::Type { .. }
                | listbox::Input::Space { .. }
                | listbox::Input::Point(_)
                | listbox::Input::Leave
                | listbox::Input::Press(_)
                | listbox::Input::Activate
                | listbox::Input::Light(_)
                | listbox::Input::Reset
                | listbox::Input::Show => Vec::new(),
            };
        }
        let steps = match input {
            listbox::Input::Nav(nav) => matches!(nav, Nav::Next | Nav::Previous),
            listbox::Input::Type { .. } | listbox::Input::Space { .. } => return Vec::new(),
            // Return keeps something to pick after the pointer passes over the list.
            listbox::Input::Leave if self.entry == Entry::ListOnly => return Vec::new(),
            listbox::Input::Point(_)
            | listbox::Input::Leave
            | listbox::Input::Press(_)
            | listbox::Input::Activate
            | listbox::Input::Light(_)
            | listbox::Input::Reset
            | listbox::Input::Show => false,
        };
        let activates = input == listbox::Input::Activate;
        let rows = self.rows(list.rows);
        let before = self.list.held().cloned();
        let pointed = self.list.pointed();
        let effects = self.list.on(input, &rows);
        self.moved |= self.list.held() != before.as_ref();
        let stayed = before.is_some() && self.list.held() == before.as_ref();
        if steps && stayed && self.entry == Entry::FreeText {
            self.list.hold(None);
        }
        if !pointed && self.list.pointed() {
            self.rested = None;
        }
        let mut events = Vec::new();
        let mut taken = false;
        for effect in effects {
            match effect {
                Effect::Reveal(reveal) => events.push(Event::Show(reveal)),
                Effect::Activate(key) => {
                    taken = true;
                    events.extend(self.choose(key, list));
                }
            }
        }
        if activates && !taken {
            events.extend(if self.commits() {
                match exact(&rows, &self.text) {
                    Some(key) => self.choose(key.clone(), list),
                    None => self.commit(list),
                }
            } else if rows.is_empty() || !self.text.trim().is_empty() {
                // The text finds nothing to choose, so leave it to be corrected.
                Vec::new()
            } else {
                self.close(Reason::None, None, list)
            });
        }
        events
    }

    fn chips(&mut self, input: chips::Input, list: &List<'_, K>) -> Vec<Event<K>> {
        let mut events = Vec::new();
        for effect in chips::on(input, list.chosen.len()) {
            match effect {
                Chips::Remove(at) => {
                    if let Some(key) = list.chosen.get(at) {
                        self.list.hold(None);
                        events.push(Event::Unpick(key.clone()));
                    }
                }
                Chips::Focus(focus) => events.push(Event::Focus(focus)),
                Chips::Nav(nav) if !self.open => {
                    events.extend(self.listed(listbox::Input::Nav(nav), list));
                }
                Chips::Nav(_) => {}
                Chips::Pass => events.push(Event::Pass),
            }
        }
        events
    }

    fn start(&mut self, opening: Opening, list: &List<'_, K>) -> Vec<Event<K>> {
        self.open = true;
        self.filter.open(list.rows);
        // A suggestion that was taken shows the others again.
        if self.entry == Entry::FreeText
            && opening != Opening::Typed
            && exact(&self.rows(list.rows), &self.text).is_none()
        {
            self.filter.retype(&self.text);
        }
        self.list = self.listbox();
        self.rested = None;
        let first = self.automatic(list);
        let chosen = first.as_ref().is_some_and(|key| list.chosen.contains(key));
        let rows = self.rows(list.rows);
        let edge = match opening {
            Opening::First if !chosen => rows.first(),
            Opening::Last if !chosen => rows.last(),
            Opening::Press | Opening::Typed | Opening::First | Opening::Last => None,
        };
        let stepped = edge.and_then(|at| rows.key(at)).cloned();
        self.light(stepped.or(first));
        self.moved = edge.is_some();
        vec![Event::Open]
    }

    fn start_shown(&mut self, opening: Opening, list: &List<'_, K>) -> Vec<Event<K>> {
        let mut events = self.start(opening, list);
        events.push(self.revealed(list));
        events
    }

    fn commits(&self) -> bool {
        self.entry == Entry::FreeText && !self.text.trim().is_empty()
    }

    fn commit(&mut self, list: &List<'_, K>) -> Vec<Event<K>> {
        let mut events = self.accept();
        match self.mode {
            Mode::Single => events.extend(self.shut(Reason::None, None, list)),
            Mode::Multiple => events.extend(self.empty_text(list)),
        }
        events
    }

    /// Send the text without the space around it.
    fn accept(&mut self) -> Vec<Event<K>> {
        let text = self.text.trim().to_owned();
        let mut events = vec![Event::Commit(text.clone())];
        if text != self.text {
            self.text.clone_from(&text);
            events.push(Event::Text(text));
        }
        events
    }

    /// Send text that was typed and then left.
    fn kept(&mut self, list: &List<'_, K>) -> Vec<Event<K>> {
        let fresh = match self.mode {
            Mode::Single => self.text.trim() != list.label,
            Mode::Multiple => true,
        };
        let emptied = self.form == Form::Field
            && self.mode == Mode::Single
            && self.text.trim().is_empty()
            && list.chosen.is_empty();
        if self.entry != Entry::FreeText || !fresh || !(self.commits() || emptied) {
            let spaced = self.commits() && self.text.trim() != self.text;
            return if spaced {
                self.accept().split_off(1)
            } else {
                Vec::new()
            };
        }
        let mut events = self.accept();
        if self.mode == Mode::Multiple {
            events.extend(self.empty_text(list));
        }
        events
    }

    fn choose(&mut self, key: K, list: &List<'_, K>) -> Vec<Event<K>> {
        let Some(label) = list.rows.iter().find_map(|row| match row {
            Row::Item(item) if item.enabled && item.key == key => Some(item.label),
            Row::Item(_) | Row::Label(_) | Row::Separator => None,
        }) else {
            return Vec::new();
        };
        match self.mode {
            Mode::Single => {
                let mut events = vec![Event::Pick(key)];
                events.extend(self.shut(Reason::ItemPress, Some(label), list));
                events
            }
            Mode::Multiple => {
                let mut events = vec![if list.chosen.contains(&key) {
                    Event::Unpick(key.clone())
                } else {
                    Event::Pick(key.clone())
                }];
                let emptied = self.empty_text(list);
                let sifted = !emptied.is_empty();
                events.extend(emptied);
                if self.list.held() != Some(&key) {
                    self.list.hold(Some(key));
                }
                self.moved = true;
                if sifted {
                    events.retain(|event| !matches!(event, Event::Show(_)));
                    events.push(self.revealed(list));
                }
                events
            }
        }
    }

    fn empty_text(&mut self, list: &List<'_, K>) -> Vec<Event<K>> {
        if self.text.is_empty() {
            return Vec::new();
        }
        self.text.clear();
        let mut events = vec![Event::Text(String::new())];
        if self.open {
            events.extend(self.sift(list));
        }
        events
    }

    fn close(&mut self, reason: Reason, fill: Option<&str>, list: &List<'_, K>) -> Vec<Event<K>> {
        if !self.open {
            return Vec::new();
        }
        let mut events = if reason == Reason::EscapeKey && self.mode == Mode::Multiple {
            self.empty_text(list)
        } else {
            self.kept(list)
        };
        events.extend(self.shut(reason, fill, list));
        events
    }

    fn shut(&mut self, reason: Reason, fill: Option<&str>, list: &List<'_, K>) -> Vec<Event<K>> {
        if !self.open {
            return Vec::new();
        }
        self.open = false;
        self.filter.close();
        self.list = self.listbox();
        self.rested = None;
        let mut events = vec![Event::Close(reason)];
        events.extend(self.settle(fill, list));
        events
    }

    fn settle(&mut self, fill: Option<&str>, list: &List<'_, K>) -> Vec<Event<K>> {
        let text = match (self.form, self.mode, self.entry) {
            (Form::Popup, Mode::Single | Mode::Multiple, Entry::ListOnly | Entry::FreeText) => {
                Some("")
            }
            (Form::Field, Mode::Single, Entry::ListOnly | Entry::FreeText) if fill.is_some() => {
                fill
            }
            (Form::Field, Mode::Single, Entry::ListOnly) => Some(list.label),
            (Form::Field, Mode::Multiple, Entry::ListOnly) => Some(""),
            (Form::Field, Mode::Single | Mode::Multiple, Entry::FreeText) => None,
        };
        match text {
            Some(text) if text != self.text => {
                text.clone_into(&mut self.text);
                vec![Event::Text(self.text.clone())]
            }
            Some(_) | None => Vec::new(),
        }
    }
}
