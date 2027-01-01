//! Suggestions that open at the caret after `@`, `/` or another trigger. Focus
//! stays in the text. Bind the text with [`crate::input`], then pass it through
//! [`field`]. While there are rows to show, mount a [`popup`] at the [`anchor`].

use leno::behavior::listbox::{Filtered, Pointer};
use leno::behavior::trigger::{Match, Rule};
use leno::pattern::trigger_menu::{Event, TriggerMenu};
use rune::{
    AutoComplete, El, HasPopup, InputCause, Key, KeyEvent, TextEdit, TextStyle, Tx, TxHandler,
};

pub use leno::behavior::filter::{Item, Matching, Row};
pub use leno::behavior::trigger;
pub use leno::pattern::trigger_menu::Input;

use crate::listbox::{self, Look, Mode, plain};
use crate::scroll_area::ScrollArea;
use crate::token_input::{self, TokenText};

#[cfg(test)]
mod tests;

/// What someone chose. Pass what it writes to [`Model::insert`], or leave the
/// text as it is to refuse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub key: String,
    /// The trigger and query that the choice replaces.
    pub found: Match,
}

/// The suggestions of one text field. Options have string keys.
#[derive(Clone, Debug)]
pub struct Model {
    core: TriggerMenu<String>,
    pointer: Pointer,
    area: ScrollArea,
    /// The key that chose or closed is still down.
    spent: bool,
}

impl Model {
    pub fn new(rules: impl Into<Vec<Rule>>) -> Self {
        Self {
            core: TriggerMenu::new(rules),
            pointer: Pointer::default(),
            area: ScrollArea::new(),
            spent: false,
        }
    }

    /// Use [`Matching::External`] for rows that a server matched and ordered,
    /// and send [`Input::RowsChanged`] when they arrive.
    #[must_use]
    pub fn matching(mut self, matching: Matching) -> Self {
        self.core = self.core.matching(matching);
        self
    }

    /// Where the list is scrolled, for its viewport and bars.
    pub fn area(&self) -> &ScrollArea {
        &self.area
    }

    /// The trigger and query that the list is open for. Its `rule` tells which
    /// rows to pass.
    pub fn active(&self) -> Option<&Match> {
        self.core.active()
    }

    pub fn is_open(&self) -> bool {
        self.active().is_some()
    }

    /// The matching rows, best first, with the headings of their groups.
    pub fn shown<'a>(&self, rows: &[Row<'a, String>]) -> Filtered<'a, String> {
        self.core.shown(rows)
    }

    /// The option that Return picks among rows from [`Model::shown`].
    pub fn highlight_in(&self, shown: &Filtered<'_, String>) -> Option<String> {
        self.core.highlight_in(shown)
    }

    /// Apply an input to the list with this `id`. Returns what was chosen.
    pub fn on(
        &mut self,
        id: &str,
        input: Input<String>,
        rows: &[Row<'_, String>],
        tx: &mut Tx,
    ) -> Option<Choice> {
        let mut choice = None;
        for event in self.core.on(input, rows) {
            match event {
                Event::Choose { key, found } => choice = Some(Choice { key, found }),
                Event::Show(target) => listbox::reveal_headed(id, &target, tx),
            }
        }
        choice
    }

    /// Put text or a token and one space in place of a chosen trigger and query,
    /// as one undo step. `edit` holds the text that the list follows, from
    /// [`token_input::editor`] if `with` has tokens.
    pub fn insert(&mut self, edit: &mut TextEdit, found: &Match, with: impl Into<TokenText>) {
        let mut with = with.into();
        if let Some(change) = self.core.write(found, with.text()) {
            with.push_text(" ");
            token_input::replace(edit, change.range, with);
        }
    }

    fn key(&mut self, event: &KeyEvent, lit: bool, drawn: bool, repeat: bool) -> Route {
        let bare = plain(event) && !event.mods.shift;
        let once = matches!(event.key, Key::Enter | Key::Tab | Key::Escape);
        if repeat && self.spent && once {
            return Route::Taken(None);
        }
        self.spent = false;
        if is_open_shortcut(event) {
            return Route::Taken(Some(Input::Open));
        }
        if !drawn || !self.is_open() {
            return Route::Editor;
        }
        if bare && event.key == Key::Escape {
            self.spent = true;
            return Route::Taken(Some(Input::Escape));
        }
        if !lit {
            return Route::Editor;
        }
        if bare && once {
            self.spent = true;
            return Route::Taken((!repeat).then_some(Input::Return));
        }
        match listbox::text_navigation(event) {
            Some(nav) => Route::Taken(Some(Input::Nav(nav))),
            None => Route::Editor,
        }
    }
}

