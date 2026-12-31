// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/spans.md")]

mod layout;
#[cfg(test)]
mod tests;

use super::{drag, roving::Arrow};
use crate::{Ms, Point};
use layout::Keep;
pub use layout::{Axis, Lane, Options, Track, is_span_free, stack_spans};

const WAIT: Ms = Ms(1000);

#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub id: String,
    pub track: String,
    pub start: f64,
    pub end: f64,
    pub disabled: bool,
}

impl Span {
    pub fn new(id: impl Into<String>, track: impl Into<String>, start: f64, end: f64) -> Self {
        Self {
            id: id.into(),
            track: track.into(),
            start,
            end,
            disabled: false,
        }
    }

    pub fn label(&self) -> String {
        format!("{}, {} to {}", self.track, self.start, self.end)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Patch<'a> {
    pub track: Option<&'a str>,
    pub start: Option<f64>,
    pub end: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Draw,
    Move,
    Resize,
    Delete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Drag,
    MoveKey,
    RemovePress,
    Imperative,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub span: Span,
    pub action: Action,
    pub reason: Reason,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Apply,
    Reject,
    Await(Ms),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Start,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input<'a> {
    Draw {
        id: &'a str,
        track: &'a str,
        at: Point,
    },
    Grab {
        id: &'a str,
        edge: Option<Edge>,
        at: Point,
    },
    Move(Point),
    Release,
    Cancel,
    Arrow {
        id: &'a str,
        arrow: Arrow,
        shift: bool,
    },
    Delete(&'a str),
    Update {
        id: &'a str,
        patch: Patch<'a>,
    },
    Remove(&'a str),
    Wake(Ms),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Commit(Change),
    Cancelled(Span),
    Focus(String),
    Wake(Ms),
    Handled,
}

impl Effect {
    pub fn message(&self, label: &str) -> Option<String> {
        match self {
            Self::Commit(change) => Some(match change.action {
                Action::Draw => format!("Added {label}."),
                Action::Delete => format!("Deleted {label}."),
                Action::Move | Action::Resize => format!("{label}."),
            }),
            Self::Cancelled(_) => Some(format!("Put back {label}.")),
            Self::Focus(_) | Self::Wake(_) | Self::Handled => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Operation {
    Draw,
    Move(f64),
    Resize(Edge),
}

impl Operation {
    fn action(self) -> Action {
        match self {
            Self::Draw => Action::Draw,
            Self::Move(_) => Action::Move,
            Self::Resize(_) => Action::Resize,
        }
    }
}

#[derive(Clone, Debug)]
struct Drag {
    base: Span,
    press: Point,
    operation: Operation,
    started: bool,
    draft: Option<Vec<Span>>,
}

fn find_track<'a>(tracks: &[Track<'a>], id: &str) -> Option<Track<'a>> {
    tracks.iter().copied().find(|track| track.id == id)
}

impl Drag {
    fn proposal(&self, options: Options, at: Point, tracks: &[Track<'_>]) -> Option<Span> {
        let mut span = self.base.clone();
        let track = find_track(tracks, &span.track);
        let keep = match self.operation {
            Operation::Draw => {
                let v = options.raw(track?, at);
                if v >= span.start {
                    span.end = options.snap(v, f64::ceil);
                    Keep::Start
                } else {
                    span.start = options.snap(v, f64::floor);
                    Keep::End
                }
            }
            Operation::Resize(edge) => {
                let v = options.value_at(track?, at);
                match edge {
                    Edge::Start => {
                        span.start = v;
                        Keep::End
                    }
                    Edge::End => {
                        span.end = v;
                        Keep::Start
                    }
                }
            }
            Operation::Move(offset) => {
                let target = options.track_at(tracks, at)?;
                let start = options.snap(options.raw(target, at) - offset, f64::round);
                target.id.clone_into(&mut span.track);
                span.end = start + (span.end - span.start);
                span.start = start;
                Keep::Size
            }
        };
        Some(options.fit(span, keep))
    }
}

#[derive(Clone, Debug)]
struct Pending {
    values: Vec<Vec<Span>>,
    due: Ms,
}

#[derive(Clone, Debug, Default)]
pub struct Spans {
    pub options: Options,
    value: Vec<Span>,
    pending: Option<Pending>,
    drag: Option<Drag>,
}

fn replace(spans: &mut Vec<Span>, span: Span) {
    if let Some(item) = spans.iter_mut().find(|s| s.id == span.id) {
        *item = span;
    } else {
        spans.push(span);
    }
}

impl Spans {
    pub fn new(value: Vec<Span>, options: Options) -> Self {
        Self {
            options,
            value,
            ..Self::default()
        }
    }

    fn latest(&self) -> &[Span] {
        self.pending
            .as_ref()
            .and_then(|p| p.values.last())
            .unwrap_or(&self.value)
    }

    pub fn spans(&self) -> &[Span] {
        self.drag
            .as_ref()
            .and_then(|d| d.draft.as_deref())
            .unwrap_or_else(|| self.latest())
    }

    pub fn spans_on<'a>(&'a self, track: &'a str) -> impl Iterator<Item = &'a Span> {
        self.spans().iter().filter(move |s| s.track == track)
    }

    pub fn action(&self, id: &str) -> Option<Action> {
        self.drag
            .as_ref()
            .filter(|d| d.started && d.base.id == id)
            .map(|d| d.operation.action())
    }

    pub fn due(&self) -> Option<Ms> {
        self.pending.as_ref().map(|p| p.due)
    }

    pub fn sync(&mut self, value: Vec<Span>, now: Ms) {
        if let Some(p) = &mut self.pending {
            if let Some(i) = p.values.iter().rposition(|v| *v == value) {
                p.values.drain(..=i);
                p.due = now.after(WAIT);
                if p.values.is_empty() {
                    self.pending = None;
                }
            } else if value != self.value {
                self.pending = None;
            }
        }
        self.value = value;
        self.rebase();
    }

    fn rebase(&mut self) {
        let Some(mut drag) = self.drag.take() else {
            return;
        };
        let current = self.latest();
        let owner = current.iter().find(|s| s.id == drag.base.id);
        match drag.operation {
            Operation::Draw if owner.is_some() => return,
            Operation::Move(_) | Operation::Resize(_) if owner.is_none_or(|s| s.disabled) => return,
            Operation::Draw | Operation::Move(_) | Operation::Resize(_) => {}
        }
        if let Some(draft) = &mut drag.draft
            && let Some(span) = draft.iter().find(|s| s.id == drag.base.id).cloned()
        {
            if !self.options.allowed(current, &span) {
                return;
            }
            *draft = current.to_vec();
            replace(draft, span);
        }
        self.drag = Some(drag);
    }

    fn begin(&mut self, base: Span, press: Point, operation: Operation) {
        self.drag = Some(Drag {
            base,
            press,
            operation,
            started: false,
            draft: None,
        });
    }

    fn move_to(&mut self, at: Point, tracks: &[Track<'_>]) {
        let Some(mut drag) = self.drag.take() else {
            return;
        };
        drag.started |= drag::threshold(drag.press, at, drag::THRESHOLD);
        if drag.started
            && let Some(span) = drag.proposal(self.options, at, tracks)
            && self.options.allowed(self.latest(), &span)
        {
            let draft = drag.draft.get_or_insert_with(|| self.latest().to_vec());
            replace(draft, span);
        }
        self.drag = Some(drag);
    }

    fn drop_change(&mut self) -> Option<Change> {
        let drag = self.drag.take()?;
        let action = drag.operation.action();
        let span = if drag.started {
            drag.draft?.into_iter().find(|s| s.id == drag.base.id)?
        } else if action == Action::Draw {
            let mut base = drag.base;
            base.end = base.start + self.options.click_size?;
            self.options.fit(base, Keep::Size)
        } else {
            return None;
        };
        Some(Change {
            span,
            action,
            reason: Reason::Drag,
        })
    }

    pub fn cancel(&mut self) -> Option<Effect> {
        let drag = self.drag.take()?;
        (drag.started && drag.operation.action() != Action::Draw)
            .then_some(Effect::Cancelled(drag.base))
    }

    fn arrow_change(
        &self,
        original: &Span,
        arrow: Arrow,
        shift: bool,
        tracks: &[Track<'_>],
    ) -> Option<Change> {
        let mut span = original.clone();
        let horizontal = matches!(arrow, Arrow::Left | Arrow::Right);
        let forward =
            matches!(arrow, Arrow::Down | Arrow::Right) ^ (horizontal && self.options.rtl);
        let mut action = Action::Move;
        if horizontal == (self.options.axis == Axis::Horizontal) {
            let by = if forward {
                self.options.step
            } else {
                -self.options.step
            };
            span.end += by;
            if shift {
                action = Action::Resize;
                span = self.options.fit(span, Keep::Start);
            } else {
                span.start += by;
                span = self.options.fit(span, Keep::Size);
            }
        } else if shift {
            return None;
        } else {
            let index = tracks.iter().position(|t| t.id == span.track)?;
            let target = tracks.get(index.checked_add_signed(if forward { 1 } else { -1 })?)?;
            target.id.clone_into(&mut span.track);
        }
        Some(Change {
            span,
            action,
            reason: Reason::MoveKey,
        })
    }

    fn update(&self, original: &Span, patch: Patch<'_>) -> Change {
        let mut span = original.clone();
        if let Some(track) = patch.track {
            track.clone_into(&mut span.track);
        }
        span.start = patch.start.unwrap_or(span.start);
        span.end = patch.end.unwrap_or(span.end);
        let keep = match (patch.start, patch.end) {
            (None, _) => Keep::Start,
            (Some(_), None) => Keep::End,
            (Some(_), Some(_)) => Keep::Size,
        };
        let span = self.options.fit(span, keep);
        let difference = (span.end - span.start) - (original.end - original.start);
        let tolerance = f64::EPSILON
            * (span.end.abs() + span.start.abs() + original.end.abs() + original.start.abs());
        let action = if difference.abs() <= tolerance {
            Action::Move
        } else {
            Action::Resize
        };
        Change {
            span,
            action,
            reason: Reason::Imperative,
        }
    }

    fn propose(&mut self, input: Input<'_>, tracks: &[Track<'_>]) -> Option<Change> {
        let options = self.options;
        let find = |id: &str| self.latest().iter().find(|s| s.id == id);
        match input {
            Input::Draw { id, track, at } if self.drag.is_none() && find(id).is_none() => {
                let start = options
                    .snap(options.raw(find_track(tracks, track)?, at), f64::floor)
                    .min(options.max - options.step);
                self.begin(
                    Span::new(id, track, start, start + options.step),
                    at,
                    Operation::Draw,
                );
            }
            Input::Grab { id, edge, at } if self.drag.is_none() => {
                let base = find(id).filter(|s| !s.disabled)?.clone();
                let track = find_track(tracks, &base.track)?;
                let operation = edge.map_or_else(
                    || Operation::Move(options.raw(track, at) - base.start),
                    Operation::Resize,
                );
                self.begin(base, at, operation);
            }
            Input::Draw { .. } | Input::Grab { .. } | Input::Cancel => {}
            Input::Move(at) => self.move_to(at, tracks),
            Input::Release => return self.drop_change(),
            Input::Update { id, patch } => return Some(self.update(find(id)?, patch)),
            Input::Remove(id) | Input::Delete(id) => {
                let span = find(id)?.clone();
                let reason = if matches!(input, Input::Delete(_)) {
                    if span.disabled || self.drag.as_ref().is_some_and(|d| d.started) {
                        return None;
                    }
                    Reason::RemovePress
                } else {
                    Reason::Imperative
                };
                return Some(Change {
                    span,
                    action: Action::Delete,
                    reason,
                });
            }
            Input::Arrow { id, arrow, shift } => {
                let span = find(id)?;
                if !span.disabled && !self.drag.as_ref().is_some_and(|d| d.started) {
                    return self.arrow_change(span, arrow, shift, tracks);
                }
            }
            Input::Wake(now) => {
                if self.due().is_some_and(|due| due <= now) {
                    self.pending = None;
                    self.rebase();
                }
            }
        }
        None
    }

    pub fn on(&mut self, input: Input<'_>, tracks: &[Track<'_>]) -> Vec<Effect> {
        self.on_with(input, tracks, |_, _| Decision::Apply)
    }

    pub fn on_with(
        &mut self,
        input: Input<'_>,
        tracks: &[Track<'_>],
        decide: impl FnOnce(&[Span], &Change) -> Decision,
    ) -> Vec<Effect> {
        if input == Input::Cancel {
            return self.cancel().into_iter().collect();
        }
        if !self.options.valid() {
            self.drag = None;
            return vec![];
        }
        let Some(change) = self.propose(input, tracks) else {
            return vec![];
        };
        let old = self.latest().iter().find(|s| s.id == change.span.id);
        let keyboard = change.reason == Reason::MoveKey;
        let focus = keyboard && old.is_some_and(|s| s.track != change.span.track);
        if ((keyboard || change.reason == Reason::Drag) && old == Some(&change.span))
            || (change.action != Action::Delete
                && !self.options.allowed(self.latest(), &change.span))
        {
            return keyboard.then_some(Effect::Handled).into_iter().collect();
        }
        let mut result = self.latest().to_vec();
        if change.action == Action::Delete {
            result.retain(|s| s.id != change.span.id);
        } else {
            replace(&mut result, change.span.clone());
        }
        let mut effects = Vec::new();
        match decide(&result, &change) {
            Decision::Reject => {
                return (keyboard || change.reason == Reason::RemovePress)
                    .then_some(Effect::Handled)
                    .into_iter()
                    .collect();
            }
            Decision::Apply => {
                self.value = result;
                self.pending = None;
            }
            Decision::Await(now) => {
                let due = now.after(WAIT);
                let p = self.pending.get_or_insert_with(|| Pending {
                    values: Vec::new(),
                    due,
                });
                p.values.push(result);
                p.due = due;
                effects.push(Effect::Wake(due));
            }
        }
        self.rebase();
        let id = focus.then(|| change.span.id.clone());
        effects.push(Effect::Commit(change));
        if let Some(key) = id {
            effects.push(Effect::Focus(key));
        }
        effects
    }
}
