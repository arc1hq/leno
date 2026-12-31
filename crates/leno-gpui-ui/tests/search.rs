#![cfg(test)]
//! Combobox, Autocomplete and Command over a list longer than its height.

use gpui::{
    Bounds, Context, Entity, EntityInputHandler, Focusable, KeyDownEvent, KeyUpEvent, Keystroke,
    Modifiers, MouseMoveEvent, Pixels, Point, Render, TestAppContext, VisualTestContext, Window,
    div, point, prelude::*, px, size,
};
use leno_gpui_ui::{
    Autocomplete, Combobox, Command, CommandDialog, Editor, Panel, Popup,
    combobox::{self, Item, Matching, Row},
    command, theme,
};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Combobox,
    Autocomplete,
    Command,
    Dialog,
}

#[derive(Clone)]
struct Entry {
    key: String,
    label: String,
    enabled: bool,
    group: usize,
}

struct Page {
    kind: Kind,
    entries: Vec<Entry>,
    combo: Entity<combobox::Model>,
    palette: Entity<command::Model>,
    outer: Option<Popup>,
    log: Vec<String>,
    disabled: bool,
}

const GROUPS: [&str; 3] = ["First", "Second", "Third"];

/// Three groups of twenty, and a last row that nothing else starts like.
fn entries() -> Vec<Entry> {
    (0..60)
        .map(|at| Entry {
            key: format!("r{at}"),
            label: if at == 59 {
                "Zebra".into()
            } else {
                format!("Row {at}")
            },
            enabled: at != 1,
            group: at / 20,
        })
        .collect()
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(false).with_motion_scale(0.);
        let mut rows = Vec::new();
        let mut items = Vec::new();
        let mut group = None;
        for entry in &self.entries {
            if group != Some(entry.group) {
                group = Some(entry.group);
                rows.push(Row::Label(entry.group));
            }
            rows.push(Row::Item(
                Item::new(entry.key.clone(), &entry.label)
                    .enabled(entry.enabled)
                    .group(entry.group),
            ));
            items.push(
                command::Item::new(entry.key.clone(), entry.label.clone())
                    .enabled(entry.enabled)
                    .group(entry.group),
            );
        }
        let combo = |window: &mut Window, cx: &mut gpui::App| {
            Combobox::new("list", "Rows")
                .groups(&GROUPS)
                .clear("Clear rows")
                .disabled(self.disabled)
                .build(t, &self.combo, &rows, window, cx)
        };
        let content = match (self.kind, &self.outer) {
            (Kind::Combobox, Some(popup)) => {
                let field = combo(window, cx);
                Panel::new(t, "Open", "Rows", "Pick one.", "Close")
                    .content(field)
                    .build(popup, window, cx)
                    .into_any_element()
            }
            (Kind::Combobox, None) => combo(window, cx).into_any_element(),
            (Kind::Autocomplete, outer) => {
                let field = Autocomplete::new("list", "Rows")
                    .groups(&GROUPS)
                    .clear("Clear text")
                    .build(t, &self.combo, &rows, window, cx);
                match outer {
                    Some(popup) => Panel::new(t, "Open", "Rows", "Type one.", "Close")
                        .content(field)
                        .build(popup, window, cx)
                        .into_any_element(),
                    None => field.into_any_element(),
                }
            }
            (Kind::Command, _) => Command::new("list", "Rows")
                .groups(&GROUPS)
                .build(t, &self.palette, &items, window, cx)
                .into_any_element(),
            (Kind::Dialog, _) => CommandDialog::new(Command::new("list", "Rows").groups(&GROUPS))
                .build(t, &self.palette, &items, window, cx)
                .into_any_element(),
        };
        div().p(px(20.)).w(px(280.)).child(content)
    }
}

struct App<'a> {
    page: Entity<Page>,
    combo: Entity<combobox::Model>,
    palette: Entity<command::Model>,
    kind: Kind,
    cx: &'a mut VisualTestContext,
}

fn name(key: String) -> &'static str {
    Box::leak(key.into_boxed_str())
}

