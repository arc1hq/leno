//! The rows of a list: options, group headings and separators.

use std::{cell::RefCell, rc::Rc};

use gpui::{
    App, Bounds, DispatchPhase, Div, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent,
    Pixels, Point, Role, SharedString, Stateful, Window, canvas, prelude::*,
};
pub use leno::behavior::filter::{Item, Row};
use leno::behavior::{
    collection::Collection,
    filter::Filter,
    listbox::{Pointer as Still, Reveal},
    roving::Orientation,
};

use crate::scroll_area::ScrollArea;

/// One row to draw.
#[derive(Clone, Copy, Debug)]
pub enum Face<'a> {
    Option(Choice<'a>),
    Heading(&'a str),
    Separator,
}

/// An option and its state. `lit` follows the keyboard and the pointer.
#[derive(Clone, Copy, Debug)]
pub struct Choice<'a> {
    pub key: &'a str,
    pub label: &'a str,
    pub enabled: bool,
    pub lit: bool,
    pub chosen: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Held {
    Item {
        key: String,
        label: SharedString,
        search: Option<SharedString>,
        enabled: bool,
        group: Option<usize>,
    },
    Label(usize),
    Separator,
}

/// The rows of the last render, for the events before the next one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Rows(Rc<Vec<Held>>);

impl Rows {
    pub fn new(rows: &[Row<'_, String>]) -> Self {
        let rows = rows.iter().map(|row| match row {
            Row::Item(item) => Held::Item {
                key: item.key.clone(),
                label: item.label.to_owned().into(),
                search: item.search.map(|text| text.to_owned().into()),
                enabled: item.enabled,
                group: item.group,
            },
            Row::Label(group) => Held::Label(*group),
            Row::Separator => Held::Separator,
        });
        Self(Rc::new(rows.collect()))
    }

    pub fn view(&self) -> Vec<Row<'_, String>> {
        let rows = self.0.iter().map(|row| match row {
            Held::Item {
                key,
                label,
                search,
                enabled,
                group,
            } => Row::Item(Item {
                key: key.clone(),
                label,
                search: search.as_deref(),
                enabled: *enabled,
                group: *group,
            }),
            Held::Label(group) => Row::Label(*group),
            Held::Separator => Row::Separator,
        });
        rows.collect()
    }

    /// Whether there is no option.
    pub fn is_empty(&self) -> bool {
        !self.0.iter().any(|row| matches!(row, Held::Item { .. }))
    }

    /// How many options follow the one with this key.
    pub fn after(&self, key: &str) -> Option<usize> {
        let mut keys = self.keys();
        keys.by_ref().find(|(k, _)| *k == key)?;
        Some(keys.count())
    }

    /// The last enabled option other than `key`.
    pub fn last_but(&self, key: &str) -> Option<String> {
        let last = self.keys().filter(|(k, enabled)| *enabled && *k != key);
        last.last().map(|(key, _)| key.to_owned())
    }

    fn keys(&self) -> impl Iterator<Item = (&str, bool)> {
        self.0.iter().filter_map(|row| match row {
            Held::Item { key, enabled, .. } => Some((key.as_str(), *enabled)),
            Held::Label(_) | Held::Separator => None,
        })
    }

    pub fn label(&self, key: &str) -> Option<SharedString> {
        self.0.iter().find_map(|row| match row {
            Held::Item { key: k, label, .. } if k == key => Some(label.clone()),
            Held::Item { .. } | Held::Label(_) | Held::Separator => None,
        })
    }
}

/// Rows with nothing filtered out.
pub(crate) fn every<'a>(rows: &[Row<'a, String>]) -> Collection<'a, String> {
    Filter::default().rows(rows)
}

/// What the pointer did to an option.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Pointer {
    Point(String),
    Leave,
    Press(String, gpui::Modifiers),
}

pub(crate) type Send = Rc<dyn Fn(Pointer, &mut Window, &mut App)>;

/// Tells a pointer that moves from one that rests while rows move under it.
#[derive(Clone, Default)]
pub(crate) struct Motion(Rc<RefCell<Track>>);

#[derive(Default)]
struct Track {
    pointer: Still,
    seen: bool,
    /// The option last pointed at.
    over: Option<String>,
}

impl Motion {
    /// Start over from where the pointer rests now, as when a list opens.
    pub fn restart(&self) {
        self.0.take();
    }

    /// The rows are about to move, or a key took the highlight.
    pub fn still(&self) {
        let mut track = self.0.borrow_mut();
        track.pointer.still();
        track.over = None;
    }

    fn report(&self, at: Point<Pixels>) -> bool {
        let at = [at.x.as_f32(), at.y.as_f32()];
        self.0.borrow_mut().pointer.report(at)
    }

    /// Report a pointer that moves onto an option.
    pub fn watch(&self, el: Stateful<Div>, key: String, send: Send) -> Stateful<Div> {
        let motion = self.clone();
        el.on_mouse_move(move |event, window, cx| {
            if !motion.report(event.position) {
                return;
            }
            let last = motion.0.borrow_mut().over.replace(key.clone());
            if last.as_ref() != Some(&key) {
                send(Pointer::Point(key.clone()), window, cx);
            }
        })
    }

