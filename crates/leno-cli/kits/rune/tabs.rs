// SPDX-License-Identifier: MIT-0

//! A tab list with one mounted panel.

use super::bar;
use super::style::{Theme, disable_if, label, spring};
use super::theme::{DISABLED, Density, FOCUS, INDICATOR_DURATION, MOTION, SPACE, inner_radius};
use leno_rune::tabs;
use rune::{El, Transition, Tx, col, el, row};
use std::sync::LazyLock;

pub use leno_rune::tabs::{Activation, Orientation};

/// The active tab uses an underline or a raised selection on a track.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabVariant {
    #[default]
    Line,
    Pill,
}

fn tab_motion(theme: &Theme) -> rune::Anim {
    const STEPS: u8 = 115;
    static STOPS: LazyLock<Vec<[f32; 2]>> = LazyLock::new(|| {
        let spring = spring(MOTION.indicator, 1.0);
        let position = |t| spring.sample(0.0, 0.0, 1.0, t).0;
        let end = position(INDICATOR_DURATION);
        (0..=STEPS)
            .map(|step| {
                let progress = f32::from(step) / f32::from(STEPS);
                [progress, position(progress * INDICATOR_DURATION) / end]
            })
            .collect()
    });
    let duration = theme.indicator_duration();
    rune::Curve::tween_proportional(duration, rune::Easing::Piecewise(&STOPS))
}

/// Sink `strip` into a well and raise a pill behind the selected key.
pub(crate) fn pill_strip<'a>(
    strip: El,
    theme: &Theme,
    key: &str,
    keys: impl Iterator<Item = &'a str>,
    selected: Option<&str>,
    orientation: Orientation,
) -> El {
    bar::well(strip, theme)
        .padding(SPACE.tight)
        .radius(theme.control().radius)
        .child(tab_track(theme, key, keys, selected, orientation))
}

fn tab_track<'a>(
    theme: &Theme,
    key: &str,
    keys: impl Iterator<Item = &'a str>,
    selected: Option<&str>,
    orientation: Orientation,
) -> El {
    let inset = SPACE.tight;
    let control = theme.control();
    let mut track = match orientation {
        Orientation::Horizontal => row(),
        Orientation::Vertical => col(),
    }
    .pin(Some(inset), Some(inset), Some(inset), Some(inset))
    .a11y_hidden();
    for id in keys {
        let mut slot = match orientation {
            Orientation::Horizontal => el().w(0.0).grow(1.0).h_full(),
            Orientation::Vertical => el().w_full().h(control.height),
        };
        if selected == Some(id) {
            let pill = el()
                .key(format!("{key}-pill-{id}"))
                .matched(format!("{key}-pill"))
                .matched_in_place()
                .matched_motion(tab_motion(theme))
                .w_full()
                .h_full()
                .radius(inner_radius(control.radius, inset));
            slot = slot.child(bar::key(pill, theme));
        }
        track = track.child(slot);
    }
    track
}

pub(crate) fn tab_face(theme: &Theme, variant: TabVariant, orientation: Orientation) -> El {
    let control = theme.control();
    let tab = match orientation {
        Orientation::Vertical => row().w_full().h(control.height),
        Orientation::Horizontal if variant == TabVariant::Pill => {
            row().w(0.0).grow(1.0).min_w(0.0).h_full()
        }
        Orientation::Horizontal => row().shrink().h_full(),
    };
    match variant {
        TabVariant::Pill => tab.radius(inner_radius(control.radius, SPACE.tight)),
        TabVariant::Line => tab
            .px(if theme.density == Density::Compact {
                SPACE.stack
            } else {
                SPACE.group
            })
            .radius(theme.radii.sm),
    }
}

fn tab_line(theme: &Theme, key: &str, orientation: Orientation) -> El {
    let underline = format!("{key}-underline");
    let line = el()
        .key(&underline)
        .fill(theme.accent)
        .a11y_hidden()
        .matched(underline)
        .matched_in_place()
        .matched_motion(tab_motion(theme));
    match orientation {
        Orientation::Horizontal => line.pin(Some(0.0), None, Some(0.0), Some(0.0)).h(2.0),
        Orientation::Vertical => line.pin(None, Some(0.0), Some(0.0), Some(0.0)).w(2.0),
    }
}

/// A tab list with one mounted panel and an animated selection.
#[must_use]
pub struct Tabs {
    key: String,
    name: String,
    items: Vec<(tabs::Tab, String)>,
    variant: TabVariant,
    orientation: Orientation,
    density: Option<Density>,
    disabled: bool,
    activation: Activation,
    looping: bool,
    direction: Option<rune::Direction>,
}

