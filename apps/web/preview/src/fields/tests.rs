use crate::{State, runtime};
use rune::{Key, Runtime};

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(key.into());
    rt.frame(0.0);
}

fn click(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

#[test]
fn name_confirms_and_clears_without_losing_focus() {
    let mut rt = runtime("input");
    key(&mut rt, Key::Tab);
    rt.paste("Website redesign");
    rt.frame(0.0);
    key(&mut rt, Key::Enter);
    assert!(rt.state.fields.confirmed);
    click(&mut rt, "clear-name");
    assert_eq!(rt.state.fields.name.text, "");
    assert!(!rt.state.fields.confirmed);
    assert_eq!(rt.presented_focus_key(), Some("project-name"));
}

#[test]
fn settings_tabs_switch_with_arrows_and_pointer() {
    let mut rt = runtime("tabs");
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Right);
    rt.frame(1. / 60.);
    assert!(rt.find("security-panel").is_some());
    click(&mut rt, "alerts");
    rt.frame(1. / 60.);
    assert!(rt.find("alerts-panel").is_some());
    assert!(rt.find("security-panel").is_none());
}

#[test]
fn compact_disabled_demos_do_not_accept_pointer_or_keyboard_edits() {
    for (slug, target) in [
        ("input", "project-name"),
        ("textarea", "comment"),
        ("field", "invite"),
        ("tabs", "alerts"),
    ] {
        let mut rt = runtime(slug);
        rt.update(|s, _| {
            s.disabled = true;
            s.theme.density = leno_rune_ui::Density::Compact;
        });
        rt.frame(0.5);
        click(&mut rt, target);
        key(&mut rt, Key::Tab);
        assert_eq!(rt.presented_focus_key(), None, "{slug}");
        let fields = &rt.state.fields;
        assert_eq!(fields.name.text, "");
        assert_eq!(fields.comment.text, "");
        assert!(!fields.submitted);
        assert_eq!(fields.tab, "profile");
    }
}

#[test]
fn a_center_press_enters_the_project_name_at_either_size() {
    let demo = crate::DEMOS
        .iter()
        .copied()
        .find(|(id, _)| *id == "input")
        .unwrap();
    for compact in [false, true] {
        let mut state = State::new(demo);
        state.theme.density = leno_rune_ui::Density::new(compact);
        let mut rt = Runtime::new(state, crate::view, (264., 288.), rune::Env::default());
        rt.frame(0.5);
        rt.pointer_down(133., 144.);
        rt.pointer_up(133., 144.);
        rt.frame(0.);
        key(&mut rt, Key::Text("Roadmap".into()));
        assert_eq!(rt.state.fields.name.text, "Roadmap");
    }
}

#[test]
fn the_pill_tracks_the_selected_tab_without_moving_its_neighbours() {
    let mut rt = crate::runtime_at_width("tabs", 264.);
    let first = rt.presented("profile").unwrap().0;
    let last = rt.presented("alerts").unwrap().0;
    assert!(first[2] >= 60. && (first[2] - last[2]).abs() <= 1.);
    click(&mut rt, "alerts");
    assert_eq!(rt.state.fields.tab, "profile");
    rt.frame(1. / 60.);
    assert!(rt.find("alerts-panel").is_some());
    rt.frame(1. / 60.);
    let moving = rt.presented("settings-pill-alerts").unwrap().0;
    assert!(first[0] < moving[0] && moving[0] < last[0]);
    for _ in 2..18 {
        rt.frame(1. / 60.);
    }
    let selected = rt.presented("settings-pill-alerts").unwrap().0;
    rt.settle_all();
    rt.frame(0.);
    assert_eq!(selected, rt.presented("settings-pill-alerts").unwrap().0);
    for (actual, expected) in selected.iter().zip(last) {
        assert!((actual - expected).abs() <= 1., "{selected:?} and {last:?}");
    }
    assert_eq!(rt.presented("profile").unwrap().0, first);
    assert_eq!(rt.state.fields.tab, "alerts");
}

#[test]
fn disabling_the_example_cancels_an_unpainted_tab_press() {
    let mut rt = runtime("tabs");
    click(&mut rt, "alerts");
    rt.update(|s, tx| s.configure((s.demo, s.render), false, false, true, 0, tx));
    rt.frame(1. / 60.);
    rt.update(|s, tx| s.configure((s.demo, s.render), false, false, false, 0, tx));
    rt.frame(1. / 60.);
    assert_eq!(rt.state.fields.tab, "profile");
}

#[test]
fn changing_the_tab_variant_keeps_the_selected_panel() {
    let mut rt = runtime("tabs");
    click(&mut rt, "alerts");
    rt.frame(0.5);
    rt.update(|s, tx| s.configure((s.demo, s.render), false, false, false, 1 << 8, tx));
    rt.frame(0.5);
    assert!(rt.find("settings-underline").is_some());
    assert!(rt.find("alerts-panel").is_some());
    rt.update(|s, tx| s.configure((s.demo, s.render), false, false, false, 0, tx));
    rt.frame(0.5);
    assert!(rt.find("settings-pill-alerts").is_some());
    assert!(rt.find("alerts-panel").is_some());
}

#[test]
fn a_comment_keeps_lines_until_it_is_posted() {
    let mut rt = runtime("textarea");
    rt.set_key_platform(rune::KeyPlatform::Linux);
    click(&mut rt, "comment");
    rt.paste("Tighten the intro");
    rt.frame(0.);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.fields.comment.text, "Tighten the intro\n");
    let mut submit = rune::KeyEvent::from(Key::Enter);
    submit.mods.ctrl = true;
    rt.key(submit);
    rt.frame(0.);
    assert_eq!(rt.state.fields.comment.text, "");
    assert!(rt.state.fields.posted);
}

#[test]
fn inviting_without_a_role_reports_the_field_until_one_is_chosen() {
    let mut rt = runtime("field");
    assert!(rt.find("access-description").is_some());
    for step in [Key::Tab, Key::Tab, Key::Enter] {
        key(&mut rt, step);
    }
    assert!(rt.find("access-error").is_some());
    assert!(rt.find("access-description").is_none());
    assert_eq!(rt.presented_focus_key(), Some("access"));
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.fields.role, Some(0));
    assert!(rt.find("access-error").is_none());
    assert!(rt.find("access-description").is_some());
}
