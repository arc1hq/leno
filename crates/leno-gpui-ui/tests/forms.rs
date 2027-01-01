#![cfg(test)]

use gpui::{
    Context, Entity, Focusable, Hsla, Modifiers, SharedString, TestAppContext, VisualTestContext,
    Window, div, point, prelude::*, px,
};
use leno_gpui_ui::{
    Density, Editor, Field, Input, InputEvent, Select, Textarea, Theme,
    primitives::field::{self, Check, Form, Shown},
    select::{Item, Model},
    theme,
};

type Checked = Form<&'static str, &'static str>;

struct Delivery {
    form: Checked,
    name: Entity<Editor>,
    note: Entity<Editor>,
    size: Model,
    chosen: Option<SharedString>,
    description: &'static str,
    override_error: &'static str,
    required: bool,
    disabled: bool,
    rows: u16,
    density: Density,
}

fn check(value: &str) -> Check<&'static str> {
    match value {
        "" => Check::Missing,
        "bad" => Check::Bad("Pick another name."),
        _ => Check::Ok,
    }
}

impl Delivery {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| Editor::new("", window, cx));
        cx.subscribe(&name, |view, editor, event: &InputEvent, cx| {
            if *event == InputEvent::Change {
                let value = editor.read(cx).text().to_owned();
                let check = check(&value);
                view.form.on(&"name", field::Input::Edit { value, check });
                cx.notify();
            }
        })
        .detach();
        Self {
            form: Form::new()
                .with("name", field::Field::new("", Check::Missing))
                .with("size", field::Field::new("", Check::Missing)),
            name,
            note: cx.new(|cx| Editor::multiline("", window, cx)),
            size: Model::new("size", cx),
            chosen: None,
            description: "",
            override_error: "",
            required: false,
            disabled: false,
            rows: 3,
            density: Density::Regular,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.form.submit().focus {
            Some("name") => self.name.focus_handle(cx).focus(window, cx),
            Some(_) => self.size.focus_handle(cx).focus(window, cx),
            None => {}
        }
        cx.notify();
    }

    fn error(&self, key: &'static str) -> &'static str {
        match self.form.get(&key).and_then(field::Field::shown) {
            Some(Shown::Missing) => "Required here.",
            Some(Shown::Bad(message)) => message,
            None => "",
        }
    }
}

impl Render for Delivery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(false).with_density(self.density);
        let size_error = self.error("size");
        let size = Select::new(t, "Size")
            .error(size_error)
            .disabled(self.disabled)
            .build(
                &self.size,
                &[Item::new("s", "Small"), Item::new("l", "Large")],
                self.chosen.as_deref(),
                cx.listener(|view, key: &SharedString, _, cx| {
                    view.chosen = Some(key.clone());
                    view.form.on(
                        &"size",
                        field::Input::Edit {
                            value: key.to_string(),
                            check: Check::Ok,
                        },
                    );
                    cx.notify();
                }),
                window,
                cx,
            );
        div()
            .w(px(220.))
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                Input::new("name", "Name")
                    .description(self.description)
                    .error(self.error("name"))
                    .required(self.required)
                    .disabled(self.disabled)
                    .build(t, &self.name, window, cx),
            )
            .child(
                Textarea::new("note", "Note")
                    .placeholder("Optional")
                    .description(self.description)
                    .error(self.override_error)
                    .required(self.required)
                    .rows(self.rows)
                    .disabled(self.disabled)
                    .build(t, &self.note, window, cx),
            )
            .child(
                Field::new("size-field", "Size")
                    .description(self.description)
                    .error(size_error)
                    .required(self.required)
                    .disabled(self.disabled)
                    .focus(self.size.focus_handle(cx))
                    .build(t, size),
            )
    }
}

fn open(cx: &mut TestAppContext) -> (Entity<Delivery>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(Delivery::new);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn change(
    view: &Entity<Delivery>,
    cx: &mut VisualTestContext,
    apply: impl FnOnce(&mut Delivery, &mut Window, &mut Context<Delivery>),
) {
    view.update_in(cx, |view, window, cx| {
        apply(view, window, cx);
        cx.notify();
    });
    cx.run_until_parked();
}

/// The border color painted around one element.
fn border(selector: &'static str, cx: &mut VisualTestContext) -> Hsla {
    let bounds = cx.debug_bounds(selector).unwrap();
    cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .iter()
            .filter(|quad| quad.border_widths.top.as_f32() > 0.)
            .find(|quad| {
                let quad = quad.bounds.map(|value| px(value.as_f32() / scale));
                // The halo around the box shares its center.
                bounds.contains(&quad.center()) && quad.size.width <= bounds.size.width
            })
            .unwrap()
            .border_color
    })
}

fn colors() -> Theme {
    theme(false)
}

#[gpui::test]
fn submitting_shows_errors_focuses_the_first_and_editing_clears_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let t = colors();
    assert!(cx.debug_bounds("name-error").is_none());
    change(&view, cx, Delivery::submit);
    assert!(cx.debug_bounds("name-error").is_some());
    assert!(cx.debug_bounds("size-field-error").is_some());
    assert_eq!(border("name-field", cx), t.field_error);
    assert_eq!(border("note-field", cx), t.field_edge);
    assert_eq!(border("size", cx), t.field_error);

    cx.simulate_keystrokes("b a d");
    view.read_with(cx, |view, cx| assert_eq!(view.name.read(cx).text(), "bad"));
    assert_eq!(
        view.read_with(cx, |view, _| view.error("name")),
        "Pick another name."
    );
    cx.simulate_keystrokes("x");
    assert!(cx.debug_bounds("name-error").is_none());
    assert_eq!(border("name-field", cx), t.field_focus);

    change(&view, cx, Delivery::submit);
    cx.update(|window, cx| {
        assert!(view.read(cx).size.focus_handle(cx).is_focused(window));
    });
    cx.simulate_keystrokes("l");
    assert_eq!(border("size", cx), t.field_focus);
    assert!(cx.debug_bounds("size-field-error").is_none());
}

