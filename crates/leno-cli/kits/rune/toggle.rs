// SPDX-License-Identifier: MIT-0

//! Buttons that stay pressed. [`Controls::toggle`] draws one, and a
//! [`ToggleGroup`] draws several that share a [`Model`].

use super::button::{ButtonKind, Glyph};
use super::controls::{ButtonSize, Controls};
use super::style::{Theme, feedback};
use super::theme::SPACE;
use leno_rune::{Status, choice::Choice, toggle};
use rune::{El, Icon, Tx, row};

pub use leno_rune::choice::{Input, Mode};

/// The pressed keys. `Model::single` allows one and `Model::multiple` any number.
pub type Model = Choice<String>;

impl Controls<'_> {
    /// Bind a button that stays pressed. The handler receives the proposed state.
    pub fn toggle<S: 'static>(
        &self,
        key: &str,
        name: &str,
        pressed: bool,
        send: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> El {
        let face = self.toggle_face(key, name, pressed, None);
        toggle::bind(face, pressed, self.status, send)
    }

    /// Bind a toggle with a decorative leading icon.
    pub fn toggle_with_icon<S: 'static>(
        &self,
        key: &str,
        name: &str,
        pressed: bool,
        icon: &'static Icon,
        send: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> El {
        let face = self.toggle_face(key, name, pressed, Some(Glyph::Start(icon)));
        toggle::bind(face, pressed, self.status, send)
    }

    fn toggle_face(&self, key: &str, name: &str, pressed: bool, glyph: Option<Glyph>) -> El {
        let d = self.button_size.metrics(&self.theme);
        let t = &self.theme;
        let base = row()
            .center()
            .gap(d.gap)
            .h(d.height)
            .min_w(d.height)
            .px(d.padding)
            .radius(d.radius)
            .fill(if pressed { t.pressed } else { t.transparent });
        let base = feedback(base, *t, self.status, !pressed);
        self.fill_face(base, key, name, ButtonKind::Ghost, glyph)
    }
}

/// A row of toggles with one Tab stop. Arrow keys move focus without pressing.
#[must_use]
pub struct ToggleGroup<'a> {
    controls: Controls<'a>,
    key: &'a str,
    name: &'a str,
    items: Vec<(&'a str, &'a str, bool)>,
}

impl<'a> ToggleGroup<'a> {
    pub fn new(theme: Theme, key: &'a str, name: &'a str) -> Self {
        Self {
            controls: Controls::new(theme),
            key,
            name,
            items: Vec::new(),
        }
    }

    /// Add a toggle. Its key must be unique in the view.
    pub fn item(self, key: &'a str, label: &'a str) -> Self {
        self.item_enabled(key, label, true)
    }

    pub fn item_enabled(mut self, key: &'a str, label: &'a str, enabled: bool) -> Self {
        self.items.push((key, label, enabled));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.controls = self.controls.disabled(disabled);
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.controls = self.controls.button_size(size);
        self
    }

    /// The handler receives the pressed key. Pass it to `Model::on` with [`Input::Press`].
    pub fn build<S: 'static>(
        self,
        model: &Model,
        send: impl Fn(&mut S, &str, &mut Tx) + Clone + 'static,
    ) -> El {
        let stop = self
            .items
            .iter()
            .find(|(key, _, enabled)| *enabled && model.is_chosen(*key))
            .map(|(key, ..)| *key);
        let group = row()
            .key(self.key)
            .label(self.name)
            .gap(SPACE.tight)
            .children(self.items.iter().map(|&(key, label, enabled)| {
                let (pressed, send) = (key.to_owned(), send.clone());
                let controls = if enabled {
                    self.controls
                } else {
                    self.controls.status(Status::Disabled)
                };
                controls
                    .toggle(key, label, model.is_chosen(key), move |s: &mut S, _, tx| {
                        send(s, &pressed, tx);
                    })
                    .focus_selected(stop == Some(key))
            }));
        toggle::group(group)
    }
}
