use gpui::{
    Bounds, Context, Entity, FocusHandle, Focusable, Modifiers, MouseButton, MouseDownEvent,
    MouseUpEvent, Pixels, SharedString, TestAppContext, VisualTestContext, Window, div, prelude::*,
    px,
};
use leno_gpui::{
    inline_edit::{InlineEdit, Save, Start},
    input::Input,
};

struct Row {
    id: usize,
    name: SharedString,
    focus: FocusHandle,
}

struct List {
    edit: Entity<InlineEdit<usize>>,
    rows: Vec<Row>,
    after: FocusHandle,
    disabled: bool,
    saved: Vec<(usize, SharedString)>,
}

impl List {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        window.activate_window();
        let edit = cx.new(|cx| InlineEdit::new(window, cx));
        edit.update(cx, |edit, _| {
            edit.set_check(|_, text, _| {
                if text.trim().is_empty() {
                    Err("Enter a name".into())
                } else {
                    Ok(())
                }
            });
        });
        cx.subscribe(&edit, |this, _, save: &Save<usize>, cx| {
            this.saved.push((save.item, save.text.clone()));
            if let Some(row) = this.rows.iter_mut().find(|row| row.id == save.item) {
                row.name = save.text.clone();
            }
            cx.notify();
        })
        .detach();
        cx.observe(&edit, |_, _, cx| cx.notify()).detach();
        let rows = ["Notes", "Plans", "Links"].into_iter().enumerate();
        Self {
            edit,
            rows: rows
                .map(|(id, name)| Row {
                    id,
                    name: name.into(),
                    focus: cx.focus_handle().tab_stop(true),
                })
                .collect(),
            after: cx.focus_handle().tab_stop(true),
            disabled: false,
            saved: Vec::new(),
        }
    }
}

const KEYS: [&str; 3] = ["row-0", "row-1", "row-2"];

impl Render for List {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut list = div().size_full().p(px(20.)).flex().flex_col();
        for row in &self.rows {
            list = list.child(if self.edit.read(cx).is_editing(&row.id) {
                let input = Input::new("field", "Name").disabled(self.disabled);
                InlineEdit::field(&self.edit, input, window, cx)
                    .w(px(120.))
                    .h(px(20.))
            } else {
                let el = div()
                    .id(KEYS[row.id])
                    .debug_selector(|| KEYS[row.id].into())
                    .aria_label("Name")
                    .w(px(120.))
                    .h(px(20.))
                    .child(row.name.clone());
                InlineEdit::display(&self.edit, el, row.id, row.name.clone(), &row.focus)
            });
        }
        list.child(
            div()
                .id("after")
                .debug_selector(|| "after".into())
                .track_focus(&self.after)
                .size(px(20.)),
        )
    }
}

