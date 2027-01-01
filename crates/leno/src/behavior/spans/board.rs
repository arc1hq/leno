#![doc = include_str!("../../../docs/span-board.md")]

#[cfg(test)]
mod tests;

use super::{
    Action, Axis, Change, Effect as Moved, Input, Options, Piece, Span, Spans, Track, layout::Keep,
};
use crate::behavior::{
    drag::{THRESHOLD, threshold},
    roving::Arrow,
    spatial::nearest_in_direction,
};
use crate::{Ms, Point, Rect};

/// The ID of a span that people are still drawing. The app names it once it
/// takes the change.
pub const NEW: &str = "\0new";

/// One surface with its own tracks, such as the hours of a week or the row of
/// whole days above them. A board stacks its sheets from top to bottom.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub options: Options,
    /// The name of each track, and its share of the room across the axis.
    pub tracks: Vec<(String, f32)>,
    /// The shortest length that a span is drawn at, in units.
    pub least: f64,
    /// How far from an end of a span a press still resizes it, in pixels.
    pub reach: f32,
    /// Whether people can add spans here.
    pub draws: bool,
    /// Where a view opens, and where a span from the keyboard starts when it has
    /// no other one to follow.
    pub start: Option<f64>,
    /// Whether people can move spans between this sheet and others that share.
    /// A span takes the length of a click on its new sheet.
    pub shares: bool,
}

impl Sheet {
    pub fn new(options: Options, track: impl Into<String>) -> Self {
        Self {
            options,
            tracks: vec![(track.into(), 1.0)],
            least: 0.0,
            reach: 6.0,
            draws: false,
            start: None,
            shares: false,
        }
    }

