#![cfg(test)]
//! Combobox, Autocomplete and Command over options that load from elsewhere.

use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui::{
    Context, Entity, Focusable, Modifiers, Render, ScrollDelta, ScrollEvent, TestAppContext,
    VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno_gpui_ui::{
    Autocomplete, Combobox, Command, CommandDialog,
    combobox::{self, Item, Row},
    command,
    primitives::async_options::{AsyncOptions, Notice, Options, Page},
    theme,
};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Combobox,
    Autocomplete,
    Command,
    Dialog,
}

/// A server with forty rows, twenty a page.
#[derive(Default)]
struct Server {
    asked: Vec<String>,
    answered: usize,
    latency: u64,
    fails: bool,
}

type Served = Rc<RefCell<Server>>;
type Found = Entity<AsyncOptions<String, &'static str>>;

fn source(server: &Served, cx: &mut gpui::App) -> Found {
    let server = server.clone();
    cx.new(|cx| {
        AsyncOptions::new(Options::default(), cx, move |ask, cx| {
            let (fails, latency) = {
                let mut server = server.borrow_mut();
                server.asked.push(format!("{}#{}", ask.query, ask.page));
                (server.fails, server.latency)
            };
            let timer = cx
                .background_executor()
                .timer(Duration::from_millis(latency));
            let server = server.clone();
            async move {
                timer.await;
                server.borrow_mut().answered += 1;
                if fails {
                    return Err("offline");
                }
                let rows = (0..40).map(|at| format!("Row {at}"));
                let rows: Vec<_> = rows.filter(|row| row.contains(&ask.query)).collect();
                let items = rows.iter().skip(ask.page * 20).take(20).cloned().collect();
                Ok(Page {
                    items,
                    has_more: rows.len() > (ask.page + 1) * 20,
                })
            }
        })
    })
}

struct View {
    kind: Kind,
    found: Found,
    combo: Entity<combobox::Model>,
    palette: Entity<command::Model>,
    log: Vec<String>,
}

impl Render for View {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(false).with_motion_scale(0.);
        let found = self.found.read(cx).state().items.clone();
        let rows: Vec<_> = found
            .iter()
            .map(|name| Row::Item(Item::new(name.clone(), name)))
            .collect();
        let items: Vec<_> = found
            .iter()
            .map(|name| command::Item::new(name.clone(), name.clone()))
            .collect();
        let command = Command::new("list", "Rows").failed("No connection", "Retry");
        let content = match self.kind {
            Kind::Combobox => Combobox::new("list", "Rows")
                .failed("No connection", "Retry")
                .build(t, &self.combo, &rows, window, cx)
                .into_any_element(),
            Kind::Autocomplete => Autocomplete::new("list", "Rows")
                .build(t, &self.combo, &rows, window, cx)
                .into_any_element(),
            Kind::Command => command
                .build(t, &self.palette, &items, window, cx)
                .into_any_element(),
            Kind::Dialog => CommandDialog::new(command)
                .build(t, &self.palette, &items, window, cx)
                .into_any_element(),
        };
        div().p(px(20.)).w(px(280.)).child(content)
    }
}

