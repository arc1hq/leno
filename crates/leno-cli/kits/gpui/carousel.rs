// SPDX-License-Identifier: MIT-0

//! Pages of slides to drag, scroll and step through. Store a [`Model`] in the view.

use std::time::Duration;

use gpui::{
    AnyElement, App, Div, SharedString, Stateful, StyleRefinement, Window, div, prelude::*, px,
};
pub use leno_gpui::carousel::{Carousel as Model, Orientation, Pages};
use leno_gpui::carousel::{Options, Shown};

use super::{
    button::ButtonKind,
    controls::{ButtonSize, Controls, Status},
    icons,
    style::{Theme, restyle, ring},
    theme::{FOCUS, SPACE},
};

/// Slides between two buttons, with a dot for each page below them.
#[must_use]
pub struct Carousel {
    theme: Theme,
    name: SharedString,
    options: Options,
    height: Option<f32>,
    dots: bool,
    view_style: StyleRefinement,
}

impl Carousel {
    /// Show `page` of `pages`. It fills its container's width.
    pub fn new(theme: Theme, name: impl Into<SharedString>, pages: Pages, page: usize) -> Self {
        let mut options = Options::new(pages, page);
        options.gap = theme.metrics.carousel.gap;
        options.settle = theme.metrics.carousel.settle * theme.motion_scale();
        Self {
            theme,
            name: name.into(),
            options,
            height: None,
            dots: true,
            view_style: StyleRefinement::default(),
        }
    }

    /// Stack the slides in a view of this height.
    pub fn vertical(mut self, height: f32) -> Self {
        self.options.orientation = Orientation::Vertical;
        self.height = Some(height);
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.options.rtl = rtl;
        self
    }

    /// The space between two slides.
    pub fn gap(mut self, gap: f32) -> Self {
        self.options.gap = gap;
        self
    }

    /// Turn the page after this long, and show a button that stops it. It waits under the
    /// pointer, and stops when someone turns a page or moves in with the keyboard.
    pub fn autoplay(mut self, every: Duration) -> Self {
        self.options.autoplay = Some(every);
        self
    }

    /// Show a dot for each page. The default is to show them.
    pub fn dots(mut self, dots: bool) -> Self {
        self.dots = dots;
        self
    }

    /// Restyle the view that the slides move through.
    pub fn style_view(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.view_style = style(self.view_style);
        self
    }