fn key_down(key: &'static str, is_held: bool) -> KeyDownEvent {
    KeyDownEvent {
        keystroke: Keystroke::parse(key).unwrap_or_default(),
        is_held,
        prefer_character_input: false,
    }
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, kind: Kind) -> Self {
        Self::with(cx, kind, |window, cx| match kind {
            Kind::Autocomplete => combobox::Model::free_text("", window, cx),
            Kind::Combobox | Kind::Command | Kind::Dialog => {
                combobox::Model::single(None, window, cx)
            }
        })
    }

    fn with(
        cx: &'a mut TestAppContext,
        kind: Kind,
        model: impl FnOnce(&mut Window, &mut Context<combobox::Model>) -> combobox::Model,
    ) -> Self {
        let (page, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            let combo = cx.new(|cx| model(window, cx));
            cx.subscribe(&combo, |page: &mut Page, combo, event, cx| {
                let combo = combo.read(cx);
                let value = format!("{event:?} {} {:?}", combo.chosen().join(","), combo.text());
                page.log.push(value);
                cx.notify();
            })
            .detach();
            let palette = cx.new(|cx| command::Model::new(window, cx));
            cx.subscribe(&palette, |page: &mut Page, _, event, cx| {
                page.log.push(match event {
                    command::Event::Run(key) => format!("run {key}"),
                    command::Event::Back => "back".into(),
                });
                cx.notify();
            })
            .detach();
            Page {
                kind,
                entries: entries(),
                combo,
                palette,
                outer: None,
                log: Vec::new(),
                disabled: false,
            }
        });
        cx.simulate_resize(size(px(500.), px(600.)));
        let (combo, palette) =
            page.read_with(cx, |page, _| (page.combo.clone(), page.palette.clone()));
        let mut app = Self {
            page,
            combo,
            palette,
            kind,
            cx,
        };
        match kind {
            Kind::Dialog => app.palette.update_in(app.cx, command::Model::open),
            Kind::Command => app.focus(&app.palette.clone()),
            Kind::Combobox | Kind::Autocomplete => app.focus(&app.combo.clone()),
        }
        app.settle();
        app
    }

    fn focus<T: Focusable>(&mut self, model: &Entity<T>) {
        self.cx
            .update(|window, cx| model.focus_handle(cx).focus(window, cx));
        self.settle();
    }

    fn settle(&mut self) {
        self.cx.run_until_parked();
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.settle();
    }

    fn times(&mut self, key: &str, count: usize) {
        for _ in 0..count {
            self.keys(key);
        }
    }

    fn write(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.settle();
    }

    fn set(&mut self, change: impl FnOnce(&mut Page)) {
        self.page.update(self.cx, |page, cx| {
            change(page);
            cx.notify();
        });
        self.settle();
    }

    fn log(&mut self) -> Vec<String> {
        self.page
            .update(self.cx, |page, _| std::mem::take(&mut page.log))
    }

    fn highlight(&self) -> Option<String> {
        match self.kind {
            Kind::Combobox | Kind::Autocomplete => self
                .combo
                .read_with(self.cx, |m, _| m.highlight().map(str::to_owned)),
            Kind::Command | Kind::Dialog => self
                .palette
                .read_with(self.cx, |m, _| m.highlight().map(str::to_owned)),
        }
    }

    fn lit(&self) -> String {
        self.highlight().unwrap_or_default()
    }

    fn view(&self) -> Bounds<Pixels> {
        match self.kind {
            Kind::Combobox | Kind::Autocomplete => self
                .combo
                .read_with(self.cx, |m, _| m.area().handle().bounds()),
            Kind::Command | Kind::Dialog => self
                .palette
                .read_with(self.cx, |m, _| m.area().handle().bounds()),
        }
    }

    fn offset(&self) -> f32 {
        let handle = match self.kind {
            Kind::Combobox | Kind::Autocomplete => self
                .combo
                .read_with(self.cx, |m, _| m.area().handle().clone()),
            Kind::Command | Kind::Dialog => self
                .palette
                .read_with(self.cx, |m, _| m.area().handle().clone()),
        };
        -handle.offset().y.as_f32()
    }

    fn row(&mut self, key: &str) -> Bounds<Pixels> {
        let bounds = self.cx.debug_bounds(name(format!("list:option:{key}")));
        assert!(bounds.is_some(), "{key} is not drawn");
        bounds.unwrap_or_default()
    }

    /// Every edge of the lit row is inside the view.
    fn sees(&mut self, key: &str) -> bool {
        let (row, view) = (self.row(key), self.view());
        row.top() >= view.top() - px(0.5) && row.bottom() <= view.bottom() + px(0.5)
    }

    fn shows_lit(&mut self, from: &str) {
        let key = self.lit();
        assert!(!key.is_empty(), "nothing is lit after {from}");
        assert!(self.sees(&key), "{key} is out of view after {from}");
    }

    fn hover(&mut self, at: Point<Pixels>) {
        self.cx.simulate_mouse_move(at, None, Modifiers::default());
        self.settle();
    }

    fn click(&mut self, at: Point<Pixels>) {
        self.cx.simulate_click(at, Modifiers::default());
        self.settle();
    }

    fn is_open(&self) -> bool {
        self.combo.read_with(self.cx, |m, _| m.is_open())
    }

    fn tree(&mut self) -> String {
        self.cx.simulate_accessibility_activation();
        self.settle();
        self.cx
            .update(|window, _| window.debug_a11y_tree_json().unwrap_or_default())
    }

    fn compose(&mut self, text: &str) {
        let (text, editor) = (text.to_owned(), self.editor());
        editor.update_in(self.cx, |editor, window, cx| {
            editor.replace_and_mark_text_in_range(None, &text, None, window, cx);
        });
        self.settle();
    }

    fn commit(&mut self, text: &str) {
        let (text, editor) = (text.to_owned(), self.editor());
        editor.update_in(self.cx, |editor, window, cx| {
            editor.replace_text_in_range(None, &text, window, cx);
        });
        self.settle();
    }

    fn editor(&self) -> Entity<Editor> {
        match self.kind {
            Kind::Combobox | Kind::Autocomplete => {
                self.combo.read_with(self.cx, |m, _| m.editor().clone())
            }
            Kind::Command | Kind::Dialog => {
                self.palette.read_with(self.cx, |m, _| m.editor().clone())
            }
        }
    }

    fn hold(&mut self, key: &'static str, count: usize) {
        for at in 0..count {
            let keystroke = Keystroke::parse(key).unwrap_or_default();
            self.cx.simulate_event(KeyDownEvent {
                keystroke,
                is_held: at > 0,
                prefer_character_input: false,
            });
            self.settle();
        }
    }
}

