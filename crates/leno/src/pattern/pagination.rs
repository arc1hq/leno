// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/pagination.md")]

#[cfg(test)]
mod tests;

/// More numbers than this never fit beside or around a page.
const MOST: usize = 50;

/// How many pages there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    Known(usize),
    /// Only whether another page follows this one.
    Unknown {
        more: bool,
    },
}

/// One place in the row of page numbers. Draw them all at the same width, and
/// nothing moves while paging.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    Page(usize),
    /// Pages left out before the current one.
    GapBefore,
    /// Pages left out after the current one.
    GapAfter,
    /// An empty place for a page that is not known yet.
    Room,
}

/// The pages around the current one. Pages count from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub struct Pages {
    page: usize,
    count: Count,
    siblings: usize,
    boundaries: usize,
}

impl Pages {
    /// A page outside the count moves to the nearest one.
    pub fn new(page: usize, count: Count) -> Self {
        let last = match count {
            Count::Known(count) => count.max(1),
            Count::Unknown { .. } => usize::MAX,
        };
        Self {
            page: page.clamp(1, last),
            count,
            siblings: 1,
            boundaries: 1,
        }
    }

    /// How many pages show on each side of the current one, up to 50. The
    /// default is 1.
    pub fn siblings(mut self, siblings: usize) -> Self {
        self.siblings = siblings.min(MOST);
        self
    }

    /// How many pages always show at each end, up to 50. The default is 1.
    pub fn boundaries(mut self, boundaries: usize) -> Self {
        self.boundaries = boundaries.min(MOST);
        self
    }

    pub const fn page(self) -> usize {
        self.page
    }

    /// The number of pages, if it is known.
    pub const fn count(self) -> Option<usize> {
        match self.count {
            Count::Known(count) => Some(count),
            Count::Unknown { .. } => None,
        }
    }

    /// The last page that certainly exists.
    const fn known(self) -> usize {
        match self.count {
            Count::Known(count) => count,
            Count::Unknown { more: true } => self.page.saturating_add(1),
            Count::Unknown { more: false } => self.page,
        }
    }

    pub fn previous(self) -> Option<usize> {
        (self.page > 1).then(|| self.page - 1)
    }

    pub fn next(self) -> Option<usize> {
        (self.page < self.known()).then(|| self.page + 1)
    }

    /// The page to go to when this one is chosen. None when it is already open
    /// or does not exist.
    pub fn press(self, page: usize) -> Option<usize> {
        (page != self.page && (1..=self.known()).contains(&page)).then_some(page)
    }

    /// Digits of the largest number shown, to size every place alike.
    pub fn digits(self) -> u16 {
        let (mut rest, mut digits) = (self.known(), 1);
        while rest > 9 {
            rest /= 10;
            digits += 1;
        }
        digits
    }

    /// The row to draw. Its length is the same on every page of one count, and
    /// a gap never stands for a single page.
    pub fn items(self) -> Vec<Item> {
        // Both ends, the pages around the current one, and two gaps.
        let slots = 2 * self.boundaries + 2 * self.siblings + 3;
        match self.count {
            Count::Known(count) => self.between(count, slots),
            Count::Unknown { more } => self.onward(more, slots),
        }
    }

    fn between(self, last: usize, slots: usize) -> Vec<Item> {
        if last <= slots {
            return pages(1, last).collect();
        }
        let ends = self.boundaries;
        // The pages around the current one slide to stay clear of the ends.
        let start = self.page.saturating_sub(self.siblings).max(ends + 2);
        let start = start.min(last - ends - 1 - 2 * self.siblings);
        let end = start + 2 * self.siblings;
        pages(1, ends)
            .chain([gap(ends + 1, start - 1, Item::GapBefore)])
            .chain(pages(start, end))
            .chain([gap(end + 1, last - ends, Item::GapAfter)])
            .chain(pages(last - ends + 1, last))
            .collect()
    }

    /// Without a last page to keep in view, its place goes to earlier pages.
    fn onward(self, more: bool, slots: usize) -> Vec<Item> {
        let last = self.known();
        let after = more.then_some(Item::GapAfter);
        let room = slots - usize::from(more);
        if last <= room {
            return pages(1, last)
                .chain(after)
                .chain(std::iter::repeat_n(Item::Room, room - last))
                .collect();
        }
        let ends = self.boundaries;
        let shown = room - ends - 1;
        let end = if shown == 1 { self.page } else { last };
        pages(1, ends)
            .chain([gap(ends + 1, end - shown, Item::GapBefore)])
            .chain(pages(end - shown + 1, end))
            .chain(after)
            .collect()
    }
}

fn pages(from: usize, to: usize) -> impl Iterator<Item = Item> {
    (from..=to).map(Item::Page)
}

fn gap(from: usize, to: usize, gap: Item) -> Item {
    if from == to { Item::Page(from) } else { gap }
}

/// How many pages hold `items`, with `per_page` on each. At least 1.
pub fn page_count(items: usize, per_page: usize) -> usize {
    items.div_ceil(per_page.max(1)).max(1)
}
