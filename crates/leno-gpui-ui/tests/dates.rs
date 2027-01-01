#![cfg(test)]
//! DateInput and TimeInput.

use gpui::{
    Bounds, ClipboardItem, Context, Entity, Focusable, Modifiers, MouseButton, Pixels, Point,
    Render, Styled, TestAppContext, VisualTestContext, Window, div, point, prelude::*, px,
};
use leno_gpui_ui::{
    ButtonKind, ButtonSize, Controls, DateInput, Density, Editor, Input, TimeInput,
    date_input::{Date, Event, Format, Model, Piece, Time, Value},
    theme,
};

struct Page {
    due: Entity<Model>,
    at: Entity<Model>,
    stay: [Entity<Model>; 2],
    text: Entity<Editor>,
    disabled: bool,
    read_only: bool,
    hidden: bool,
    error: &'static str,
    density: Density,
    opened: usize,
    wide: f32,
    log: Vec<String>,
}

fn date(text: &str) -> Date {
    text.parse().unwrap()
}

impl Page {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut model = |format, value: Option<Value>, name: &'static str| {
            let model = cx.new(|cx| Model::new(format, value, window, cx));
            cx.subscribe(&model, move |page: &mut Self, model, event, cx| {
                if *event == Event::Change {
                    let value = model.read(cx).value().map(|value| value.to_string());
                    page.log
                        .push(format!("{name} {}", value.unwrap_or_default()));
                }
                cx.notify();
            })
            .detach();
            model
        };
        Self {
            due: model(Format::date(), Some(date("2026-11-02").into()), "due"),
            at: model(Format::time(), None, "at"),
            stay: [
                model(Format::iso_date(), None, "start"),
                model(Format::iso_date(), None, "end"),
            ],
            text: cx.new(|cx| Editor::new("x", window, cx)),
            disabled: false,
            read_only: false,
            hidden: false,
            error: "",
            density: Density::Regular,
            opened: 0,
            wide: 340.,
            log: Vec::new(),
        }
    }
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(false).with_density(self.density);
        let today = date("2026-10-16");
        let open = Controls::new(t).button_size(ButtonSize::Xs).button(
            "open",
            "Open",
            ButtonKind::Ghost,
            cx.listener(|page, _, _, cx| {
                page.opened += 1;
                cx.notify();
            }),
        );
        let open = open.debug_selector(|| "open".into());
        let due = DateInput::new("due", "Due", today)
            .min(date("2026-10-16"))
            .max(date("2026-12-31"))
            .unavailable(|date| date == "2026-12-25".parse().unwrap())
            .description("A working day")
            .error(self.error)
            .required(true)
            .disabled(self.disabled)
            .read_only(self.read_only)
            .clear("due-clear", "Clear due date")
            .trailing(open);
        let due = if self.hidden {
            div()
        } else {
            due.build(t, &self.due, window, cx)
        };
        let at = TimeInput::new("at", "At")
            .min(Time::new(9, 0, 0).unwrap())
            .build(t, &self.at, window, cx);
        let [start, end] = &self.stay;
        let stay = DateInput::new("stay", "Stay", today)
            .ends("Arrival", "Departure")
            .clear("stay-clear", "Clear stay")
            .build_range(t, start, end, window, cx);
        let text = Input::new("text", "Text").build(t, &self.text, window, cx);
        div()
            .p(px(20.))
            .w(px(self.wide))
            .flex()
            .flex_col()
            .gap(px(12.))
            .children([due, at, stay, text])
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

    fn model(&mut self, pick: impl FnOnce(&Page) -> &Entity<Model>) -> Entity<Model> {
        self.page.read_with(self.cx, |page, _| pick(page).clone())
    }

    fn focus(&mut self, model: &Entity<Model>) {
        self.cx
            .update(|window, cx| model.focus_handle(cx).focus(window, cx));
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
        let bounds = self.cx.debug_bounds(key);
        bounds.unwrap_or_else(|| panic!("{key} is missing"))
    }

    fn click(&mut self, key: &'static str) {
        let at = self.rect(key).center();
        self.click_at(at);
    }

    fn click_at(&mut self, at: Point<Pixels>) {
        self.cx
            .simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
        self.cx
            .simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn shown(&mut self, model: &Entity<Model>) -> String {
        let pieces = model.update_in(self.cx, |model, window, _| model.pieces(window));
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

    fn tree(&mut self) -> String {
        self.cx.simulate_accessibility_activation();
        self.cx.run_until_parked();
        self.cx
            .update(|window, _| window.debug_a11y_tree_json().unwrap())
    }
}

#[gpui::test]
fn a_field_sits_like_an_input_and_keeps_its_width(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    for density in [Density::Regular, Density::Compact] {
        app.set(|page| page.density = density);
        let (text, due) = (app.rect("text-field"), app.rect("due-field"));
        assert_eq!(text.size, due.size);
        assert_eq!(app.rect("stay-field").size, due.size);
    }
    let at = app.model(|page| &page.at);
    app.focus(&at);
    let places = |app: &mut App| ["at-hour", "at-minute", "at-period"].map(|key| app.rect(key));
    let empty = places(&mut app);
    app.write("1");
    assert_eq!(places(&mut app), empty);
    app.write("130");
    assert_eq!(places(&mut app), empty);
    app.write("p");
    assert_eq!(places(&mut app), empty);
    assert_eq!(app.shown(&at), "11:30 [PM]");
    assert_eq!(app.log(), ["at 23:30:00"]);
}

#[gpui::test]
fn a_press_on_the_label_or_the_box_reaches_a_part(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let due = app.model(|page| &page.due);
    app.click("due-label");
    assert_eq!(app.shown(&due), "[11]/02/2026");
    let year = app.rect("due-year");
    app.click_at(year.center() + point(px(40.), px(0.)));
    assert_eq!(app.shown(&due), "11/02/[2026]");
    app.click("due-day");
    assert_eq!(app.shown(&due), "11/[02]/2026");
}

#[gpui::test]
fn the_end_of_the_field_holds_a_button_of_the_app(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.click("open");
    assert_eq!(app.page.read_with(app.cx, |page, _| page.opened), 1);
    let due = app.model(|page| &page.due);
    assert_eq!(
        app.shown(&due),
        "11/02/2026",
        "a press there is not for a part"
    );
    let (open, clear) = (app.rect("open"), app.rect("due-clear"));
    let field = app.rect("due-field");
    assert!(clear.right() <= open.left() && open.right() <= field.right());
}

#[gpui::test]
fn clearing_empties_the_field_and_gives_it_focus(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let due = app.model(|page| &page.due);
    app.click("due-clear");
    assert_eq!(app.shown(&due), "[mm]/dd/yyyy");
    assert_eq!(app.log(), ["due "]);
    assert!(app.cx.debug_bounds("due-clear").is_none());
    app.write("3");
    assert!(app.cx.debug_bounds("due-clear").is_some());
    app.set(|page| page.read_only = true);
    assert!(app.cx.debug_bounds("due-clear").is_none());
}

#[gpui::test]
fn a_value_out_of_reach_explains_itself(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let (due, at) = (app.model(|page| &page.due), app.model(|page| &page.at));
    for (typed, error) in [
        ("10152026", "Enter 10/16/2026 or later."),
        ("01012027", "Enter 12/31/2026 or earlier."),
        ("12252026", "This date is not available."),
    ] {
        app.focus(&due);
        app.write(typed);
        app.focus(&at);
        let tree = app.tree();
        assert!(tree.contains(&format!("Required. Invalid: {error}")));
    }
    app.set(|page| page.error = "Ask first.");
    assert!(app.tree().contains("Invalid: Ask first."));
    app.write("8");
    app.focus(&due);
    assert!(app.tree().contains("Enter a full time."));
    app.keys("cmd-backspace ctrl-backspace");
    app.set(|page| page.error = "");
    assert!(app.tree().contains("Required. A working day"));
    app.focus(&at);
    app.write("800a");
    app.focus(&due);
    assert!(app.tree().contains("Enter 09:00 AM or later."));
}

#[gpui::test]
fn a_range_reads_as_one_control(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let start = app.model(|page| &page.stay[0]);
    let end = app.model(|page| &page.stay[1]);
    app.click("stay-label");
    app.write("2026110220261101");
    assert_eq!(app.shown(&start), "2026-11-02");
    assert_eq!(app.shown(&end), "2026-11-[01]");
    assert_eq!(app.log(), ["start 2026-11-02", "end 2026-11-01"]);
    let due = app.model(|page| &page.due);
    app.focus(&due);
    let tree = app.tree();
    for part in ["Arrival", "Departure", "Enter 2026-11-02 or later."] {
        assert!(tree.contains(part), "{part}");
    }
    app.click("stay-end-day");
    app.keys("right up");
    assert_eq!(app.shown(&end), "2026-11-[02]");
    app.keys("left left left");
    assert_eq!(app.shown(&start), "2026-11-[02]");
    app.click("stay-clear");
    assert_eq!(app.shown(&start), "[yyyy]-mm-dd");
    assert_eq!(app.shown(&end), "yyyy-mm-dd");
}

#[gpui::test]
fn a_disabled_or_removed_field_lets_go(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let due = app.model(|page| &page.due);
    app.click("due-day");
    app.set(|page| page.disabled = true);
    assert_eq!(app.shown(&due), "11/02/2026");
    app.click("due-day");
    app.click("due-label");
    assert_eq!(app.shown(&due), "11/02/2026");
    assert!(app.cx.debug_bounds("due-clear").is_none());
    app.set(|page| page.disabled = false);
    app.click("due-day");
    app.write("1");
    app.set(|page| page.hidden = true);
    assert_eq!(app.log(), ["due 2026-11-01"]);
}

#[gpui::test]
fn a_pasted_range_fills_both_ends_and_other_text_says_so(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let paste = |app: &mut App, text: &str| {
        app.cx
            .write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        app.keys("secondary-v");
    };
    let [start, end] = [
        app.model(|page| &page.stay[0]),
        app.model(|page| &page.stay[1]),
    ];
    for field in [&start, &end] {
        app.focus(field);
        paste(&mut app, "Nov 2 \u{2013} Nov 5, 2026");
        let (from, to) = (app.shown(&start), app.shown(&end));
        let plain = |text: String| text.replace(['[', ']'], "");
        assert_eq!(plain(from), "2026-11-02");
        assert_eq!(plain(to), "2026-11-05");
        app.keys("secondary-backspace");
    }
    // One field has no place for two dates.
    let due = app.model(|page| &page.due);
    app.focus(&due);
    paste(&mut app, "11/03/2026 - 11/04/2026");
    assert_eq!(app.shown(&due), "[11]/02/2026");
    assert!(app.tree().contains("The pasted text is not a date."));
    app.keys("up");
    assert!(!app.tree().contains("pasted text"));
}

#[gpui::test]
fn a_narrow_field_scrolls_to_the_part_with_focus(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.set(|page| page.wide = 190.);
    let start = app.model(|page| &page.stay[0]);
    app.focus(&start);
    app.write("2026110220261105");
    app.set(|_| {});
    let (field, clear) = (app.rect("stay-field"), app.rect("stay-clear"));
    let day = app.rect("stay-end-day");
    assert!(day.left() > field.left() && day.right() <= clear.left());
    app.keys("left left left left left");
    app.set(|_| {});
    let year = app.rect("stay-start-year");
    assert!(year.left() > field.left(), "{year:?} in {field:?}");
    app.keys("right right right right right");
    app.set(|_| {});
    let due = app.model(|page| &page.due);
    app.focus(&due);
    app.set(|_| {});
    let back = app.rect("stay-start-year");
    assert!(back.left() >= year.left(), "it goes back to the start");
}
