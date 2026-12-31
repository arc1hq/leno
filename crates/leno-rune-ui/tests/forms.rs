use leno_rune::{
    field::{self, Check, Shown},
    overlay,
};
use leno_rune_ui::{
    Controls, Field, Input, InputEvent, Textarea, Theme, radio_group,
    select::{Item, Model, Select, update},
    theme,
    theme::{Density, TYPE},
};
use rune::{Color, Cx, El, Env, Key, KeyEvent, KeyPlatform, Mods, Runtime, TextEdit, col};

fn key<S: 'static>(rt: &mut Runtime<S>, key: Key) {
    rt.key(key.into());
    rt.frame(0.0);
}

fn click<S: 'static>(rt: &mut Runtime<S>, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn settle<S: 'static>(rt: &mut Runtime<S>) {
    rt.frame(1.0);
    rt.settle_all();
    rt.frame(0.0);
}

#[derive(Debug, PartialEq)]
struct Spoken {
    name: String,
    description: String,
    invalid: bool,
    required: bool,
}

/// What the platform hears about the node keyed `key`, or about the group named `key`.
fn spoken<S: 'static>(rt: &Runtime<S>, key: &str) -> Option<Spoken> {
    let tree = rt.accessibility_tree();
    let (_, node) = tree.nodes.iter().find(|(_, node)| {
        node.author_id() == Some(key)
            || node.label() == Some(key) && format!("{:?}", node.role()) == "Group"
    })?;
    Some(Spoken {
        name: node.label().unwrap_or_default().to_owned(),
        description: node.description().unwrap_or_default().to_owned(),
        invalid: node.invalid().is_some(),
        required: node.is_required(),
    })
}

fn says(name: &str, description: &str, invalid: bool, required: bool) -> Spoken {
    Spoken {
        name: name.to_owned(),
        description: description.to_owned(),
        invalid,
        required,
    }
}

fn drawn<S: 'static>(rt: &Runtime<S>, color: Color) -> bool {
    let expected = color.premul(1.0);
    rt.instances().iter().any(|item| {
        item.border
            .iter()
            .zip(expected)
            .all(|(value, wanted)| (value - wanted).abs() < 0.001)
    })
}

fn ink<S: 'static>(rt: &Runtime<S>, key: &str) -> Option<Color> {
    rt.elements()
        .into_iter()
        .find(|item| item.key.as_deref() == Some(key))
        .and_then(|item| item.text_color)
}

#[derive(Default)]
struct Draft {
    edit: TextEdit,
    other: TextEdit,
    events: Vec<InputEvent>,
    description: &'static str,
    error: &'static str,
    required: bool,
    disabled: bool,
    compact: bool,
}

fn input(s: &Draft, _: &mut Cx<Draft>) -> El {
    col().w_full().child(
        Input::new("email", "Email")
            .description(s.description)
            .error(s.error)
            .required(s.required)
            .disabled(s.disabled)
            .build(
                theme(true),
                &s.edit,
                |s: &mut Draft| &mut s.edit,
                |s, event, _| s.events.push(event),
            ),
    )
}

fn notes(s: &Draft, _: &mut Cx<Draft>) -> El {
    col()
        .w_full()
        .child(
            Textarea::new("notes", "Notes")
                .placeholder("Add a note")
                .description(s.description)
                .error(s.error)
                .required(s.required)
                .disabled(s.disabled)
                .compact(s.compact)
                .build(
                    theme(true),
                    &s.edit,
                    |s: &mut Draft| &mut s.edit,
                    |s, event, _| s.events.push(event),
                ),
        )
        .child(Input::new("next", "Next").build(
            theme(true),
            &s.other,
            |s: &mut Draft| &mut s.other,
            |_, _, _| {},
        ))
}

type View = fn(&Draft, &mut Cx<Draft>) -> El;
const EDITORS: [(View, &str, &str); 2] = [(input, "email", "Email"), (notes, "notes", "Notes")];

fn runtime(state: Draft, view: View) -> Runtime<Draft> {
    let mut rt = Runtime::new(state, view, (240.0, 220.0), Env::default());
    rt.set_srgb_blend(false);
    rt.set_key_platform(KeyPlatform::Mac);
    rt.frame(0.0);
    rt
}