struct App<'a> {
    view: Entity<View>,
    server: Served,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, kind: Kind, latency: u64) -> Self {
        let server = Served::default();
        server.borrow_mut().latency = latency;
        let shared = server.clone();
        let (view, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            let found = source(&shared, cx);
            let combo = cx.new(|cx| {
                let mut model = match kind {
                    Kind::Autocomplete => combobox::Model::free_text("", window, cx),
                    Kind::Combobox | Kind::Command | Kind::Dialog => {
                        combobox::Model::single(None, window, cx)
                    }
                };
                model.set_source(&found);
                model
            });
            cx.subscribe(&combo, |view: &mut View, combo, event, cx| {
                let chosen = combo.read(cx).chosen().join(",");
                view.log.push(format!("{event:?} {chosen}"));
            })
            .detach();
            let palette = cx.new(|cx| {
                let mut model = command::Model::new(window, cx);
                model.set_source(&found);
                model
            });
            cx.subscribe(&palette, |view: &mut View, _, event, _| {
                view.log.push(format!("{event:?}"));
            })
            .detach();
            View {
                kind,
                found,
                combo,
                palette,
                log: Vec::new(),
            }
        });
        cx.simulate_resize(size(px(500.), px(600.)));
        let mut app = Self { view, server, cx };
        let (combo, palette) = app.models();
        match kind {
            Kind::Dialog => {}
            Kind::Command => app
                .cx
                .update(|window, cx| palette.focus_handle(cx).focus(window, cx)),
            Kind::Combobox | Kind::Autocomplete => app
                .cx
                .update(|window, cx| combo.focus_handle(cx).focus(window, cx)),
        }
        app.wait(0);
        app
    }

    fn models(&self) -> (Entity<combobox::Model>, Entity<command::Model>) {
        self.view
            .read_with(self.cx, |v, _| (v.combo.clone(), v.palette.clone()))
    }

    fn wait(&mut self, millis: u64) {
        self.cx.run_until_parked();
        self.cx
            .executor()
            .advance_clock(Duration::from_millis(millis));
        self.cx.run_until_parked();
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn write(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.server.borrow_mut().asked)
    }

    fn lit(&self) -> String {
        let (combo, palette) = self.models();
        match self.view.read_with(self.cx, |v, _| v.kind) {
            Kind::Combobox | Kind::Autocomplete => {
                combo.read_with(self.cx, |m, _| m.highlight().unwrap_or_default().to_owned())
            }
            Kind::Command | Kind::Dialog => {
                palette.read_with(self.cx, |m, _| m.highlight().unwrap_or_default().to_owned())
            }
        }
    }

    fn notice(&self) -> Notice {
        self.view
            .read_with(self.cx, |v, cx| v.found.read(cx).notice())
    }

    fn draws(&mut self, selector: &'static str) -> bool {
        self.cx.debug_bounds(selector).is_some()
    }

    fn scroll(&mut self, to: f32) {
        let (combo, palette) = self.models();
        let at = match self.view.read_with(self.cx, |v, _| v.kind) {
            Kind::Combobox | Kind::Autocomplete => {
                combo.read_with(self.cx, |m, _| m.area().handle().bounds())
            }
            Kind::Command | Kind::Dialog => {
                palette.read_with(self.cx, |m, _| m.area().handle().bounds())
            }
        };
        self.cx.simulate_event(ScrollEvent {
            position: at.center(),
            delta: ScrollDelta::Pixels(point(px(0.), px(-to))),
            ..ScrollEvent::default()
        });
        self.cx.run_until_parked();
    }

    fn tree(&mut self) -> String {
        self.cx.simulate_accessibility_activation();
        self.cx.run_until_parked();
        self.cx
            .update(|window, _| window.debug_a11y_tree_json().unwrap_or_default())
    }
}

#[gpui::test]
fn a_fast_answer_opens_the_list_with_its_options_and_nothing_before(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Kind::Combobox, 100);
    assert_eq!(app.asked().len(), 0);
    app.keys("down");
    assert_eq!(app.asked(), ["#0"]);
    assert!(!app.draws("list:list"));
    app.wait(99);
    assert!(!app.draws("list:list"));
    app.wait(1);
    assert!(app.draws("list:option:Row 0"));
    assert!(!app.draws("loading"));
    assert_eq!(app.lit(), "Row 0");
}

#[gpui::test]
fn a_slow_answer_shows_and_announces_loading(cx: &mut TestAppContext) {
    for kind in [Kind::Combobox, Kind::Command] {
        let mut app = App::new(cx, kind, 1000);
        if kind == Kind::Combobox {
            app.keys("down");
        }
        app.wait(150);
        assert!(app.draws("loading"));
        let tree = app.tree();
        assert!(tree.contains("announcement") && tree.contains("Loading"));
        app.wait(850);
        assert!(app.draws("list:option:Row 0") && !app.draws("loading"));
        assert!(app.tree().contains("20 results"));
    }
}

#[gpui::test]
fn typing_waits_for_a_pause_and_drops_stale_answers(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Kind::Combobox, 100);
    app.keys("down");
    app.wait(100);
    app.asked();
    app.write("3");
    app.wait(200);
    app.write("9");
    assert_eq!(app.asked(), ["3#0"]);
    app.wait(150);
    assert_eq!(app.server.borrow().answered, 1, "the request was canceled");
    assert!(app.draws("list:option:Row 0"), "old options stay");
    app.wait(50);
    assert_eq!(app.asked(), ["39#0"]);
    app.wait(100);
    assert!(app.draws("list:option:Row 39") && !app.draws("list:option:Row 0"));
    app.keys("enter");
    let log = app.view.update(app.cx, |v, _| std::mem::take(&mut v.log));
    assert_eq!(log, ["Change Row 39"]);

    // The next time starts over, and never with the options of that search.
    app.keys("down");
    assert_eq!(app.asked(), ["#0"]);
    assert!(!app.draws("list:list"));
    app.wait(100);
    assert!(app.draws("list:option:Row 0"));
}

#[gpui::test]
fn an_empty_answer_says_so_and_the_message_holds_until_the_next(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Kind::Combobox, 10);
    app.keys("down");
    app.write("x");
    app.wait(210);
    assert!(app.draws("empty"));
    assert!(app.tree().contains("No matches"));
    app.write("y");
    app.wait(205);
    assert!(app.draws("empty"), "nothing flickers in between");

    let mut app = App::new(cx, Kind::Autocomplete, 10);
    app.write("x");
    app.wait(210);
    assert!(!app.draws("list:list"));
    assert!(app.tree().contains("No results"));
}

