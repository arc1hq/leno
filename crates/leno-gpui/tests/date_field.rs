#![cfg(test)]
//! A start and an end drawn by hand, one under the other.

use gpui::{
    Bounds, ClipboardItem, Context, Entity, EntityInputHandler, Focusable, Modifiers, MouseButton,
    Pixels, Point, SharedString, TestAppContext, VisualTestContext, Window, div, point, prelude::*,
    px,
};
use leno_gpui::{
    Status,
    date_field::{Date, DateField, Event, Format, Piece, Problem, Rules, Value},
};

struct Page {
    start: Entity<DateField>,
    end: Entity<DateField>,
    status: Status,
    max: Option<Value>,
    paired: bool,
    hidden: bool,
    refuses: bool,
    log: Vec<String>,
}

fn day(text: &str) -> Value {
    Value::from(text.parse::<Date>().unwrap())
}

fn read(field: &DateField) -> String {
    field
        .value()
        .map_or_else(|| "none".to_owned(), |value| value.to_string())
}

impl Page {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let fields = [None, Some(day("2026-11-02"))].map(|value| {
            let field = cx.new(|cx| DateField::new(Format::date(), value, window, cx));
            cx.subscribe_in(
                &field,
                window,
                |page: &mut Page, field, event, window, cx| {
                    let name = if *field == page.start { "start" } else { "end" };
                    let text = match event {
                        Event::Change => format!("{name} {}", read(field.read(cx))),
                        Event::Focus(on) => format!("{name} focus {on}"),
                        Event::Submit => format!("{name} submit"),
                    };
                    page.log.push(text);
                    if page.refuses && *event == Event::Change {
                        field.update(cx, |field, cx| {
                            field.set(Some(day("2026-11-02")), window, cx);
                        });
                    }
                    cx.notify();
                },
            )
            .detach();
            field
        });
        let [start, end] = fields;
        Self {
            start,
            end,
            status: Status::Enabled,
            max: None,
            paired: true,
            hidden: false,
            refuses: false,
            log: Vec::new(),
        }
    }
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fields = [(&self.start, "start"), (&self.end, "end")];
        for (model, _) in fields {
            let rules = Rules {
                status: self.status,
                max: self.max,
                ..Rules::new("2026-10-16".parse().unwrap())
            };
            DateField::configure(model, rules, window, cx);
        }
        if self.paired {
            DateField::pair(&self.start, &self.end, cx);
        }
        let rows = fields.map(|(model, name)| {
            let pieces = model.read(cx).pieces(window);
            let pieces = pieces.into_iter().map(|piece| match piece {
                Piece::Text(text) => div().child(text).into_any_element(),
                Piece::Segment(segment) => {
                    let id = SharedString::from(format!("{name}-{}", segment.name));
                    let face = div()
                        .id(id.clone())
                        .debug_selector(|| id.to_string())
                        .w(px(40.))
                        .h(px(20.))
                        .child(segment.text.clone());
                    DateField::segment(model, &segment, face, cx).into_any_element()
                }
            });
            let group = div().id(name).aria_label(name).flex().gap(px(10.));
            DateField::control(model, group.children(pieces), true, "Wrong.", "", cx)
        });
        let models = [self.start.clone(), self.end.clone()];
        let rows = rows.into_iter().filter(|_| !self.hidden);
        let page = div().id("page").w(px(300.)).p(px(20.)).children(rows);
        DateField::beside(&models, page, window, cx)
    }
}