#[test]
fn an_error_replaces_the_description_and_marks_the_editor() {
    for (view, id, name) in EDITORS {
        let mut rt = runtime(
            Draft {
                description: "Used for receipts",
                required: true,
                ..Draft::default()
            },
            view,
        );
        let help = format!("{id}-description");
        let error = format!("{id}-error");
        assert_eq!(
            spoken(&rt, id),
            Some(says(name, "Used for receipts", false, true))
        );
        assert_eq!(ink(&rt, &help), Some(theme(true).muted));
        assert!(rt.find(&error).is_none());
        rt.update(|s, _| s.error = "Enter a valid value");
        rt.frame(0.0);
        assert_eq!(
            spoken(&rt, id),
            Some(says(name, "Enter a valid value", true, true))
        );
        assert_eq!(ink(&rt, &error), Some(theme(true).error));
        assert!(rt.find(&help).is_none());
        let tree = rt.accessibility_tree();
        let live = tree
            .nodes
            .iter()
            .find(|(_, node)| node.author_id() == Some(error.as_str()))
            .and_then(|(_, node)| node.live());
        assert_eq!(format!("{live:?}"), "Some(Polite)");
        assert!(tree.nodes.iter().all(|(_, node)| node.value() != Some("*")));
        rt.update(|s, _| s.error = "");
        rt.frame(0.0);
        assert_eq!(
            spoken(&rt, id),
            Some(says(name, "Used for receipts", false, true))
        );
        assert!(rt.find(&help).is_some());
    }
}

#[test]
fn the_error_border_and_halo_win_over_hover_and_focus() {
    let t = theme(true);
    for (view, id, _) in EDITORS {
        let mut rt = runtime(Draft::default(), view);
        let (x, y) = rt.find(id).unwrap();
        rt.pointer_move(x, y);
        settle(&mut rt);
        assert!(drawn(&rt, t.field_hover));
        rt.update(|s, _| s.error = "No");
        settle(&mut rt);
        assert!(drawn(&rt, t.field_error) && !drawn(&rt, t.field_hover));
        assert!(!drawn(&rt, t.field_error_ring));
        click(&mut rt, x, y);
        settle(&mut rt);
        assert!(rt.state.edit.focused);
        assert!(drawn(&rt, t.field_error) && !drawn(&rt, t.field_focus));
        assert!(drawn(&rt, t.field_error_ring) && !drawn(&rt, t.field_ring));
        rt.update(|s, _| s.error = "");
        settle(&mut rt);
        assert!(drawn(&rt, t.field_focus) && drawn(&rt, t.field_ring));
        assert!(!drawn(&rt, t.field_error));
    }
}

#[test]
fn long_messages_wrap_and_every_part_of_the_label_row_focuses() {
    let mut rt = runtime(
        Draft {
            required: true,
            error: "This address is already used by another account in the workspace",
            ..Draft::default()
        },
        input,
    );
    let [x, _, width, height] = rt.presented("email-error").unwrap().0;
    assert!(x >= 0.0 && x + width <= 240.0);
    assert!(height >= 2.0 * TYPE.small.line_height, "{height}");
    let [x, y, width, height] = rt.presented("email-label").unwrap().0;
    assert!(width < 100.0);
    click(&mut rt, x + width + 60.0, y + height / 2.0);
    assert_eq!(rt.presented_focus_key(), Some("email"));
}

#[test]
fn return_inserts_a_line_and_the_primary_shortcut_submits() {
    let mut rt = runtime(Draft::default(), notes);
    rt.click("notes-label");
    key(&mut rt, Key::Text("one".into()));
    key(&mut rt, Key::Enter);
    key(&mut rt, Key::Text("two".into()));
    assert_eq!(rt.state.edit.text, "one\ntwo");
    assert!(!rt.state.events.contains(&InputEvent::Submit));
    for (platform, mods) in [
        (
            KeyPlatform::Mac,
            Mods {
                cmd: true,
                ..Mods::default()
            },
        ),
        (
            KeyPlatform::Linux,
            Mods {
                ctrl: true,
                ..Mods::default()
            },
        ),
    ] {
        rt.state.events.clear();
        rt.set_key_platform(platform);
        let mut press = KeyEvent::from(Key::Enter);
        press.mods = mods;
        rt.key(press);
        rt.frame(0.0);
        assert_eq!(rt.state.events, [InputEvent::Submit]);
        assert_eq!(rt.state.edit.text, "one\ntwo");
    }
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("next"));
    assert_eq!(rt.state.edit.text, "one\ntwo");
}