const LISTS: [Kind; 2] = [Kind::Combobox, Kind::Command];

#[gpui::test]
fn typing_goes_back_to_the_top_and_lights_the_best_match(cx: &mut TestAppContext) {
    for kind in LISTS {
        let mut app = App::new(cx, kind);
        app.times("down", 30);
        assert!(app.offset() > 100., "the list did not scroll");
        app.write("row");
        assert_eq!((app.offset(), app.lit().as_str()), (0., "r0"));
        app.shows_lit("typing");
        app.times("down", 30);
        app.keys("backspace backspace backspace");
        assert_eq!(app.offset(), 0.);
        app.write("z");
        assert_eq!(app.lit(), "r59");
        app.shows_lit("a match from the end of the list");
        let heading = app.view().top() + px(28.);
        assert!(
            app.row("r59").top() <= heading + px(8.),
            "not the first row"
        );
    }
}

#[gpui::test]
fn results_that_shrink_and_grow_leave_no_stale_offset(cx: &mut TestAppContext) {
    for kind in LISTS {
        let mut app = App::new(cx, kind);
        app.times("up", 2);
        assert!(app.offset() > 500.);
        app.write("zebra");
        assert_eq!(app.offset(), 0.);
        assert!(app.sees("r59"));
        app.times("backspace", 5);
        assert_eq!(app.offset(), 0.);
        assert!(app.sees("r0"));
        // Without matches there is nothing to scroll, and nothing to run.
        app.write("qq");
        assert!(app.cx.debug_bounds("empty").is_some());
        app.log();
        if kind == Kind::Command {
            app.keys("enter");
            assert_eq!(app.log(), [""; 0]);
        }
    }
}

#[gpui::test]
fn arrows_keep_the_lit_row_in_view_with_its_heading(cx: &mut TestAppContext) {
    for kind in LISTS {
        let mut app = App::new(cx, kind);
        if kind == Kind::Combobox {
            app.keys("down");
        }
        for step in 0..70 {
            app.keys("down");
            app.shows_lit(&format!("down {step}"));
        }
        for step in 0..80 {
            app.keys("up");
            app.shows_lit(&format!("up {step}"));
            let lit = app.lit();
            if lit == "r20" || lit == "r40" {
                let above = app.row(&lit).top() - app.view().top();
                assert!(above >= px(20.), "the heading over {lit} is hidden");
            }
            if lit == "r0" {
                assert_eq!(app.offset(), 0.);
            }
        }
    }
}

#[gpui::test]
fn the_ends_wrap_and_scroll(cx: &mut TestAppContext) {
    for kind in LISTS {
        let mut app = App::new(cx, kind);
        if kind == Kind::Combobox {
            app.keys("down");
        }
        app.keys("up");
        assert_eq!(app.lit(), "r59");
        app.shows_lit("wrapping up");
        app.keys("down");
        assert_eq!((app.lit().as_str(), app.offset()), ("r0", 0.));
    }
}

