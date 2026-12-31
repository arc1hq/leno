#![cfg(test)]

use std::time::Duration;

use gpui::{
    Bounds, Context, Focusable, KeyDownEvent, Keystroke, Modifiers, Pixels, Render, TestAppContext,
    VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno_gpui_ui::{
    Listbox,
    listbox::{Item, Model, Row},
    theme,
};

struct Page {
    model: Model,
    names: Vec<String>,
    disabled: bool,
    log: Vec<String>,
}

const GROUPS: [&str; 2] = ["Early", "Late"];

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rows = Vec::new();
        for (at, name) in self.names.iter().enumerate() {
            if at % 20 == 0 {
                rows.push(Row::Label(at / 20));
            }
            rows.push(Row::Item(
                Item::new(format!("k{at}"), name)
                    .enabled(at != 1)
                    .group(at / 20),
            ));
        }
        let change = cx.listener(|page, keys: &[String], _, cx| {
            page.log.push(keys.join(","));
            cx.notify();
        });
        let list = Listbox::new("list", "Rows")
            .groups(&GROUPS)
            .empty("Nothing here")
            .disabled(self.disabled)
            .build(theme(false), &self.model, &rows, change, window, cx);
        div().p(px(20.)).w(px(240.)).child(list)
    }
}

struct App<'a> {
    page: gpui::Entity<Page>,
    model: Model,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, model: impl FnOnce(&gpui::App) -> Model) -> Self {
        let (page, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            let names = (0..40).map(|at| match at {
                7 => "Willow".into(),
                31 => "Wisteria".into(),
                _ => format!("Row {at}"),
            });
            Page {
                model: model(cx),
                names: names.collect(),
                disabled: false,
                log: Vec::new(),
            }
        });
        cx.simulate_resize(size(px(400.), px(400.)));
        let model = page.read_with(cx, |page, _| page.model.clone());
        Self { page, model, cx }
    }

    fn focus(&mut self) {
        let model = self.model.clone();
        self.cx
            .update(|window, cx| model.focus_handle(cx).focus(window, cx));
        self.set(|_| {});
    }

    fn set(&mut self, change: impl FnOnce(&mut Page)) {
        self.page.update(self.cx, |page, cx| {
            change(page);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn lit(&self) -> String {
        self.model.highlight().unwrap_or_default()
    }

    fn row(&mut self, key: &str) -> Bounds<Pixels> {
        let name: &'static str = Box::leak(format!("list:option:{key}").into_boxed_str());
        self.cx.debug_bounds(name).unwrap_or_default()
    }

    fn sees(&mut self, key: &str) -> bool {
        let (row, view) = (self.row(key), self.model.area().handle().bounds());
        row.top() >= view.top() - px(0.5) && row.bottom() <= view.bottom() + px(0.5)
    }

    fn click(&mut self, key: &str, modifiers: Modifiers) {
        let at = self.row(key).center();
        self.cx.simulate_click(at, modifiers);
        self.cx.run_until_parked();
    }

    fn log(&mut self) -> Vec<String> {
        self.page
            .update(self.cx, |page, _| std::mem::take(&mut page.log))
    }
}

#[gpui::test]
fn focus_starts_on_the_choice_and_shows_it(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |cx| Model::single(Some("k30".into()), cx));
    app.focus();
    assert_eq!(app.lit(), "k30");
    assert!(app.sees("k30"));
    for _ in 0..12 {
        app.keys("up");
        let lit = app.lit();
        assert!(app.sees(&lit), "{lit}");
    }
    app.keys("home");
    assert_eq!(app.lit(), "k0");
    assert_eq!(app.model.area().handle().offset().y, px(0.));
    app.keys("down");
    assert_eq!(app.lit(), "k2", "a disabled row was lit");
    app.keys("end");
    assert!(app.lit() == "k39" && app.sees("k39"));
    assert!(app.log().iter().all(|keys| !keys.contains("k1,")));
}

#[gpui::test]
fn letters_find_the_next_match(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |cx| Model::multiple(Vec::new(), cx));
    app.focus();
    app.keys("w");
    assert_eq!(app.lit(), "k7");
    app.keys("i s");
    assert_eq!(app.lit(), "k31");
    assert!(app.sees("k31"));
    app.cx.executor().advance_clock(Duration::from_secs(2));
    app.keys("w");
    assert_eq!(app.lit(), "k7");
    app.cx.executor().advance_clock(Duration::from_secs(2));
    app.keys("space");
    assert_eq!(app.log(), ["k7"]);
}