#[test]
fn overflowing_text_scrolls_with_the_caret_in_a_fixed_height() {
    for compact in [false, true] {
        let mut rt = runtime(
            Draft {
                compact,
                ..Draft::default()
            },
            notes,
        );
        let style = theme(true).with_density(Density::new(compact));
        let height = style.textarea_height(3);
        let line = style.sizes().field.line_height;
        let inset = (style.control().height - line) / 2.0;
        let [_, top, _, tall] = rt.presented("notes").unwrap().0;
        assert_eq!(tall, height);
        let below = rt.presented("next-label").unwrap().0[1];
        rt.click("notes");
        for text in ["one", "two", "three"] {
            key(&mut rt, Key::Text(text.into()));
            assert_eq!(rt.presented("notes").unwrap().0[..2], [0.0, top]);
            key(&mut rt, Key::Enter);
        }
        rt.settle_all();
        rt.frame(0.0);
        let caret = |rt: &Runtime<Draft>| {
            rt.elements()
                .into_iter()
                .find(|item| item.key.as_deref() == Some("notes"))
                .and_then(|item| item.caret)
                .unwrap()
        };
        let scrolled = rt.presented("notes").unwrap().0[1];
        assert!((top - scrolled - line).abs() < 0.6, "{top} {scrolled}");
        let [_, y, _, h] = caret(&rt);
        assert!(y >= top && y + h <= top + height - inset + 1.5, "{y} {h}");
        assert_eq!(rt.presented("next-label").unwrap().0[1], below);
        for _ in 0..3 {
            key(&mut rt, Key::Up);
        }
        rt.settle_all();
        rt.frame(0.0);
        assert!((rt.presented("notes").unwrap().0[1] - top).abs() < 0.6);
        rt.wheel(60.0, top + 2.0, -400.0);
        settle(&mut rt);
        assert!(rt.presented("notes").unwrap().0[1] < top);
    }
}

#[test]
fn soft_wrapping_keeps_long_words_inside_the_textarea() {
    let mut rt = runtime(Draft::default(), notes);
    let top = rt.presented("notes").unwrap().0;
    rt.click("notes");
    rt.paste("unbroken".repeat(40));
    settle(&mut rt);
    let [_, y, width, height] = rt.presented("notes").unwrap().0;
    assert_eq!(width, top[2]);
    assert!(height > top[3] && y < top[1]);
}

#[test]
fn pressing_any_corner_of_the_textarea_focuses_it() {
    let mut rt = runtime(Draft::default(), notes);
    let [x, y, w, h] = rt.presented("notes").unwrap().0;
    assert_eq!((x, w), (0.0, 240.0));
    for (x, y) in [
        (x + 3.0, y + 3.0),
        (x + w - 3.0, y + 3.0),
        (x + 3.0, y + h - 3.0),
        (x + w - 3.0, y + h - 3.0),
    ] {
        rt.click("next");
        assert_eq!(rt.presented_focus_key(), Some("next"));
        rt.pointer_move(x, y);
        assert_eq!(rt.cursor(), rune::Cursor::Text);
        click(&mut rt, x, y);
        assert_eq!(rt.presented_focus_key(), Some("notes"));
    }
}

#[test]
fn a_disabled_textarea_ignores_every_input() {
    let mut rt = runtime(
        Draft {
            disabled: true,
            edit: TextEdit::new("kept"),
            ..Draft::default()
        },
        notes,
    );
    assert!(rt.find_by_role("textbox", "Notes").unwrap().disabled);
    let (x, y) = rt.find("notes").unwrap();
    click(&mut rt, x, y);
    key(&mut rt, Key::Text("!".into()));
    assert_eq!(rt.presented_focus_key(), None);
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("next"));
    assert_eq!(rt.state.edit.text, "kept");
    assert_eq!(rt.state.events, []);
}

#[derive(Default)]
struct Role {
    menu: Model,
    chosen: Option<usize>,
    disabled: bool,
}

fn options(chosen: Option<usize>) -> [Item<'static>; 2] {
    let labels = ["Viewer", "Editor"];
    std::array::from_fn(|i| Item {
        label: labels[i],
        enabled: true,
        chosen: chosen == Some(i),
    })
}

fn role(s: &Role, _: &mut Cx<Role>) -> El {
    let t: Theme = theme(true);
    let error = if s.chosen.is_none() {
        "Choose a role"
    } else {
        ""
    };
    let select = Select::new("role", "Role")
        .error(error)
        .disabled(s.disabled)
        .build(t, &s.menu, &options(s.chosen), |s: &mut Role, input, tx| {
            if let Some(at) = update(&mut s.menu, "role", &options(s.chosen), input, tx) {
                s.chosen = Some(at);
            }
        });
    let field = Field::new("role", "Role")
        .description("Controls who can edit")
        .error(error)
        .required(true)
        .disabled(s.disabled)
        .build(t, select);
    overlay::root(col().w_full().h_full().child(field))
}

