//! Suggestions that open at the caret after `@`, `/` or another trigger. Focus
//! stays in the text. Keep an [`Entity<TriggerMenu>`] beside the [`Editor`] it
//! belongs to and subscribe to [`Event`]. The field needs no binding of its own:
//! while an option is highlighted, the editor hands the arrow keys, Enter, Tab
//! and Escape to the list. On each render call [`TriggerMenu::sync`], then show
//! [`TriggerMenu::popup`] anywhere after the field.

use std::{cell::Cell, rc::Rc};

use gpui::{
    Anchor, AnyElement, App, AvailableSpace, Bounds, Context, Div, Entity, EventEmitter, Focusable,
    KeyDownEvent, Pixels, Role, SharedString, Stateful, WeakEntity, Window,
    accesskit::{AutoComplete, HasPopup},
    canvas, deferred, div,
    prelude::*,
    px,
};
pub use leno::behavior::{
    filter::Matching,
    trigger::{Boundary, Match, Rule},
};
use leno::{
    behavior::listbox::Focus as Keys,
    pattern::trigger_menu::{Event as Effect, Input, TriggerMenu as Core},
};

pub use crate::combobox::Room;
pub use crate::rows::{Choice, Face, Item, Row};
use crate::{
    combobox::describe_active,
    cover::{Cover, cover},
    held::is_held,
    input::{self, Editor, TokenText},
    listbox::navigation,
    panels::{MARGIN, attached},
    rows::{self, List, Motion, Pointer},
    scroll_area::{Axis, ScrollArea},
};

/// What someone chose. Pass what it writes to [`TriggerMenu::insert`], or leave
/// the text as it is to refuse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub key: String,
    /// The trigger and query that the choice replaces.
    pub found: Match,
}

/// The list for one render.
#[derive(Clone, Copy)]
pub struct Popup<'a> {
    pub id: &'a str,
    pub name: &'a str,
    /// The headings that `Row::Label` refers to by index.
    pub groups: &'a [SharedString],
    /// From [`TriggerMenu::room`].
    pub room: Room,
    /// What to say about the option with this key after its label. Empty for none.
    pub describe: &'a dyn Fn(&str) -> SharedString,
}

/// Model for the suggestions of one editor.
pub struct TriggerMenu {
    core: Core<String>,
    editor: Entity<Editor>,
    rows: rows::Rows,
    /// The matching rows, best first.
    shown: rows::Rows,
    lit: Option<String>,
    /// A key that chose or closed is still down.
    spent: bool,
    motion: Motion,
    area: ScrollArea,
    /// Where the open list is.
    list: Rc<Cell<Bounds<Pixels>>>,
    cover: Option<Cover>,
    /// A list without a row draws nothing.
    bare: bool,
}

impl EventEmitter<Event> for TriggerMenu {}

impl TriggerMenu {
    /// Follow `editor`, which then belongs to this menu alone.
    pub fn new(
        editor: &Entity<Editor>,
        rules: impl Into<Vec<Rule>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let menu = cx.weak_entity();
        editor.update(cx, |editor, _| editor.attach(menu));
        cx.observe_in(editor, window, |this, _, window, cx| {
            this.follow(window, cx);
        })
        .detach();
        cx.subscribe_in(editor, window, |this, _, event, window, cx| match event {
            input::Event::Focus(false) => this.close(window, cx),
            input::Event::Focus(true) | input::Event::Change | input::Event::Submit => {}
        })
        .detach();
        let mut this = Self {
            core: Core::new(rules),
            editor: editor.clone(),
            rows: rows::Rows::default(),
            shown: rows::Rows::default(),
            lit: None,
            spent: false,
            motion: Motion::default(),
            area: ScrollArea::new("options", cx),
            list: Rc::default(),
            cover: None,
            bare: false,
        };
        let text = editor.read(cx).text().to_owned();
        let start = Input::Text {
            text,
            caret: None,
            by_user: false,
        };
        this.apply(start, window, cx);
        this
    }

    /// Use [`Matching::External`] for rows that a server matched and ordered.
    pub fn set_matching(&mut self, matching: Matching) {
        self.core = self.core.clone().matching(matching);
    }

    /// Draw no list while no row matches. Escape then goes to what is around the
    /// field.
    pub fn hide_when_empty(&mut self, hide: bool) {
        self.bare = hide;
    }

    /// The trigger and query that the list is open for. Its `rule` tells which
    /// rows to pass to [`Self::sync`].
    pub fn active(&self) -> Option<&Match> {
        self.core.active()
    }

    pub fn is_open(&self) -> bool {
        self.active().is_some()
    }

