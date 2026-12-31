//! A button that shows and hides the panel below it. The caller owns the open
//! state and draws both parts. The panel slides, and a closed one is unmounted.

use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyElement, App, Div, ElementId, FocusHandle, Role, SharedString, Stateful, Subscription,
    Window, div, prelude::*, px,
};
pub use leno::behavior::disclosure::{Disclosures, Effect, Input};

use crate::{Status, choices, scope::Scope, spring::Spring};

/// The panel's height settles within this fraction of its content.
const CLOSE: f32 = 0.001;

/// A trigger and its panel.
#[must_use]
pub struct Disclosure {
    id: ElementId,
    name: SharedString,
    open: bool,
    status: Status,
    slide: f32,
}

/// The bound elements. Draw the panel below the trigger.
pub struct Parts {
    pub trigger: Stateful<Div>,
    /// `None` once the panel has closed.
    pub panel: Option<AnyElement>,
}

/// What the panel remembers between frames.
struct Slide {
    open: Cell<Spring>,
    height: Rc<Cell<f32>>,
    closing: Rc<Cell<bool>>,
    trigger: FocusHandle,
    inside: FocusHandle,
    _watch: Subscription,
}

impl Slide {
    fn new(open: bool, window: &mut Window, cx: &mut App) -> Self {
        let (trigger, inside) = (cx.focus_handle().tab_stop(true), cx.focus_handle());
        let closing = Rc::new(Cell::new(!open));
        // A leaving panel hands any focus it receives back to the trigger.
        let watch = window.on_focus_in(&inside, cx, {
            let (closing, trigger) = (closing.clone(), trigger.clone());
            move |window, cx| {
                if closing.get() {
                    let trigger = trigger.clone();
                    window.defer(cx, move |window, cx| trigger.focus(window, cx));
                }
            }
        });
        Self {
            open: Cell::new(Spring::new(f32::from(open))),
            height: Rc::default(),
            closing,
            trigger,
            inside,
            _watch: watch,
        }
    }
}

impl Disclosure {
    /// The name labels the trigger and the panel.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, open: bool) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            open,
            status: Status::Enabled,
            slide: 0.,
        }
    }

    pub fn status(mut self, status: Status) -> Self {
        self.status = status;
        self
    }

    /// The duration of the panel's spring in seconds. Zero, the default, and
    /// reduced motion skip it.
    pub fn slide(mut self, seconds: f32) -> Self {
        self.slide = seconds;
        self
    }

    /// Bind the faces. The trigger's builder receives the keyed element and
    /// whether to show keyboard focus. Keep space around the content inside it, so that the
    /// space slides too. Focus in a closing panel moves to the trigger.
    pub fn bind(
        self,
        trigger: impl FnOnce(Stateful<Div>, bool) -> Stateful<Div>,
        content: impl IntoElement,
        on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Parts {
        let open = self.open;
        let key = ElementId::NamedChild(self.id.clone().into(), "slide".into());
        let state = window.use_keyed_state(key, cx, |window, cx| Slide::new(open, window, cx));
        let (handle, inside) = {
            let state = state.read(cx);
            (state.trigger.clone(), state.inside.clone())
        };
        let was_closing = state.read(cx).closing.replace(!open);
        if !open && !was_closing && inside.contains_focused(window, cx) {
            handle.focus(window, cx);
        }
        let ringed = window.last_input_was_keyboard() && handle.is_focused(window);
        let key = format!("{}:trigger", self.id);
        let face = div().debug_selector(move || key);
        let face = face.id("trigger").aria_label(self.name.clone());
        let face = choices::button(trigger(face, ringed), self.status, move |_, window, cx| {
            on_change(&!open, window, cx);
        });
        let face = face.aria_expanded(open);
        let face = if self.status == Status::Disabled {
            face
        } else {
            face.track_focus(&handle)
        };
        let seconds = if cx.reduce_motion() { 0. } else { self.slide };
        let now = cx.background_executor().now();
        let slide = state.read(cx);
        let mut spring = slide.open.get();
        let moving = spring.step(f32::from(open), seconds, CLOSE, now);
        slide.open.set(spring);
        if moving {
            window.request_animation_frame();
        }
        let shown = moving.then(|| spring.value() * slide.height.get());
        let height = slide.height.clone();
        let panel = (open || moving).then(|| {
            let panel = self.panel(content, shown, height);
            Scope::new(&inside, panel).into_any_element()
        });
        Parts {
            trigger: face,
            panel,
        }
    }

    /// `shown` clips a sliding panel. At rest the content sets the height.
    fn panel(
        &self,
        content: impl IntoElement,
        shown: Option<f32>,
        height: Rc<Cell<f32>>,
    ) -> Stateful<Div> {
        let closing = !self.open;
        let body = div()
            .w_full()
            .when(shown.is_some(), |el| el.absolute().top_0().left_0())
            .child(content);
        let key = format!("{}:panel", self.id);
        div()
            .debug_selector(move || key)
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(content) = bounds.first() {
                    height.set(content.size.height.as_f32());
                }
            })
            .id("panel")
            .role(Role::Region)
            .aria_label(self.name.clone())
            .a11y_synthetic_children(move |tree| {
                if closing {
                    tree.parent_node().set_hidden();
                }
            })
            .relative()
            .w_full()
            .when_some(shown, |el, shown| el.overflow_hidden().h(px(shown)))
            .child(body)
            .when(closing, |el| {
                el.child(div().absolute().inset_0().block_mouse_except_scroll())
            })
    }
}
