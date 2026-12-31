// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
//! Split a length between panes that people resize by their dividers.
//!
//! Sizes are kept as shares, so panes scale with the window. Limits are in the
//! same units as the `total` that the host passes in. Divider `n` sits after
//! pane `n`.
//!
//! ```
//! use leno::pattern::panes::{Pane, Panes};
//!
//! let mut panes = Panes::new([
//!     Pane::new(0.25).min(120.0).collapsible(),
//!     Pane::new(0.75).min(200.0),
//! ]);
//! assert_eq!(panes.sizes(800.0), [200.0, 600.0]);
//!
//! panes.begin(0, 800.0);
//! panes.drag(-50.0);
//! assert_eq!(panes.sizes(800.0), [150.0, 650.0]);
//! panes.drag(-170.0);
//! assert_eq!(panes.sizes(800.0), [0.0, 800.0]);
//! panes.cancel();
//! assert_eq!(panes.sizes(800.0), [200.0, 600.0]);
//! ```

#[cfg(test)]
mod tests;

/// Distances of an arrow key, alone and with Shift.
pub const STEP: f32 = 10.0;
pub const LARGE_STEP: f32 = 50.0;
const SLACK: f32 = 0.01;

/// A pane's starting share and its limits. A collapsible pane closes when it is
/// dragged below half of its minimum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pane {
    share: f32,
    min: f32,
    max: f32,
    collapses: bool,
}

impl Pane {
    pub const fn new(share: f32) -> Self {
        Self {
            share: if share.is_finite() {
                share.max(0.0)
            } else {
                0.0
            },
            min: 0.0,
            max: f32::INFINITY,
            collapses: false,
        }
    }

    #[must_use]
    pub const fn min(mut self, min: f32) -> Self {
        self.min = min.max(0.0);
        self
    }

    #[must_use]
    pub const fn max(mut self, max: f32) -> Self {
        self.max = max.max(0.0);
        self
    }

    #[must_use]
    pub const fn collapsible(mut self) -> Self {
        self.collapses = true;
        self
    }

    const fn most(&self) -> f32 {
        self.max.max(self.min)
    }

    fn fit(&self, size: f32) -> f32 {
        if size >= self.min {
            size.min(self.most())
        } else if self.collapses && size < self.min / 2.0 {
            0.0
        } else {
            self.min
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Back {
        large: bool,
    },
    Forward {
        large: bool,
    },
    Min,
    Max,
    /// Collapse the pane before the divider, or bring it back. When only the pane
    /// after it can collapse, act on that one.
    Toggle,
}

/// The size and limits of the pane before a divider, for assistive technology.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Value {
    pub now: f32,
    pub min: f32,
    pub max: f32,
}

#[derive(Clone, Debug, PartialEq)]
struct Drag {
    divider: usize,
    total: f32,
    from: Vec<f32>,
    shares: Vec<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Panes {
    limits: Vec<Pane>,
    shares: Vec<f32>,
    /// The size each pane returns to after it collapses.
    open: Vec<f32>,
    drag: Option<Drag>,
}

impl Panes {
    pub fn new(panes: impl IntoIterator<Item = Pane>) -> Self {
        let limits: Vec<Pane> = panes.into_iter().collect();
        let shares = shares(limits.iter().map(|pane| pane.share).collect());
        Self {
            open: shares.clone(),
            shares,
            limits,
            drag: None,
        }
    }

    pub fn len(&self) -> usize {
        self.limits.len()
    }

    pub fn is_empty(&self) -> bool {
        self.limits.is_empty()
    }

    /// Each pane's share of the total, for saving a layout.
    pub fn shares(&self) -> &[f32] {
        &self.shares
    }

    /// Restore saved shares. A list of another length is ignored.
    pub fn set_shares(&mut self, saved: &[f32]) {
        if saved.len() == self.limits.len() && self.drag.is_none() {
            self.shares = shares(saved.to_vec());
        }
    }

    pub fn dragging(&self) -> Option<usize> {
        self.drag.as_ref().map(|drag| drag.divider)
    }

    /// Replace the limits and keep the layout, a drag and the sizes to return to.
    /// Another number of panes starts over from their own shares.
    pub fn limit(&mut self, limits: &[Pane]) {
        if limits.len() == self.limits.len() {
            self.limits = limits.to_vec();
        } else {
            *self = Self::new(limits.iter().copied());
        }
    }

    pub fn collapsed(&self, pane: usize) -> bool {
        let share = self.shares.get(pane);
        self.limits.get(pane).is_some_and(|pane| pane.collapses)
            && share.is_some_and(|share| *share <= 0.0)
    }

