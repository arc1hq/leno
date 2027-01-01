// SPDX-License-Identifier: MIT-0

//! Previous, next and page numbers. The app keeps the page.

use std::rc::Rc;

use gpui::{AnyElement, App, Div, SharedString, Stateful, Window, div, prelude::*, px};
use leno_gpui::pagination::{self, Item, Pager, Pages, Turn};
pub use leno_gpui::pagination::{Count, page_count};

use super::{
    button::ButtonKind,
    controls::{Controls, Status},
    icons,
    style::{Theme, typography},
    theme::{DISABLED, Density},
};

/// The words in a pagination. The default is English.
#[derive(Clone, Debug)]
pub struct Words {
    pub previous: SharedString,
    pub next: SharedString,
    /// The name of one page number.
    pub page: fn(usize) -> String,
    /// The current page, and the number of pages if it is known.
    pub status: fn(usize, Option<usize>) -> String,
}

impl Default for Words {
    fn default() -> Self {
        Self {
            previous: "Previous".into(),
            next: "Next".into(),
            page: |page| format!("Page {page}"),
            status: |page, count| match count {
                Some(count) => format!("Page {page} of {count}"),
                None => format!("Page {page}"),
            },
        }
    }
}

type Go = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// Page numbers that stay in place while paging, between two buttons.
#[must_use]
pub struct Pagination {
    theme: Theme,
    key: SharedString,
    name: SharedString,
    siblings: usize,
    boundaries: usize,
    short: bool,
    rtl: bool,
    disabled: bool,
    words: Words,
}

impl Pagination {
    /// `name` says what has pages, such as “Invoices”.
    pub fn new(theme: Theme, key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            siblings: 1,
            boundaries: 1,
            short: false,
            rtl: false,
            disabled: false,
            words: Words::default(),
        }
    }

    /// How many pages show on each side of the current one. The default is 1.
    pub fn siblings(mut self, siblings: usize) -> Self {
        self.siblings = siblings;
        self
    }

    /// How many pages always show at each end. The default is 1.
    pub fn boundaries(mut self, boundaries: usize) -> Self {
        self.boundaries = boundaries;
        self
    }

    /// Show “Page 3 of 12” instead of page numbers, for a narrow place.
    pub fn short(mut self, short: bool) -> Self {
        self.short = short;
        self
    }

    /// Start at the right.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn density(mut self, density: Density) -> Self {
        self.theme.density = density;
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Use your own words, such as in another language.
    pub fn words(mut self, words: Words) -> Self {
        self.words = words;
        self
    }

    /// Pages count from 1. `on_go` receives the page that a person wants.
    pub fn build(
        self,
        page: usize,
        count: Count,
        on_go: impl Fn(&usize, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let pages = Pages::new(page, count)
            .siblings(self.siblings)
            .boundaries(self.boundaries);
        let bound = pagination::bind(self.key.clone(), pages, self.disabled, window, cx);
        let go: Go = Rc::new(on_go);
        let middle = if self.short {
            vec![self.status(pages)]
        } else {
            let items = pages.items().into_iter().enumerate();
            items
                .map(|(at, item)| self.place(at, item, &bound, &go))
                .collect()
        };
        let key = self.key.clone();
        let root = div()
            .id(self.key.clone())
            .debug_selector(move || key.to_string())
            .flex()
            .flex_wrap()
            .items_center()
            .max_w_full()
            .self_start()
            .gap(px(2.))
            .when(self.rtl, Styled::flex_row_reverse)
            .child(self.turn(Turn::Previous, &bound, &go))
            .children(middle)
            .child(self.turn(Turn::Next, &bound, &go));
        bound.root(root, self.name.clone())
    }

    fn turn(&self, turn: Turn, pager: &Pager, go: &Go) -> Stateful<Div> {
        let d = self.theme.control();
        let (part, name, left) = match turn {
            Turn::Previous => ("previous", &self.words.previous, !self.rtl),
            Turn::Next => ("next", &self.words.next, self.rtl),
        };
        let icon = if left {
            &icons::CARET_LEFT
        } else {
            &icons::CARET_RIGHT
        };
        let key = SharedString::from(format!("{}-{part}", self.key));
        let selector = key.clone();
        let icon = icon.draw(d.icon, ButtonKind::Ghost.ink(self.theme));
        let text = (!self.short).then(|| name.clone());
        let face = Controls::new(self.theme)
            .status(pager.turn_status(turn))
            .button_row(key, name.clone(), ButtonKind::Ghost)
            .debug_selector(move || selector.to_string())
            .flex_none()
            .when(self.short, |el| el.px_0().w(px(d.height)))
            // The caret is always on the outside.
            .when(!left, Styled::flex_row_reverse)
            .child(icon)
            .children(text);
        let go = go.clone();
        pager.turn(turn, face, move |page, window, cx| go(page, window, cx))
    }

    fn place(&self, at: usize, item: Item, pager: &Pager, go: &Go) -> AnyElement {
        let d = self.theme.control();
        let page = match item {
            Item::Page(page) => page,
            Item::GapBefore | Item::GapAfter => {
                let key = format!("{}-gap-{at}", self.key);
                let dots = icons::DOTS_THREE.draw(d.icon, self.theme.muted);
                return self
                    .room(pager.pages())
                    .debug_selector(move || key)
                    .when(self.disabled, |el| el.opacity(DISABLED))
                    .child(dots)
                    .into_any_element();
            }
            Item::Room => return self.room(pager.pages()).into_any_element(),
        };
        let kind = if page == pager.pages().page() {
            ButtonKind::Outline
        } else {
            ButtonKind::Ghost
        };
        let status = if self.disabled {
            Status::Disabled
        } else {
            Status::Enabled
        };
        let key = SharedString::from(format!("{}-page-{page}", self.key));
        let selector = key.clone();
        let face = Controls::new(self.theme)
            .status(status)
            .button_row(key, (self.words.page)(page).into(), kind)
            .debug_selector(move || selector.to_string())
            .flex_none()
            .px_0()
            .w(px(self.width(pager.pages())))
            .child(page.to_string());
        let go = go.clone();
        pager
            .page(page, face, move |page, window, cx| go(page, window, cx))
            .into_any_element()
    }

    fn room(&self, pages: Pages) -> Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(self.width(pages)))
            .h(px(self.theme.control().height))
    }

    /// Every place is as wide as the largest number needs.
    fn width(&self, pages: Pages) -> f32 {
        let d = self.theme.control();
        let text = f32::from(pages.digits()) * d.font.size * 0.65;
        d.height.max(text + d.padding)
    }

    fn status(&self, pages: Pages) -> AnyElement {
        let text = (self.words.status)(pages.page(), pages.count());
        let key = format!("{}-status", self.key);
        let line = typography(div(), self.theme.control().font)
            .id("status")
            .debug_selector(move || key)
            .px(px(self.theme.control().padding))
            .text_color(self.theme.ink)
            .when(self.disabled, |el| el.opacity(DISABLED))
            .child(text.clone());
        pagination::status(line, text).into_any_element()
    }
}