    /// The tracks with their bounds as fractions of the surface.
    fn frames(&self) -> Vec<Track<'_>> {
        let total: f32 = self.tracks.iter().map(|(_, share)| share.max(0.0)).sum();
        let mut at = 0.0;
        self.tracks
            .iter()
            .map(|(id, share)| {
                let size = if total > 0.0 {
                    share.max(0.0) / total
                } else {
                    0.0
                };
                let from = at;
                at += size;
                let bounds = match self.options.axis {
                    Axis::Horizontal => [0.0, from, 1.0, size],
                    Axis::Vertical if self.options.rtl => [1.0 - at, 0.0, size, 1.0],
                    Axis::Vertical => [from, 0.0, size, 1.0],
                };
                Track { id, bounds }
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Arrow { arrow: Arrow, shift: bool },
    Home,
    End,
    Enter,
    Space,
    Escape,
    Delete,
    New,
}

/// Something to tell people about a span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    PickedUp,
    /// The keyboard changed a span that it still holds.
    Carried,
    Dropped,
    Added,
    Deleted,
    PutBack,
    /// A new span was given up before the app took it.
    Discarded,
    Locked,
    /// The app refused a change, with its reason or an empty text.
    Refused(String),
}

impl Notice {
    /// The notice in English. `label` names the span and says where it is.
    pub fn message(&self, label: &str) -> String {
        match self {
            Self::PickedUp => format!("Picked up {label}."),
            Self::Carried => format!("{label}."),
            Self::Dropped => format!("Dropped {label}."),
            Self::Added => format!("Added {label}."),
            Self::Deleted => format!("Deleted {label}."),
            Self::PutBack => format!("Put back {label}."),
            Self::Discarded => format!("Discarded {label}."),
            Self::Locked => format!("{label} is locked."),
            Self::Refused(reason) if reason.is_empty() => format!("Put back {label}."),
            Self::Refused(reason) => reason.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Ask the app for this change, then call [`Board::settle`].
    Ask(Change),
    Open(String),
    Say(Notice, Span),
    /// Scroll this part of a sheet into view. The rectangle is a fraction of it.
    Reveal(usize, Rect),
}

#[derive(Clone, Debug)]
struct Press {
    sheet: usize,
    id: Option<String>,
    from: Point,
    moved: bool,
}

#[derive(Clone, Debug)]
enum Hold {
    Pointer(Press),
    Keys(usize),
}

#[derive(Clone, Debug)]
struct Side {
    sheet: Sheet,
    spans: Spans,
    size: Point,
    /// Whether the held span shows on another sheet for now.
    away: bool,
}

impl Side {
    fn pieces(&self) -> Vec<Piece> {
        let (options, mut spans) = (self.sheet.options, self.spans.spans());
        let rest: Vec<_>;
        if let Some(held) = self.spans.held().filter(|_| self.away) {
            rest = spans.iter().filter(|s| s.id != held).cloned().collect();
            spans = &rest;
        }
        options.pieces(&self.sheet.frames(), spans, self.sheet.least)
    }

    /// Where in its part of a track a span starts, such as its time of day.
    fn within(&self, start: f64) -> f64 {
        let options = self.sheet.options;
        (start - options.min).rem_euclid(options.part())
    }

    /// Whether a carried span has nowhere further to go towards another sheet.
    fn at_end(&self, id: &str, down: bool) -> bool {
        let Some(span) = self.find(id) else {
            return false;
        };
        match self.sheet.options.axis {
            Axis::Horizontal => {
                let mut tracks = self.sheet.tracks.iter();
                let end = if down {
                    tracks.next_back()
                } else {
                    tracks.next()
                };
                end.is_some_and(|(track, _)| *track == span.track)
            }
            Axis::Vertical => self.within(if down { span.end } else { span.start }) == 0.0,
        }
    }

    /// The place for a span that comes in from above or below at `x`. `within`
    /// is where it starts in its part, if that is known.
    fn arrival(&self, id: &str, x: f32, down: bool, within: Option<f64>) -> Option<Span> {
        let Sheet { options, start, .. } = self.sheet;
        let frames = self.sheet.frames();
        let at = [x, if down { 0.0 } else { 1.0 }];
        let track = options.track_at(&frames, at)?;
        let start = match options.axis {
            Axis::Horizontal => options.snap(options.raw(track, at), f64::floor),
            Axis::Vertical => {
                let within = within.or(start.map(|start| self.within(start)));
                options.raw(track, [x, 0.0]) + within.unwrap_or_default()
            }
        };
        let size = options.click_size.unwrap_or(options.step);
        let span = Span::new(id, track.id, start, start + size);
        Some(options.fit(span, Keep::Size))
    }

    fn scale(&self, [x, y, w, h]: Rect) -> Rect {
        let [width, height] = self.size;
        [x * width, y * height, w * width, h * height]
    }

    /// The pieces in pixels.
    fn measured(&self) -> Vec<Piece> {
        let mut pieces = self.pieces();
        for piece in &mut pieces {
            piece.rect = self.scale(piece.rect);
        }
        pieces
    }

    fn on(&mut self, input: Input<'_>) -> Vec<Moved> {
        let mut tracks = self.sheet.frames();
        for track in &mut tracks {
            track.bounds = self.scale(track.bounds);
        }
        self.spans.on(input, &tracks)
    }

    fn find(&self, id: &str) -> Option<&Span> {
        self.spans.spans().iter().find(|span| span.id == id)
    }
}

/// The sheets, the active span and what a pointer or the keyboard holds. Call
/// [`sync`](Self::sync) with the app's spans before every render.
#[derive(Clone, Debug, Default)]
pub struct Board {
    sides: Vec<Side>,
    active: Option<String>,
    /// Which piece of the active span the arrows leave from.
    piece: usize,
    hold: Option<Hold>,
    /// The sheet of a change the app has not answered, and its spans before it.
    asked: Option<(usize, Spans, Change)>,
    /// Where the active span was, for when it goes away.
    place: Option<(usize, Rect)>,
    /// The spans from before an addition, to find the one the app made of it.
    known: Option<Vec<String>>,
    /// The sheet that the held span moved to, while it still belongs to another.
    guest: Option<usize>,
}

impl Board {
    /// Match the board to this render. A drag goes on with the spans as they
    /// are now, and ends when its span is gone or locked.
    pub fn sync(&mut self, sheets: &[Sheet], spans: &[Span]) {
        self.sides.truncate(sheets.len());
        for (at, sheet) in sheets.iter().enumerate() {
            let on = |span: &&Span| sheet.tracks.iter().any(|(id, _)| *id == span.track);
            let value = spans.iter().filter(on).cloned().collect();
            if let Some(side) = self.sides.get_mut(at) {
                if side.sheet != *sheet {
                    side.sheet = sheet.clone();
                    side.spans.options = sheet.options;
                }
                side.spans.sync(value, Ms(0));
            } else {
                self.sides.push(Side {
                    sheet: sheet.clone(),
                    spans: Spans::new(value, sheet.options),
                    size: [1.0, 1.0],
                    away: false,
                });
            }
        }
        // A span that is gone, locked or moved by the app takes its guest along.
        let here = |side: &Side| side.spans.held().is_some();
        if let Some(guest) = self.guest
            && !(self.sides.get(guest).is_some_and(here)
                && self.sides.iter().any(|side| side.away && here(side)))
        {
            self.end_visit();
            for side in &mut self.sides {
                side.spans.cancel();
            }
        }
        self.recover(spans);
    }

    fn recover(&mut self, spans: &[Span]) {
        let held = self.sides.iter().any(|side| side.spans.held().is_some());
        let waits = match &self.hold {
            Some(Hold::Pointer(press)) => {
                let gone = |id: &String| self.locate(id).is_none();
                !press.moved && !press.id.as_ref().is_some_and(gone)
            }
            Some(Hold::Keys(_)) | None => false,
        };
        if !held && !waits {
            self.hold = None;
        }
        if let Some(known) = &self.known
            && let Some(span) = spans.iter().find(|span| !known.contains(&span.id))
        {
            self.active = Some(span.id.clone());
            self.piece = 0;
            self.known = None;
        }
        let Some(active) = self.active.clone() else {
            return;
        };
        if self.locate(&active).is_none() {
            self.active = self.nearest().map(|span| span.id);
            self.piece = 0;
        }
        self.remember();
    }

    /// The span closest to where the active one was.
    fn nearest(&self) -> Option<Span> {
        let (sheet, [x, y, w, h]) = self.place?;
        let middle = [x + w / 2.0, y + h / 2.0];
        let near = self.sides.get(sheet).into_iter().flat_map(Side::pieces);
        let near = near.min_by(|a, b| {
            let far = |[x, y, w, h]: Rect| (x + w / 2.0 - middle[0]).hypot(y + h / 2.0 - middle[1]);
            far(a.rect).total_cmp(&far(b.rect))
        });
        let others = self.sides.iter().flat_map(Side::pieces);
        near.or_else(|| others.into_iter().next())
            .map(|piece| piece.span)
    }

    fn remember(&mut self) {
        let place = self.active.as_deref().and_then(|id| self.locate(id));
        self.place = place.map(|(sheet, piece)| (sheet, piece.rect));
    }

    /// The sheet and the piece that the arrows leave from.
    fn locate(&self, id: &str) -> Option<(usize, Piece)> {
        self.sides.iter().enumerate().find_map(|(at, side)| {
            let pieces = side.pieces();
            let mut own = pieces.into_iter().filter(|piece| piece.span.id == id);
            let first = own.next()?;
            let same = own.find(|piece| piece.index == self.piece);
            let same = same.filter(|_| self.active.as_deref() == Some(id));
            Some((at, same.unwrap_or(first)))
        })
    }

    /// Set the size of a sheet on screen, in pixels.
    pub fn measure(&mut self, sheet: usize, size: Point) {
        if let Some(side) = self.sides.get_mut(sheet) {
            side.size = size;
        }
    }

    /// The pieces to draw, in reading order. Their places are fractions of the
    /// sheet. Give the first piece of each span its name and role.
    pub fn pieces(&self, sheet: usize) -> Vec<Piece> {
        self.sides.get(sheet).map(Side::pieces).unwrap_or_default()
    }

    /// Where a view opens: the first [`Sheet::start`], as a step on its sheet.
    pub fn opening(&self) -> Option<(usize, Rect)> {
        self.sides.iter().enumerate().find_map(|(at, side)| {
            let Sheet { options, start, .. } = &side.sheet;
            let start = (*start)?;
            let frames = side.sheet.frames();
            let span = Span::new(NEW, frames.first()?.id, start, start + options.step);
            let piece = options.pieces(&frames, &[span], 0.0).into_iter().next()?;
            Some((at, piece.rect))
        })
    }

    /// The span that the next key acts on, which is [`NEW`] while the keyboard
    /// places a new one.
    pub fn active(&self) -> Option<&str> {
        let held = self.sides.iter().find_map(|side| side.spans.held());
        let held = held.filter(|_| self.is_carrying());
        held.or(self.active.as_deref())
    }

    /// Choose the span that the next key acts on.
    pub fn set_active(&mut self, id: Option<String>) {
        self.active = id.filter(|id| self.locate(id).is_some());
        self.piece = 0;
        self.remember();
    }

    /// What a pointer or the keyboard is doing to a span.
    pub fn action(&self, id: &str) -> Option<Action> {
        self.sides.iter().find_map(|side| side.spans.action(id))
    }

    /// The sheet that shows the held span, which can be another one than it
    /// came from.
    pub fn over(&self) -> Option<usize> {
        let held = |side: &Side| side.spans.held().is_some();
        self.guest.or_else(|| self.sides.iter().position(held))
    }

    /// Whether the keyboard holds a span.
    pub fn is_carrying(&self) -> bool {
        matches!(self.hold, Some(Hold::Keys(_)))
    }

    /// The sheet that a pointer pressed, until it lets go.
    pub fn pressed(&self) -> Option<usize> {
        match &self.hold {
            Some(Hold::Pointer(press)) => Some(press.sheet),
            Some(Hold::Keys(_)) | None => None,
        }
    }

    /// The end of a span that a press at this point would resize, and the span.
    pub fn hit(&self, sheet: usize, at: Point) -> Option<(Piece, Option<super::Edge>)> {
        let side = self.sides.get(sheet)?;
        let mut pieces = side.measured();
        let (found, edge) = side.sheet.options.hit(&pieces, at, side.sheet.reach)?;
        let piece = pieces.swap_remove(found);
        let edge = edge.filter(|_| !piece.span.disabled);
        Some((piece, edge))
    }

    /// Press a sheet at a point in pixels from its top left corner.
    pub fn press(&mut self, sheet: usize, at: Point) -> Vec<Effect> {
        let effects = self.cancel();
        self.known = None;
        let hit = self.hit(sheet, at);
        let Some(side) = self.sides.get_mut(sheet) else {
            return effects;
        };
        let mut id = None;
        if let Some((piece, edge)) = hit {
            let name = piece.span.id;
            side.on(Input::Grab {
                id: &name,
                edge,
                at,
            });
            self.active = Some(name.clone());
            self.piece = piece.index;
            id = Some(name);
        } else if side.sheet.draws {
            let room = side.size;
            let frames: Vec<_> = side.sheet.frames();
            let track = side.sheet.options.track_at(&frames, fraction(at, room));
            if let Some(track) = track.map(|track| track.id.to_owned()) {
                side.on(Input::Draw {
                    id: NEW,
                    track: &track,
                    at,
                });
            }
        }
        self.hold = Some(Hold::Pointer(Press {
            sheet,
            id,
            from: at,
            moved: false,
        }));
        self.remember();
        effects
    }

    /// Move the pointer that pressed a sheet.
    pub fn drag(&mut self, at: Point) {
        let Some(Hold::Pointer(press)) = &mut self.hold else {
            return;
        };
        press.moved |= threshold(press.from, at, THRESHOLD);
        if let Some(side) = self.sides.get_mut(press.sheet) {
            side.on(Input::Move(at));
        }
    }

    /// Say which sheet is under the pointer, and where on it. Call this after
    /// [`drag`](Self::drag). A span that people move goes on there when both
    /// sheets [share](Sheet::shares), and returns with the pointer.
    pub fn drag_over(&mut self, sheet: usize, at: Point) {
        let Some(Hold::Pointer(Press {
            sheet: home,
            id: Some(id),
            moved: true,
            ..
        })) = self.hold.clone()
        else {
            return;
        };
        if self.guest != Some(sheet) {
            self.end_visit();
            if !self.can_cross(home, sheet) || self.action(&id) != Some(Action::Move) {
                return;
            }
            let (source, target) = (&self.sides[home], &self.sides[sheet]);
            let options = target.sheet.options;
            let size = options.click_size.unwrap_or(options.step);
            let track = target.sheet.tracks.first().map(|(track, _)| track.clone());
            if source.find(&id).is_none() {
                return;
            }
            let base = Span::new(id, track.unwrap_or_default(), 0.0, size);
            self.visit(home, sheet, base, true);
        }
        self.sides[sheet].on(Input::Move(at));
    }

    fn can_cross(&self, from: usize, to: usize) -> bool {
        let shares = |at: usize| self.sides.get(at).is_some_and(|side| side.sheet.shares);
        from != to && shares(from) && shares(to)
    }

    fn visit(&mut self, home: usize, sheet: usize, span: Span, pointer: bool) {
        self.sides[sheet].spans.host(span, pointer);
        self.sides[home].away = true;
        self.guest = Some(sheet);
    }

    /// Show the held span on its own sheet again.
    fn end_visit(&mut self) {
        if let Some(sheet) = self.guest.take() {
            if let Some(side) = self.sides.get_mut(sheet) {
                side.spans.cancel();
            }
            for side in &mut self.sides {
                side.away = false;
            }
        }
    }

    /// Whether the pointer moved far enough to drag something.
    pub fn is_dragging(&self) -> bool {
        matches!(&self.hold, Some(Hold::Pointer(press)) if press.moved)
            && self.sides.iter().any(|side| side.spans.held().is_some())
    }

    /// Let go of the pointer. A press that did not move opens its span.
    pub fn release(&mut self) -> Vec<Effect> {
        let Some(Hold::Pointer(press)) = self.hold.take() else {
            return Vec::new();
        };
        let sheet = self.guest.unwrap_or(press.sheet);
        if let Some(ask) = self.ask(sheet, Input::Release) {
            return vec![ask];
        }
        if self.guest.is_some() {
            self.end_visit();
            self.sides[press.sheet].spans.cancel();
        }
        let open = press.id.filter(|_| !press.moved);
        open.map(Effect::Open).into_iter().collect()
    }

    /// Put back what a pointer or the keyboard holds.
    pub fn cancel(&mut self) -> Vec<Effect> {
        let sheet = match self.hold.take() {
            Some(Hold::Pointer(press)) => press.sheet,
            Some(Hold::Keys(sheet)) => sheet,
            None => return Vec::new(),
        };
        self.end_visit();
        let Some(side) = self.sides.get_mut(sheet) else {
            return Vec::new();
        };
        let held = side.spans.held().map(str::to_owned);
        let new = held.as_ref().and_then(|id| side.find(id).cloned());
        let back = if let Some(Moved::Cancelled(span)) = side.spans.cancel() {
            Some(Effect::Say(Notice::PutBack, span))
        } else {
            new.filter(|span| span.id == NEW)
                .map(|span| Effect::Say(Notice::Discarded, span))
        };
        back.into_iter().collect()
    }

    /// Change a sheet and keep what it was, for when the app refuses.
    fn ask(&mut self, sheet: usize, input: Input<'_>) -> Option<Effect> {
        let side = self.sides.get_mut(sheet)?;
        let before = side.spans.clone();
        let change = side.on(input).into_iter().find_map(|effect| match effect {
            Moved::Commit(change) => Some(change),
            Moved::Cancelled(_) | Moved::Focus(_) | Moved::Wake(_) | Moved::Handled => None,
        })?;
        self.asked = Some((sheet, before, change.clone()));
        Some(Effect::Ask(change))
    }

    /// Tell the board what the app made of a change. The app has it in its own
    /// data by now, or gives a reason that people hear. Without a reason, a
    /// refused addition or removal stays silent.
    ///
    /// The keyboard keeps a span that the app refused, to try another place.
    pub fn settle(&mut self, answer: Result<(), String>) -> Vec<Effect> {
        let Some((sheet, mut before, change)) = self.asked.take() else {
            return Vec::new();
        };
        let span = change.span;
        let Err(reason) = answer else {
            self.hold = None;
            if self.guest.take().is_some() {
                for side in self.sides.iter_mut().filter(|side| side.away) {
                    side.away = false;
                    side.spans.cancel();
                    side.on(Input::Remove(&span.id));
                }
            }
            let notice = match change.action {
                Action::Draw => {
                    let known = self.sides.iter().flat_map(|side| side.spans.spans());
                    let known = known.filter(|span| span.id != NEW);
                    self.known = Some(known.map(|span| span.id.clone()).collect());
                    Notice::Added
                }
                Action::Delete => Notice::Deleted,
                Action::Move | Action::Resize => Notice::Dropped,
            };
            return vec![Effect::Say(notice, span)];
        };
        let silent = reason.is_empty() && matches!(change.action, Action::Draw | Action::Delete);
        let carrying = self.is_carrying();
        let mut shown = span;
        if !carrying {
            if let Some(Moved::Cancelled(original)) = before.cancel() {
                shown = original;
            }
            self.hold = None;
        }
        if let Some(side) = self.sides.get_mut(sheet) {
            side.spans = before;
        }
        if !carrying && self.guest.take().is_some() {
            for side in self.sides.iter_mut().filter(|side| side.away) {
                side.away = false;
                if let Some(Moved::Cancelled(original)) = side.spans.cancel() {
                    shown = original;
                }
            }
        }
        if silent {
            return Vec::new();
        }
        vec![Effect::Say(Notice::Refused(reason), shown)]
    }

    /// Choose a span when the keyboard arrives. `view` is the part of a sheet
    /// that is on screen, as a fraction of it.
    pub fn enter(&mut self, view: Option<(usize, Rect)>) -> Vec<Effect> {
        if self.is_carrying() {
            return Vec::new();
        }
        if self.active.is_none() {
            let seen = view.and_then(|(sheet, [x, y, w, h])| {
                self.pieces(sheet).into_iter().find(|piece| {
                    let [left, top, ..] = piece.rect;
                    (x..x + w).contains(&left) && (y..y + h).contains(&top)
                })
            });
            let first = || self.sides.iter().flat_map(Side::pieces).next();
            self.active = seen.or_else(first).map(|piece| piece.span.id);
            self.piece = 0;
            self.remember();
        }
        self.reveal()
    }

    fn reveal(&self) -> Vec<Effect> {
        let place = self.active.as_deref().and_then(|id| self.locate(id));
        let place = place.map(|(sheet, piece)| Effect::Reveal(sheet, piece.rect));
        place.into_iter().collect()
    }

    /// Returns `None` for a key that means nothing here, so that the elements
    /// around the board can have it.
    pub fn key(&mut self, key: Key) -> Option<Vec<Effect>> {
        match self.hold {
            Some(Hold::Keys(sheet)) => return Some(self.carry(sheet, key)),
            // A press that has nothing to hold leaves Escape alone.
            Some(Hold::Pointer(_)) => {
                let idle = self.sides.iter().all(|side| side.spans.held().is_none());
                if key == Key::Escape {
                    return if idle { None } else { Some(self.cancel()) };
                }
                return Some(Vec::new());
            }
            None => {}
        }
        self.known = None;
        let active = self.active.clone().and_then(|id| {
            let (sheet, piece) = self.locate(&id)?;
            Some((sheet, piece.span))
        });
        match key {
            Key::Arrow { shift: true, .. } | Key::Escape => None,
            Key::New => Some(self.place(None)),
            Key::Enter if active.is_none() => {
                let effects = self.place(None);
                (!effects.is_empty()).then_some(effects)
            }
            Key::Enter => Some(vec![Effect::Open(active?.1.id)]),
            Key::Space => {
                let (sheet, span) = active?;
                Some(self.pick_up(sheet, span))
            }
            Key::Delete => {
                let (sheet, span) = active?;
                if span.disabled {
                    return Some(vec![Effect::Say(Notice::Locked, span)]);
                }
                let ask = self.ask(sheet, Input::Delete(&span.id));
                Some(ask.into_iter().collect())
            }
            Key::Arrow { .. } | Key::Home | Key::End => {
                if active.is_none() {
                    let effects = self.enter(None);
                    return (!effects.is_empty()).then_some(effects);
                }
                if let Some((id, piece)) = self.next(key) {
                    self.active = Some(id);
                    self.piece = piece;
                    self.remember();
                }
                Some(self.reveal())
            }
        }
    }

    fn pick_up(&mut self, sheet: usize, span: Span) -> Vec<Effect> {
        if span.disabled {
            return vec![Effect::Say(Notice::Locked, span)];
        }
        if let Some(side) = self.sides.get_mut(sheet) {
            side.on(Input::PickUp(&span.id));
            self.hold = Some(Hold::Keys(sheet));
        }
        vec![Effect::Say(Notice::PickedUp, span)]
    }

    /// Hold a new span from the keyboard. Without a place it follows the active
    /// span, or starts where the first sheet with a start wants it.
    pub fn place(&mut self, at: Option<(String, f64)>) -> Vec<Effect> {
        let mut effects = self.cancel();
        let follow = || {
            let (sheet, piece) = self.locate(self.active.as_deref()?)?;
            let sheet = &self.sides.get(sheet)?.sheet;
            let end = piece.span.end;
            let start = if end < sheet.options.max {
                end
            } else {
                piece.span.start
            };
            sheet.draws.then_some((piece.span.track, start))
        };
        let first = || {
            self.sides.iter().find_map(|side| {
                let start = side.sheet.start.filter(|_| side.sheet.draws)?;
                Some((side.sheet.tracks.first()?.0.clone(), start))
            })
        };
        let Some((track, start)) = at.or_else(follow).or_else(first) else {
            return effects;
        };
        let holds = |side: &Side| side.sheet.tracks.iter().any(|(id, _)| *id == track);
        let Some(sheet) = self.sides.iter().position(holds) else {
            return effects;
        };
        let side = &mut self.sides[sheet];
        side.on(Input::Place {
            id: NEW,
            track: &track,
            start,
        });
        if let Some(span) = side.find(NEW).cloned() {
            self.hold = Some(Hold::Keys(sheet));
            effects.push(Effect::Say(Notice::PickedUp, span));
            effects.extend(self.show(sheet, NEW, false));
        }
        effects
    }

    /// Scroll to the first piece of a span, or to its last one.
    fn show(&self, sheet: usize, id: &str, end: bool) -> Option<Effect> {
        let piece = self.piece_at(sheet, id, end)?;
        Some(Effect::Reveal(sheet, piece.rect))
    }

    fn piece_at(&self, sheet: usize, id: &str, end: bool) -> Option<Piece> {
        let mut own = self.pieces(sheet).into_iter().filter(|p| p.span.id == id);
        if end { own.next_back() } else { own.next() }
    }

    /// Take a carried span to the sheet above or below, from the end of its own.
    fn cross(&mut self, home: usize, id: &str, arrow: Arrow) -> Option<usize> {
        let down = match arrow {
            Arrow::Up => false,
            Arrow::Down => true,
            Arrow::Left | Arrow::Right => return None,
        };
        let from = self.guest.unwrap_or(home);
        let to = from.checked_add_signed(if down { 1 } else { -1 })?;
        let source = self.sides.get(from)?;
        if !self.can_cross(from, to) || !source.at_end(id, down) {
            return None;
        }
        let [x, _, w, _] = self.piece_at(from, id, false)?.rect;
        // The day that it starts on, also where the days run from the right.
        let inset = (w / 2.0).min(0.001);
        let options = source.sheet.options;
        let x = if options.rtl && options.axis == Axis::Horizontal {
            x + w - inset
        } else {
            x + inset
        };
        let target = &self.sides[to];
        if to == home {
            let within = target.find(id).map(|span| target.within(span.start));
            let start = target.arrival(id, x, down, within)?.start;
            self.sides[to]
                .spans
                .shift(start)
                .then(|| self.end_visit())?;
            return Some(to);
        }
        let span = target.arrival(id, x, down, None)?;
        if !target.sheet.options.allowed(target.spans.spans(), &span) {
            return None;
        }
        if id == NEW {
            if !target.sheet.draws {
                return None;
            }
            self.sides[from].spans.cancel();
            self.sides[to].spans.carry(span, true);
            self.hold = Some(Hold::Keys(to));
        } else {
            self.end_visit();
            self.visit(home, to, span, false);
        }
        Some(to)
    }

    fn carry(&mut self, home: usize, key: Key) -> Vec<Effect> {
        let mut sheet = self.guest.unwrap_or(home);
        let side = &mut self.sides[sheet];
        let Some(id) = side.spans.held().map(str::to_owned) else {
            self.hold = None;
            return Vec::new();
        };
        match key {
            Key::Arrow { arrow, shift } => {
                let before = side.find(&id).cloned();
                let crossed = if shift {
                    None
                } else {
                    self.cross(home, &id, arrow)
                };
                if let Some(to) = crossed {
                    sheet = to;
                } else {
                    self.sides[sheet].on(Input::Arrow {
                        id: &id,
                        arrow,
                        shift,
                    });
                }
                let after = self.sides[sheet].find(&id).cloned();
                let mut effects = Vec::new();
                if let Some(span) = after.filter(|after| before.as_ref() != Some(after)) {
                    effects.push(Effect::Say(Notice::Carried, span));
                    effects.extend(self.show(sheet, &id, shift));
                }
                effects
            }
            Key::Enter | Key::Space => {
                let span = side.find(&id).cloned();
                if let Some(ask) = self.ask(sheet, Input::Release) {
                    return vec![ask];
                }
                self.end_visit();
                self.hold = None;
                let back = span.map(|span| Effect::Say(Notice::Dropped, span));
                back.into_iter().collect()
            }
            Key::Escape => self.put_back(&id),
            Key::Delete if id == NEW => self.put_back(&id),
            Key::Delete | Key::Home | Key::End | Key::New => Vec::new(),
        }
    }

    fn put_back(&mut self, id: &str) -> Vec<Effect> {
        let mut effects = self.cancel();
        if id != NEW {
            effects.extend(self.reveal());
        }
        effects
    }

    /// The span and piece that a key moves to.
    fn next(&self, key: Key) -> Option<(String, usize)> {
        let (sheet, from) = self.locate(self.active.as_deref()?)?;
        let to = match key {
            Key::Home => self.sides.iter().flat_map(Side::pieces).next(),
            Key::End => {
                let mut all = self.sides.iter().flat_map(Side::pieces);
                all.rfind(|piece| piece.index == 0)
            }
            Key::Arrow { arrow, .. } => self.toward(sheet, &from, arrow),
            Key::Enter | Key::Space | Key::Escape | Key::Delete | Key::New => None,
        }?;
        Some((to.span.id, to.index))
    }

    fn toward(&self, sheet: usize, from: &Piece, arrow: Arrow) -> Option<Piece> {
        let side = self.sides.get(sheet)?;
        let options = side.sheet.options;
        let pieces = side.measured();
        let origin = side.scale(from.rect);
        let others = || pieces.iter().filter(|piece| piece.span.id != from.span.id);
        let horizontal = matches!(arrow, Arrow::Left | Arrow::Right);
        let forward = matches!(arrow, Arrow::Down | Arrow::Right) ^ (horizontal && options.rtl);
        let along = horizontal == (options.axis == Axis::Horizontal);
        let beside = |piece: &&Piece| piece.strip == from.strip;
        if along {
            let same = pick(origin, others().filter(beside), arrow);
            return same
                .or_else(|| self.beyond(sheet, from, arrow))
                .or_else(|| {
                    // At the end of a part, go on in the order of time.
                    let mut order = others().filter(|piece| piece.index == 0);
                    let after = |piece: &&Piece| {
                        (piece.strip, piece.span.start) > (from.strip, from.span.start)
                    };
                    if forward {
                        order.find(after).cloned()
                    } else {
                        order.rfind(|piece| !after(piece)).cloned()
                    }
                });
        }
        let level = |piece: &&Piece| overlaps(origin, piece.rect, options.axis);
        let lane = pick(origin, others().filter(beside).filter(level), arrow);
        lane.or_else(|| {
            let mut strips: Vec<_> = others()
                .map(|piece| piece.strip)
                .filter(|strip| (*strip > from.strip) == forward && *strip != from.strip)
                .collect();
            strips.sort_by_key(|strip| strip.abs_diff(from.strip));
            let near = *strips.first()?;
            pick(origin, others().filter(|piece| piece.strip == near), arrow)
        })
        .or_else(|| self.beyond(sheet, from, arrow))
        .or_else(|| pick(origin, others().filter(beside), arrow))
    }

    /// The nearest span in the sheet above or below.
    fn beyond(&self, sheet: usize, from: &Piece, arrow: Arrow) -> Option<Piece> {
        let [x, _, w, _] = from.rect;
        let (next, y) = match arrow {
            Arrow::Up => (sheet.checked_sub(1)?, 1.5),
            Arrow::Down => (sheet.checked_add(1)?, -1.5),
            Arrow::Left | Arrow::Right => return None,
        };
        let side = self.sides.get(next)?;
        let origin = side.scale([x, y, w, 0.5]);
        let pieces = side.measured();
        let level = |piece: &&Piece| overlaps(origin, piece.rect, Axis::Horizontal);
        let same = pick(origin, pieces.iter().filter(level), arrow);
        same.or_else(|| pick(origin, pieces.iter(), arrow))
    }
}

fn fraction([x, y]: Point, [w, h]: Point) -> Point {
    let part = |at: f32, size: f32| if size > 0.0 { at / size } else { 0.0 };
    [part(x, w), part(y, h)]
}

fn pick<'a>(origin: Rect, pieces: impl Iterator<Item = &'a Piece>, arrow: Arrow) -> Option<Piece> {
    let pieces: Vec<_> = pieces.collect();
    let rects: Vec<_> = pieces.iter().map(|piece| piece.rect).collect();
    let found = nearest_in_direction(origin, &rects, arrow)?;
    pieces.get(found).map(|piece| (*piece).clone())
}

/// Whether two rectangles share some of their extent along an axis.
fn overlaps(a: Rect, b: Rect, axis: Axis) -> bool {
    let axis = usize::from(axis == Axis::Vertical);
    a[axis] < b[axis] + b[axis + 2] && b[axis] < a[axis] + a[axis + 2]
}
