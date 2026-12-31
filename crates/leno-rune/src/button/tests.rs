use super::{Status, bind, button};
use crate::{checkbox, radio, switch};
use rune::{Cx, El, Env, Key, KeyEvent, Runtime, Tx, col, row};

struct State {
    hits: Vec<&'static str>,
    checked: checkbox::Checked,
    on: bool,
    selected: usize,
    checks: checkbox::Group<usize>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            hits: Vec::new(),
            checked: checkbox::Checked::Mixed,
            on: false,
            selected: 0,
            checks: checkbox::Group::new(vec![0]),
        }
    }
}

fn runtime(view: fn(&State, &mut Cx<State>) -> El) -> Runtime<State> {
    let mut rt = Runtime::new(State::default(), view, (500.0, 400.0), Env::default());
    rt.frame(0.0);
    rt
}

fn control(key: &'static str) -> El {
    row().size(95.0, 38.0).key(key).label(key)
}

fn click(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent::from(key));
    rt.frame(0.0);
}

fn space() -> Key {
    Key::Text(" ".into())
}

fn hit(name: &'static str) -> impl Fn(&mut State, &mut Tx) {
    move |state, _| state.hits.push(name)
}

#[test]
fn disabled_is_skipped_while_busy_and_unavailable_absorb_default_activation() {
    let mut rt = runtime(|_, _| {
        col()
            .child(bind(control("off"), Status::Disabled, hit("off")))
            .child(bind(control("pending"), Status::Busy, hit("pending")))
            .child(bind(control("later"), Status::Unavailable, hit("later")))
            .child(button(control("run"), hit("run")))
            .child(button(control("save").default_button(), hit("save")))
    });
    let busy = rt.elements().into_iter().find(|item| item.busy).unwrap();
    assert_eq!(busy.key.as_deref(), Some("pending"));
    assert!(busy.disabled && busy.focusable);
    for name in ["pending", "later"] {
        key(&mut rt, Key::Tab);
        assert_eq!(rt.presented_focus_key(), Some(name));
        key(&mut rt, Key::Enter);
        key(&mut rt, space());
    }
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Enter);
    rt.repeat_key(Key::Enter.into());
    key(&mut rt, space());
    click(&mut rt, "pending");
    click(&mut rt, "off");
    click(&mut rt, "later");
    click(&mut rt, "run");
    assert_eq!(rt.state.hits, ["run"; 3]);
}

#[test]
fn mixed_checkbox_and_switch_emit_controlled_values() {
    let mut rt = runtime(|s, _| {
        col()
            .child(checkbox::checkbox(
                control("all"),
                s.checked,
                |s: &mut State, checked, _| {
                    s.checked = checked.into();
                },
            ))
            .child(switch::switch(
                control("wifi"),
                s.on,
                |s: &mut State, on, _| s.on = on,
            ))
            .child(checkbox::bind(
                control("fixed"),
                true,
                Status::ReadOnly,
                |s: &mut State, _, _| s.hits.push("fixed"),
            ))
    });
    click(&mut rt, "all");
    assert_eq!(rt.state.checked, checkbox::Checked::On);
    key(&mut rt, space());
    assert_eq!(rt.state.checked, checkbox::Checked::Off);
    click(&mut rt, "wifi");
    assert!(rt.state.on);
    key(&mut rt, space());
    assert!(!rt.state.on);
    click(&mut rt, "fixed");
    key(&mut rt, space());
    assert_eq!(rt.state.hits, Vec::<&str>::new());
}

#[test]
fn radio_group_wraps_and_skips_disabled_items_with_one_tab_stop() {
    let mut rt = runtime(|s, _| {
        col()
            .child(
                radio::group(row().key("size"))
                    .child(radio::item(
                        control("small"),
                        s.selected == 0,
                        |s: &mut State, _| s.selected = 0,
                    ))
                    .child(radio::bind(
                        control("medium"),
                        false,
                        Status::Disabled,
                        hit("medium"),
                    ))
                    .child(radio::item(
                        control("large"),
                        s.selected == 2,
                        |s: &mut State, _| s.selected = 2,
                    )),
            )
            .child(button(control("help"), hit("help")))
    });
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("small"));
    key(&mut rt, Key::Right);
    assert_eq!(rt.presented_focus_key(), Some("large"));
    assert_eq!(rt.state.selected, 2);
    key(&mut rt, Key::Right);
    assert_eq!(rt.state.selected, 0);
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("help"));
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.hits, ["help"]);
}

