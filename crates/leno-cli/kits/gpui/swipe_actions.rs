// SPDX-License-Identifier: MIT-0

//! A list whose rows slide aside to show buttons, such as Archive behind a
//! message. Store a [`Model`] in the view.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, Hsla, SharedString, Stateful, StyleRefinement, Window, div, prelude::*,
    px,
};
use leno_gpui::swipe_actions::{self as parts, Button, Options, Press, Row};
pub use leno_gpui::swipe_actions::{Side, SwipeActions as Model};

use super::{
    style::{Theme, restyle, typography},
    theme::{DISABLED, FOCUS, SPACE},
};

type Draw = Box<dyn Fn(&Item) -> AnyElement>;
type Glyph = Rc<dyn Fn() -> AnyElement>;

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
    pub fn colors(self, theme: &Theme) -> (Hsla, Hsla) {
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
    key: SharedString,
    label: SharedString,
    tone: Tone,
    icon: Option<Glyph>,
}

impl Action {
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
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

    /// Place a decorative icon above the label. It gets a box of the theme's
    /// icon size and the color of the label.
    pub fn icon<E: IntoElement>(mut self, draw: impl Fn() -> E + 'static) -> Self {
        self.icon = Some(Rc::new(move || draw().into_any_element()));
        self
    }
}

/// One row and the buttons behind it.
#[must_use]
#[derive(Clone)]
pub struct Item {
    pub key: SharedString,
    pub label: SharedString,
    start: Vec<Action>,
    end: Vec<Action>,
    disabled: bool,
}

impl Item {
    /// The key is unique in the list. The label names the row.
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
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
pub struct SwipeActions {
    theme: Theme,
    key: SharedString,
    name: SharedString,
    more: SharedString,
    rtl: bool,
    full_swipe: bool,
    content: Option<Draw>,
    press: Option<Press>,
    row_style: StyleRefinement,
    action_style: StyleRefinement,
}

impl SwipeActions {
    pub fn new(theme: Theme, key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            more: "Show actions".into(),
            rtl: false,
            full_swipe: true,
            content: None,
            press: None,
            row_style: StyleRefinement::default(),
            action_style: StyleRefinement::default(),
        }
    }

    /// Draw each row. Without it a row shows its label.
    pub fn content<E: IntoElement>(mut self, draw: impl Fn(&Item) -> E + 'static) -> Self {
        self.content = Some(Box::new(move |item| draw(item).into_any_element()));
        self
    }

    /// Make the rows pressable. The handler receives the key of the row.
    pub fn on_press(mut self, press: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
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
    pub fn more_label(mut self, label: impl Into<SharedString>) -> Self {
        self.more = label.into();
        self
    }

    /// Put the start on the right.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /// Restyle every row. Keep its fill opaque, because the buttons are behind it.
    pub fn style_row(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.row_style = style(self.row_style);
        self
    }

    /// Restyle every button.
    pub fn style_action(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.action_style = style(self.action_style);
        self
    }

    /// `on_action` receives the keys of the row and the action. Return false to
    /// refuse, which keeps the buttons in view.
    pub fn build(
        self,
        items: &[Item],
        model: &Model,
        on_action: impl Fn(&str, &str, &mut Window, &mut App) -> bool + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let t = &self.theme;
        let key = self.key.clone();
        let list = div()
            .id(self.key.clone())
            .debug_selector(move || key.to_string())
            .relative()
            .flex()
            .flex_col()
            .w_full();
        let shown: Vec<_> = items.iter().map(Item::part).collect();
        let options = Options {
            id: &self.key,
            name: &self.name,
            items: &shown,
            action_width: t.sizes().action_width,
            more: &self.more,
            full_swipe: self.full_swipe,
            rtl: self.rtl,
            seconds: t.metrics.disclosure.slide.seconds * t.motion_scale(),
        };
        model.bind(
            list,
            options,
            |row, more| self.row(items, row, more),
            |button| self.button(items, button),
            on_action,
            self.press.as_ref(),
            window,
            cx,
        )
    }

    fn row(&self, items: &[Item], row: Row<'_>, more: Option<Stateful<Div>>) -> Div {
        let t = &self.theme;
        let m = t.metrics.table;
        let item = items.get(row.at);
        let content = item.map(|item| match &self.content {
            Some(draw) => draw(item),
            None => div()
                .truncate()
                .child(item.label.clone())
                .into_any_element(),
        });
        let content = div()
            .flex_1()
            .min_w_0()
            .when(self.rtl, Styled::text_right)
            .when(row.item.disabled, |el| el.opacity(DISABLED))
            .children(content);
        let last = row.at + 1 == items.len();
        let line = typography(div(), m.cell)
            .flex()
            .items_center()
            .when(self.rtl, Styled::flex_row_reverse)
            .min_h(px(m.row))
            .px(px(m.padding))
            .py(px(SPACE.inline))
            .gap(px(SPACE.stack))
            .bg(t.surface)
            .text_color(t.ink)
            .when(!last, |el| {
                el.border_b(px(t.metrics.separator)).border_color(t.border)
            });
        restyle(line, &self.row_style)
            .child(content)
            .children(more.map(|more| self.more(more)))
            .when(row.focused, |el| el.child(ring(t.focus)))
    }

    fn more(&self, more: Stateful<Div>) -> Stateful<Div> {
        let t = &self.theme;
        let side = t.metrics.button.xs.height;
        let dot = || div().size(px(DOT)).rounded_full().bg(t.muted);
        more.flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(DOT))
            .size(px(side))
            .rounded(px(t.radii.md))
            .hover(|el| el.bg(t.hover))
            .child(dot())
            .child(dot())
            .child(dot())
    }

    fn button(&self, items: &[Item], button: Button<'_>) -> Div {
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
        let icon = action.and_then(|action| action.icon.as_ref());
        let icon = icon.map(|icon| div().flex_none().size(px(size.icon)).child(icon()));
        let label = div()
            .max_w_full()
            .truncate()
            .child(button.action.label.clone());
        let face = typography(div(), t.metrics.chip.font)
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(SPACE.tight))
            .px(px(SPACE.inline))
            .overflow_hidden()
            .bg(fill)
            .text_color(ink);
        restyle(face, &self.action_style)
            .children(icon)
            .child(label)
            .when(button.focused, |el| {
                el.child(ring(match tone {
                    // The focus color does not show on the accent.
                    Tone::Accent => ink,
                    Tone::Neutral | Tone::Success | Tone::Warning | Tone::Danger => t.focus,
                }))
            })
    }
}

/// The rows and buttons touch, so the ring stays inside.
fn ring(color: Hsla) -> Div {
    div()
        .absolute()
        .inset_0()
        .border(px(FOCUS.width))
        .border_color(color)
}

/// The diameter of the dots that stand for more actions, and the space between.
const DOT: f32 = 3.;