    /// Follow the pointer over the whole window. Put this beside the list, not
    /// inside its view.
    pub fn follow(
        &self,
        area: &ScrollArea,
        send: Send,
        window: &Window,
    ) -> impl IntoElement + use<> {
        let mut track = self.0.borrow_mut();
        if !track.seen {
            track.seen = true;
            let at = window.mouse_position();
            track.pointer.report([at.x.as_f32(), at.y.as_f32()]);
        }
        drop(track);
        let (motion, area) = (self.clone(), area.clone());
        let listen = move |_, (), window: &mut Window, _: &mut App| {
            let (exit, gone) = (motion.clone(), send.clone());
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || !motion.report(event.position) {
                    return;
                }
                let inside = area.handle().bounds().contains(&event.position);
                if !inside && motion.0.borrow_mut().over.take().is_some() {
                    send(Pointer::Leave, window, cx);
                }
            });
            window.on_mouse_event(move |_: &MouseExitEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && exit.0.borrow_mut().over.take().is_some() {
                    gone(Pointer::Leave, window, cx);
                }
            });
        };
        canvas(|_, _, _| (), listen).absolute().size_0()
    }
}

pub(crate) struct List<'a> {
    pub id: &'a str,
    /// Every visible row, in order.
    pub rows: &'a [Row<'a, String>],
    pub groups: &'a [SharedString],
    pub lit: Option<&'a str>,
    pub chosen: &'a [String],
    pub motion: &'a Motion,
    /// A disabled list only shows its rows.
    pub send: Option<Send>,
}

impl List<'_> {
    /// Add the rows to the element that scrolls them.
    pub fn fill(self, view: Stateful<Div>, face: impl Fn(Face<'_>) -> Div) -> Stateful<Div> {
        self.fill_described(view, face, |_| SharedString::default())
    }

    /// [`Self::fill`] with more for assistive technology to say about an option.
    pub fn fill_described(
        self,
        view: Stateful<Div>,
        face: impl Fn(Face<'_>) -> Div,
        describe: impl Fn(&str) -> SharedString,
    ) -> Stateful<Div> {
        let options = |row: &&Row<'_, String>| matches!(row, Row::Item(_));
        let size = self.rows.iter().filter(options).count();
        let mut position = 0;
        let mut view = view.flex().flex_col();
        for (at, row) in self.rows.iter().enumerate() {
            let el = match row {
                Row::Separator => face(Face::Separator).id(("separator", at)).flex_none(),
                Row::Label(group) => {
                    let name = self.groups.get(*group).cloned().unwrap_or_default();
                    face(Face::Heading(&name))
                        .id(("heading", at))
                        .role(Role::Label)
                        .aria_label(name.clone())
                        .aria_value(name)
                        .flex_none()
                }
                Row::Item(item) => {
                    position += 1;
                    let note = describe(&item.key);
                    self.option(item, &face)
                        .when(item.enabled && !note.is_empty(), |el| {
                            el.aria_description(note)
                        })
                        .aria_position_in_set(position)
                        .aria_size_of_set(size)
                }
            };
            view = view.child(el);
        }
        view
    }

    fn option(&self, item: &Item<'_, String>, face: impl Fn(Face<'_>) -> Div) -> Stateful<Div> {
        let choice = Choice {
            key: &item.key,
            label: item.label,
            enabled: item.enabled && self.send.is_some(),
            lit: self.lit == Some(item.key.as_str()),
            chosen: self.chosen.contains(&item.key),
        };
        let key = format!("{}:option:{}", self.id, item.key);
        let el = face(Face::Option(choice))
            .debug_selector(move || key)
            .id(SharedString::from(item.key.clone()))
            .role(Role::ListBoxOption)
            .aria_label(item.label.to_owned())
            .aria_selected(choice.chosen)
            .when(choice.lit, Stateful::aria_active_descendant)
            .flex_none();
        let Some(send) = self.send.clone().filter(|_| item.enabled) else {
            return el.aria_description("Disabled");
        };
        let el = self.motion.watch(el, item.key.clone(), send.clone());
        let key = item.key.clone();
        el.on_click(move |event, window, cx| {
            let modifiers = event.modifiers();
            send(Pointer::Press(key.clone(), modifiers), window, cx);
        })
    }
}

/// Keep a press on a list from moving focus out of the field above it.
pub(crate) fn hold_focus(_: &MouseDownEvent, window: &mut Window, cx: &mut App) {
    window.prevent_default();
    cx.stop_propagation();
}

/// A floating list. Presses inside it keep focus where it is.
pub(crate) fn floating(panel: Stateful<Div>) -> Stateful<Div> {
    panel.occlude().on_mouse_down(MouseButton::Left, hold_focus)
}

/// Scroll a row into view, along with the heading of the group it leads. The
/// view keeps this until it is laid out.
pub(crate) fn reveal(area: &ScrollArea, rows: &[Row<'_, String>], target: &Reveal<String>) {
    let scroll = area.handle();
    let (key, leads) = match target {
        Reveal::Start => {
            area.set_offset(Orientation::Vertical, 0.);
            // This also drops an earlier target.
            scroll.scroll_to_item(0);
            return;
        }
        Reveal::Head(key) => (key, true),
        Reveal::Row(key) => (key, false),
    };
    let at = rows.iter().position(|row| match row {
        Row::Item(item) => item.key == *key,
        Row::Label(_) | Row::Separator => false,
    });
    let Some(at) = at else {
        return;
    };
    // From below, the heading is already in view over the row.
    let above = |row: Bounds<Pixels>| row.top() + scroll.offset().y < scroll.bounds().top();
    let head = at.checked_sub(1).filter(|_| leads);
    let head = head.filter(|&at| scroll.bounds_for_item(at).is_some_and(above));
    scroll.scroll_to_item(head.unwrap_or(at));
}

/// Where to scroll for an option that is already highlighted.
pub(crate) fn place(rows: &Collection<'_, String>, key: &String) -> Option<Reveal<String>> {
    leno::behavior::listbox::reveal(rows, rows.reaches(key)?)
}