#[test]
fn toolbar_navigation_does_not_activate_actions_or_change_radios() {
    let mut rt = runtime(|s, _| {
        row()
            .key("tools")
            .role("toolbar")
            .focus_group()
            .no_focus_follows()
            .child(button(control("copy"), hit("copy")))
            .child(
                radio::in_toolbar(row().key("alignment"))
                    .child(radio::item(
                        control("left"),
                        s.selected == 0,
                        |s: &mut State, _| s.selected = 0,
                    ))
                    .child(radio::item(
                        control("right"),
                        s.selected == 1,
                        |s: &mut State, _| s.selected = 1,
                    )),
            )
    });
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::End);
    assert_eq!(rt.presented_focus_key(), Some("right"));
    assert_eq!(rt.state.selected, 0);
    key(&mut rt, space());
    assert_eq!(rt.state.selected, 1);
    key(&mut rt, Key::Home);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.hits, ["copy"]);
}

#[test]
fn grouped_checkbox_parent_restores_the_previous_partial_selection() {
    const ALL: [usize; 3] = [0, 1, 2];
    let mut rt = runtime(|s, _| {
        let mut group = checkbox::group(col()).child(checkbox::parent(
            control("all"),
            &s.checks,
            &ALL,
            Status::Enabled,
            |s: &mut State, _| s.checks.press_parent(&ALL, &[2]),
        ));
        for (at, name) in ["red", "green", "blue"].into_iter().enumerate() {
            group = group.child(checkbox::item(
                control(name),
                &s.checks,
                at,
                if at == 2 {
                    Status::Disabled
                } else {
                    Status::Enabled
                },
                |s: &mut State, k, _| s.checks.press(&k),
            ));
        }
        group
    });
    click(&mut rt, "blue");
    assert_eq!(rt.state.checks.checked(), [0]);
    click(&mut rt, "all");
    assert_eq!(rt.state.checks.checked(), [0, 1]);
    key(&mut rt, space());
    assert_eq!(rt.state.checks.checked(), Vec::<usize>::new());
    key(&mut rt, space());
    assert_eq!(rt.state.checks.checked(), [0]);
    click(&mut rt, "green");
    assert_eq!(rt.state.checks.checked(), [0, 1]);
}

#[test]
fn focusable_unavailable_radios_do_not_trap_arrow_navigation() {
    let mut rt = runtime(|s, _| {
        radio::group(row())
            .child(radio::item(control("small"), s.selected == 0, hit("small")))
            .child(radio::bind(
                control("medium"),
                false,
                Status::Unavailable,
                hit("medium"),
            ))
            .child(radio::item(
                control("large"),
                s.selected == 2,
                |s: &mut State, _| s.selected = 2,
            ))
    });
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Right);
    assert_eq!(rt.presented_focus_key(), Some("medium"));
    key(&mut rt, space());
    assert_eq!(rt.state.hits, Vec::<&str>::new());
    assert_eq!(rt.state.selected, 0);
    key(&mut rt, Key::Right);
    assert_eq!(rt.presented_focus_key(), Some("large"));
    assert_eq!(rt.state.selected, 2);
}

#[test]
fn restoring_partial_checks_preserves_newly_disabled_children() {
    let mut rt = runtime(|s, _| {
        col()
            .child(checkbox::parent(
                control("all"),
                &s.checks,
                &[0, 1, 2],
                Status::Enabled,
                |s: &mut State, _| {
                    let disabled: &[usize] = if s.on { &[1] } else { &[] };
                    s.checks.press_parent(&[0, 1, 2], disabled);
                },
            ))
            .child(switch::switch(
                control("lock"),
                s.on,
                |s: &mut State, on, _| s.on = on,
            ))
    });
    click(&mut rt, "all");
    click(&mut rt, "lock");
    click(&mut rt, "all");
    assert_eq!(rt.state.checks.checked(), [1]);
    key(&mut rt, space());
    assert_eq!(rt.state.checks.checked(), [0, 1]);
}

#[test]
fn enter_on_a_boolean_field_runs_the_default_action_while_space_toggles() {
    let mut rt = runtime(|s, _| {
        col()
            .child(checkbox::checkbox(
                control("files"),
                s.checked,
                |s: &mut State, value, _| s.checked = value.into(),
            ))
            .child(switch::switch(
                control("sync"),
                s.on,
                |s: &mut State, value, _| s.on = value,
            ))
            .child(button(control("save").default_button(), hit("save")))
    });
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.checked, checkbox::Checked::Mixed);
    key(&mut rt, space());
    assert_eq!(rt.state.checked, checkbox::Checked::On);
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Enter);
    assert!(!rt.state.on);
    key(&mut rt, space());
    assert!(rt.state.on);
    assert_eq!(rt.state.hits, ["save", "save"]);
}
