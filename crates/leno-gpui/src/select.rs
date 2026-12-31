//! Single selection with stable keys, keyboard navigation and typeahead.
use crate::flyout::{Event, Host, SendEvent, Target};
use gpui::{App, Div, Role, SharedString, Stateful, Window, prelude::*};
use leno::{
    Ms, Reason,
    behavior::{
        choice::Mode,
        listbox::{Input as List, Reveal},
    },
    pattern::select::{self, Act, Input},
};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub key: SharedString,
    pub label: SharedString,
    pub enabled: bool,
}

impl Item {
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            enabled: true,
        }
    }
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

#[derive(Clone)]
pub struct Select {
    host: Rc<Host>,
    entrance: std::time::Duration,
    model: Rc<RefCell<select::Select>>,
    previous: Rc<RefCell<Vec<SharedString>>>,
}

fn options<'a>(items: &'a [select::Item<'a>]) -> select::List<'a> {
    select::List {
        items,
        mode: Mode::Single,
        read_only: false,
    }
}

fn records(items: &[Item], chosen: Option<usize>) -> Vec<select::Item<'_>> {
    items
        .iter()
        .enumerate()
        .map(|(at, it)| select::Item {
            enabled: it.enabled,
            label: it.label.as_str(),
            chosen: Some(at) == chosen,
        })
        .collect()
}

/// The controls and values for one render. Items must have unique keys.
pub struct Field<'a> {
    pub trigger: Stateful<Div>,
    pub items: &'a [Item],
    pub selected: Option<&'a str>,
    pub disabled: bool,
    pub panel: Div,
}

impl Select {
    pub fn new(id: impl Into<SharedString>, cx: &App) -> Self {
        let model: Rc<RefCell<select::Select>> = Rc::default();
        let list = model.clone();
        let shut = move || {
            list.borrow_mut().close(Reason::FocusOut);
        };
        Self {
            entrance: std::time::Duration::ZERO,
            host: Rc::new(Host::new(id, Target::Select, shut, cx)),
            model,
            previous: Rc::default(),
        }
    }

    /// Fade this binding’s list in on mount. Reduced motion skips the fade.
    #[must_use]
    pub fn with_entrance(mut self, duration: std::time::Duration) -> Self {
        self.entrance = duration;
        self
    }

    pub fn id(&self) -> SharedString {
        self.host.id.clone()
    }
    pub fn is_open(&self) -> bool {
        self.model.borrow().is_open()
    }
    pub fn highlight(&self) -> Option<usize> {
        self.model.borrow().highlight()
    }

    pub fn close(&self) {
        self.model.borrow_mut().close(Reason::Imperative);
        self.host.reset();
    }

    fn apply(&self, event: Event, items: &[select::Item<'_>], now: Ms) -> Option<usize> {
        let input = match event {
            Event::Key(list) => Input::from_key(list, self.is_open())?,
            Event::Row(_, list) => Input::List(list),
            Event::Rest(_, i) => Input::Rest(i),
            Event::Dismiss(r) => Input::Dismiss(r),
            Event::Press => Input::Press,
            Event::Forward(_) | Event::At(..) => return None,
        };
        let mut model = self.model.borrow_mut();
        let act = model.on(input, options(items), now);
        if let Event::Row(_, List::Point(at)) = event {
            model.on(Input::Rest(at), options(items), now);
        }
        if !model.is_open() {
            self.host.reset();
        }
        match act {
            Act::Choose { at, .. } => return Some(at),
            Act::Show(target) => self.host.reveal(0, target),
            Act::Open => {
                if let Some(at) = model.highlight() {
                    self.host.reveal(0, Reveal::Row(at));
                }
            }
            Act::Pass | Act::Stay | Act::Close(_) => {}
        }
        None
    }

    /// The host owns the selected key. Preserve each option's key across filtering and sorting.
    pub fn bind(
        &self,
        field: Field<'_>,
        row: impl Fn(&Item, bool, bool) -> Div,
        choose: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let Field {
            trigger,
            items,
            selected,
            disabled,
            panel,
        } = field;
        let enabled = !disabled && items.iter().any(|item| item.enabled);
        if !enabled && self.is_open() {
            self.close();
        }
        let keys: Vec<_> = items.iter().map(|it| it.key.clone()).collect();
        let chosen = items
            .iter()
            .position(|it| Some(it.key.as_str()) == selected);
        let items: Rc<[Item]> = items.into();
        let view = window.current_view();
        let this = self.clone();
        if self.is_open() {
            let at = self.model.borrow_mut().reconcile(
                &self.previous.borrow(),
                &keys,
                options(&records(&items, chosen)),
            );
            if let Some(at) = at
                && *self.previous.borrow() != keys
            {
                self.host.reveal(0, Reveal::Row(at));
            }
        }
        self.previous.replace(keys);
        let input_items = items.clone();
        let send: SendEvent = Rc::new(move |event, window, cx| {
            if !this.is_open() {
                this.host.rest(window);
            }
            let at = this.apply(event, &records(&input_items, chosen), this.host.now(cx));
            cx.notify(view);
            if let Some(item) = at.and_then(|i| input_items.get(i)) {
                choose(&item.key, window, cx);
            }
        });
        let trigger = trigger
            .role(Role::ComboBox)
            .aria_value(chosen.map_or_else(SharedString::default, |i| items[i].label.clone()));
        let trigger = if window.is_a11y_active()
            && let Some(active) = self.model.borrow().active().and_then(|i| items.get(i))
        {
            trigger.aria_description(active.label.clone())
        } else {
            trigger
        };
        let root = self
            .host
            .frame(trigger, &send, enabled, self.is_open(), window, cx);
        if !self.is_open() {
            return root;
        }
        let mut list = panel
            .debug_selector(|| format!("{}:list", self.id()))
            .id(format!("{}:list", self.id()))
            .role(Role::ListBox);
        for (index, item) in items.iter().enumerate() {
            let hot = self.highlight() == Some(index);
            let checked = chosen == Some(index);
            let mut element = row(item, hot, checked)
                .debug_selector(|| format!("{}:option:{index}", self.id()))
                .id((item.key.clone(), index))
                .role(Role::ListBoxOption)
                .aria_label(item.label.clone())
                .aria_selected(checked);
            if item.enabled {
                element = self.host.row(element, &send, 0, index, None);
            } else {
                element = element.aria_description("Disabled");
            }
            list = list.child(element);
        }
        root.child(self.host.panel(list, None, self.entrance, window))
    }
}

impl gpui::Focusable for Select {
    fn focus_handle(&self, _: &App) -> gpui::FocusHandle {
        self.host.focus.clone()
    }
}