#[test]
fn a_field_labels_and_describes_a_select() {
    let mut rt = Runtime::new(Role::default(), role, (240.0, 260.0), Env::default());
    rt.set_srgb_blend(false);
    settle(&mut rt);
    let t = theme(true);
    assert_eq!(
        spoken(&rt, "Role"),
        Some(says("Role", "Choose a role", true, true))
    );
    assert_eq!(
        spoken(&rt, "role"),
        Some(says("Role", "Choose a role", true, false))
    );
    let shown = |rt: &Runtime<Role>, text: &str| {
        rt.elements()
            .iter()
            .filter(|item| item.text.as_deref() == Some(text))
            .count()
    };
    assert_eq!(shown(&rt, "Choose a role"), 1);
    rt.click("role-label");
    assert_eq!(rt.presented_focus_key(), Some("role"));
    for step in [Key::Enter, Key::Down] {
        settle(&mut rt);
        assert!(drawn(&rt, t.field_error) && !drawn(&rt, t.field_focus));
        assert!(drawn(&rt, t.field_error_ring) && !drawn(&rt, t.field_ring));
        key(&mut rt, step);
    }
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(rt.state.chosen, Some(1));
    assert_eq!(
        spoken(&rt, "Role"),
        Some(says("Role", "Controls who can edit", false, true))
    );
    assert_eq!(spoken(&rt, "role"), Some(says("Role", "", false, false)));
    assert!(!drawn(&rt, t.field_error));
    rt.update(|s, _| s.disabled = true);
    settle(&mut rt);
    let (x, y) = rt.find("role").unwrap();
    click(&mut rt, x, y);
    let (x, y) = rt.find("role-label").unwrap();
    click(&mut rt, x, y);
    key(&mut rt, Key::Enter);
    assert!(!rt.state.menu.is_open());
    assert_eq!(rt.presented_focus_key(), None);
}

#[test]
fn a_field_describes_a_radio_group_without_a_message() {
    let mut rt = Runtime::new(
        0_usize,
        |chosen: &usize, _: &mut Cx<usize>| {
            let controls = Controls::new(theme(false));
            let items = ["Light", "Dark"].into_iter().enumerate().map(|(at, name)| {
                controls.radio(name, name, *chosen == at, move |s: &mut usize, _| *s = at)
            });
            Field::new("appearance", "Appearance").build(
                theme(false),
                radio_group("Appearance", items).key("appearance"),
            )
        },
        (240.0, 160.0),
        Env::default(),
    );
    rt.frame(0.0);
    assert_eq!(
        spoken(&rt, "Appearance"),
        Some(says("Appearance", "", false, false))
    );
    assert!(rt.find("appearance-description").is_none() && rt.find("appearance-error").is_none());
    rt.click("Dark");
    assert_eq!(rt.state, 1);
}

struct Signup {
    name: TextEdit,
    email: TextEdit,
    form: field::Form<&'static str, &'static str>,
}

fn check(text: &str) -> Check<&'static str> {
    match text {
        "" => Check::Missing,
        _ if text.contains('@') => Check::Ok,
        _ => Check::Bad("Enter an email address"),
    }
}

fn signup(s: &Signup, _: &mut Cx<Signup>) -> El {
    let error = |key| match s.form.get(&key).and_then(field::Field::shown) {
        Some(Shown::Missing) => "Required",
        Some(Shown::Bad(error)) => error,
        None => "",
    };
    col()
        .w_full()
        .child(Input::new("name", "Name").build(
            theme(false),
            &s.name,
            |s: &mut Signup| &mut s.name,
            |_, _, _| {},
        ))
        .child(Input::new("email", "Email").error(error("email")).build(
            theme(false),
            &s.email,
            |s: &mut Signup| &mut s.email,
            |s, event, _| {
                if event == InputEvent::Change {
                    let value = s.email.text.clone();
                    let check = check(&value);
                    s.form.on(&"email", field::Input::Edit { value, check });
                }
            },
        ))
}

#[test]
fn submitting_a_form_shows_the_error_and_focuses_the_first_invalid_field() {
    let mut rt = Runtime::new(
        Signup {
            name: TextEdit::default(),
            email: TextEdit::default(),
            form: field::Form::new()
                .with("name", field::Field::new("", Check::Ok))
                .with("email", field::Field::new("", Check::Missing)),
        },
        signup,
        (240.0, 200.0),
        Env::default(),
    );
    rt.frame(0.0);
    rt.update(|s, tx| {
        let submit = s.form.submit();
        assert!(!submit.go);
        tx.focus(submit.focus.unwrap(), true);
    });
    rt.frame(0.0);
    assert_eq!(rt.presented_focus_key(), Some("email"));
    assert_eq!(
        spoken(&rt, "email"),
        Some(says("Email", "Required", true, false))
    );
    key(&mut rt, Key::Text("a@b".into()));
    assert!(rt.find("email-error").is_none());
    assert_eq!(spoken(&rt, "email"), Some(says("Email", "", false, false)));
    assert!(rt.state.form.submit().go);
}
