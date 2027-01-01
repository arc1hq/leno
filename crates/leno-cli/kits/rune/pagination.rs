// SPDX-License-Identifier: MIT-0

//! Previous, next and page numbers. The app keeps the page.

use super::button::ButtonKind;
use super::controls::Controls;
use super::icons;
use super::style::{Theme, label};
use super::theme::{DISABLED, Density};
use leno_rune::pagination::{self, Item, Pages, Turn};
use rune::{El, Tx, icon, row};

pub use leno_rune::pagination::{Count, page_count};

/// The words in a pagination. The default is English.
#[derive(Clone, Copy, Debug)]
pub struct Words<'a> {
    pub previous: &'a str,
    pub next: &'a str,
    /// The name of one page number.
    pub page: fn(usize) -> String,
    /// The current page, and the number of pages if it is known.
    pub status: fn(usize, Option<usize>) -> String,
}

impl Default for Words<'_> {
    fn default() -> Self {
        Self {
            previous: "Previous",
            next: "Next",
            page: |page| format!("Page {page}"),
            status: |page, count| match count {
                Some(count) => format!("Page {page} of {count}"),
                None => format!("Page {page}"),
            },
        }
    }
}

/// Page numbers that stay in place while paging, between two buttons.
#[must_use]
pub struct Pagination<'a> {
    theme: Theme,
    key: &'a str,
    name: &'a str,
    siblings: usize,
    boundaries: usize,
    short: bool,
    disabled: bool,
    words: Words<'a>,
}

impl<'a> Pagination<'a> {
    /// `name` says what has pages, such as “Invoices”.
    pub fn new(theme: Theme, key: &'a str, name: &'a str) -> Self {
        Self {
            theme,
            key,
            name,
            siblings: 1,
            boundaries: 1,
            short: false,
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
    pub fn words(mut self, words: Words<'a>) -> Self {
        self.words = words;
        self
    }

    /// Pages count from 1. `send` receives the page that a person wants.
    pub fn build<S: 'static>(
        self,
        page: usize,
        count: Count,
        send: impl Fn(&mut S, usize, &mut Tx) + Clone + 'static,
    ) -> El {
        let pages = Pages::new(page, count)
            .siblings(self.siblings)
            .boundaries(self.boundaries);
        let mut root = row()
            .key(self.key)
            .label(self.name)
            .flex_wrap()
            .center_y()
            .max_w_full()
            .self_start()
            .gap(2.0)
            // Numbers would slide to their new places otherwise.
            .instant_changes()
            .child(self.turn(Turn::Previous, pages, send.clone()));
        if self.short {
            root = root.child(self.status(pages));
        } else {
            for (at, item) in pages.items().into_iter().enumerate() {
                root = root.child(self.place(at, item, pages, send.clone()));
            }
        }
        pagination::root(root.child(self.turn(Turn::Next, pages, send)))
    }

    fn turn<S: 'static>(
        &self,
        turn: Turn,
        pages: Pages,
        send: impl Fn(&mut S, usize, &mut Tx) + 'static,
    ) -> El {
        let d = self.theme.control();
        let (part, name, glyph) = match turn {
            Turn::Previous => ("previous", self.words.previous, &icons::CARET_LEFT),
            Turn::Next => ("next", self.words.next, &icons::CARET_RIGHT),
        };
        let ink = ButtonKind::Ghost.ink(self.theme);
        let glyph = icon(glyph, d.icon).color(ink).mirror_in_rtl().a11y_hidden();
        let face = Controls::new(self.theme)
            .status(turn.status(pages, self.disabled))
            .button_row(ButtonKind::Ghost)
            .key(format!("{}-{part}", self.key))
            .label(name);
        let text = || label(name, d.font, ink).a11y_hidden();
        let face = match turn {
            _ if self.short => face.px(0.0).w(d.height).center().child(glyph),
            Turn::Previous => face.child(glyph).child(text()),
            Turn::Next => face.child(text()).child(glyph),
        };
        pagination::turn(face, pages, turn, self.disabled, send)
    }

    fn place<S: 'static>(
        &self,
        at: usize,
        item: Item,
        pages: Pages,
        send: impl Fn(&mut S, usize, &mut Tx) + 'static,
    ) -> El {
        let d = self.theme.control();
        let width = self.width(pages);
        let room = row().center().size(width, d.height).a11y_hidden();
        let page = match item {
            Item::Page(page) => page,
            Item::GapBefore | Item::GapAfter => {
                let dots = icon(&icons::DOTS_THREE, d.icon).color(self.theme.muted);
                let room = room.key(format!("{}-gap-{at}", self.key)).child(dots);
                return if self.disabled {
                    room.opacity(DISABLED)
                } else {
                    room
                };
            }
            Item::Room => return room,
        };
        let kind = if page == pages.page() {
            ButtonKind::Outline
        } else {
            ButtonKind::Ghost
        };
        let face = Controls::new(self.theme)
            .disabled(self.disabled)
            .button_row(kind)
            .key(format!("{}-page-{page}", self.key))
            .label((self.words.page)(page))
            .px(0.0)
            .w(width)
            .center()
            .child(label(page.to_string(), d.font, kind.ink(self.theme)).a11y_hidden());
        pagination::page(face, pages, page, self.disabled, send)
    }

    /// Every place is as wide as the largest number needs.
    fn width(&self, pages: Pages) -> f32 {
        let d = self.theme.control();
        let text = f32::from(pages.digits()) * d.font.size * 0.65;
        d.height.max(text + d.padding)
    }

    fn status(&self, pages: Pages) -> El {
        let d = self.theme.control();
        let words = (self.words.status)(pages.page(), pages.count());
        let text = label(words.as_str(), d.font, self.theme.ink)
            .key(format!("{}-status", self.key))
            .mx(d.padding);
        let text = if self.disabled {
            text.opacity(DISABLED)
        } else {
            text
        };
        pagination::status(text, words)
    }
}
