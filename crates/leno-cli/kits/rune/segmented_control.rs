// SPDX-License-Identifier: MIT-0

//! One choice from a few, on a shared track.

use super::style::{Theme, disable_if, label};
use super::tabs::{TabVariant, pill_strip, tab_face};
use super::theme::{DISABLED, FOCUS};
use leno_rune::{Status, radio, tabs::Orientation};
use rune::{El, Tx, row};

/// Equal segments that fill their container's width, with a pill behind the chosen one.
#[must_use]
pub struct SegmentedControl<'a> {
    theme: Theme,
    key: &'a str,
    name: &'a str,
    options: Vec<(&'a str, &'a str, bool)>,
    disabled: bool,
}

impl<'a> SegmentedControl<'a> {
    pub fn new(theme: Theme, key: &'a str, name: &'a str) -> Self {
        Self {
            theme,
            key,
            name,
            options: Vec::new(),
            disabled: false,
        }
    }

    /// Add an option. Its key must be unique in the view.
    pub fn option(self, key: &'a str, label: &'a str) -> Self {
        self.option_enabled(key, label, true)
    }

    pub fn option_enabled(mut self, key: &'a str, label: &'a str, enabled: bool) -> Self {
        self.options.push((key, label, enabled));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The handler receives the chosen key. Arrow keys move focus and the choice together.
    pub fn build<S: 'static>(
        self,
        selected: &str,
        send: impl Fn(&mut S, &str, &mut Tx) + Clone + 'static,
    ) -> El {
        let t = &self.theme;
        let control = t.control();
        let strip = pill_strip(
            row().key(self.key).w_full().h(control.height),
            t,
            self.key,
            self.options.iter().map(|(key, ..)| *key),
            Some(selected),
            Orientation::Horizontal,
        );
        let options = self.options.iter().map(|&(key, name, enabled)| {
            let chosen = key == selected;
            let face = tab_face(t, TabVariant::Pill, Orientation::Horizontal)
                .key(key)
                .center()
                .label(name)
                .focus_ring(FOCUS.width, FOCUS.offset, t.focus)
                .child(
                    label(name, control.font, if chosen { t.ink } else { t.muted })
                        .truncate()
                        .group_color(t.ink)
                        .a11y_hidden(),
                );
            let (face, status) = match (enabled, self.disabled) {
                (true, false) => (face.hover_group(), Status::Enabled),
                (false, false) => (face.opacity(DISABLED), Status::Disabled),
                (_, true) => (face, Status::Disabled),
            };
            let (key, send) = (key.to_owned(), send.clone());
            radio::bind(face, chosen, status, move |s: &mut S, tx| {
                send(s, &key, tx);
            })
        });
        let group = radio::group(strip.label(self.name).children(options));
        disable_if(group, self.disabled)
    }
}