#[gpui::test]
fn an_invalid_border_outranks_hover_and_focus(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let t = colors();
    change(&view, cx, |view, _, _| view.override_error = "Too long.");
    let area = cx.debug_bounds("note-field").unwrap();
    cx.simulate_mouse_move(area.center(), None, Modifiers::default());
    assert_eq!(border("note-field", cx), t.field_error);
    cx.simulate_click(area.center(), Modifiers::default());
    assert_eq!(border("note-field", cx), t.field_error);
    change(&view, cx, |view, _, _| view.override_error = "");
    assert_eq!(border("note-field", cx), t.field_focus);
    cx.update(Window::blur);
    cx.run_until_parked();
    assert_eq!(border("note-field", cx), t.field_hover);
}

#[gpui::test]
fn messages_wrap_and_an_error_replaces_the_description(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let plain = cx.debug_bounds("note-field").unwrap().top();
    assert!(cx.debug_bounds("name-description").is_none());
    change(&view, cx, |view, _, _| {
        view.description =
            "A long description that cannot fit on a single line of this narrow form.";
    });
    let help = cx.debug_bounds("name-description").unwrap();
    let field = cx.debug_bounds("name-field").unwrap();
    assert!(help.size.height >= px(32.));
    assert_eq!(help.size.width, field.size.width);
    assert!(help.top() > field.bottom());
    assert!(cx.debug_bounds("note-field").unwrap().top() > plain);
    change(&view, cx, |view, _, _| view.override_error = "Too long.");
    assert!(cx.debug_bounds("note-description").is_none());
    assert_eq!(cx.debug_bounds("note-error").unwrap().size.height, px(16.));
}

#[gpui::test]
fn a_textarea_grows_by_whole_rows_and_its_padding_accepts_clicks(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    for (density, line) in [(Density::Regular, 20.), (Density::Compact, 18.)] {
        for rows in [1, 3, 5] {
            change(&view, cx, |view, _, _| {
                view.rows = rows;
                view.density = density;
            });
            let input = cx.debug_bounds("name-field").unwrap().size.height;
            let height = cx.debug_bounds("note-field").unwrap().size.height;
            assert_eq!(height, input + px(line) * f32::from(rows - 1));
        }
    }
    change(&view, cx, |view, window, cx| {
        view.rows = 3;
        view.note
            .update(cx, |editor, cx| editor.set_text("ab\ncd", window, cx));
    });
    let area = cx.debug_bounds("note-field").unwrap();
    for (corner, expected) in [
        (area.origin + point(px(2.), px(2.)), "xab\ncd"),
        (area.bottom_right() - point(px(2.), px(2.)), "xab\ncdx"),
    ] {
        cx.update(Window::blur);
        cx.simulate_click(corner, Modifiers::default());
        cx.simulate_keystrokes("x");
        view.read_with(cx, |view, cx| {
            assert_eq!(view.note.read(cx).text(), expected);
        });
    }
    // The outermost pixel is the border.
    cx.update(Window::blur);
    cx.simulate_click(area.origin + point(px(20.), px(0.5)), Modifiers::default());
    cx.update(|window, cx| {
        assert!(view.read(cx).note.focus_handle(cx).is_focused(window));
    });
}

#[gpui::test]
fn labels_focus_their_control_unless_disabled(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    change(&view, cx, |view, _, _| view.required = true);
    let focused = |view: &Entity<Delivery>, cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let view = view.read(cx);
            [
                view.name.focus_handle(cx),
                view.note.focus_handle(cx),
                view.size.focus_handle(cx),
            ]
            .map(|focus| focus.is_focused(window))
        })
    };
    let labels = ["name-label", "note-label", "size-field-label"];
    for (at, label) in labels.into_iter().enumerate() {
        let center = cx.debug_bounds(label).unwrap().center();
        cx.simulate_click(center, Modifiers::default());
        assert_eq!(focused(&view, cx), [at == 0, at == 1, at == 2]);
    }
    change(&view, cx, |view, _, _| view.disabled = true);
    for selector in labels.into_iter().chain(["note", "note-field"]) {
        let center = cx.debug_bounds(selector).unwrap().center();
        cx.simulate_click(center, Modifiers::default());
        assert!(!focused(&view, cx).contains(&true));
    }
}

#[gpui::test]
fn assistive_technology_gets_the_group_the_state_and_the_message(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.simulate_accessibility_activation();
    change(&view, cx, |view, window, cx| {
        view.required = true;
        view.description = "Any will do.";
        view.submit(window, cx);
    });
    let tree = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
    let compact: String = tree.split_whitespace().collect::<Vec<_>>().join(" ");
    for part in [
        "Group",
        "Alert",
        "Required. Invalid: Required here. Any will do.",
        "\"Invalid: Required here.\"",
        "\"Required. Any will do.\"",
    ] {
        assert!(compact.contains(part), "missing {part}: {tree}");
    }
}