#[gpui::test]
fn a_resting_pointer_never_moves_the_highlight(cx: &mut TestAppContext) {
    for kind in LISTS {
        let mut app = App::new(cx, Kind::Combobox);
        app.keys("down");
        let rest = app.row("r5").center();
        app.keys("escape");
        app.hover(rest);
        app.kind = kind;
        app.set(|page| page.kind = kind);
        let again = MouseMoveEvent {
            position: rest,
            pressed_button: None,
            modifiers: Modifiers::default(),
        };
        if kind == Kind::Combobox {
            app.focus(&app.combo.clone());
            app.keys("down");
        } else {
            app.focus(&app.palette.clone());
        }
        app.cx.simulate_event(again.clone());
        app.settle();
        assert_eq!(app.lit(), "r0", "opened under the pointer");
        app.write("row");
        app.cx.simulate_event(again.clone());
        app.settle();
        assert_eq!(app.lit(), "r0", "rows moved by typing");
        app.times("down", 24);
        let lit = app.lit();
        app.cx.simulate_event(again);
        app.settle();
        assert_eq!(app.lit(), lit, "rows scrolled by the keyboard");
        let offset = app.offset();
        app.hover(rest + point(px(3.), px(1.)));
        let under = app.lit();
        assert!(
            app.row(&under).contains(&rest),
            "real movement lit {under}, not the row at {rest:?}"
        );
        assert_eq!(app.offset(), offset, "the pointer never scrolls");
        app.shows_lit("pointing");
    }
}

#[gpui::test]
fn opening_shows_a_choice_far_down(cx: &mut TestAppContext) {
    let mut app = App::with(cx, Kind::Combobox, |window, cx| {
        combobox::Model::single(Some("r45".into()), window, cx)
    });
    for _ in 0..2 {
        app.keys("down");
        assert_eq!(app.lit(), "r45");
        app.shows_lit("opening");
        assert!(app.offset() > 500.);
        app.keys("up up up up up");
        assert_eq!(app.lit(), "r40");
        app.keys("escape");
    }
}

#[gpui::test]
fn composing_keeps_every_key_and_holds_the_filter(cx: &mut TestAppContext) {
    for kind in [Kind::Combobox, Kind::Command, Kind::Dialog] {
        let mut app = App::new(cx, kind);
        app.keys("down");
        let lit = app.lit();
        app.log();
        app.compose("ze");
        app.keys("down enter backspace escape");
        assert_eq!(app.lit(), lit);
        assert!(app.log().is_empty(), "a key reached the list");
        match kind {
            Kind::Combobox | Kind::Autocomplete => assert!(app.is_open()),
            Kind::Dialog => assert!(app.palette.read_with(app.cx, |m, _| m.is_open())),
            Kind::Command => {}
        }
        app.commit("zebra");
        assert_eq!(app.lit(), "r59", "the finished text filters");
    }
}

#[gpui::test]
fn arrows_repeat_while_return_acts_once(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Kind::Command);
    app.hold("down", 6);
    assert_eq!(app.lit(), "r7", "a disabled row was skipped");
    app.hold("enter", 4);
    assert_eq!(app.log(), ["run r7"]);
    let mut app = App::with(cx, Kind::Combobox, |window, cx| {
        combobox::Model::multiple(Vec::new(), window, cx)
    });
    app.keys("down");
    app.hold("enter", 4);
    assert_eq!(app.log(), ["Change r0 \"\""]);
}

#[gpui::test]
fn control_n_and_p_and_alt_arrows_move(cx: &mut TestAppContext) {
    for kind in LISTS {
        let mut app = App::new(cx, kind);
        if kind == Kind::Combobox {
            app.keys("ctrl-n");
        }
        app.keys("ctrl-n ctrl-n");
        assert_eq!(app.lit(), "r3");
        app.keys("ctrl-p");
        assert_eq!(app.lit(), "r2");
        app.keys("alt-down");
        assert_eq!(app.lit(), "r20");
        app.shows_lit("alt-down");
        app.keys("alt-down alt-up");
        assert_eq!(app.lit(), "r20");
    }
}

#[gpui::test]
fn late_rows_keep_a_highlight_that_was_moved(cx: &mut TestAppContext) {
    for kind in LISTS {
        let mut app = App::new(cx, kind);
        app.combo
            .update(app.cx, |m, _| m.set_matching(Matching::External));
        app.palette
            .update(app.cx, |m, _| m.set_matching(Matching::External));
        app.set(|page| page.entries.clear());
        if kind == Kind::Combobox {
            app.keys("down");
        }
        app.keys("enter");
        assert!(app.log().is_empty(), "Return ran nothing");
        if kind == Kind::Combobox {
            app.keys("down");
        }
        app.set(|page| page.entries = entries().split_off(10));
        assert_eq!(app.lit(), "r10");
        app.set(|page| page.entries = entries());
        assert_eq!(app.lit(), "r0", "an untouched highlight stays first");
        app.keys("down down");
        app.set(|page| page.entries = entries().split_off(2));
        assert_eq!(app.lit(), "r3");
        app.set(|page| page.entries = entries().split_off(30));
        assert_eq!(app.lit(), "r30");
        app.shows_lit("the row went away");
        // Rows from a server are drawn as given.
        app.write("nothing like them");
        assert_eq!(app.lit(), "r30");
    }
}

