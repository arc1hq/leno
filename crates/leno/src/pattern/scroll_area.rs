// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
//! Geometry of a scroll bar along one axis. Offsets grow from zero at the start
//! to [`Bar::reach`] at the end.

#[cfg(test)]
mod tests;

/// The part of the view that a press beside the thumb scrolls by.
pub const PAGE: f32 = 0.9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    view: f32,
    content: f32,
    track: f32,
    least: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thumb {
    pub start: f32,
    pub length: f32,
}

/// The sides with more content out of view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Edges {
    pub start: bool,
    pub end: bool,
}

impl Bar {
    /// Measure a view over its content. The track is as long as the view.
    pub fn new(view: f32, content: f32) -> Bar {
        let view = view.max(0.0);
        Bar {
            view,
            content: content.max(0.0),
            track: view,
            least: 0.0,
        }
    }

    #[must_use]
    pub fn track(mut self, length: f32) -> Bar {
        self.track = length.max(0.0);
        self
    }

    /// Keep the thumb at least this long.
    #[must_use]
    pub fn least(mut self, length: f32) -> Bar {
        self.least = length.max(0.0);
        self
    }

    /// The largest offset, or zero if the content fits.
    pub fn reach(self) -> f32 {
        let reach = self.content - self.view;
        // Layout rounding can leave a fraction of a pixel that nobody can scroll.
        if reach < 0.5 { 0.0 } else { reach }
    }

    /// Where to draw the thumb. `None` if there is nothing to scroll.
    pub fn thumb(self, offset: f32) -> Option<Thumb> {
        let reach = self.reach();
        if reach == 0.0 || self.track == 0.0 {
            return None;
        }
        let length = self.length();
        let start = offset.clamp(0.0, reach) / reach * (self.track - length);
        Some(Thumb { start, length })
    }

    /// The offset after dragging the thumb by `moved`, from a press at `offset`.
    pub fn drag(self, offset: f32, moved: f32) -> f32 {
        let room = self.track - self.length();
        if room <= 0.0 {
            return offset;
        }
        (offset + moved / room * self.reach()).clamp(0.0, self.reach())
    }

    /// The offset after a press at `at` on the track. A press on the thumb moves nothing.
    pub fn page(self, offset: f32, at: f32) -> f32 {
        let Some(thumb) = self.thumb(offset) else {
            return offset;
        };
        let step = self.view * PAGE;
        let next = if at < thumb.start {
            offset - step
        } else if at > thumb.start + thumb.length {
            offset + step
        } else {
            offset
        };
        next.clamp(0.0, self.reach())
    }

    pub fn edges(self, offset: f32) -> Edges {
        Edges {
            start: self.reach() > 0.0 && offset >= 0.5,
            end: self.reach() - offset >= 0.5,
        }
    }

    fn length(self) -> f32 {
        let shown = self.view / self.content.max(self.view).max(f32::MIN_POSITIVE);
        (self.track * shown).max(self.least).min(self.track)
    }
}
