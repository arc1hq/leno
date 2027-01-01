// SPDX-License-Identifier: MIT-0

//! The steps of a task, such as a checkout. The app keeps the current step.

use super::icons;
use super::style::{Theme, label};
use super::theme::{DISABLED, FOCUS};
use leno_rune::stepper;
use leno_rune::tabs::Orientation;
use rune::{Cursor, El, Tx, col, el, icon, row};

pub use leno_rune::stepper::{Mark, State, Status, state_text};

/// One step. Its key goes to the handler.
#[derive(Clone, Debug)]
#[must_use]
pub struct Step<'a> {
    key: &'a str,
    title: &'a str,
    description: Option<&'a str>,
    mark: Mark,
    disabled: bool,
}

impl<'a> Step<'a> {
    pub const fn new(key: &'a str, title: &'a str) -> Self {
        Self {
            key,
            title,
            description: None,
            mark: Mark::Auto,
            disabled: false,
        }
    }

    /// Show a line below the title.
    pub fn description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }

    /// Show that the step failed, or that it was finished out of order.
    pub fn mark(mut self, mark: Mark) -> Self {
        self.mark = mark;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Steps joined by lines, in one Tab stop. People can go back to any step and
/// forward to the next one.
#[must_use]
pub struct Stepper<'a> {
    theme: Theme,
    key: &'a str,
    name: &'a str,
    steps: &'a [Step<'a>],
    orientation: Orientation,
    linear: bool,
    words: Option<&'a dyn Fn(State) -> String>,
}