struct App<'a> {
    page: Entity<Page>,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        let (page, cx) = cx.add_window_view(Page::new);
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        Self { page, cx }
    }

    fn set(&mut self, change: impl FnOnce(&mut Page)) {
        self.page.update(self.cx, |page, cx| {
            change(page);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn start(&mut self) -> Entity<DateField> {
        self.page.read_with(self.cx, |page, _| page.start.clone())
    }

    fn end(&mut self) -> Entity<DateField> {
        self.page.read_with(self.cx, |page, _| page.end.clone())
    }

    fn with<R>(
        &mut self,
        field: &Entity<DateField>,
        run: impl FnOnce(&mut DateField, &mut Window, &mut Context<DateField>) -> R,
    ) -> R {
        let result = field.update_in(self.cx, run);
        self.cx.run_until_parked();
        result
    }

    fn focus(&mut self, field: &Entity<DateField>) {
        self.cx
            .update(|window, cx| field.focus_handle(cx).focus(window, cx));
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

    fn rect(&mut self, key: &'static str) -> Bounds<Pixels> {
        self.cx.debug_bounds(key).unwrap()
    }

    fn press(&mut self, at: Point<Pixels>) {
        self.cx
            .simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
        self.cx
            .simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn shown(&mut self, field: &Entity<DateField>) -> String {
        let pieces = field.update_in(self.cx, |field, window, _| field.pieces(window));
        let text = pieces.into_iter().map(|piece| match piece {
            Piece::Text(text) => text,
            Piece::Segment(segment) if segment.active => format!("[{}]", segment.text),
            Piece::Segment(segment) => segment.text,
        });
        text.collect()
    }

    fn log(&mut self) -> Vec<String> {
        self.page
            .update(self.cx, |page, _| std::mem::take(&mut page.log))
    }

    fn copied(&mut self) -> Option<String> {
        self.cx.read_from_clipboard().and_then(|item| item.text())
    }

    fn tree(&mut self) -> String {
        self.cx.simulate_accessibility_activation();
        self.cx.run_until_parked();
        self.cx
            .update(|window, _| window.debug_a11y_tree_json().unwrap())
    }
}

#[gpui::test]
fn typing_fills_the_parts_and_goes_on_into_the_end(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let (start, end) = (app.start(), app.end());
    assert_eq!(app.shown(&start), "mm/dd/yyyy");
    app.focus(&start);
    app.write("1");
    assert_eq!(app.shown(&start), "[1]/dd/yyyy");
    app.write("/5/2026");
    assert_eq!(app.shown(&start), "01/05/2026");
    assert_eq!(app.shown(&end), "[11]/02/2026");
    assert_eq!(
        app.log(),
        [
            "start focus true",
            "start 2026-01-05",
            "start focus false",
            "end focus true"
        ]
    );
    app.keys("left");
    assert_eq!(app.shown(&start), "01/05/[2026]");
    app.set(|page| page.paired = false);
    app.keys("right");
    assert_eq!(app.shown(&start), "01/05/[2026]", "a lone field ends here");
}

#[gpui::test]
fn keys_step_erase_and_submit(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let end = app.end();
    app.focus(&end);
    app.keys("up right end");
    assert_eq!(app.shown(&end), "12/[31]/2026");
    app.log();
    app.keys("backspace");
    assert_eq!(app.shown(&end), "12/[dd]/2026");
    app.keys("backspace");
    assert_eq!(app.shown(&end), "[12]/dd/2026");
    app.keys("right");
    app.write("3");
    app.keys("enter");
    assert_eq!(app.log(), ["end none", "end 2026-12-03", "end submit"]);
    app.keys("ctrl-backspace");
    assert_eq!(app.shown(&end), "mm/[dd]/yyyy");
}

#[gpui::test]
fn the_clipboard_takes_and_gives_a_whole_date(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let end = app.end();
    app.focus(&end);
    app.keys("right secondary-c");
    assert_eq!(app.copied().as_deref(), Some("11/02/2026"));
    app.cx
        .write_to_clipboard(ClipboardItem::new_string("2027-03-04".into()));
    app.keys("secondary-v");
    assert_eq!(app.shown(&end), "03/[04]/2027");
    app.cx
        .write_to_clipboard(ClipboardItem::new_string("soon".into()));
    app.keys("secondary-v");
    assert_eq!(app.shown(&end), "03/[04]/2027", "no date changes nothing");
    app.keys("secondary-x");
    assert_eq!(app.copied().as_deref(), Some("03/04/2027"));
    assert_eq!(app.shown(&end), "mm/[dd]/yyyy");
}

#[gpui::test]
fn a_press_lands_on_the_nearest_part(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let (start, end) = (app.start(), app.end());
    let at = app.rect("start-day").center();
    app.press(at);
    assert_eq!(app.shown(&start), "mm/[dd]/yyyy");
    let year = app.rect("end-year");
    app.press(year.center() + point(px(60.), px(15.)));
    assert_eq!(app.shown(&end), "11/02/[2026]");
    let day = app.rect("end-day");
    app.press(point(day.right() + px(2.), day.center().y));
    assert_eq!(app.shown(&end), "11/[02]/2026");
}

#[gpui::test]
fn an_input_method_composes_one_part_and_commits_once(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let (start, end) = (app.start(), app.end());
    app.focus(&end);
    app.with(&end, |field, window, cx| {
        let selected = field.selected_text_range(false, window, cx).unwrap();
        assert_eq!(selected.range, 0..2);
        field.replace_and_mark_text_in_range(None, "１", None, window, cx);
        assert_eq!(field.marked_text_range(window, cx), Some(0..1));
    });
    assert_eq!(app.shown(&end), "[１]/02/2026");
    app.keys("up");
    assert_eq!(app.shown(&end), "[１]/02/2026", "keys wait for it");
    app.with(&end, |field, window, cx| {
        field.replace_text_in_range(None, "１２", window, cx);
    });
    assert_eq!(app.shown(&end), "12/[02]/2026");
    app.with(&end, |field, window, cx| {
        field.replace_and_mark_text_in_range(None, "7", None, window, cx);
    });
    app.focus(&start);
    assert_eq!(app.shown(&end), "12/07/2026", "leaving keeps it");
    assert_eq!(app.shown(&start), "[mm]/dd/yyyy");
    app.with(&start, |field, window, cx| {
        field.replace_text_in_range(None, "2027-01-31", window, cx);
    });
    assert_eq!(app.shown(&start), "01/31/2027", "autofill sends it whole");
}

#[gpui::test]
fn an_error_waits_for_focus_to_leave_and_stays_until_it_is_right(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let (start, end) = (app.start(), app.end());
    app.set(|page| {
        page.max = Some(day("2026-11-10"));
        page.paired = false;
    });
    app.focus(&end);
    app.keys("right");
    app.write("15");
    let problem = |app: &mut App, field: &Entity<DateField>| {
        field.read_with(app.cx, |field, _| field.problem())
    };
    assert_eq!(problem(&mut app, &end), None);
    app.focus(&start);
    assert_eq!(problem(&mut app, &end), Some(Problem::AfterMax));
    app.write("2");
    assert_eq!(problem(&mut app, &start), None);
    app.focus(&end);
    app.keys("up");
    assert_eq!(problem(&mut app, &end), Some(Problem::AfterMax));
    assert_eq!(problem(&mut app, &start), Some(Problem::Partial));
    app.keys("right");
    app.write("1");
    assert_eq!(problem(&mut app, &end), Some(Problem::AfterMax));
    app.write("/");
    app.keys("left left");
    app.write("10");
    app.keys("left");
    app.write("05");
    assert_eq!(problem(&mut app, &end), None);
}

#[gpui::test]
fn a_refused_change_goes_back(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let end = app.end();
    app.set(|page| page.refuses = true);
    app.focus(&end);
    app.keys("right up");
    assert_eq!(app.shown(&end), "11/[02]/2026");
}

#[gpui::test]
fn a_locked_field_shows_its_parts_and_a_disabled_one_takes_no_focus(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let end = app.end();
    app.set(|page| page.status = Status::ReadOnly);
    app.focus(&end);
    app.keys("up right backspace secondary-c secondary-x");
    app.write("5");
    assert_eq!(app.shown(&end), "11/[02]/2026");
    assert_eq!(app.copied().as_deref(), Some("11/02/2026"));
    assert!(app.tree().contains("Read only. Required."));
    app.log();
    app.set(|page| page.status = Status::Disabled);
    assert_eq!(app.shown(&end), "11/02/2026", "disabling takes focus away");
    assert_eq!(app.log(), ["end focus false"]);
    let at = app.rect("end-day").center();
    app.press(at);
    app.cx.update(Window::focus_next);
    app.cx.run_until_parked();
    assert_eq!(app.shown(&end), "11/02/2026");
}

#[gpui::test]
fn focus_moves_on_when_its_part_goes_away(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let end = app.end();
    app.with(&end, |field, window, cx| {
        field.set_format(Format::date_time(), window, cx);
    });
    app.focus(&end);
    app.keys("right right right right");
    assert_eq!(app.shown(&end), "11/02/2026, 12:[00] AM");
    app.with(&end, |field, window, cx| {
        field.set_format(Format::iso_date(), window, cx);
    });
    assert_eq!(app.shown(&end), "[2026]-11-02");
    app.log();
    app.write("1");
    app.set(|page| page.hidden = true);
    assert_eq!(
        app.log(),
        ["end 2001-11-02", "end focus false"],
        "a field that is gone settles"
    );
}

#[gpui::test]
fn every_part_is_a_named_spin_button_in_a_named_group(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let start = app.start();
    app.focus(&start);
    let tree = app.tree();
    for part in [
        "\"Group\"",
        "\"SpinButton\"",
        "\"month\"",
        "\"day\"",
        "\"year\"",
        "November",
        "\"empty\"",
        "numeric_value",
        "max_numeric_value",
        "Increment",
        "Required. Invalid: Wrong.",
    ] {
        assert!(tree.contains(part), "{part} is missing in {tree}");
    }
}
