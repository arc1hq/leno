// SPDX-License-Identifier: MIT-0

//! Actions in one bar with a single Tab stop.

use super::bar;
use super::separator::Separator;
use super::style::{Theme, disable_if};
use super::theme::inner_radius;
use leno_rune::toolbar;
use rune::{El, Orientation, col, row};

/// A bar of buttons and toggles. The arrow keys, Home and End move focus.
#[must_use]
pub struct Toolbar<'a> {
    theme: Theme,
    key: &'a str,
    name: &'a str,
    orientation: Orientation,
    disabled: bool,
    items: Vec<Item<'a>>,
}

enum Item<'a> {
    Control(El),
    Group(&'a str, Vec<El>),
    Separator,
}

impl<'a> Toolbar<'a> {
    pub fn new(theme: Theme, key: &'a str, name: &'a str) -> Self {
        Self {
            theme,
            key,
            name,
            orientation: Orientation::Horizontal,
            disabled: false,
            items: Vec::new(),
        }
    }

    /// Stack the controls. Up and Down then move focus.
    pub fn vertical(mut self) -> Self {
        self.orientation = Orientation::Vertical;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Add a button from [`Controls`](super::controls::Controls). The bar sets its corners and side padding.
    pub fn button(mut self, button: El) -> Self {
        self.items.push(Item::Control(button));
        self
    }

    /// Add a toggle from [`Controls::toggle`](super::controls::Controls::toggle).
    pub fn toggle(self, toggle: El) -> Self {
        self.button(toggle)
    }

    /// Name controls that belong together. Pass toggles rather than a
    /// [`ToggleGroup`](super::toggle::ToggleGroup), which has a Tab stop of its own.
    pub fn group(mut self, name: &'a str, controls: impl IntoIterator<Item = El>) -> Self {
        let controls = controls.into_iter().collect();
        self.items.push(Item::Group(name, controls));
        self
    }

    /// Add a line between groups of controls.
    pub fn separator(mut self) -> Self {
        self.items.push(Item::Separator);
        self
    }

    fn line(&self) -> El {
        match self.orientation {
            Orientation::Horizontal => row().flex_wrap().center_y(),
            Orientation::Vertical => col(),
        }
        .gap(self.theme.metrics.toolbar.gap)
    }

    pub fn build(mut self) -> El {
        let m = self.theme.metrics.toolbar;
        let corner = self.theme.radii.xl;
        let items = std::mem::take(&mut self.items);
        let nest = |control: El| control.px(m.padding).radius(inner_radius(corner, m.inset));
        let children = items.into_iter().map(|item| match item {
            Item::Control(control) => nest(control),
            Item::Group(name, controls) => toolbar::group(
                self.line()
                    .label(name)
                    .children(controls.into_iter().map(nest)),
            ),
            Item::Separator => match self.orientation {
                Orientation::Horizontal => {
                    Separator::vertical(self.theme).build().mx(m.gap).my(m.gap)
                }
                Orientation::Vertical => Separator::horizontal(self.theme).build().my(m.gap),
            },
        });
        let bar = self
            .line()
            .key(self.key)
            .label(self.name)
            .self_start()
            .max_w_full()
            .padding(m.inset)
            .radius(corner)
            .children(children);
        let bar = toolbar::toolbar(bar::well(bar, &self.theme), self.orientation);
        disable_if(bar, self.disabled)
    }
}
