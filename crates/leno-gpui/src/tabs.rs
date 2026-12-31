//! Roving keyboard focus for tabs, radio groups and toggle groups. The caller
//! owns selection.
//! Stable keys preserve each focus handle across insertion and reordering.

use gpui::{
    App, Div, ElementId, FocusHandle, KeyDownEvent, Role, SharedString, Stateful, Window, div,
    prelude::*,
};
use leno::behavior::{
    collection::{Collection, Item},
    roving::{self, Arrow, Axis, Nav, Rove},
};
use std::{collections::HashMap, rc::Rc};

pub use leno::behavior::roving::{Activation, Orientation};

/// The input to an item's visual renderer.
#[derive(Clone, Debug)]
pub struct OptionItem {
    pub key: SharedString,
    pub label: SharedString,
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Tabs,
    Radios,
    Toggles,
}

/// A controlled tab list, radio group or toggle group. The first entry for a key wins.
#[must_use]
pub struct Group {
    id: ElementId,
    name: SharedString,
    items: Vec<OptionItem>,
    kind: Kind,
    axis: Axis,
    activation: Activation,
    looping: bool,
    rtl: bool,
    disabled: bool,
}

impl Group {
    pub fn tabs(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            items: Vec::new(),
            kind: Kind::Tabs,
            axis: Orientation::Horizontal.into(),
            activation: Activation::Automatic,
            looping: true,
            rtl: false,
            disabled: false,
        }
    }

    pub fn radios(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            kind: Kind::Radios,
            axis: Axis::Both,
            ..Self::tabs(id, name)
        }
    }

    /// Buttons that each stay pressed. Arrow keys move focus and press nothing.
    /// Bind the group with [`Self::bind_toggles`].
    pub fn toggles(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            kind: Kind::Toggles,
            activation: Activation::Manual,
            ..Self::radios(id, name)
        }
    }

    /// Configure tab orientation and whether selection follows focus.
    pub fn tab_navigation(mut self, orientation: Orientation, activation: Activation) -> Self {
        if self.kind == Kind::Tabs {
            self.axis = orientation.into();
            self.activation = activation;
        }
        self
    }

    pub fn item(
        mut self,
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        enabled: bool,
    ) -> Self {
        let key = key.into();
        if !self.items.iter().any(|item| item.key == key) {
            self.items.push(OptionItem {
                key,
                label: label.into(),
                enabled,
            });
        }
        self
    }

    pub fn looping(mut self, looping: bool) -> Self {
        self.looping = looping;
        self
    }

    /// Reverse left and right arrow directions to match the host layout.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Tabs fall back to the first enabled panel. Radios reflect the supplied
    /// value even when the checked option becomes unavailable.
    pub fn selected_index(&self, selected: &str) -> Option<usize> {
        let index = self
            .items
            .iter()
            .position(|item| item.key.as_ref() == selected);
        if self.kind == Kind::Tabs {
            index
                .filter(|&at| self.items[at].enabled)
                .or_else(|| self.items.iter().position(|item| item.enabled))
        } else {
            index
        }
    }

    pub fn items(&self) -> &[OptionItem] {
        &self.items
    }

    /// Bind the supplied faces to the list. The renderer receives the keyed
    /// element, its data and whether it is currently selected.
    pub fn bind(
        self,
        root: Div,
        selected: &str,
        face: impl FnMut(Stateful<Div>, &OptionItem, bool) -> Stateful<Div>,
        send: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> BoundGroup {
        let selected = self.selected_index(selected);
        self.bound(root, selected, |at, _| selected == Some(at), face, send)
    }

    /// Like [`Self::bind`], for a group where any number of items is pressed.
    /// The handler receives every activated key, pressed or not.
    pub fn bind_toggles(
        self,
        root: Div,
        pressed: impl Fn(&str) -> bool,
        face: impl FnMut(Stateful<Div>, &OptionItem, bool) -> Stateful<Div>,
        send: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> BoundGroup {
        let first = self.items.iter().position(|item| pressed(&item.key));
        self.bound(root, first, |_, item| pressed(&item.key), face, send)
    }

    fn bound(
        self,
        root: Div,
        selected: Option<usize>,
        active: impl Fn(usize, &OptionItem) -> bool,
        mut face: impl FnMut(Stateful<Div>, &OptionItem, bool) -> Stateful<Div>,
        send: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> BoundGroup {
        let elements = self
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let active = active(i, item);
                let element = div().id(item.key.clone()).aria_label(item.label.clone());
                let element = match self.kind {
                    Kind::Tabs => element.role(Role::Tab).aria_selected(active),
                    Kind::Radios => element.role(Role::RadioButton).aria_toggled(active.into()),
                    Kind::Toggles => element.role(Role::Button).aria_toggled(active.into()),
                };
                face(element, item, active)
            })
            .collect();
        BoundGroup {
            group: self,
            selected,
            root,
            elements,
            send: Rc::new(send),
        }
    }
}

/// Supply an accessible name for the currently mounted panel.
pub fn panel(element: Stateful<Div>, label: impl Into<SharedString>) -> Stateful<Div> {
    element
        .role(Role::TabPanel)
        .aria_label(label)
        .focusable()
        .tab_stop(true)
}