impl<'a> Stepper<'a> {
    pub fn new(theme: Theme, key: &'a str, name: &'a str, steps: &'a [Step<'a>]) -> Self {
        Self {
            theme,
            key,
            name,
            steps,
            orientation: Orientation::Horizontal,
            linear: true,
            words: None,
        }
    }

    /// Stack the steps, which suits a narrow place. Up and Down then move focus.
    pub fn vertical(mut self) -> Self {
        self.orientation = Orientation::Vertical;
        self
    }

    /// Steps are taken in order unless this is false.
    pub fn linear(mut self, linear: bool) -> Self {
        self.linear = linear;
        self
    }

    /// Say each state in your own words. The default is English, such as “Done”.
    pub fn state_text(mut self, words: &'a dyn Fn(State) -> String) -> Self {
        self.words = Some(words);
        self
    }

    /// `send` receives the key of the step that a person wants to go to.
    pub fn build<S: 'static>(
        self,
        current: &str,
        send: impl Fn(&mut S, &str, &mut Tx) + Clone + 'static,
    ) -> El {
        let steps = self.steps.iter().map(|step| {
            stepper::Step::new(step.key.to_owned())
                .mark(step.mark)
                .disabled(step.disabled)
        });
        let steps = stepper::Stepper::new(steps, &current.to_owned()).linear(self.linear);
        let list = match self.orientation {
            Orientation::Horizontal => row().items_start(),
            Orientation::Vertical => col(),
        };
        let list = list.key(self.key).label(self.name).w_full();
        stepper::list(list, self.orientation).children(
            self.steps
                .iter()
                .enumerate()
                .filter_map(|(at, step)| self.item(at, step, &steps, send.clone())),
        )
    }

    fn item<S: 'static>(
        &self,
        at: usize,
        step: &Step<'_>,
        steps: &stepper::Stepper<String>,
        send: impl Fn(&mut S, &str, &mut Tx) + 'static,
    ) -> Option<El> {
        let m = self.theme.metrics.stepper;
        let state = steps.state(at)?;
        let words = match self.words {
            Some(words) => words(state),
            None => state_text(state).to_owned(),
        };
        let words = match step.description {
            Some(description) => format!("{description}. {words}"),
            None => words,
        };
        let face = self.face(at, step, state);
        let button = stepper::button(face, steps, at, words, move |s, key: &String, tx| {
            send(s, key, tx);
        });
        let item = row()
            .key(format!("{}-{}-step", self.key, step.key))
            .items_start()
            .min_w(0.0)
            .shrink();
        let item = match (self.orientation, at + 1 == self.steps.len()) {
            (Orientation::Vertical, true) => item.child(button),
            // Without a limit its text would take the room of the other steps.
            (Orientation::Horizontal, true) => item.max_w_frac(self.share()).child(button),
            (Orientation::Vertical, false) => {
                item.pb(m.space).child(self.line_below(state)).child(button)
            }
            (Orientation::Horizontal, false) => {
                item.grow(1.0).child(button).child(self.line_after(state))
            }
        };
        Some(stepper::item(item, steps, at))
    }

    /// The part of the width that is each step's.
    fn share(&self) -> f32 {
        1.0 / f32::from(u16::try_from(self.steps.len()).unwrap_or(u16::MAX))
    }

    fn line(&self, state: State) -> El {
        el().fill(if state.status == Status::Done {
            self.theme.choice_edge
        } else {
            self.theme.border
        })
    }

    fn line_after(&self, state: State) -> El {
        let m = self.theme.metrics.stepper;
        self.line(state)
            .grow(1.0)
            .min_w(m.least)
            .h(m.line)
            .mt(m.inset + (m.mark - m.line) / 2.0)
            .mx(m.inset)
    }

    /// From under this step's mark to the next one.
    fn line_below(&self, state: State) -> El {
        let m = self.theme.metrics.stepper;
        let rail = col()
            .w(m.mark + m.inset * 2.0)
            .pt(m.mark + m.inset * 2.0)
            .self_stretch()
            .items_center()
            .child(self.line(state).w(m.line).grow(1.0));
        // A row puts the rail at the right in right-to-left text.
        row()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .child(rail)
    }

    fn face(&self, at: usize, step: &Step<'_>, state: State) -> El {
        let t = &self.theme;
        let m = t.metrics.stepper;
        let ahead = state.status == Status::Upcoming;
        let ink = if ahead { t.muted } else { t.ink };
        let title = label(step.title, m.title, ink)
            .my((m.mark - m.title.line_height) / 2.0)
            .wrap()
            .a11y_hidden();
        let mut text = col().min_w(0.0).shrink().child(title);
        if let Some(description) = step.description {
            let line = label(description, m.description, t.muted).wrap();
            text = text.child(line.a11y_hidden());
        }
        let face = row()
            .key(format!("{}-{}", self.key, step.key))
            .label(step.title)
            .items_start()
            .min_w(0.0)
            .shrink()
            .gap(m.gap)
            .padding(m.inset)
            .radius(t.radii.lg)
            .cursor(Cursor::Default)
            .focus_ring(FOCUS.width, FOCUS.offset, t.focus)
            .child(self.mark(at, state))
            .child(text);
        if state.disabled {
            face.opacity(DISABLED)
        } else if state.reachable() && !state.current {
            face.hover(t.hover).press(t.pressed)
        } else {
            face
        }
    }

    fn mark(&self, at: usize, state: State) -> El {
        let t = &self.theme;
        let m = t.metrics.stepper;
        let (fill, ink) = match state.status {
            Status::Current => (t.accent, t.on_accent),
            Status::Done => (t.chip, t.ink),
            Status::Upcoming => (t.chip, t.muted),
            Status::Failed => (t.error_soft, t.error),
        };
        let content = match state.status {
            Status::Done => icon(&icons::CHECK, m.icon).color(ink),
            Status::Failed => icon(&icons::X, m.icon).color(ink),
            Status::Current | Status::Upcoming => label((at + 1).to_string(), m.number, ink),
        };
        let mark = row()
            .center()
            .size(m.mark, m.mark)
            .radius(m.mark / 2.0)
            .fill(fill)
            .child(content)
            .a11y_hidden();
        if state.status != Status::Failed {
            return mark;
        }
        // A failed step that is also the current one keeps its error color.
        let edge = if state.current { t.error } else { t.error_edge };
        mark.border(1.0, edge)
    }
}