#[gpui::test]
fn a_press_picks_without_taking_focus(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Kind::Combobox);
    app.keys("down");
    let at = app.row("r4").center();
    app.click(at);
    assert_eq!(app.log(), ["Change r4 \"Row 4\""]);
    let combo = app.combo.clone();
    let focused = |app: &mut App<'_>| {
        app.cx
            .update(|window, cx| combo.focus_handle(cx).is_focused(window))
    };
    assert!(focused(&mut app) && !app.is_open());
    // The old label is selected, so typing replaces it.
    let field = app.cx.debug_bounds("list-field").unwrap_or_default();
    app.click(point(field.left() + px(60.), field.center().y));
    assert!(app.is_open());
    app.write("z");
    let text = app.combo.read_with(app.cx, |m, _| m.text().to_owned());
    assert_eq!((text.as_str(), app.lit().as_str()), ("z", "r59"));
    let mut app = App::new(cx, Kind::Command);
    let at = app.row("r4").center();
    app.click(at);
    assert_eq!(app.log(), ["run r4"]);
    app.write("z");
    assert_eq!(app.lit(), "r59");
}

#[gpui::test]
fn disabled_matches_are_drawn_and_never_lit(cx: &mut TestAppContext) {
    for kind in LISTS {
        let mut app = App::new(cx, kind);
        app.write("row 1");
        let row = app.row("r1");
        assert_ne!(app.lit(), "r1");
        let lit = app.lit();
        app.hover(row.center());
        assert_eq!(app.lit(), lit);
        app.log();
        app.click(row.center());
        assert_eq!(app.log(), [""; 0]);
        app.set(|page| page.entries.retain(|entry| entry.key == "r1"));
        assert_eq!(app.highlight(), None);
        app.keys("down");
        assert_eq!(app.highlight(), None);
        if kind == Kind::Command {
            app.keys("enter");
            assert_eq!(app.log(), [""; 0]);
        }
    }
}

#[gpui::test]
fn escape_closes_the_list_before_the_panel_around_it(cx: &mut TestAppContext) {
    for kind in [Popup::dialog, Popup::popover] {
        let mut app = App::new(cx, Kind::Combobox);
        let popup = app.cx.update(|_, cx| kind("outer", cx));
        app.set(|page| page.outer = Some(popup.clone()));
        app.cx.update(|window, cx| popup.open(window, cx));
        app.settle();
        app.focus(&app.combo.clone());
        app.keys("down");
        assert!(app.is_open() && popup.is_open());
        // A press on the list is not outside the panel.
        let row = app.row("r2").center();
        app.click(row);
        assert_eq!(app.log(), ["Change r2 \"Row 2\""]);
        assert!(popup.is_open());
        app.keys("down escape");
        assert!(!app.is_open() && popup.is_open());
        app.keys("escape");
        assert!(!popup.is_open());
    }
}

#[gpui::test]
fn escape_on_a_chip_closes_the_list_before_the_panel(cx: &mut TestAppContext) {
    let mut app = App::with(cx, Kind::Combobox, |window, cx| {
        combobox::Model::multiple(vec!["r2".into()], window, cx)
    });
    let popup = app.cx.update(|_, cx| Popup::dialog("outer", cx));
    app.set(|page| page.outer = Some(popup.clone()));
    app.cx.update(|window, cx| popup.open(window, cx));
    app.settle();
    app.focus(&app.combo.clone());
    app.keys("down left");
    let chip = |app: &mut App<'_>| {
        let combo = app.combo.clone();
        app.cx
            .update(|window, cx| combo.read(cx).focused_chip(window))
    };
    assert_eq!(chip(&mut app), Some(0));
    assert!(app.is_open());
    app.keys("escape");
    assert!(!app.is_open() && popup.is_open());
    app.keys("escape");
    assert!(!popup.is_open());
}

