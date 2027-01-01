#![cfg(test)]

use gpui::{
    Bounds, Context, Entity, KeyUpEvent, Keystroke, Modifiers, Pixels, Render, SharedString,
    TestAppContext, VisualTestContext, Window, div, prelude::*, px, size,
};
use leno_gpui_ui::{
    Stepper,
    stepper::{Mark, Step},
    theme,
};

#[expect(clippy::struct_excessive_bools, reason = "each is one setting")]
struct Checkout {
    current: &'static str,
    asked: Vec<SharedString>,
    accept: bool,
    free: bool,
    vertical: bool,
    rtl: bool,
    /// Steps that are disabled, failed and missing.
    off: &'static str,
    failed: &'static str,
    gone: &'static str,
    /// The last step has a long description.
    long: bool,
}

const STEPS: [(&str, &str); 4] = [
    ("cart", "Cart"),
    ("address", "Address"),
    ("payment", "Payment"),
    ("review", "Review"),
];

impl Render for Checkout {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let steps = STEPS.into_iter().filter(|(key, _)| *key != self.gone);
        let steps = steps.map(|(key, title)| {
            let step =
                Step::new(key, title)
                    .disabled(key == self.off)
                    .mark(if key == self.failed {
                        Mark::Failed
                    } else {
                        Mark::Auto
                    });
            if key == "address" {
                step.description("Where it goes")
            } else if self.long && key == "review" {
                step.description("Read everything once more before you pay for it")
            } else {
                step
            }
        });
        let t = theme(false).with_motion_scale(0.);
        let stepper = Stepper::new(t, "checkout", "Checkout", steps)
            .linear(!self.free)
            .rtl(self.rtl);
        let stepper = if self.vertical {
            stepper.vertical()
        } else {
            stepper
        };
        let go = cx.listener(|this, key: &SharedString, _, cx| {
            this.asked.push(key.clone());
            let known = STEPS.iter().find(|(step, _)| *step == key.as_ref());
            if let Some((key, _)) = known.filter(|_| this.accept) {
                this.current = key;
            }
            cx.notify();
        });
        div()
            .size_full()
            .p(px(20.))
            .child(stepper.build(self.current, go, window, cx))
            .child(div().id("after").size(px(10.)).focusable().tab_stop(true))
    }
}