enum Route {
    Taken(Option<Input<String>>),
    Editor,
}

/// Ctrl+Space.
fn is_open_shortcut(event: &KeyEvent) -> bool {
    let mods = event.mods;
    mods.ctrl
        && !(mods.alt || mods.shift || mods.logo)
        && matches!(&event.key, Key::Text(text) if text == " ")
}

/// What the list has to hear of an editor's text and caret.
fn text(edit: &TextEdit, by_user: bool) -> Input<String> {
    let (start, end) = edit.range();
    Input::Text {
        text: token_input::value(edit).text().to_owned(),
        caret: (start == end).then(|| token_input::offset(edit, end)),
        by_user,
    }
}

/// Undo and assistive technology do not open the list.
fn by_user(tx: &Tx) -> bool {
    !matches!(
        tx.input_cause(),
        Some(InputCause::Undo | InputCause::Redo | InputCause::Replace)
    )
}

/// Bind a `text_input` that is already bound to `edit` to the list with this
/// `id`. `highlight` comes from [`Model::highlight_in`], and `drawn` says whether
/// an open list has anything to show.
pub fn field<S: 'static>(
    element: El,
    id: &str,
    highlight: Option<&String>,
    drawn: bool,
    edit: impl Fn(&mut S) -> &mut TextEdit + Clone + 'static,
    get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
    send: impl Fn(&mut S, Input<String>, &mut Tx) + Clone + 'static,
) -> El {
    let lit = highlight.is_some();
    let (typed, moved, focus) = (send.clone(), send.clone(), send.clone());
    let (change, caret, entered) = (edit.clone(), edit.clone(), edit.clone());
    listbox::active(element, id, highlight.filter(|_| drawn))
        .has_popup(HasPopup::Listbox)
        .auto_complete(AutoComplete::List)
        .controls(format!("{id}-list"))
        .expanded(drawn)
        .chain_on_input_change_handler(TxHandler::new(move |s: &mut S, tx| {
            let edit = change(s);
            if !edit.is_composing() {
                let input = text(edit, by_user(tx));
                typed(s, input, tx);
            }
        }))
        .chain_on_input_selection_handler(TxHandler::new(move |s: &mut S, tx| {
            let edit = caret(s);
            if !edit.is_composing() {
                let input = text(edit, false);
                moved(s, input, tx);
            }
        }))
        .chain_on_focus_change(move |s: &mut S, inside, tx| {
            let input = if inside {
                text(entered(s), false)
            } else {
                Input::Blur
            };
            focus(s, input, tx);
        })
        .chain_on_input_key(move |s: &mut S, event, tx| {
            if edit(s).is_composing() {
                return false;
            }
            match get(s).key(event, lit, drawn, tx.key_repeat()) {
                Route::Taken(input) => {
                    if let Some(input) = input {
                        send(s, input, tx);
                    }
                    true
                }
                Route::Editor => false,
            }
        })
}

/// The line that the list opens at, from where the trigger starts. `caret` is
/// what `Cx::caret` returns for the `field`, and `style` is the font of its text.
pub fn anchor(caret: [f32; 4], field: &str, model: &Model, style: TextStyle) -> [f32; 4] {
    let [x, y, _, height] = caret;
    let typed = model.core.typed().unwrap_or_default();
    let (width, _) = rune::text::measure(typed, &[], style, None);
    let edge = rune::memo::window_layout(field).map_or(0.0, |[left, ..]| left);
    [(x - width).max(edge), y, 0.0, height]
}

/// Put the frame around the [`list`] at an [`anchor`]. It opens below, or above
/// where that has more room, and keeps its side while someone types. Mount it
/// only while open, inside an overlay root.
pub fn popup(element: El, id: &str, field: &str, anchor: [f32; 4], gap: f32) -> El {
    let key = format!("{id}-popup");
    let side = rune::memo::anchor_placement(&key).map_or(rune::Side::Bottom, |(side, _)| side);
    let frame = element
        .key(key)
        .anchored_rect_fit(anchor, side, rune::Align::Start, gap)
        .anchored_scope(field);
    crate::overlay::surface(id, listbox::frame(frame))
}

/// Bind the options, inside a [`popup`].
pub fn list(element: El, id: &str) -> El {
    listbox::list(element, id, Mode::Single)
}

/// An option of the list. Only a moving pointer lights it.
pub fn item<S: 'static>(
    element: El,
    id: &str,
    row: &Item<'_, String>,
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
