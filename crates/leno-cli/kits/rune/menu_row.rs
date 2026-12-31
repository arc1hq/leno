// SPDX-License-Identifier: MIT-0

//! One level of a menu and its rows.

use super::icons;
use super::list_row::{option, option_row};
use super::popup::{anchored_on, surface};
use super::style::{Theme, label};
use super::theme::{DISABLED, SPACE, TYPE};
use leno_rune::dropdown::{Dropdown, Kind, Row};
use rune::{Align, El, ScrollSpec, Side, el, icon};

/// The space between a menu's edge and its rows.
pub(crate) const INSET: f32 = 4.0;

/// One level of a menu, before its rows.
pub(crate) fn panel(t: &Theme, name: &str, width: f32, menu: &Dropdown, depth: usize) -> El {
    let side = match (depth, menu.is_rtl()) {
        (0, _) => Side::Bottom,
        (_, true) => Side::Left,
        (_, false) => Side::Right,
    };
    let panel = surface(*t)
        .w(width)
        .padding(INSET)
        .label(name)
        .scroll(ScrollSpec::default())
        .no_focus_ring();
    let key = menu.panel_key(depth);
    anchored_on(panel, &key, side, Align::Start, t.motion_scale())
}

/// What a menu draws in a row besides its label.
#[derive(Default)]
pub(crate) struct Details<'a> {
    pub leading: Option<&'a dyn Fn(&str) -> El>,
    pub shortcuts: Vec<(&'a str, &'a str)>,
    pub danger: Vec<&'a str>,
}

impl Details<'_> {
    pub fn row(&self, t: &Theme, item: &Row, active: bool) -> El {
        if matches!(item.kind, Kind::Separator) {
            return el().w_full().h(1.).fill(t.border);
        }
        let mut line = option_row(t, t.sizes().menu_row, SPACE.inline);
        if matches!(item.kind, Kind::Label) {
            return line.child(label(&item.label, TYPE.small, t.muted).truncate());
        }
        if let Some(render) = self.leading {
            line = line.child(render(&item.label));
        }
        line = if self.danger.contains(&item.label.as_str()) {
            danger(line, t, item, active)
        } else {
            option(line, t, &item.label, item.enabled, active)
        };
        if let Some((_, keys)) = self.shortcuts.iter().find(|(name, _)| *name == item.label) {
            line = line
                .shortcut_hint(*keys)
                .child(label(*keys, TYPE.small, t.muted).a11y_hidden());
        }
        let size = t.control().icon;
        if item.checked {
            line = line.child(icon(&icons::CHECK, size).color(t.accent).a11y_hidden());
        }
        if item.opens() {
            let caret = icon(&icons::CARET_RIGHT, size).color(t.muted);
            line = line.child(caret.mirror_in_rtl().a11y_hidden());
        }
        line
    }
}

fn danger(line: El, t: &Theme, item: &Row, active: bool) -> El {
    let line = line.child(
        label(&item.label, TYPE.body, t.on_danger)
            .grow(1.0)
            .min_w(0.0)
            .truncate(),
    );
    if !item.enabled {
        line.opacity(DISABLED)
    } else if active {
        line.fill(t.error_soft)
    } else {
        line
    }
}

/// The builder methods for the details of a row.
macro_rules! row_details {
    () => {
        /// Show the keys that run the row with this label. The app binds them.
        pub fn shortcut(mut self, label: &'a str, keys: &'a str) -> Self {
            self.details.shortcuts.push((label, keys));
            self
        }

        /// Draw the row with this label as one that destroys something.
        pub fn danger(mut self, label: &'a str) -> Self {
            self.details.danger.push(label);
            self
        }
    };
}
pub(crate) use row_details;