struct Page<'a> {
    view: Entity<Checkout>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Page<'a> {
    fn new(cx: &'a mut TestAppContext, change: impl FnOnce(&mut Checkout)) -> Self {
        let (view, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            let mut view = Checkout {
                current: "address",
                asked: Vec::new(),
                accept: true,
                free: false,
                vertical: false,
                rtl: false,
                off: "",
                failed: "",
                gone: "",
                long: false,
            };
            change(&mut view);
            view
        });
        cx.simulate_resize(size(px(900.), px(400.)));
        cx.run_until_parked();
        Self { view, cx }
    }

    fn set(&mut self, change: impl FnOnce(&mut Checkout)) {
        self.view.update(self.cx, |view, cx| {
            change(view);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn rect(&mut self, key: &'static str) -> Bounds<Pixels> {
        let bounds = self.cx.debug_bounds(key);
        assert!(bounds.is_some(), "{key} is missing");
        bounds.unwrap_or_default()
    }

    fn click(&mut self, key: &'static str) {
        let at = self.rect(key).center();
        self.cx.simulate_click(at, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn tab(&mut self) {
        self.cx.update(Window::focus_next);
        self.cx.run_until_parked();
    }

    /// Move with some keys, press Return, and take the step asked for.
    fn goes(&mut self, keys: &str) -> String {
        self.cx.simulate_keystrokes(keys);
        self.cx.simulate_keystrokes("enter");
        let keystroke = Keystroke::parse("enter").unwrap();
        self.cx.simulate_event(KeyUpEvent { keystroke });
        self.cx.run_until_parked();
        self.take()
    }

    fn take(&mut self) -> String {
        let asked = self
            .view
            .update(self.cx, |view, _| std::mem::take(&mut view.asked));
        asked.join(" ")
    }

    fn current(&self) -> &'static str {
        self.view.read_with(self.cx, |view, _| view.current)
    }

    fn hears(&mut self, parts: &[&str]) {
        self.cx.simulate_accessibility_activation();
        let tree = self.cx.update(|window, _| window.debug_a11y_tree_json());
        let heard = tree.unwrap_or_default();
        for part in parts {
            assert!(heard.contains(part), "{part} {heard}");
        }
    }
}

#[gpui::test]
fn presses_go_back_and_one_step_ahead(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |_| {});
    page.click("review");
    page.click("address");
    assert_eq!(page.take(), "", "one is too far and one is current");
    page.click("payment");
    assert_eq!(
        (page.take().as_str(), page.current()),
        ("payment", "payment")
    );
    page.click("cart");
    assert_eq!(page.current(), "cart");
    page.click("review");
    assert_eq!(page.current(), "cart");
    page.set(|view| view.free = true);
    page.click("review");
    assert_eq!(page.current(), "review");
}

#[gpui::test]
fn one_tab_stop_enters_at_the_current_step(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |view| view.accept = false);
    page.tab();
    assert_eq!(page.goes(""), "", "the current step");
    assert_eq!(page.goes("right"), "payment");
    assert_eq!(
        page.goes("right"),
        "",
        "focus reaches a step that is locked"
    );
    assert_eq!(page.goes("right left"), "payment", "the ends stop");
    assert_eq!(page.goes("home"), "cart");
    assert_eq!(page.goes("down"), "cart");
    page.tab();
    assert_eq!(page.goes(""), "", "after the steps");
    page.cx.update(Window::focus_prev);
    page.cx.run_until_parked();
    assert_eq!(page.goes("left"), "cart", "Tab came back to Address");
}

#[gpui::test]
fn a_vertical_or_mirrored_stepper_moves_along_its_own_axis(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |view| {
        view.vertical = true;
        view.accept = false;
    });
    page.tab();
    assert_eq!(page.goes("right down"), "payment");
    let (cart, address) = (page.rect("cart"), page.rect("address"));
    assert_eq!(cart.left(), address.left());
    assert!(cart.bottom() < address.top());
    page.set(|view| {
        view.vertical = false;
        view.rtl = true;
    });
    assert!(page.rect("cart").left() > page.rect("address").left());
    assert_eq!(page.goes("home left left"), "payment");
}

#[gpui::test]
fn a_refused_step_keeps_the_current_one(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |view| view.accept = false);
    page.click("payment");
    assert_eq!(page.take(), "payment");
    page.hears(&["Where it goes. Current step"]);
}

#[gpui::test]
fn focus_moves_to_the_current_step_when_its_step_goes(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |view| view.accept = false);
    page.tab();
    assert_eq!(page.goes("right"), "payment");
    page.set(|view| view.off = "payment");
    assert_eq!(
        page.goes("right"),
        "review",
        "a disabled step can be passed"
    );
    page.set(|view| view.gone = "review");
    assert_eq!(page.goes("left"), "cart");
}

#[gpui::test]
fn each_step_says_its_name_place_and_state(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |view| view.failed = "cart");
    page.hears(&[
        "Checkout",
        "\"List\"",
        "\"ListItem\"",
        "Failed",
        "Where it goes. Current step",
        "Not started",
        "Not available yet",
    ]);
}

#[gpui::test]
fn steps_in_a_narrow_row_do_not_cover_each_other(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |view| view.long = true);
    for (rtl, width) in [(false, 400.), (true, 400.), (false, 900.)] {
        page.set(|view| view.rtl = rtl);
        page.cx.simulate_resize(size(px(width), px(900.)));
        page.cx.run_until_parked();
        let mut steps = ["cart", "address", "payment", "review"].map(|key| page.rect(key));
        if rtl {
            steps.reverse();
        }
        for pair in steps.windows(2) {
            assert!(pair[0].right() < pair[1].left(), "{width} {pair:?}");
        }
        assert!(steps[3].right() <= px(width - 20.));
    }
}

#[gpui::test]
fn each_step_is_as_tall_as_its_own_text(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |_| {});
    for rtl in [false, true] {
        page.set(|view| view.rtl = rtl);
        let (cart, address) = (page.rect("cart"), page.rect("address"));
        assert!(cart.size.height < address.size.height);
        assert_eq!(cart.top(), address.top());
    }
    page.set(|view| view.vertical = true);
    assert_eq!(page.rect("cart").right(), page.rect("address").right());
}
