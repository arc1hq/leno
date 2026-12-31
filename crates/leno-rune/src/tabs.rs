mod roving;

use crate::button::{self, Status};
pub use leno::behavior::roving::{Activation, Orientation};
use roving::Strip;
pub use roving::Trigger as Tab;
use rune::{El, Tx};

#[derive(Clone, Debug)]
pub struct Tabs {
    items: Strip,
    selected: Option<usize>,
    pub orientation: Orientation,
    pub activation: Activation,
    pub looping: bool,
}

impl Tabs {
    pub fn new(items: impl IntoIterator<Item = Tab>, selected: Option<&str>) -> Self {
        let items = Strip::new(items);
        Self {
            selected: items.preferred(selected),
            items,
            orientation: Orientation::Horizontal,
            activation: Activation::Automatic,
            looping: true,
        }
    }

    pub fn selected(&self) -> Option<&str> {
        Some(&self.items.get(self.selected?)?.key)
    }
}

pub fn root(element: El) -> El {
    element.role("group")
}

pub fn list(element: El, tabs: &Tabs) -> El {
    roving::scope(element.role("tablist"), tabs.orientation)
}

pub fn tab<S: 'static>(
    element: El,
    tabs: &Tabs,
    at: usize,
    send: impl Fn(&mut S, &str, &mut Tx) + Clone + 'static,
) -> El {
    let Some(item) = tabs.items.get(at) else {
        return element.disabled(true);
    };
    let selected = tabs.selected == Some(at);
    let button = element.key(item.key.clone()).role("tab");
    let mut button = crate::listbox::selected(button, selected);
    if selected {
        button = button.controls(format!("{}-panel", item.key));
    }
    let press = send.clone();
    let key = item.key.clone();
    let status = if item.disabled {
        Status::Unavailable
    } else {
        Status::Enabled
    };
    let button = button::press(
        button.focus_on_press().press_on_return(),
        status,
        move |s, tx| {
            if !selected {
                press(s, &key, tx);
            }
        },
    );
    let automatic = tabs.activation == Activation::Automatic;
    let current = tabs.selected().map(str::to_owned);
    tabs.items.bind(
        button,
        at,
        tabs.orientation,
        tabs.looping,
        move |s, next, tx| {
            if automatic && current.as_deref() != Some(&next.key) {
                send(s, &next.key, tx);
            }
        },
    )
}

pub fn panel(element: El, tab: &str) -> El {
    element
        .key(format!("{tab}-panel"))
        .role("tabpanel")
        .labelled_by(tab)
        .focusable(true)
}

#[cfg(test)]
mod tests;