#[gpui::test]
fn several_can_be_chosen(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |cx| Model::multiple(Vec::new(), cx));
    app.click("k0", Modifiers::default());
    app.click("k2", Modifiers::default());
    assert_eq!(app.log(), ["k0", "k0,k2"]);
    app.click("k0", Modifiers::default());
    app.click("k1", Modifiers::default());
    assert_eq!(app.log(), ["k2"], "a disabled row reacted");
    app.keys("secondary-a");
    assert_eq!(app.model.chosen().len(), 39);
    app.cx.simulate_accessibility_activation();
    app.set(|_| {});
    let tree = app
        .cx
        .update(|window, _| window.debug_a11y_tree_json().unwrap_or_default());
    for part in ["\"ListBox\"", "\"selected\": true", "\"size_of_set\": 40"] {
        assert!(tree.contains(part), "{part} is missing");
    }
}

#[gpui::test]
fn the_pointer_lights_without_scrolling(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |cx| Model::single(None, cx));
    app.focus();
    let at = app.row("k4").center();
    app.cx.simulate_mouse_move(at, None, Modifiers::default());
    app.cx
        .simulate_mouse_move(at + point(px(2.), px(0.)), None, Modifiers::default());
    app.cx.run_until_parked();
    assert_eq!(app.lit(), "k4");
    assert_eq!(app.model.area().handle().offset().y, px(0.));
    assert_eq!(app.log(), [""; 0]);
}

#[gpui::test]
fn a_disabled_or_empty_list_is_inert(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |cx| Model::single(Some("k3".into()), cx));
    app.focus();
    app.set(|page| page.disabled = true);
    app.click("k0", Modifiers::default());
    app.keys("down space");
    assert_eq!(app.log(), [""; 0]);
    assert_eq!(app.model.chosen(), ["k3"]);
    app.set(|page| {
        page.disabled = false;
        page.names.clear();
    });
    assert!(app.cx.debug_bounds("empty").is_some());
    app.focus();
    app.keys("down space");
    assert_eq!(app.log(), [""; 0]);
}

#[gpui::test]
fn a_first_press_lands_on_the_row_under_it(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |cx| Model::single(Some("k30".into()), cx));
    app.click("k0", Modifiers::default());
    assert_eq!(app.log(), ["k0"]);
    assert_eq!(app.model.area().handle().offset().y, px(0.));
}

#[gpui::test]
fn a_held_space_toggles_once(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |cx| Model::multiple(Vec::new(), cx));
    app.focus();
    for is_held in [false, true, true] {
        app.cx.simulate_event(KeyDownEvent {
            keystroke: Keystroke::parse("space").unwrap_or_default(),
            is_held,
            prefer_character_input: false,
        });
        app.cx.run_until_parked();
    }
    assert_eq!(app.log(), ["k0"]);
}

#[gpui::test]
fn return_chooses_like_space_and_only_once_while_held(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |cx| Model::multiple(Vec::new(), cx));
    app.focus();
    app.keys("down enter");
    assert_eq!(app.model.chosen(), ["k2"]);
    app.cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse("enter").unwrap_or_default(),
        is_held: true,
        prefer_character_input: false,
    });
    assert_eq!(app.model.chosen(), ["k2"]);
    app.keys("enter");
    assert_eq!(app.model.chosen(), [""; 0]);
}
