// SPDX-License-Identifier: MIT-0

//! A list whose rows slide aside to show buttons, such as Archive behind a
//! message. Store a [`Model`] in app state and call [`Model::poll`] from the
//! app's `poll` hook.

use super::style::{Part, Theme, label, restyle, spring};
use super::theme::{DISABLED, FOCUS, SPACE};
use leno_rune::swipe_actions::{self as parts, Button, Host, Options, Press, Row};
use rune::{Color, El, Icon, Spring, Tx, col, el, icon, row};
use std::rc::Rc;

pub use leno_rune::swipe_actions::{Model, Side, button_key, more_key, row_key};

/// The color of an action.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
}

impl Tone {
    /// The text and the fill.
    pub fn colors(self, theme: &Theme) -> (Color, Color) {
        match self {
            Self::Neutral => (theme.ink, theme.soft),
            Self::Accent => (theme.on_accent, theme.accent),
            Self::Success => (theme.success, theme.success_soft),
            Self::Warning => (theme.warning, theme.warning_soft),
            Self::Danger => (theme.error, theme.error_soft),
        }
    }
}

/// A button behind a row.
#[must_use]
#[derive(Clone)]
pub struct Action {
    key: String,
    label: String,
    tone: Tone,
    icon: Option<&'static Icon>,
}

impl Action {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            tone: Tone::default(),
            icon: None,
        }
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Place a decorative icon above the label.
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }
}

/// One row and the buttons behind it.
#[must_use]
#[derive(Clone)]
pub struct Item {
    pub key: String,
    pub label: String,
    start: Vec<Action>,
    end: Vec<Action>,
    disabled: bool,
}

impl Item {
    /// The key is unique in the list. The label names the row.
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            start: Vec::new(),
            end: Vec::new(),
            disabled: false,
        }
    }

    /// The buttons before the row. A full swipe runs the first, at the edge.
    pub fn start(mut self, actions: impl IntoIterator<Item = Action>) -> Self {
        self.start = actions.into_iter().collect();
        self
    }

    /// The buttons after the row. A full swipe runs the first, at the edge.
    pub fn end(mut self, actions: impl IntoIterator<Item = Action>) -> Self {
        self.end = actions.into_iter().collect();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn part(&self) -> parts::Item {
        let list = |actions: &[Action]| {
            let parts = actions.iter().map(|action| parts::Action {
                key: action.key.clone(),
                label: action.label.clone(),
            });
            parts.collect()
        };
        parts::Item {
            key: self.key.clone(),
            label: self.label.clone(),
            start: list(&self.start),
            end: list(&self.end),
            disabled: self.disabled,
        }
    }
}

/// A list with one Tab stop. The arrow keys move through its rows and buttons.
#[must_use]
pub struct SwipeActions<'a, S> {
    theme: Theme,
    key: &'a str,
    name: &'a str,
    more: &'a str,
    rtl: bool,
    full_swipe: bool,
    content: Option<&'a dyn Fn(&Item) -> El>,
    press: Option<Press<S>>,
    row_style: Option<Part<'a>>,
    action_style: Option<Part<'a>>,
}

