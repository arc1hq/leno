// SPDX-License-Identifier: MIT-0

//! The steps of a task, such as a checkout. The app keeps the current step.

use std::rc::Rc;

use gpui::{AnyElement, App, Div, SharedString, Stateful, Window, div, prelude::*, px, relative};
use leno_gpui::stepper::{self, Steps};
pub use leno_gpui::stepper::{Mark, Orientation, State, Status, state_text};

use super::{
    button::ringed,
    icons,
    style::{Theme, typography},
    theme::DISABLED,
};

/// One step. Its key identifies it in the view.
#[derive(Clone, Debug)]
#[must_use]
pub struct Step {
    key: SharedString,
    title: SharedString,
    description: Option<SharedString>,
    mark: Mark,
    disabled: bool,
}

impl Step {
    pub fn new(key: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            description: None,
            mark: Mark::Auto,
            disabled: false,
        }
    }

    /// Show a line below the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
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

type Words = Box<dyn Fn(State) -> SharedString>;
type Go = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// Steps joined by lines, in one Tab stop. People can go back to any step and
/// forward to the next one.
#[must_use]
pub struct Stepper {
    theme: Theme,
    key: SharedString,
    name: SharedString,
    steps: Vec<Step>,
    orientation: Orientation,
    linear: bool,
    rtl: bool,
    words: Option<Words>,
}

impl Stepper {
    pub fn new(
        theme: Theme,
        key: impl Into<SharedString>,
        name: impl Into<SharedString>,
        steps: impl IntoIterator<Item = Step>,
    ) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            steps: steps.into_iter().collect(),
            orientation: Orientation::Horizontal,
            linear: true,
            rtl: false,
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

    /// Start at the right.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /// Say each state in your own words. The default is English, such as “Done”.
    pub fn state_text<T: Into<SharedString>>(
        mut self,
        words: impl Fn(State) -> T + 'static,
    ) -> Self {
        self.words = Some(Box::new(move |state| words(state).into()));
        self
    }

    /// `on_go` receives the key of the step that a person wants to go to.
    pub fn build(
        self,
        current: impl Into<SharedString>,
        on_go: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let steps = self.steps.iter().map(|step| {
            stepper::Step::new(step.key.clone())
                .mark(step.mark)
                .disabled(step.disabled)
        });
        let steps = stepper::Stepper::new(steps, &current.into()).linear(self.linear);
        let id = self.key.clone();
        let bound = stepper::bind(id, steps, self.orientation, self.rtl, window, cx);
        let on_go: Go = Rc::new(on_go);
        let key = self.key.clone();
        let list = div()
            .id(self.key.clone())
            .debug_selector(move || key.to_string())
            .flex()
            .w_full()
            .map(|el| match self.orientation {
                Orientation::Vertical => el.flex_col(),
                Orientation::Horizontal if self.rtl => el.flex_row_reverse().items_start(),
                Orientation::Horizontal => el.items_start(),
            })
            .children(self.steps.iter().enumerate().filter_map(|(at, step)| {
                let state = bound.stepper().state(at)?;
                Some(self.item(at, step, state, &bound, on_go.clone()))
            }));
        bound.list(list, self.name.clone())
    }

    fn item(
        &self,
        at: usize,
        step: &Step,
        state: State,
        bound: &Steps,
        on_go: Go,
    ) -> Stateful<Div> {
        let m = self.theme.metrics.stepper;
        let vertical = self.orientation == Orientation::Vertical;
        let last = at + 1 == self.steps.len();
        let words = match &self.words {
            Some(words) => words(state),
            None => state_text(state).into(),
        };
        let words = match &step.description {
            Some(description) => format!("{description}. {words}").into(),
            None => words,
        };
        let button = bound.button(
            at,
            self.face(at, step, state),
            words,
            move |key, window, cx| {
                on_go(key, window, cx);
            },
        );
        let item = div().id(("step", at)).relative().flex().min_w_0();
        let item = match (vertical, last) {
            (true, true) => item.child(button),
            // Without a limit its text would take the room of the other steps.
            (false, true) => item.max_w(relative(self.share())).child(button),
            (true, false) => item
                .pb(px(m.space))
                .child(self.line_below(state))
                .child(button),
            (false, false) => item.flex_1().child(button).child(self.line_after(state)),
        };
        let item = item.when(self.rtl, Styled::flex_row_reverse);
        bound.item(at, item)
    }