    /// Whether an open list has something to draw.
    pub fn is_shown(&self) -> bool {
        self.is_open() && !(self.bare && self.is_empty())
    }

    /// Whether no option matches the query.
    pub fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }

    /// The option that Enter picks.
    pub fn highlight(&self) -> Option<&str> {
        self.lit.as_deref()
    }

    pub fn editor(&self) -> &Entity<Editor> {
        &self.editor
    }

    /// The scrolling of the open list, for drawing bars over it.
    pub fn area(&self) -> &ScrollArea {
        &self.area
    }

    /// Open the list if the caret is after a trigger, also one that was dismissed.
    /// Ctrl+Space does the same.
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.apply(Input::Open, window, cx);
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.apply(Input::Blur, window, cx);
    }

    /// Put text or a token and one space in place of a chosen trigger and query,
    /// as one undo step.
    pub fn insert(
        &mut self,
        found: &Match,
        with: impl Into<TokenText>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut with = with.into();
        let Some(edit) = self.core.write(found, with.text()) else {
            return;
        };
        with.push_text(" ");
        self.editor.update(cx, |editor, cx| {
            editor.replace(edit.range, with, window, cx);
        });
    }

    /// Take the rows of this render, for the trigger in [`Self::active`]. Every key
    /// is unique, and the rows of one group follow its label.
    pub fn sync(model: &Entity<Self>, rows: &[Row<'_, String>], window: &mut Window, cx: &mut App) {
        let rows = rows::Rows::new(rows);
        if model.read(cx).rows != rows {
            model.update(cx, |this, cx| {
                this.rows = rows;
                this.apply(Input::RowsChanged, window, cx);
            });
        }
    }

    /// The editor changed its text or caret, or only blinked.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let editor = self.editor.read(cx);
        if editor.is_composing() {
            return;
        }
        let focused = editor.focus_handle(cx).is_focused(window);
        let selection = editor.selection();
        let caret = selection.is_empty().then_some(selection.start);
        let changed = !self.core.is_at(editor.text(), caret);
        if changed {
            let input = Input::Text {
                text: editor.text().to_owned(),
                caret,
                by_user: editor.is_by_user() && focused,
            };
            self.apply(input, window, cx);
        }
    }

    fn apply(&mut self, input: Input<String>, window: &mut Window, cx: &mut Context<Self>) {
        let was = self.active().map(|found| (found.rule, found.range.start));
        let pointed = matches!(input, Input::Point(_));
        let rows = self.rows.clone();
        let view = rows.view();
        let effects = self.core.on(input, &view);
        let now = self.active().map(|found| (found.rule, found.range.start));
        if !pointed {
            self.motion.still();
        }
        if was != now {
            self.motion.restart();
            self.list.take();
            self.cover = now.map(|_| {
                let list = self.list.clone();
                cover(move |at| list.get().contains(&at), window, cx)
            });
            if was.map(|was| was.0) != now.map(|now| now.0) {
                // The rows of another trigger arrive with the next render.
                self.rows = rows::Rows::default();
            }
        }
        let held = self.rows.clone();
        let view = held.view();
        let shown = self.core.shown(&view);
        self.lit = self.core.highlight_in(&shown);
        if !pointed {
            self.shown = rows::Rows::new(shown.rows());
        }
        for effect in effects {
            match effect {
                Effect::Choose { key, found } => cx.emit(Event { key, found }),
                Effect::Show(target) => rows::reveal(&self.area, &self.shown.view(), &target),
            }
        }
        cx.notify();
    }

    /// Offer a key of `editor` to its menu. Returns whether the menu used it.
    pub(crate) fn key(
        editor: &Entity<Editor>,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let state = editor.read(cx);
        if event.prefer_character_input || state.is_composing() {
            return false;
        }
        let menu = state.menu().and_then(WeakEntity::upgrade);
        menu.is_some_and(|menu| menu.update(cx, |this, cx| this.press(event, window, cx)))
    }

    fn press(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let held = is_held(event, cx);
        let mods = event.keystroke.modifiers;
        let key = event.keystroke.key.as_str();
        if held && self.spent && matches!(key, "enter" | "tab" | "escape") {
            return true;
        }
        self.spent = false;
        if key == "space" && mods.control && mods.number_of_modifiers() == 1 {
            self.open(window, cx);
            return self.is_open();
        }
        if !self.is_shown() {
            return false;
        }
        if key == "escape" && !mods.modified() {
            self.spent = true;
            self.apply(Input::Escape, window, cx);
            return true;
        }
        if self.lit.is_none() {
            return false;
        }
        if let Some(nav) = navigation(event, Keys::Virtual) {
            self.apply(Input::Nav(nav), window, cx);
            return true;
        }
        if matches!(key, "enter" | "tab") && !mods.modified() {
            if !held {
                self.spent = true;
                self.apply(Input::Return, window, cx);
            }
            return true;
        }
        false
    }

    /// Tell assistive technology about the list from the field that has focus.
    pub(crate) fn describe(&self, field: Stateful<Div>) -> Stateful<Div> {
        let open = self.is_shown();
        let active = self.highlight().filter(|_| open);
        let active = active.and_then(|key| Some((self.rows.label(key)?, true)));
        field
            .aria_expanded(open)
            .a11y_synthetic_children(move |tree| {
                let node = tree.parent_node();
                node.set_has_popup(HasPopup::Listbox);
                node.set_auto_complete(AutoComplete::List);
                describe_active(tree, active);
            })
    }

    /// The side of the caret's line for a list that wants `size`. It opens below
    /// unless it only fits, or fits better, above. Pass the height of every row, so
    /// that the list keeps its side while someone types. `None` while the trigger
    /// is scrolled out of view.
    pub fn room(
        &self,
        gap: Pixels,
        size: gpui::Size<Pixels>,
        window: &Window,
        cx: &App,
    ) -> Option<Room> {
        let at = self.editor.read(cx).bounds_at(self.active()?.range.start)?;
        let view = window.viewport_size();
        let (over, under) = (at.top(), view.height - at.bottom());
        let above = under - gap - MARGIN < size.height && over > under;
        let most = if above { over } else { under };
        Some(Room {
            above,
            gap,
            width: size.width.min(view.width - MARGIN * 2.).max(px(1.)),
            height: (most - gap - MARGIN).max(px(1.)),
        })
    }

    /// The open list, from where the trigger starts. `panel` draws the surface
    /// around the view, which holds the rows and scrolls them. Put it after the
    /// field, outside the element that clips it.
    pub fn popup(
        model: &Entity<Self>,
        popup: Popup<'_>,
        face: impl Fn(Face<'_>) -> Div,
        panel: impl FnOnce(Stateful<Div>, Stateful<Div>) -> AnyElement,
        window: &Window,
        cx: &App,
    ) -> Option<AnyElement> {
        let this = model.read(cx);
        let start = this.active().filter(|_| this.is_shown())?.range.start;
        let events = model.clone();
        let send: rows::Send = Rc::new(move |pointer, window, cx| {
            let input = match pointer {
                Pointer::Point(key) => Input::Point(key),
                Pointer::Press(key, _) => Input::Press(key),
                // The last option stays highlighted for Enter.
                Pointer::Leave => return,
            };
            events.update(cx, |this, cx| this.apply(input, window, cx));
        });
        let track = this.motion.follow(&this.area, send.clone(), window);
        let id = format!("{}:list", popup.id);
        let view = List {
            id: popup.id,
            rows: &this.shown.view(),
            groups: popup.groups,
            lit: this.highlight(),
            chosen: &[],
            motion: &this.motion,
            send: Some(send),
        }
        .fill_described(div().id("view"), face, popup.describe);
        let list = this.list.clone();
        let measure = canvas(move |at, _, _| list.set(at), |_, (), _, _| {});
        let close = model.clone();
        let base = rows::floating(div().id(SharedString::from(id.clone())))
            .debug_selector(move || id)
            .child(track)
            .child(measure.absolute().inset_0().size_full())
            .on_mouse_down_out(move |_, window, cx| {
                close.update(cx, |this, cx| this.close(window, cx));
            })
            .role(Role::ListBox)
            .aria_label(popup.name.to_owned());
        let list = panel(base, this.area.view(view, Axis::Vertical));
        let edge = if popup.room.above {
            Anchor::TopLeft
        } else {
            Anchor::BottomLeft
        };
        let editor = this.editor.clone();
        // The line may have wrapped in this very frame, so place the list once the
        // text is laid out.
        let place = canvas(
            move |_, window, cx| {
                let at = editor.read(cx).bounds_at(start)?;
                let mut list = attached(at, edge, popup.room.gap)
                    .child(list)
                    .into_any_element();
                let room = window.viewport_size().map(AvailableSpace::Definite);
                list.prepaint_as_root(gpui::Point::default(), room, window, cx);
                Some(list)
            },
            |_, list, window, cx| {
                if let Some(mut list) = list {
                    list.paint(window, cx);
                }
            },
        )
        .absolute()
        .size_0();
        Some(deferred(place).priority(100).into_any_element())
    }
}