impl<'a, S: 'static> SwipeActions<'a, S> {
    pub fn new(theme: Theme, key: &'a str, name: &'a str) -> Self {
        Self {
            theme,
            key,
            name,
            more: "Show actions",
            rtl: false,
            full_swipe: true,
            content: None,
            press: None,
            row_style: None,
            action_style: None,
        }
    }

    /// Draw each row. Without it a row shows its label.
    pub fn content(mut self, draw: &'a dyn Fn(&Item) -> El) -> Self {
        self.content = Some(draw);
        self
    }

    /// Make the rows pressable. The handler receives the key of the row.
    pub fn on_press(mut self, press: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.press = Some(Rc::new(press));
        self
    }

    /// Whether a long swipe runs the first action of its side. The default is
    /// true.
    pub fn full_swipe(mut self, full_swipe: bool) -> Self {
        self.full_swipe = full_swipe;
        self
    }

    /// Name the button that shows the actions. The default is "Show actions".
    pub fn more_label(mut self, label: &'a str) -> Self {
        self.more = label;
        self
    }

    /// Put the start on the right.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /// Restyle every row. Keep its fill opaque, because the buttons are behind it.
    pub fn style_row(mut self, style: Part<'a>) -> Self {
        self.row_style = Some(style);
        self
    }

    /// Restyle every button.
    pub fn style_action(mut self, style: Part<'a>) -> Self {
        self.action_style = Some(style);
        self
    }

    /// `bind` finds the model in app state. `on_action` receives the keys of the
    /// row and the action. Return false to refuse, which keeps the buttons in view.
    pub fn build(
        self,
        items: &[Item],
        model: &Model,
        bind: impl Fn(&mut S) -> &mut Model + 'static,
        on_action: impl Fn(&mut S, &str, &str, &mut Tx) -> bool + 'static,
    ) -> El {
        let t = &self.theme;
        let mut host = Host::new(bind, on_action);
        if let Some(press) = self.press.clone() {
            host = host.on_press(press);
        }
        let options = Options {
            id: self.key.to_owned(),
            name: self.name.to_owned(),
            items: items.iter().map(Item::part).collect(),
            action_width: t.sizes().action_width,
            more: self.more.to_owned(),
            full_swipe: self.full_swipe,
            rtl: self.rtl,
            motion: spring(t.metrics.disclosure.slide, t.motion_scale()),
        };
        parts::list(
            col().w_full().motion(Spring::NONE),
            options,
            model,
            |row, more| self.row(items, &row, more),
            |button| self.button(items, &button),
            &host,
        )
    }

    fn row(&self, items: &[Item], line: &Row<'_>, more: Option<El>) -> El {
        let t = &self.theme;
        let m = t.metrics.table;
        let content = items.get(line.at).map(|item| match self.content {
            Some(draw) => draw(item),
            None => label(item.label.as_str(), m.cell, t.ink)
                .truncate()
                .min_w(0.0)
                .a11y_hidden(),
        });
        let mut content = row().grow(1.0).min_w(0.0).children(content);
        if line.item.disabled {
            content = content.opacity(DISABLED);
        }
        let mut face = row()
            .center_y()
            .min_h(m.row)
            .px(m.padding)
            .py(SPACE.inline)
            .gap(SPACE.stack)
            .fill(t.surface)
            .motion(Spring::NONE)
            .focus_ring_for(line.focus, FOCUS.width, -FOCUS.width, t.focus);
        if line.at + 1 < items.len() {
            face = face.border_sides([0.0, 0.0, t.metrics.separator, 0.0], t.border);
        }
        restyle(face, self.row_style)
            .child(content)
            .children(more.map(|more| self.more(more)))
    }

    fn more(&self, more: El) -> El {
        let t = &self.theme;
        let side = t.metrics.button.xs.height;
        let dot = || el().size(DOT, DOT).radius(DOT / 2.0).fill(t.muted);
        let dots = row().center().gap(DOT).size(side, side);
        more.size(side, side)
            .radius(t.radii.md)
            .hover(t.hover)
            .press(t.hover)
            .child(dots.child(dot()).child(dot()).child(dot()).a11y_hidden())
    }

    fn button(&self, items: &[Item], button: &Button<'_>) -> El {
        let t = &self.theme;
        let size = t.sizes().control;
        let action = items.get(button.row).and_then(|item| {
            let actions = match button.side {
                Side::Start => &item.start,
                Side::End => &item.end,
            };
            actions.get(button.at)
        });
        let tone = action.map_or_default(|action| action.tone);
        let (ink, fill) = tone.colors(t);
        let edge = match tone {
            // The focus color does not show on the accent.
            Tone::Accent => ink,
            Tone::Neutral | Tone::Success | Tone::Warning | Tone::Danger => t.focus,
        };
        let glyph = action.and_then(|action| action.icon);
        let name = label(button.action.label.as_str(), t.metrics.chip.font, ink)
            .truncate()
            .a11y_hidden();
        let face = col()
            .center()
            .gap(SPACE.tight)
            .px(SPACE.inline)
            .fill(fill)
            .focus_ring(FOCUS.width, -FOCUS.width, edge);
        restyle(face, self.action_style)
            .children(glyph.map(|glyph| icon(glyph, size.icon).color(ink).a11y_hidden()))
            .child(name)
    }
}

/// The diameter of the dots that stand for more actions, and the space between.
const DOT: f32 = 3.0;