struct App<'a> {
    view: Entity<List>,
    edit: Entity<InlineEdit<usize>>,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        let (view, cx) = cx.add_window_view(List::new);
        cx.run_until_parked();
        let edit = view.read_with(cx, |this, _| this.edit.clone());
        Self { view, edit, cx }
    }

    fn rect(&mut self, key: &'static str) -> Bounds<Pixels> {
        let bounds = self.cx.debug_bounds(key);
        assert!(bounds.is_some(), "{key} is missing");
        bounds.unwrap_or_default()
    }

    fn click(&mut self, key: &'static str, times: usize) {
        let position = self.rect(key).center();
        for click_count in 1..=times {
            self.cx.simulate_event(MouseDownEvent {
                position,
                click_count,
                button: MouseButton::Left,
                modifiers: Modifiers::default(),
                first_mouse: false,
            });
            self.cx.simulate_event(MouseUpEvent {
                position,
                click_count,
                button: MouseButton::Left,
                modifiers: Modifiers::default(),
            });
        }
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
    }

    fn focus(&mut self, at: usize) {
        let focus = self
            .view
            .read_with(self.cx, |this, _| this.rows[at].focus.clone());
        self.cx.update(|window, cx| focus.focus(window, cx));
        self.cx.run_until_parked();
    }

    fn start(&mut self, item: usize, value: &str) -> bool {
        let edit = self.edit.clone();
        let open = edit.update_in(self.cx, |edit, window, cx| {
            edit.start(item, value, Start::SelectAll, window, cx)
        });
        self.cx.run_until_parked();
        open
    }

    fn editing(&mut self) -> Option<usize> {
        self.edit.read_with(self.cx, |edit, _| edit.item().copied())
    }

    fn text(&mut self) -> String {
        self.edit
            .read_with(self.cx, |edit, cx| edit.editor().read(cx).text().to_owned())
    }

    fn saved(&mut self) -> Vec<(usize, String)> {
        self.view.update(self.cx, |this, _| {
            let saved = std::mem::take(&mut this.saved);
            saved
                .into_iter()
                .map(|(id, text)| (id, text.into()))
                .collect()
        })
    }

    /// What has focus: a row, the field or the stop after the list.
    fn focused(&mut self) -> String {
        self.view.update_in(self.cx, |this, window, cx| {
            if let Some(row) = this.rows.iter().find(|row| row.focus.is_focused(window)) {
                KEYS[row.id].into()
            } else if this.edit.focus_handle(cx).is_focused(window) {
                "field".into()
            } else if this.after.is_focused(window) {
                "after".into()
            } else {
                String::new()
            }
        })
    }
}

#[gpui::test]
fn enter_f2_typing_and_a_double_click_open_the_field(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    for key in ["enter", "f2"] {
        app.focus(1);
        app.keys(key);
        assert_eq!((app.editing(), app.text()), (Some(1), "Plans".into()));
        assert_eq!(app.focused(), "field");
        app.keys("escape");
        assert_eq!((app.editing(), app.focused()), (None, "row-1".into()));
    }
    app.keys("L");
    assert_eq!((app.editing(), app.text()), (Some(1), "L".into()));
    app.keys("escape space ctrl-l");
    assert_eq!((app.editing(), app.focused()), (None, "row-1".into()));

    app.click("row-0", 1);
    assert_eq!((app.editing(), app.focused()), (None, "row-0".into()));
    app.click("row-0", 2);
    assert_eq!((app.editing(), app.focused()), (Some(0), "field".into()));
    app.cx.simulate_input("Ideas");
    app.keys("enter");
    assert_eq!(app.saved(), [(0, "Ideas".into())]);
    assert_eq!(app.focused(), "row-0");
}

#[gpui::test]
fn typing_replaces_the_text_and_undo_brings_it_back(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.focus(0);
    app.keys("x");
    assert_eq!(app.text(), "x");
    app.keys("secondary-z");
    assert_eq!(app.text(), "Notes");
    app.keys("enter");
    assert_eq!(app.saved(), [], "nothing changed in the end");
}

#[gpui::test]
fn leaving_saves_and_escape_does_not(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.focus(0);
    app.keys("x tab");
    assert_eq!(app.saved(), [(0, "x".into())]);
    assert_eq!(app.focused(), "row-1", "Tab goes on from the text");
    app.keys("y shift-tab");
    assert_eq!(app.saved(), [(1, "y".into())]);
    assert_eq!(app.focused(), "row-0");

    app.keys("z");
    app.click("after", 1);
    assert_eq!(app.saved(), [(0, "z".into())]);
    assert_eq!((app.editing(), app.focused()), (None, "after".into()));

    app.focus(2);
    app.keys("w escape");
    assert_eq!((app.saved(), app.focused()), (vec![], "row-2".into()));
}