#[gpui::test]
fn a_held_key_acts_once_on_chips_and_layers(cx: &mut TestAppContext) {
    // On a Mac a key that the input method hands back says it is not held.
    let mac = cx.update(|cx| cx.platform_info().is_mac());
    for says_held in [true, false].into_iter().take(1 + usize::from(mac)) {
        let mut app = App::with(cx, Kind::Combobox, |window, cx| {
            combobox::Model::multiple(vec!["r2".into(), "r3".into()], window, cx)
        });
        let popup = app.cx.update(|_, cx| Popup::dialog("outer", cx));
        app.set(|page| page.outer = Some(popup.clone()));
        app.cx.update(|window, cx| popup.open(window, cx));
        app.settle();
        app.focus(&app.combo.clone());
        app.write("ab");
        let hold = |app: &mut App<'_>, key: &'static str| {
            for at in 0..8 {
                app.cx.simulate_event(key_down(key, says_held && at > 0));
                let step = std::time::Duration::from_millis(50);
                app.cx.executor().advance_clock(step);
                app.settle();
            }
            let keystroke = Keystroke::parse(key).unwrap_or_default();
            app.cx.simulate_event(KeyUpEvent { keystroke });
        };
        hold(&mut app, "backspace");
        let count = |app: &App<'_>| app.combo.read_with(app.cx, |m, _| m.chosen().len());
        assert_eq!(app.combo.read_with(app.cx, |m, _| m.text().len()), 0);
        assert_eq!(count(&app), 2);
        app.keys("backspace");
        assert_eq!(count(&app), 1);
        app.keys("down");
        assert!(app.is_open());
        hold(&mut app, "escape");
        assert!(!app.is_open() && popup.is_open(), "{says_held}");
        app.keys("escape");
        assert!(!popup.is_open());
    }
}

#[gpui::test]
fn suggestions_with_nothing_to_draw_take_no_keys(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Kind::Autocomplete);
    let popup = app.cx.update(|_, cx| Popup::dialog("outer", cx));
    app.set(|page| page.outer = Some(popup.clone()));
    app.cx.update(|window, cx| popup.open(window, cx));
    app.settle();
    app.focus(&app.combo.clone());
    app.write("ro");
    let field = |tree: &str| {
        let nodes = tree.split("\"accesskit_id\"");
        let mut nodes = nodes.filter(|node| node.contains("EditableComboBox"));
        nodes.next().unwrap_or_default().to_owned()
    };
    assert!(field(&app.tree()).contains("\"expanded\": true"));
    app.write("qq");
    assert!(app.cx.debug_bounds("list:list").is_none());
    assert!(!field(&app.tree()).contains("\"expanded\": true"));
    app.keys("escape");
    assert!(!app.is_open() && !popup.is_open());
}

#[gpui::test]
fn backspace_works_after_one_with_command(cx: &mut TestAppContext) {
    // Only a Mac sends such keys.
    if !cx.update(|cx| cx.platform_info().is_mac()) {
        return;
    }
    let mut app = App::with(cx, Kind::Combobox, |window, cx| {
        combobox::Model::multiple(vec!["r2".into(), "r3".into()], window, cx)
    });
    app.write("zz");
    app.keys("cmd-backspace");
    assert_eq!(app.combo.read_with(app.cx, |m, _| m.text().len()), 0);
    // A Mac sends no key-up for a key pressed with Command.
    let step = std::time::Duration::from_millis(200);
    app.cx.executor().advance_clock(step);
    app.keys("backspace");
    assert_eq!(app.combo.read_with(app.cx, |m, _| m.chosen().len()), 1);
}

#[gpui::test]
fn a_list_that_is_no_longer_drawn_covers_nothing(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Kind::Autocomplete);
    let popup = app.cx.update(|_, cx| Popup::popover("outer", cx));
    app.set(|page| page.outer = Some(popup.clone()));
    app.cx.update(|window, cx| popup.open(window, cx));
    app.settle();
    app.focus(&app.combo.clone());
    app.write("ro");
    let list = app.cx.debug_bounds("list:list").unwrap_or_default();
    let at = point(list.center().x, list.bottom() - px(6.));
    app.write("qq");
    assert!(app.is_open() && app.cx.debug_bounds("list:list").is_none());
    app.click(at);
    assert!(!app.is_open() && !popup.is_open());
}

#[gpui::test]
fn clearing_and_replacing_free_text(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Kind::Autocomplete);
    let text = |app: &App<'_>| app.combo.read_with(app.cx, |m, _| m.text().to_owned());
    app.write("ro");
    app.log();
    let clear = app.cx.debug_bounds("list-clear").unwrap_or_default();
    app.click(clear.center());
    assert_eq!(text(&app), "");
    assert_eq!(app.log().first().map(String::as_str), Some("Change  \"\""));
    app.write("ro");
    app.log();
    app.combo
        .update_in(app.cx, |m, window, cx| m.set_text("New", window, cx));
    app.settle();
    assert_eq!((text(&app).as_str(), app.is_open()), ("New", false));
    let drawn = app
        .combo
        .read_with(app.cx, |m, cx| m.editor().read(cx).text().to_owned());
    assert_eq!(drawn, "New");
    assert!(app.log().is_empty(), "the app already knows");
    app.write(" one ");
    app.keys("enter");
    let commits = app
        .log()
        .into_iter()
        .filter(|line| line.starts_with("Commit"));
    assert_eq!(commits.collect::<Vec<_>>(), ["Commit  \"New one\""]);
}