impl Tabs {
    /// Give the list a stable key for motion and a name for assistive technology.
    pub fn new(key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            items: Vec::new(),
            variant: TabVariant::default(),
            orientation: Orientation::Horizontal,
            density: None,
            disabled: false,
            activation: Activation::Automatic,
            looping: true,
            direction: None,
        }
    }

    /// Add a named tab in navigation order. Tab keys must be unique in the view.
    /// The associated panel uses the derived key `{key}-panel`.
    pub fn tab(self, key: impl Into<String>, name: impl Into<String>) -> Self {
        self.tab_enabled(key, name, true)
    }

    /// Keep a temporarily unavailable view in the strip. Arrow keys can focus
    /// its label for discovery, but activation never selects it.
    pub fn tab_enabled(
        mut self,
        key: impl Into<String>,
        name: impl Into<String>,
        enabled: bool,
    ) -> Self {
        let key = key.into();
        if !self.items.iter().any(|(item, _)| item.key == key) {
            self.items
                .push((tabs::Tab::new(key).disabled(!enabled), name.into()));
        }
        self
    }

    /// Choose an underline (default) or a raised pill behind equal-width tabs.
    pub fn variant(mut self, variant: TabVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Place tabs above the panel by default, or stack them along its leading edge.
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Use compact triggers with tighter spacing.
    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Use the shared density for this control.
    pub fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }

    /// In manual mode, arrows move focus and Enter or Space selects the panel.
    pub fn activation(mut self, activation: Activation) -> Self {
        self.activation = activation;
        self
    }

    /// Wrap at the ends of the strip by default.
    pub fn looping(mut self, looping: bool) -> Self {
        self.looping = looping;
        self
    }

    /// Override the inherited reading direction for the strip and its arrow keys.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.direction = Some(if rtl {
            rune::Direction::Rtl
        } else {
            rune::Direction::Ltr
        });
        self
    }

    /// Disable the tab list and its panel together.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn strip(&self, theme: &Theme, selected: Option<&str>) -> El {
        let control = theme.control();
        let strip = match self.orientation {
            Orientation::Horizontal => row().w_full().h(control.height),
            Orientation::Vertical => col().w(theme.sizes().tab_rail),
        }
        .key(&self.key);
        if self.variant == TabVariant::Pill {
            let keys = self.items.iter().map(|(trigger, _)| trigger.key.as_str());
            pill_strip(strip, theme, &self.key, keys, selected, self.orientation)
        } else {
            let edge = match self.orientation {
                Orientation::Horizontal => [0.0, 0.0, 1.0, 0.0],
                Orientation::Vertical => [0.0, 1.0, 0.0, 0.0],
            };
            strip.gap(4.0).border_sides(edge, theme.border)
        }
    }

    /// Render the selected panel, using the first enabled tab if the key is missing or disabled.
    /// An empty or fully unavailable list mounts no panel. Clicks and arrow navigation send the new key
    /// to the host, which should update `selected` before the next frame.
    pub fn build<S: 'static>(
        self,
        theme: Theme,
        selected: &str,
        panel: impl FnOnce(&str) -> El,
        send: impl Fn(&mut S, &str, &mut Tx) + Clone + 'static,
    ) -> El {
        let mut model = tabs::Tabs::new(
            self.items.iter().map(|(trigger, _)| trigger.clone()),
            Some(selected),
        );
        model.orientation = self.orientation;
        model.activation = self.activation;
        model.looping = self.looping;
        let theme = theme.with_density(self.density.unwrap_or(theme.density));
        let control = theme.control();
        let pill = self.variant == TabVariant::Pill;
        let strip = self.strip(&theme, model.selected()).label(self.name);
        let mut list = tabs::list(strip, &model);
        let font = control.font;
        for (at, (trigger, name)) in self.items.into_iter().enumerate() {
            let key = trigger.key;
            let active = model.selected() == Some(key.as_str());
            let color = if active { theme.ink } else { theme.muted };
            let tab = tab_face(&theme, self.variant, self.orientation);
            let tab = if self.disabled {
                tab
            } else if trigger.disabled {
                tab.opacity(DISABLED)
            } else {
                tab.hover_group()
            };
            let mut tab = tab
                .center()
                .focus_ring(FOCUS.width, FOCUS.offset, theme.focus)
                .label(&name)
                .child(
                    label(name, font, color)
                        .truncate()
                        .group_color(theme.ink)
                        .a11y_hidden(),
                );
            if active && !pill {
                tab = tab.child(tab_line(&theme, &self.key, self.orientation));
            }
            list = list.child(tabs::tab(tab, &model, at, send.clone()));
        }
        let layout = match self.orientation {
            Orientation::Horizontal => col(),
            Orientation::Vertical => row().center_y(),
        };
        let mut root = tabs::root(layout.w_full().min_w(0.0).gap(SPACE.card)).child(list);
        if let Some(direction) = self.direction {
            root = root.dir(direction);
        }
        if let Some(key) = model.selected() {
            let content = match self.orientation {
                Orientation::Horizontal => col().w_full(),
                Orientation::Vertical => col().w(0.0).min_w(0.0).grow(1.0),
            }
            .radius(theme.radii.md)
            .focus_ring(FOCUS.width, FOCUS.offset, theme.focus)
            .transition(Transition::none())
            .child(panel(key));
            root = root.child(tabs::panel(content, key));
        }
        disable_if(root, self.disabled)
    }
}
