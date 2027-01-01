// SPDX-License-Identifier: MIT-0

//! Pages of slides to drag, scroll and step through. Store a [`Model`] in app state,
//! and call [`Model::poll`] from Rune's poll hook.

use super::button::ButtonKind;
use super::controls::{ButtonSize, Controls, Status};
use super::icons;
use super::style::{Part, Theme, restyle};
use super::theme::{FOCUS, SPACE};
use leno_rune::carousel::{Options, Shown};
use rune::{Cx, Direction, El, Icon, Tx, col, el, row};
use std::time::Duration;

pub use leno_rune::carousel::{Carousel as Model, Orientation, Pages};

/// Slides between two buttons, with a dot for each page below them.
#[must_use]
pub struct Carousel<'a> {
    theme: Theme,
    name: &'a str,
    options: Options,
    height: Option<f32>,
    dots: bool,
    view_style: Option<Part<'a>>,
}

impl<'a> Carousel<'a> {
    /// Show `page` of `pages`. It fills its container's width.
    pub fn new(theme: Theme, name: &'a str, pages: Pages, page: usize) -> Self {
        let mut options = Options::new(pages, page);
        options.gap = theme.metrics.carousel.gap;
        options.settle = theme.metrics.carousel.settle * theme.motion_scale();
        Self {
            theme,
            name,
            options,
            height: None,
            dots: true,
            view_style: None,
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
    pub fn style_view(mut self, style: Part<'a>) -> Self {
        self.view_style = Some(style);
        self
    }

    /// Draw each slide with `slide`, by its position. `on_turn` asks for a page: store it
    /// and show it.
    pub fn build<S: 'static>(
        self,
        model: &Model,
        cx: &Cx<S>,
        mut slide: impl FnMut(usize) -> El,
        on_turn: impl Fn(&mut S, usize, &mut Tx) + 'static,
    ) -> El {
        let t = self.theme;
        let shown = model.bind(self.options, cx, on_turn);
        let vertical = self.options.orientation == Orientation::Vertical;
        let view = if vertical { col() } else { row() };
        let view = view
            .key(format!("{}-view", model.key()))
            .radius(t.radii.xl)
            .min_w(0.0);
        let view = match self.height {
            Some(height) => view.w_full().h(height),
            None => view.grow(1.0).shrink(),
        };
        let view = shown.viewport(restyle(view, self.view_style), |at| {
            // A ring inside the view, which cuts off what is outside.
            let ring = el()
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .radius(t.radii.xl)
                .focus_ring_for(model.slide_key(at), FOCUS.width, -FOCUS.width, t.focus)
                .a11y_hidden();
            col().w_full().grow(1.0).child(slide(at)).child(ring)
        });
        let several = self.options.pages.count() > 1;
        let line = if vertical {
            col().grow(1.0).shrink()
        } else {
            row().w_full().dir(self.direction())
        };
        let mut line = line.items_center().min_w(0.0).gap(SPACE.group);
        if several {
            let [previous, next] = self.steps(model, &shown);
            line = line.child(previous).child(view).child(next);
        } else {
            line = line.child(view);
        }
        let root = if vertical { row() } else { col() };
        let root = root
            .label(self.name)
            .items_center()
            .w_full()
            .min_w(0.0)
            .gap(SPACE.group)
            .child(line)
            .children(several.then(|| self.footer(model, &shown)).flatten());
        shown.region(root)
    }

    fn direction(&self) -> Direction {
        if self.options.rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        }
    }

    fn steps<S: 'static>(&self, model: &Model, shown: &Shown<S>) -> [El; 2] {
        let [back, on] = match (self.options.orientation, self.options.rtl) {
            (Orientation::Vertical, _) => [&icons::CARET_UP, &icons::CARET_DOWN],
            (Orientation::Horizontal, false) => [&icons::CARET_LEFT, &icons::CARET_RIGHT],
            (Orientation::Horizontal, true) => [&icons::CARET_RIGHT, &icons::CARET_LEFT],
        };
        let button = |part: &str, name, icon: &'static Icon, is_on| {
            let controls = Controls::new(self.theme).status(if is_on {
                Status::Enabled
            } else {
                Status::Unavailable
            });
            let key = format!("{}-{part}", model.key());
            controls
                .symbol_button(&key, name, ButtonKind::Outline, icon)
                .radius(self.theme.control().height / 2.0)
        };
        let previous = button("previous", "Previous slide", back, shown.has_previous());
        let next = button("next", "Next slide", on, shown.has_next());
        [shown.previous(previous), shown.next(next)]
    }

    /// The dots, and the button that stops and starts autoplay.
    fn footer<S: 'static>(&self, model: &Model, shown: &Shown<S>) -> Option<El> {
        let (t, m) = (self.theme, self.theme.metrics.carousel);
        let flow = || match self.options.orientation {
            Orientation::Vertical => col().items_center(),
            Orientation::Horizontal => row().center_y().dir(self.direction()),
        };
        let dots = self.dots.then(|| {
            let root = flow().key(format!("{}-dots", model.key())).label("Slides");
            let root = match self.options.orientation {
                Orientation::Vertical => root,
                // Many dots take more lines in a narrow carousel.
                Orientation::Horizontal => root.shrink().min_w(0.0).flex_wrap().center(),
            };
            shown.dots(root, |on| {
                let color = if on { t.ink } else { t.choice_edge };
                let dot = el().size(m.dot, m.dot).radius(m.dot / 2.0).fill(color);
                row()
                    .size(m.hit, m.hit)
                    .center()
                    .radius(m.hit / 2.0)
                    .focus_ring(FOCUS.width, -FOCUS.width, t.focus)
                    .child(dot)
            })
        });
        let play = self.options.autoplay.is_some().then(|| {
            let (name, icon) = if model.is_playing() {
                ("Pause slides", &icons::PAUSE)
            } else {
                ("Play slides", &icons::PLAY)
            };
            let key = format!("{}-play", model.key());
            let button = Controls::new(t).button_size(ButtonSize::Xs).symbol_button(
                &key,
                name,
                ButtonKind::Ghost,
                icon,
            );
            shown.play(button)
        });
        let parts: Vec<El> = dots.into_iter().chain(play).collect();
        let root = match self.options.orientation {
            Orientation::Vertical => flow(),
            Orientation::Horizontal => flow().w_full().center(),
        };
        (!parts.is_empty()).then(|| root.gap(SPACE.inline).children(parts))
    }
}