#[gpui::test]
fn picking_the_chosen_option_again_changes_nothing(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Kind::Combobox);
    app.keys("down enter");
    assert_eq!(app.log(), ["Change r0 \"Row 0\""]);
    app.keys("down enter");
    assert!(!app.is_open() && app.log().is_empty());
}

/// The option under the field that names the lit row.
fn active(tree: &str) -> Option<&str> {
    tree.split("\"accesskit_id\"")
        .find(|node| node.contains("ListBoxOption") && node.contains("\"synthetic\": true"))
}

#[gpui::test]
fn assistive_technology_hears_the_state_and_the_lit_row(cx: &mut TestAppContext) {
    for kind in LISTS {
        let mut app = App::new(cx, kind);
        app.keys("down down down");
        for _ in 0..12 {
            app.keys("down");
            let label = format!("\"Row {}\"", app.lit().trim_start_matches('r'));
            let tree = app.tree();
            assert!(tree.contains("EditableComboBox") && tree.contains("ListBox"));
            assert_eq!(tree.matches(&label).count(), 2, "{label} is not mounted");
            assert!(active(&tree).is_some_and(|node| node.contains(&label)));
        }
        app.write("qq");
        let tree = app.tree();
        assert!(tree.contains("\"Status\"") && active(&tree).is_none());
    }
}

#[gpui::test]
fn suggestions_wait_for_an_arrow_and_text_stays_free(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Kind::Autocomplete);
    let field = app.cx.debug_bounds("list-field").unwrap_or_default();
    app.click(field.center());
    assert!(!app.is_open(), "a press alone suggests nothing");
    app.write("ro");
    assert!(app.is_open());
    assert_eq!(app.highlight(), None);
    app.keys("enter");
    assert!(!app.is_open());
    let log = app.log();
    assert_eq!(log.last().map(String::as_str), Some("Commit  \"ro\""));
    app.write("w");
    app.keys("down enter");
    let text = app.combo.read_with(app.cx, |m, _| m.text().to_owned());
    assert_eq!(text, "Row 0");
    assert_eq!(
        app.log().last().map(String::as_str),
        Some("Commit  \"Row 0\"")
    );
    app.times("backspace", 5);
    app.write("nothing");
    assert!(app.cx.debug_bounds("list:list").is_none(), "an empty panel");
}

#[gpui::test]
fn the_lit_row_stays_in_view_as_chips_grow_the_field(cx: &mut TestAppContext) {
    let mut app = App::with(cx, Kind::Combobox, |window, cx| {
        combobox::Model::multiple(vec!["r2".into(), "r3".into()], window, cx)
    });
    app.cx.simulate_resize(size(px(500.), px(200.)));
    for text in ["zeb", "row 7", "row 21", "row 22"] {
        app.write(text);
        app.keys("enter");
        app.shows_lit(text);
    }
}

#[gpui::test]
fn chips_wrap_and_take_the_keyboard(cx: &mut TestAppContext) {
    let mut app = App::with(cx, Kind::Combobox, |window, cx| {
        combobox::Model::multiple(vec!["r2".into(), "r3".into()], window, cx)
    });
    let before = app.cx.debug_bounds("list-field").unwrap_or_default();
    app.write("zeb");
    app.keys("enter");
    assert_eq!(app.log(), ["Change r2,r3,r59 \"\""]);
    app.write("row 7");
    app.keys("enter escape");
    let after = app.cx.debug_bounds("list-field").unwrap_or_default();
    assert!(after.size.height > before.size.height, "chips did not wrap");
    assert_eq!(after.size.width, before.size.width);
    app.log();
    app.keys("left left backspace");
    assert_eq!(app.log(), ["Change r2,r3,r7 \"\""]);
    let chip = app.combo.clone();
    let focused = |app: &mut App<'_>| {
        app.cx
            .update(|window, cx| chip.read(cx).focused_chip(window))
    };
    assert_eq!(focused(&mut app), Some(2));
    app.write("z");
    assert_eq!(focused(&mut app), None);
    assert_eq!(app.lit(), "r59", "typing on a chip goes on in the text");
    app.keys("escape backspace");
    app.log();
    let remove = app.cx.debug_bounds("list-remove-0").unwrap_or_default();
    app.click(remove.center());
    assert_eq!(app.log().len(), 1);
    let tree = app.tree();
    assert!(tree.contains("Remove Row 3"), "{tree}");
    let clear = app.cx.debug_bounds("list-clear").unwrap_or_default();
    app.click(clear.center());
    let left = app.combo.read_with(app.cx, |m, _| m.chosen().len());
    assert_eq!(left, 0);
}