#[gpui::test]
fn a_refused_text_stays_open_with_its_error(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let error = |app: &mut App| {
        app.edit
            .read_with(app.cx, |edit, _| edit.error().map(ToString::to_string))
    };
    app.focus(0);
    for key in ["enter", "tab"] {
        app.keys("enter backspace");
        app.keys(key);
        assert_eq!((app.editing(), app.focused()), (Some(0), "field".into()));
        assert_eq!(error(&mut app).as_deref(), Some("Enter a name"));
        app.keys("a");
        assert_eq!(error(&mut app), None, "typing clears it");
        app.keys("escape");
    }
    app.keys("enter backspace");
    app.click("after", 1);
    assert_eq!((app.editing(), app.focused()), (Some(0), "after".into()));
    assert!(!app.start(1, "Plans"), "the refused edit comes first");
    assert_eq!((app.editing(), app.focused()), (Some(0), "field".into()));
    assert_eq!(app.saved(), []);
}

#[gpui::test]
fn starting_another_item_saves_the_first(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.focus(0);
    app.keys("x");
    assert!(app.start(2, "Links"));
    assert_eq!(app.saved(), [(0, "x".into())]);
    assert_eq!((app.editing(), app.text()), (Some(2), "Links".into()));
    assert_eq!(app.focused(), "field");

    app.keys("y");
    app.click("row-1", 2);
    assert_eq!(app.saved(), [(2, "y".into())]);
    assert_eq!((app.editing(), app.text()), (Some(1), "Plans".into()));
}

#[gpui::test]
fn a_removed_item_ends_without_a_save_and_an_unmounted_one_waits(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.focus(1);
    app.keys("x");
    let row = app.view.update(app.cx, |this, cx| {
        cx.notify();
        this.rows.remove(1)
    });
    app.cx.run_until_parked();
    assert_eq!((app.editing(), app.text()), (Some(1), "x".into()));
    app.view.update(app.cx, |this, cx| {
        this.rows.insert(1, row);
        cx.notify();
    });
    app.cx.run_until_parked();
    app.keys("y");
    assert_eq!(app.text(), "xy", "the draft and focus came back");

    app.view.update_in(app.cx, |this, window, cx| {
        this.rows.remove(1);
        this.edit.update(cx, |edit, cx| edit.cancel(window, cx));
    });
    app.cx.run_until_parked();
    assert_eq!((app.editing(), app.saved()), (None, vec![]));
}

#[gpui::test]
fn disabling_ends_the_edit_without_a_save(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.focus(1);
    app.keys("x");
    app.view.update(app.cx, |this, cx| {
        this.disabled = true;
        cx.notify();
    });
    app.cx.run_until_parked();
    assert_eq!((app.editing(), app.saved()), (None, vec![]));
    assert_eq!(app.focused(), "row-1");
}

#[gpui::test]
fn a_failed_save_opens_again_and_does_not_steal_focus(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let reopen = |app: &mut App| {
        let edit = app.edit.clone();
        edit.update_in(app.cx, |edit, window, cx| {
            edit.reopen(0, "Notes", "x", "You are offline", window, cx)
        });
        app.cx.run_until_parked();
    };
    app.focus(0);
    app.keys("x enter");
    reopen(&mut app);
    assert_eq!((app.editing(), app.text()), (Some(0), "x".into()));
    assert_eq!(app.focused(), "field");
    let error = app
        .edit
        .read_with(app.cx, |edit, _| edit.error().cloned().unwrap_or_default());
    assert_eq!(error, "You are offline");
    app.saved();
    app.keys("enter");
    assert_eq!(
        app.saved(),
        [(0, "x".into())],
        "the same text can be tried again"
    );
    assert_eq!(app.focused(), "row-0");

    app.click("after", 1);
    reopen(&mut app);
    assert_eq!((app.editing(), app.focused()), (Some(0), "after".into()));
}

#[gpui::test]
fn another_window_leaves_the_draft_alone(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.focus(0);
    app.keys("x");
    app.cx.deactivate_window();
    app.cx.run_until_parked();
    assert_eq!((app.editing(), app.saved()), (Some(0), vec![]));
}