    /// The part of the width that is each step's.
    fn share(&self) -> f32 {
        1. / f32::from(u16::try_from(self.steps.len()).unwrap_or(u16::MAX))
    }

    fn line(&self, state: State) -> Div {
        div().bg(if state.status == Status::Done {
            self.theme.choice_edge
        } else {
            self.theme.border
        })
    }

    fn line_after(&self, state: State) -> Div {
        let m = self.theme.metrics.stepper;
        self.line(state)
            .flex_1()
            .min_w(px(m.least))
            .h(px(m.line))
            .mt(px(m.inset + (m.mark - m.line) / 2.))
            .mx(px(m.inset))
    }

    /// From under this step's mark to the next one.
    fn line_below(&self, state: State) -> Div {
        let m = self.theme.metrics.stepper;
        let middle = px(m.inset + (m.mark - m.line) / 2.);
        let line = self
            .line(state)
            .absolute()
            .w(px(m.line))
            .top(px(m.mark + m.inset * 2.))
            .bottom_0();
        if self.rtl {
            line.right(middle)
        } else {
            line.left(middle)
        }
    }

    fn face(&self, at: usize, step: &Step, state: State) -> Stateful<Div> {
        let t = &self.theme;
        let m = t.metrics.stepper;
        let ahead = state.status == Status::Upcoming;
        let title = typography(div(), m.title)
            .py(px((m.mark - m.title.line_height) / 2.))
            .text_color(if ahead { t.muted } else { t.ink })
            .child(step.title.clone());
        let text = div()
            .min_w_0()
            .when(self.rtl, Styled::text_right)
            .child(title)
            .children(step.description.clone().map(|description| {
                typography(div(), m.description)
                    .text_color(t.muted)
                    .child(description)
            }));
        let key = step.key.clone();
        let face = div()
            .id(step.key.clone())
            .debug_selector(move || key.to_string())
            .aria_label(step.title.clone())
            .flex()
            .min_w_0()
            .items_start()
            .when(self.rtl, Styled::flex_row_reverse)
            .gap(px(m.gap))
            .p(px(m.inset))
            .rounded(px(t.radii.lg))
            .when(state.disabled, |el| el.opacity(DISABLED))
            .when(state.reachable() && !state.current, |el| {
                el.hover(|s| s.bg(t.hover)).active(|s| s.bg(t.pressed))
            });
        ringed(face, t).child(self.mark(at, state)).child(text)
    }

    fn mark(&self, at: usize, state: State) -> Div {
        let t = &self.theme;
        let m = t.metrics.stepper;
        let (fill, ink) = match state.status {
            Status::Current => (t.accent, t.on_accent),
            Status::Done => (t.chip, t.ink),
            Status::Upcoming => (t.chip, t.muted),
            Status::Failed => (t.error_soft, t.error),
        };
        let content: AnyElement = match state.status {
            Status::Done => icons::CHECK.draw(m.icon, ink).into_any_element(),
            Status::Failed => icons::X.draw(m.icon, ink).into_any_element(),
            Status::Current | Status::Upcoming => (at + 1).to_string().into_any_element(),
        };
        typography(div(), m.number)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(m.mark))
            .rounded_full()
            .bg(fill)
            .text_color(ink)
            // A failed step that is also the current one keeps its error color.
            .when(state.status == Status::Failed, |el| {
                el.border_1()
                    .border_color(if state.current { t.error } else { t.error_edge })
            })
            .child(content)
    }
}