#[gpui::test]
fn leaving_or_disabling_the_field_closes_it(cx: &mut TestAppContext) {
    let mut app = App::with(cx, Kind::Combobox, |window, cx| {
        combobox::Model::single(Some("r2".into()), window, cx)
    });
    app.write("zz");
    app.click(point(px(480.), px(580.)));
    let text = app.combo.read_with(app.cx, |m, _| m.text().to_owned());
    assert!(!app.is_open());
    assert_eq!(text, "Row 2", "the label comes back");
    app.focus(&app.combo.clone());
    app.keys("down");
    app.set(|page| page.disabled = true);
    assert!(!app.is_open());
    let field = app.cx.debug_bounds("list-field").unwrap_or_default();
    app.click(field.center());
    assert!(!app.is_open());
}

#[gpui::test]
fn the_dialog_fits_starts_empty_and_returns_focus(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Kind::Dialog);
    let tray = app.cx.debug_bounds("list-tray").unwrap_or_default();
    assert_eq!(tray.size.width, px(384.));
    assert!((tray.top() - px(198.)).abs() < px(1.));
    assert!(tray.bottom() <= px(600.));
    app.write("zebra");
    app.keys("enter");
    assert_eq!(app.log(), ["run r59"]);
    let open = |app: &App<'_>| app.palette.read_with(app.cx, |m, _| m.is_open());
    assert!(!open(&app));
    app.set(|page| page.kind = Kind::Dialog);
    app.cx.simulate_resize(size(px(300.), px(320.)));
    app.palette.update_in(app.cx, command::Model::open);
    app.settle();
    let tray = app.cx.debug_bounds("list-tray").unwrap_or_default();
    assert!(tray.left() > px(0.) && tray.right() < px(300.) && tray.bottom() <= px(320.));
    assert_eq!(app.lit(), "r0", "each opening starts empty");
    app.keys("backspace");
    assert_eq!(app.log(), ["back"]);
    app.click(point(px(5.), px(5.)));
    assert!(!open(&app), "a press outside closes it");
}

#[gpui::test]
fn a_short_window_opens_the_list_above(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Kind::Combobox);
    app.keys("down");
    let field = app.cx.debug_bounds("list-field").unwrap_or_default();
    let list = app.cx.debug_bounds("list:list").unwrap_or_default();
    assert_eq!(list.top() - field.bottom(), px(4.));
    assert_eq!(list.size, size(field.size.width, px(252.)));
    app.cx.simulate_resize(size(px(500.), px(180.)));
    app.settle();
    let list = app.cx.debug_bounds("list:list").unwrap_or_default();
    assert!(
        list.bottom() <= px(172.) && list.top() >= field.bottom(),
        "{list:?}"
    );
    app.shows_lit("a shorter window");
}

#[gpui::test]
fn a_suggestion_commits_even_when_its_label_was_typed(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Kind::Autocomplete);
    app.write("Zebra");
    app.log();
    app.keys("down enter");
    assert_eq!(app.log(), ["Commit  \"Zebra\""]);
    app.keys("backspace");
    app.log();
    app.keys("down enter");
    assert_eq!(app.log(), ["Change  \"Zebra\"", "Commit  \"Zebra\""]);
}

#[gpui::test]
fn a_choice_keeps_its_label_while_a_server_leaves_it_out(cx: &mut TestAppContext) {
    let text = |app: &App<'_>| app.combo.read_with(app.cx, |m, _| m.text().to_owned());
    let mut app = App::with(cx, Kind::Combobox, |window, cx| {
        let mut model = combobox::Model::single(Some("r3".into()), window, cx);
        model.set_matching(Matching::External);
        model
    });
    app.keys("down");
    app.write("z");
    app.set(|page| page.entries = entries().split_off(59));
    app.keys("escape");
    assert_eq!(text(&app), "Row 3");
    app.keys("down enter");
    app.set(|page| page.entries.clear());
    assert_eq!(text(&app), "Zebra");
    let labels = app.combo.read_with(app.cx, |m, _| m.labels());
    assert_eq!(labels, ["Zebra"]);
}
