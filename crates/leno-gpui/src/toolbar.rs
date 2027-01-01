//! One Tab stop for a bar of controls. [`Toolbar::stops`] gives each control
//! its focus handle, and [`Stops::bind`] attaches it with the arrow keys.

use std::{collections::HashMap, rc::Rc};

use gpui::{
    App, Div, ElementId, FocusHandle, KeyDownEvent, Role, SharedString, Stateful, Window,
    prelude::*,
};
pub use leno::behavior::roving::Orientation;
use leno::behavior::{
    collection::{Collection, Item as Entry},
    roving::{self, Arrow, Axis, Nav, Rove},
};

/// One control, in visual order. Keys keep focus on a control as others come
/// and go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub key: SharedString,
    pub enabled: bool,
}

#[derive(Clone, Debug)]
#[must_use]
pub struct Toolbar {
    id: ElementId,
    orientation: Orientation,
    rtl: bool,
    clamped: bool,
    entry: Option<SharedString>,
}

#[derive(Default)]
struct Handles {
    keyed: HashMap<SharedString, FocusHandle>,
    last: Option<SharedString>,
    /// Where the last stop was, to stay near it once it is gone.
    at: usize,
}

impl Toolbar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            orientation: Orientation::Horizontal,
            rtl: false,
            clamped: false,
            entry: None,
        }
    }

    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /// Stop at the ends instead of going around.
    pub(crate) fn clamped(mut self) -> Self {
        self.clamped = true;
        self
    }

    /// Let Tab enter at this key, instead of where focus was last.
    pub(crate) fn enter_at(mut self, key: SharedString) -> Self {
        self.entry = Some(key);
        self
    }

    /// Match the focus handles to the controls of this render. Focus moves to
    /// a neighbor when the control that has it is disabled or gone.
    pub fn stops(self, items: &[Item], window: &mut Window, cx: &mut App) -> Stops {
        let rows: Collection<'static, SharedString> = items
            .iter()
            .map(|item| Entry::new(item.key.clone()).enabled(item.enabled))
            .collect();
        let state =
            window.use_keyed_state((self.id.clone(), "stops"), cx, |_, _| Handles::default());
        let handles = state.update(cx, |state, cx| {
            let had_focus = state.keyed.values().any(|focus| focus.is_focused(window));
            let mut before = std::mem::take(&mut state.keyed);
            let mut handles: Vec<_> = items
                .iter()
                .map(|item| {
                    let focus = before.remove(&item.key);
                    let focus = focus.unwrap_or_else(|| cx.focus_handle());
                    state.keyed.insert(item.key.clone(), focus.clone());
                    focus
                })
                .collect();
            let holding = handles.iter().position(|focus| focus.is_focused(window));
            let holding = holding.filter(|&at| rows.reachable(at));
            if let Some(at) = holding {
                state.last = rows.key(at).cloned();
            }
            let last = self.entry.as_ref().or(state.last.as_ref());
            let last = last.and_then(|key| rows.reaches(key));
            let near = || {
                let (before, after) = (0..state.at, state.at..handles.len());
                after.chain(before.rev()).find(|&at| rows.reachable(at))
            };
            let stop = holding.or(last).or_else(near);
            state.at = stop.unwrap_or(state.at);
            if had_focus && holding.is_none() {
                match stop.and_then(|at| handles.get(at)) {
                    Some(focus) => focus.focus(window, cx),
                    None => window.blur(cx),
                }
            }
            for (at, focus) in handles.iter_mut().enumerate() {
                *focus = focus.clone().tab_stop(stop == Some(at));
            }
            handles
        });
        Stops(Rc::new(Bar {
            rows,
            handles,
            orientation: self.orientation,
            rtl: self.rtl,
            looping: !self.clamped,
        }))
    }
}

struct Bar {
    rows: Collection<'static, SharedString>,
    handles: Vec<FocusHandle>,
    orientation: Orientation,
    rtl: bool,
    looping: bool,
}

/// The focus handles of one render.
#[derive(Clone)]
pub struct Stops(Rc<Bar>);

impl Stops {
    /// Bind the control at this index. A disabled one is left alone.
    pub fn bind(&self, at: usize, control: Stateful<Div>) -> Stateful<Div> {
        let Some(focus) = self.0.handles.get(at).filter(|_| self.0.rows.reachable(at)) else {
            return control;
        };
        let bar = self.0.clone();
        control
            .track_focus(focus)
            .on_key_down(move |event, window, cx| bar.key(at, event, window, cx))
    }

    /// Whether the control has focus and the keyboard was used last.
    pub(crate) fn is_focus_visible(&self, at: usize, window: &Window) -> bool {
        let focus = self.0.handles.get(at);
        window.last_input_was_keyboard() && focus.is_some_and(|focus| focus.is_focused(window))
    }

    /// Give the bar around the controls its role.
    pub fn root(&self, bar: Stateful<Div>, name: impl Into<SharedString>) -> Stateful<Div> {
        bar.role(Role::Toolbar)
            .aria_label(name)
            .aria_orientation(match self.0.orientation {
                Orientation::Horizontal => gpui::Orientation::Horizontal,
                Orientation::Vertical => gpui::Orientation::Vertical,
            })
    }
}

impl Bar {
    fn key(&self, at: usize, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let key = &event.keystroke;
        // Keys from something inside a control are its own.
        let focused = self.handles[at].is_focused(window);
        if !focused || key.modifiers.modified() || window.default_prevented() {
            return;
        }
        let axis = Axis::from(self.orientation);
        let nav = match key.key.as_str() {
            "home" => Some(Nav::First),
            "end" => Some(Nav::Last),
            "left" => axis.nav(Arrow::Left.inline(self.rtl)),
            "right" => axis.nav(Arrow::Right.inline(self.rtl)),
            "up" => axis.nav(Arrow::Up),
            "down" => axis.nav(Arrow::Down),
            _ => None,
        };
        let Some(nav) = nav else {
            return;
        };
        window.prevent_default();
        cx.stop_propagation();
        let options = Rove {
            looping: self.looping,
            ..Rove::default()
        };
        let next = roving::step(&self.rows, Some(at), nav, options);
        if let Some(focus) = next.and_then(|next| self.handles.get(next)) {
            focus.focus(window, cx);
            window.refresh();
        }
    }
}