#[derive(Default)]
struct Handles {
    keyed: HashMap<SharedString, FocusHandle>,
    last: Option<SharedString>,
}

type Change = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct BoundGroup {
    group: Group,
    selected: Option<usize>,
    root: Div,
    elements: Vec<Stateful<Div>>,
    send: Change,
}

struct Navigation {
    rows: Collection<'static, OptionItem>,
    handles: Vec<FocusHandle>,
    kind: Kind,
    axis: Axis,
    activation: Activation,
    rtl: bool,
    looping: bool,
    selected: Option<usize>,
    send: Change,
}

impl Navigation {
    fn navigate(&self, at: usize, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let key = &event.keystroke;
        if key.modifiers.modified()
            || window.default_prevented()
            || !self.handles[at].is_focused(window)
        {
            return;
        }
        let direction = match key.key.as_str() {
            "home" => Some(Nav::First),
            "end" => Some(Nav::Last),
            "left" => self.axis.nav(Arrow::Left.inline(self.rtl)),
            "right" => self.axis.nav(Arrow::Right.inline(self.rtl)),
            "up" => self.axis.nav(Arrow::Up),
            "down" => self.axis.nav(Arrow::Down),
            _ => return,
        };
        let Some(direction) = direction else { return };
        window.prevent_default();
        cx.stop_propagation();
        let options = Rove {
            looping: self.looping,
            ..Rove::default()
        };
        if let Some(next) = roving::step(&self.rows, Some(at), direction, options)
            && next != at
        {
            self.handles[next].focus(window, cx);
            if self.activation == Activation::Automatic {
                self.choose(next, window, cx);
            }
        }
    }

    fn choose(&self, index: usize, window: &mut Window, cx: &mut App) {
        if (self.kind == Kind::Toggles || Some(index) != self.selected)
            && let Some(item) = self.rows.key(index)
            && item.enabled
        {
            (self.send)(&item.key, window, cx);
        }
    }
}

impl RenderOnce for BoundGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let group = self.group;
        let root = self.root.id(group.id.clone()).aria_label(group.name);
        let root = root.role(match group.kind {
            Kind::Tabs => Role::TabList,
            Kind::Radios => Role::RadioGroup,
            Kind::Toggles => Role::Group,
        });
        let root = match group.axis {
            Axis::One(Orientation::Horizontal) => {
                root.aria_orientation(gpui::Orientation::Horizontal)
            }
            Axis::One(Orientation::Vertical) => root.aria_orientation(gpui::Orientation::Vertical),
            Axis::Both => root,
        };
        let rows: Collection<'static, _> = group
            .items
            .into_iter()
            .map(|item| {
                let reachable = !group.disabled && (item.enabled || group.kind == Kind::Tabs);
                Item::new(item).enabled(reachable)
            })
            .collect();
        let state = window.use_keyed_state(group.id, cx, |_, _| Handles::default());
        let handles = state.update(cx, |cache, cx| {
            let had_focus = cache.keyed.values().any(|handle| handle.is_focused(window));
            let mut previous = std::mem::take(&mut cache.keyed);
            let mut handles: Vec<_> = rows
                .items()
                .iter()
                .map(|Item { key: item, .. }| {
                    let handle = previous
                        .remove(&item.key)
                        .unwrap_or_else(|| cx.focus_handle());
                    cache.keyed.insert(item.key.clone(), handle.clone());
                    handle
                })
                .collect();
            let holding = handles
                .iter()
                .enumerate()
                .position(|(at, handle)| rows.reachable(at) && handle.is_focused(window));
            // A press can change several items, so a toggle group returns to the
            // item that had focus last.
            let held =
                |last: &SharedString| rows.items().iter().position(|row| row.key.key == *last);
            if group.kind == Kind::Toggles
                && let Some(at) = holding
            {
                cache.last = rows.key(at).map(|item| item.key.clone());
            }
            let last = cache.last.as_ref().and_then(held);
            let stop = holding
                .or(last.filter(|&at| rows.reachable(at)))
                .or(self.selected.filter(|&at| rows.reachable(at)))
                .or_else(|| rows.first());
            if had_focus && holding.is_none() {
                if let Some(at) = stop {
                    handles[at].focus(window, cx);
                } else {
                    window.blur(cx);
                }
            }
            for (index, handle) in handles.iter_mut().enumerate() {
                *handle = handle.clone().tab_stop(stop == Some(index));
            }
            handles
        });
        let nav = Rc::new(Navigation {
            rows,
            handles,
            kind: group.kind,
            axis: group.axis,
            activation: group.activation,
            rtl: group.rtl,
            looping: group.looping,
            selected: self.selected,
            send: self.send,
        });
        root.children(self.elements.into_iter().enumerate().map(|(at, element)| {
            if !nav.rows.reachable(at) {
                return element.aria_description("Disabled");
            }
            let keys = nav.clone();
            let element = crate::choices::activation_keys(element, true)
                .track_focus(&nav.handles[at])
                .on_key_down(move |event, window, cx| keys.navigate(at, event, window, cx));
            if !nav.rows.items()[at].key.enabled {
                return element.aria_description("Unavailable");
            }
            let clicks = nav.clone();
            element.on_click(move |_, window, cx| clicks.choose(at, window, cx))
        }))
    }
}