    /// Draw each slide with `slide`, by its position. `on_turn` asks for a page: store it
    /// and show it.
    pub fn build(
        self,
        id: impl Into<SharedString>,
        model: &Model,
        mut slide: impl FnMut(usize, &mut Window, &mut App) -> AnyElement,
        on_turn: impl Fn(&usize, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let (id, t) = (id.into(), self.theme);
        let shown = model.bind(self.options, on_turn, window, cx);
        let vertical = self.options.orientation == Orientation::Vertical;
        let part = |name: &str| SharedString::from(format!("{id}-{name}"));
        let key = part("view");
        let view = div()
            .debug_selector(|| key.to_string())
            .id(key)
            .rounded(px(t.radii.xl))
            .min_w_0()
            .when_else(vertical, Styled::w_full, Styled::flex_1)
            .when_some(self.height, |el, height| el.h(px(height)));
        let view = shown.viewport(
            restyle(view, &self.view_style),
            |at, window, cx| {
                let focused = window.last_input_was_keyboard()
                    && model
                        .slide_focus(at)
                        .is_some_and(|focus| focus.is_focused(window));
                let content = slide(at, window, cx);
                let content = div().relative().size_full().child(content);
                content
                    .when(focused, |el| el.child(inset_ring(&t)))
                    .into_any_element()
            },
            window,
            cx,
        );
        let several = self.options.pages.count() > 1;
        let [previous, next] = self.steps(&shown, &part);
        let line = div()
            .flex()
            .items_center()
            .min_w_0()
            .gap(px(SPACE.group))
            .map(|line| match (vertical, self.options.rtl) {
                (true, _) => line.flex_col().flex_1(),
                (false, true) => line.w_full().flex_row_reverse(),
                (false, false) => line.w_full(),
            })
            .when(several, |el| el.child(previous))
            .child(view)
            .when(several, |el| el.child(next));
        let root = div()
            .debug_selector(|| id.to_string())
            .id(id.clone())
            .aria_label(self.name.clone())
            .flex()
            .items_center()
            .w_full()
            .min_w_0()
            .gap(px(SPACE.group))
            .when(!vertical, Styled::flex_col)
            .child(line)
            .when(several, |el| el.children(self.footer(model, &shown, &part)));
        shown.region(root)
    }

    fn steps(&self, shown: &Shown, part: &impl Fn(&str) -> SharedString) -> [Stateful<Div>; 2] {
        // Turns of a caret that points down.
        let [back, on] = match (self.options.orientation, self.options.rtl) {
            (Orientation::Vertical, _) => [0.5, 0.],
            (Orientation::Horizontal, false) => [0.25, -0.25],
            (Orientation::Horizontal, true) => [-0.25, 0.25],
        };
        let button = |name, label, turns, is_on| {
            Controls::new(self.theme)
                .status(if is_on {
                    Status::Enabled
                } else {
                    Status::Unavailable
                })
                .symbol_button(part(name), label, ButtonKind::Outline, |side| {
                    icons::CARET_DOWN.turned(side, turns).into_any_element()
                })
                .rounded_full()
        };
        [
            shown.previous(button(
                "previous",
                "Previous slide",
                back,
                shown.has_previous(),
            )),
            shown.next(button("next", "Next slide", on, shown.has_next())),
        ]
    }

    /// The dots, and the button that stops and starts autoplay.
    fn footer(
        &self,
        model: &Model,
        shown: &Shown,
        part: &impl Fn(&str) -> SharedString,
    ) -> Option<Div> {
        let (t, m) = (self.theme, self.theme.metrics.carousel);
        let vertical = self.options.orientation == Orientation::Vertical;
        let flow = |el: Div| match (vertical, self.options.rtl) {
            (true, _) => el.flex_col(),
            (false, true) => el.flex_row_reverse(),
            (false, false) => el,
        };
        let dots = self.dots.then(|| {
            let key = part("dots");
            let root = flow(div().flex().items_center())
                .debug_selector(move || key.to_string())
                .min_w_0()
                // Many dots take more lines in a narrow carousel.
                .when(!vertical, |el| el.flex_wrap().justify_center());
            shown.dots(part("dots"), "Slides", root, |dot, on| {
                let color = if on { t.ink } else { t.choice_edge };
                dot.flex()
                    .items_center()
                    .justify_center()
                    .size(px(m.hit))
                    .rounded_full()
                    .focus_visible(|s| s.shadow(vec![ring(t.focus, FOCUS.width).inset()]))
                    .child(div().size(px(m.dot)).rounded_full().bg(color))
            })
        });
        let play = self.options.autoplay.is_some().then(|| {
            let (label, icon) = if model.is_playing() {
                ("Pause slides", &icons::PAUSE)
            } else {
                ("Play slides", &icons::PLAY)
            };
            let button = Controls::new(t).button_size(ButtonSize::Xs).symbol_button(
                part("play"),
                label,
                ButtonKind::Ghost,
                |side| icon.draw(side, t.ink).into_any_element(),
            );
            shown.play(button)
        });
        (self.dots || play.is_some()).then(|| {
            flow(div().flex().items_center())
                .max_w_full()
                .gap(px(SPACE.inline))
                .children(dots)
                .children(play)
        })
    }
}

/// A focus ring inside the view, which cuts off what is outside.
fn inset_ring(t: &Theme) -> Div {
    div()
        .debug_selector(|| "slide-ring".into())
        .absolute()
        .inset_0()
        .rounded(px(t.radii.xl))
        .border(px(FOCUS.width))
        .border_color(t.focus)
}