#[gpui::test]
fn the_end_loads_each_page_once(cx: &mut TestAppContext) {
    for kind in [Kind::Combobox, Kind::Command] {
        let mut app = App::new(cx, kind, 300);
        if kind == Kind::Combobox {
            app.keys("down");
        }
        app.wait(300);
        assert_eq!(app.asked(), ["#0"]);
        for _ in 0..15 {
            app.keys("down");
        }
        assert_eq!(app.asked().len(), 0);
        app.keys("down down down");
        assert_eq!(app.asked(), ["#1"]);
        app.scroll(5000.);
        app.wait(150);
        assert!(app.draws("loading"));
        assert_eq!(app.notice(), Notice::LoadingMore);
        app.wait(150);
        assert_eq!(app.lit(), "Row 18", "the highlight stays");
        app.scroll(5000.);
        app.wait(1000);
        assert_eq!(app.asked().len(), 0, "there is no third page");
        assert!(app.tree().contains("40 results"));
    }
}

#[gpui::test]
fn scrolling_to_the_end_loads_more_without_the_keyboard(cx: &mut TestAppContext) {
    for kind in [Kind::Combobox, Kind::Dialog] {
        let mut app = App::new(cx, kind, 10);
        let palette = app.models().1;
        match kind {
            Kind::Dialog => {
                assert_eq!(app.asked().len(), 0, "a closed palette asks for nothing");
                palette.update_in(app.cx, command::Model::open);
            }
            Kind::Combobox | Kind::Autocomplete | Kind::Command => app.keys("down"),
        }
        app.wait(10);
        app.wait(0);
        assert_eq!(app.asked(), ["#0"]);
        app.scroll(40.);
        assert_eq!(app.asked().len(), 0);
        app.scroll(5000.);
        app.wait(0);
        assert_eq!(app.asked(), ["#1"]);
        app.wait(10);
        assert!(app.draws("list:option:Row 39"));
    }
}

#[gpui::test]
fn a_failed_list_retries_from_the_keyboard_and_the_pointer(cx: &mut TestAppContext) {
    for kind in [Kind::Combobox, Kind::Command] {
        let mut app = App::new(cx, kind, 10);
        app.server.borrow_mut().fails = true;
        if kind == Kind::Combobox {
            app.keys("down");
        } else {
            // The palette asked when it was first drawn.
            app.wait(10);
            app.write("R");
            app.wait(200);
        }
        app.wait(10);
        app.asked();
        assert_eq!(app.notice(), Notice::Failed);
        assert_eq!(app.lit(), "leno:retry");
        assert!(!app.draws("list:option:Row 0"));
        assert!(app.tree().contains("No connection. Retry"));
        app.keys("enter");
        assert_eq!(app.asked().len(), 1);
        assert!(app.draws("loading"), "a retry answers at once");
        app.wait(10);
        assert_eq!(app.notice(), Notice::Failed);

        app.server.borrow_mut().fails = false;
        let at = app.cx.debug_bounds("list:option:leno:retry").unwrap();
        app.cx.simulate_click(at.center(), Modifiers::default());
        app.wait(10);
        assert_eq!(app.lit(), "Row 0");
        let log = app.view.read_with(app.cx, |v, _| v.log.clone());
        assert_eq!(log.len(), 0, "{log:?}");
    }
}

#[gpui::test]
fn a_failed_page_keeps_the_options_and_the_place(cx: &mut TestAppContext) {
    for kind in [Kind::Combobox, Kind::Command, Kind::Autocomplete] {
        let mut app = App::new(cx, kind, 10);
        match kind {
            Kind::Autocomplete => app.write("R"),
            Kind::Combobox | Kind::Command | Kind::Dialog => app.keys("down"),
        }
        app.wait(200);
        app.wait(10);
        app.server.borrow_mut().fails = true;
        app.scroll(5000.);
        app.wait(10);
        assert_eq!(app.notice(), Notice::FailedMore);
        app.asked();
        app.scroll(5000.);
        app.wait(1000);
        assert_eq!(app.asked().len(), 0, "nothing retries by itself");
        assert!(app.draws("list:option:leno:retry"));
        app.server.borrow_mut().fails = false;
        while app.lit() != "leno:retry" {
            app.keys("down");
        }
        app.keys("enter");
        assert_eq!(app.lit(), "Row 19");
        app.wait(10);
        assert_eq!(app.lit(), "Row 19");
        app.keys("down");
        assert_eq!(app.lit(), "Row 20");
    }
}

#[gpui::test]
fn closing_stops_what_is_loading(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Kind::Combobox, 100);
    app.keys("down");
    app.wait(50);
    app.keys("escape");
    app.wait(100);
    assert_eq!(app.server.borrow().answered, 0);

    let mut app = App::new(cx, Kind::Dialog, 100);
    let palette = app.models().1;
    palette.update_in(app.cx, command::Model::open);
    app.wait(50);
    app.keys("escape");
    app.wait(100);
    assert_eq!(app.server.borrow().answered, 0);
}