    /// Pane sizes that fill `total`. Panes keep their limits while others have
    /// room, and shrink together when none can give any. A pane passes its maximum
    /// only when every open pane is at its own.
    pub fn sizes(&self, total: f32) -> Vec<f32> {
        let total = if total.is_finite() {
            total.max(0.0)
        } else {
            0.0
        };
        let mut sizes: Vec<f32> = self.shares.iter().map(|share| share * total).collect();
        let floor = |at: usize| {
            if self.collapsed(at) {
                0.0
            } else {
                self.limits[at].min
            }
        };
        let least: f32 = (0..sizes.len()).map(&floor).sum();
        if least > total {
            let scale = total / least;
            return (0..sizes.len()).map(|at| floor(at) * scale).collect();
        }
        let mut owed = 0.0;
        for (at, size) in sizes.iter_mut().enumerate() {
            let least = floor(at);
            owed += (least - *size).max(0.0);
            *size = size.max(least);
        }
        for (at, size) in sizes.iter_mut().enumerate().rev() {
            let give = (*size - floor(at)).max(0.0).min(owed);
            *size -= give;
            owed -= give;
        }
        self.cap(&mut sizes);
        sizes
    }

    /// Move what panes have beyond their maximum to their nearest neighbors with room.
    fn cap(&self, sizes: &mut [f32]) {
        let shut = |at: usize, size: f32| self.limits[at].collapses && size <= 0.0;
        let room = |at: usize, size: f32| {
            if shut(at, size) {
                0.0
            } else {
                self.limits[at].most() - size
            }
        };
        for at in 0..sizes.len() {
            let mut extra = -room(at, sizes[at]);
            if extra <= 0.0 {
                continue;
            }
            let mut others: Vec<usize> = (0..sizes.len()).filter(|to| *to != at).collect();
            others.sort_by_key(|to| to.abs_diff(at));
            for to in others {
                let take = room(to, sizes[to]).max(0.0).min(extra);
                sizes[to] += take;
                sizes[at] -= take;
                extra -= take;
            }
        }
    }

    pub fn value(&self, divider: usize, total: f32) -> Option<Value> {
        let sizes = self.sizes(total);
        if divider + 1 >= sizes.len() {
            return None;
        }
        let now = sizes[divider];
        let reach = |by: f32| self.moved(&sizes, divider, by)[divider];
        let most = self.limits[divider].most().min(total);
        Some(Value {
            now,
            min: reach(-now).min(now),
            max: reach((most - now).max(0.0)).max(now),
        })
    }

    /// Start dragging a divider. Returns false when there is no such divider.
    pub fn begin(&mut self, divider: usize, total: f32) -> bool {
        let valid = divider + 1 < self.limits.len() && total.is_finite() && total > 0.0;
        if valid {
            self.remember();
            self.drag = Some(Drag {
                divider,
                total,
                from: self.sizes(total),
                shares: self.shares.clone(),
            });
        }
        valid
    }

    /// Move the held divider by the whole distance since [`begin`](Self::begin).
    /// Returns whether a size changed.
    pub fn drag(&mut self, by: f32) -> bool {
        let Some(drag) = self.drag.clone() else {
            return false;
        };
        let sizes = self.moved(&drag.from, drag.divider, by);
        if sizes == drag.from {
            let changed = self.shares != drag.shares;
            self.shares = drag.shares;
            return changed;
        }
        self.keep(sizes)
    }

    pub fn finish(&mut self) {
        self.drag = None;
    }

    /// Return the panes to where the drag began.
    pub fn cancel(&mut self) {
        if let Some(drag) = self.drag.take() {
            self.shares = drag.shares;
        }
    }

    /// Move a focused divider. Returns whether a size changed.
    pub fn key(&mut self, divider: usize, key: Key, total: f32) -> bool {
        if self.drag.is_some() || !self.begin(divider, total) {
            return false;
        }
        let Some(Drag { from, .. }) = self.drag.take() else {
            return false;
        };
        let now = from[divider];
        let step = |large| if large { LARGE_STEP } else { STEP };
        let pane = self.limits[divider];
        let next = self.limits[divider + 1];
        let beside = from[divider + 1];
        let last = divider + 2 == from.len();
        let by = match key {
            Key::Back { .. } if now <= 0.0 && pane.collapses => return false,
            Key::Back { large } if self.collapsed(divider + 1) => -next.min.max(step(large)),
            Key::Forward { large } if self.collapsed(divider) => pane.min.max(step(large)),
            Key::Back { .. } if pane.collapses && now <= pane.min + SLACK => -now,
            Key::Forward { .. } if last && next.collapses && beside <= next.min + SLACK => beside,
            Key::Back { large } => (-step(large)).max((pane.min - now).min(0.0)),
            Key::Forward { large } => step(large),
            Key::Min => pane.min - now,
            Key::Max => (pane.most().min(total) - now).max(0.0),
            Key::Toggle => {
                let after = !pane.collapses && self.limits[divider + 1].collapses;
                return self.toggle(divider + usize::from(after), total);
            }
        };
        let mut sizes = self.moved(&from, divider, by);
        if let Key::Back { large } = key
            && sizes == from
            && self.collapsed(divider + 1)
        {
            // The closed pane does not fit here, so the divider passes it.
            let by = step(large).min((now - pane.min).max(0.0));
            sizes = self.given(&from, divider, by, divider + 1);
        }
        sizes != from && self.keep(sizes)
    }

