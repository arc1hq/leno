#![cfg(test)]

use gpui::{
    Bounds, Context, Entity, Modifiers, Pixels, Render, TestAppContext, VisualTestContext, Window,
    div, prelude::*, px, size,
};
use leno_gpui_ui::{ButtonKind, Controls, Timeline, theme, timeline::Event};

#[derive(Default)]
struct History {
    gone: &'static str,
    rtl: bool,
    opened: usize,
}

const EVENTS: [(&str, &str, &str, &str); 4] = [
    ("made", "Order placed", "09:12", "Monday"),
    ("sent", "Sent", "15:40", "Monday"),
    ("sorted", "Sorted", "06:05", "Tuesday"),
    ("home", "Delivered", "Expected at 18:00", "Tuesday"),
];

impl Render for History {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(false).with_motion_scale(0.);
        let open = cx.listener(|this, _, _, _| this.opened += 1);
        let mut open = Some(Controls::new(t).button("track", "Track", ButtonKind::Outline, open));
        let events = EVENTS.into_iter().filter(|(key, ..)| *key != self.gone);
        let events = events.map(|(key, title, time, day)| {
            let event = Event::new(key, title).time(time).heading(day);
            match open.take_if(|_| key == "sent") {
                Some(open) => event.content(open.debug_selector(|| "track".into())),
                None if key == "sorted" => event.content("In the night"),
                None if key == "home" => event.content(String::from("By bicycle")),
                None => event,
            }
        });
        let timeline = Timeline::new(t, "history", "History", events)
            .pending(true)
            .rtl(self.rtl);
        div()
            .size_full()
            .p(px(20.))
            .child(timeline.build(window, cx))
    }
}

struct Page<'a> {
    view: Entity<History>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Page<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        let (view, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            History::default()
        });
        cx.simulate_resize(size(px(500.), px(500.)));
        cx.run_until_parked();
        Self { view, cx }
    }

    fn set(&mut self, change: impl FnOnce(&mut History)) {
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

    fn tab(&mut self) {
        self.cx.update(Window::focus_next);
        self.cx.run_until_parked();
    }

    fn heard(&mut self) -> String {
        self.cx.simulate_accessibility_activation();
        let tree = self.cx.update(|window, _| window.debug_a11y_tree_json());
        tree.unwrap_or_default()
    }

    /// The name of what has focus after some keys.
    fn focused(&mut self, keys: &str) -> String {
        if !keys.is_empty() {
            self.cx.simulate_keystrokes(keys);
            self.cx.run_until_parked();
        }
        let heard = self.heard();
        let after = |text: &str, mark: &str| {
            let found = text.split_once(mark).map(|(_, rest)| rest.to_owned());
            found.unwrap_or_default()
        };
        let id = after(&heard, "\"gpui_focus\": \"");
        let id = id.split('"').next().unwrap_or_default();
        let node = after(&heard, &format!("    \"{id}\": {{"));
        let label = after(&node, "\"label\": \"");
        label.split('"').next().unwrap_or_default().into()
    }
}

#[gpui::test]
fn arrows_move_between_events_in_one_tab_stop(cx: &mut TestAppContext) {
    let mut page = Page::new(cx);
    page.tab();
    assert_eq!(page.focused(""), "Order placed");
    assert_eq!(page.focused("up"), "Order placed", "the ends stop");
    assert_eq!(page.focused("down"), "Sent");
    page.tab();
    assert_eq!(
        page.focused(""),
        "Track",
        "a control inside is its own stop"
    );
    assert_eq!(page.focused("down"), "Track", "and keeps its keys");
    page.cx.update(Window::focus_prev);
    assert_eq!(page.focused("down"), "Sorted", "past the heading");
    assert_eq!(page.focused("end"), "Delivered");
    assert_eq!(page.focused("home"), "Order placed");
}

#[gpui::test]
fn focus_stays_near_an_event_that_goes(cx: &mut TestAppContext) {
    let mut page = Page::new(cx);
    page.tab();
    assert_eq!(page.focused("down down"), "Sorted");
    page.set(|view| view.gone = "sorted");
    assert_eq!(page.focused(""), "Delivered");
    page.set(|view| view.gone = "home");
    assert_eq!(page.focused(""), "Sorted");
}

#[gpui::test]
fn controls_inside_an_event_work(cx: &mut TestAppContext) {
    let mut page = Page::new(cx);
    let at = page.rect("track").center();
    page.cx.simulate_click(at, Modifiers::default());
    assert_eq!(page.view.read_with(page.cx, |view, _| view.opened), 1);
}

#[gpui::test]
fn events_and_headings_have_names_and_times(cx: &mut TestAppContext) {
    let heard = Page::new(cx).heard();
    let roles = [("Heading", 2), ("ListItem", 4), ("List", 1)];
    for (role, count) in roles {
        let role = format!("\"role\": \"{role}\"");
        assert_eq!(heard.matches(&role).count(), count, "{role} {heard}");
    }
    for part in [
        "History",
        "Monday",
        "Tuesday",
        "Delivered",
        "Expected at 18:00",
        // Plain text below a title.
        "In the night",
        "By bicycle",
    ] {
        assert!(heard.contains(part), "{part} {heard}");
    }
}

#[gpui::test]
fn events_stack_in_order_on_either_side(cx: &mut TestAppContext) {
    let mut page = Page::new(cx);
    let (made, sent) = (page.rect("made"), page.rect("sent"));
    assert!(made.bottom() <= sent.top());
    let track = page.rect("track");
    assert!(track.left() > sent.left() && track.bottom() < sent.bottom());
    page.set(|view| view.rtl = true);
    let (sent, track) = (page.rect("sent"), page.rect("track"));
    assert!(track.right() < sent.right());
}