    /// Collapse a pane, or bring it back to its last size. Its room goes to the
    /// next pane, or to the one before the last.
    pub fn toggle(&mut self, pane: usize, total: f32) -> bool {
        let Some(limit) = self.limits.get(pane).filter(|pane| pane.collapses).copied() else {
            return false;
        };
        if self.limits.len() < 2 || total <= 0.0 {
            return false;
        }
        self.remember();
        let from = self.sizes(total);
        let to = if self.collapsed(pane) {
            (self.open[pane] * total).max(limit.min)
        } else {
            0.0
        };
        let by = to - from[pane];
        let beside = if pane + 1 < self.limits.len() {
            pane + 1
        } else {
            pane - 1
        };
        let sizes = if by < 0.0 {
            self.given(&from, pane, from[pane], beside)
        } else if beside > pane {
            self.moved(&from, pane, by)
        } else {
            self.moved(&from, pane - 1, -by)
        };
        sizes != from && self.keep(sizes)
    }

    fn remember(&mut self) {
        for (open, share) in self.open.iter_mut().zip(&self.shares) {
            if *share > 0.0 {
                *open = *share;
            }
        }
    }

    /// Move a divider, and close the pane it presses shut even when the pane that
    /// would grow has no room for it.
    fn moved(&self, from: &[f32], divider: usize, by: f32) -> Vec<f32> {
        let sizes = self.pushed(from, divider, by);
        let (first, grower) = if by > 0.0 {
            (divider + 1, divider)
        } else {
            (divider, divider + 1)
        };
        let shuts = self.limits[first].collapses
            && from[first] > 0.0
            && self.limits[first].fit((from[first] - by.abs()).max(0.0)) <= 0.0;
        if shuts && sizes[first] > 0.0 {
            self.given(from, first, by.abs(), grower)
        } else {
            sizes
        }
    }

    /// Take room from a pane for `to`, or for the nearest open pane when that one
    /// is closed.
    fn given(&self, from: &[f32], pane: usize, by: f32, to: usize) -> Vec<f32> {
        let open = |at: &usize| !(self.limits[*at].collapses && from[*at] <= 0.0);
        let near = (0..from.len()).filter(|at| *at != pane && open(at));
        let near = near.min_by_key(|at| at.abs_diff(pane));
        let mut sizes = from.to_vec();
        if let Some(to) = Some(to).filter(open).or(near) {
            let left = self.limits[pane].fit((from[pane] - by).max(0.0));
            let left = left.min(from[pane]);
            sizes[to] += from[pane] - left;
            sizes[pane] = left;
            self.cap(&mut sizes);
        }
        sizes
    }

    fn pushed(&self, from: &[f32], divider: usize, by: f32) -> Vec<f32> {
        let forward = by > 0.0;
        let (grower, shrinkers): (usize, Vec<usize>) = if forward {
            (divider, (divider + 1..from.len()).collect())
        } else {
            (divider + 1, (0..=divider).rev().collect())
        };
        let want = from[grower] + by.abs();
        let grown = self.limits[grower].fit(want) - from[grower];
        if grown <= 0.0 {
            return from.to_vec();
        }
        let mut sizes = from.to_vec();
        let mut left = grown;
        for (order, at) in shrinkers.into_iter().enumerate() {
            let size = from[at];
            let least = self.limits[at].min.min(size);
            let to = if order == 0 {
                self.limits[at].fit(size - left).min(size)
            } else {
                (size - left).max(least)
            };
            sizes[at] = to;
            left -= size - to;
            if left <= SLACK {
                break;
            }
        }
        sizes[grower] += grown - left;
        let settled = self.limits[grower].fit(sizes[grower]);
        if (settled - sizes[grower]).abs() > SLACK {
            return from.to_vec();
        }
        sizes
    }

    fn keep(&mut self, sizes: Vec<f32>) -> bool {
        let next = shares(sizes);
        let changed = next
            .iter()
            .zip(&self.shares)
            .any(|(a, b)| (a - b).abs() > f32::EPSILON);
        if changed {
            self.shares = next;
        }
        changed
    }
}

fn shares(mut sizes: Vec<f32>) -> Vec<f32> {
    for size in &mut sizes {
        *size = if size.is_finite() { size.max(0.0) } else { 0.0 };
    }
    let total: f32 = sizes.iter().sum();
    #[expect(clippy::cast_precision_loss, reason = "a window holds few panes")]
    let even = 1.0 / sizes.len().max(1) as f32;
    for size in &mut sizes {
        *size = if total > 0.0 { *size / total } else { even };
    }
    sizes
}
