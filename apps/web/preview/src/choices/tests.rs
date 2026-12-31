use crate::{State, runtime};
use rune::{Key, Runtime};

fn click(rt: &mut Runtime<State>, target: &str) {
    let (x, y) = rt.find(target).unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(key.into());
    rt.frame(0.0);
}

#[test]
fn continue_accepts_pointer_and_keyboard_activation() {
    let mut rt = runtime("button");
    click(&mut rt, "continue");
    assert!(rt.state.choices.continued);
    let mut rt = runtime("button");
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Enter);
    assert!(rt.state.choices.continued);
}

#[test]
fn auto_save_switch_is_reversible() {
    let mut rt = runtime("switch");
    let x = |rt: &Runtime<State>| rt.presented("auto-save-thumb").unwrap().0[0];
    let on = x(&rt);
    click(&mut rt, "auto-save");
    assert!(!rt.state.choices.paused);
    rt.frame(1. / 60.);
    assert!(rt.state.choices.paused);
    rt.frame(1. / 60.);
    let mid = x(&rt);
    rt.settle_all();
    rt.frame(0.);
    let off = x(&rt);
    assert!(off < mid && mid < on);
    key(&mut rt, Key::Text(" ".into()));
    rt.frame(1. / 60.);
    assert!(!rt.state.choices.paused);
    rt.frame(1. / 60.);
    assert!(off < x(&rt) && x(&rt) < on);
}

#[test]
fn disabling_the_switch_cancels_a_queued_change() {
    let mut rt = runtime("switch");
    click(&mut rt, "auto-save");
    rt.update(|s, tx| s.configure((s.demo, s.render), false, false, true, 0, tx));
    rt.frame(1. / 60.);
    assert!(!rt.state.choices.paused);
}

#[test]
fn grouped_actions_stop_at_history_boundaries() {
    let mut rt = runtime("button-group");
    click(&mut rt, "undo");
    click(&mut rt, "undo");
    assert_eq!(rt.state.choices.history, 0);
    assert!(rt.find_by_role("button", "Undo").unwrap().disabled);
    click(&mut rt, "redo");
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.choices.history, 2);
    assert!(rt.find_by_role("button", "Redo").unwrap().disabled);
    click(&mut rt, "undo");
    assert_eq!(rt.state.choices.history, 1);
}

#[test]
fn parent_checkbox_recovers_the_partial_selection() {
    let mut rt = runtime("checkbox");
    click(&mut rt, "Images");
    click(&mut rt, "select-all");
    assert_eq!(
        rt.state.choices.file_types.checked(),
        ["Documents", "Images", "Videos"]
    );
    click(&mut rt, "select-all");
    assert_eq!(rt.state.choices.file_types.checked(), Vec::<&str>::new());
    click(&mut rt, "select-all");
    assert_eq!(rt.state.choices.file_types.checked(), ["Images"]);
}

#[test]
fn keyboard_selection_moves_with_the_active_option() {
    let mut rt = runtime("radio");
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Down);
    assert_eq!(rt.state.choices.appearance, 1);
    assert_eq!(rt.presented_focus_key(), Some("Light"));
}

#[test]
fn disabled_controls_ignore_input_and_compact_targets_fit_the_stage() {
    for (demo, target) in [
        ("button", "continue"),
        ("switch", "auto-save"),
        ("checkbox", "Images"),
        ("radio", "Dark"),
        ("button-group", "redo"),
    ] {
        let mut rt = runtime(demo);
        let [_, _, _, height] = rt.presented(target).unwrap().0;
        rt.update(|s, _| {
            s.theme.density = leno_rune_ui::Density::Compact;
            s.disabled = true;
        });
        rt.frame(0.5);
        let [_, _, w, h] = rt.presented(target).unwrap().0;
        assert!(w <= 256.0 && h < height, "{demo}");
        click(&mut rt, target);
        key(&mut rt, Key::Tab);
        assert_eq!(rt.presented_focus_key(), None, "{demo}");
        let choices = &rt.state.choices;
        assert!(!choices.continued);
        assert!(!choices.paused);
        assert_eq!(choices.file_types.checked(), Vec::<&str>::new());
        assert_eq!(choices.appearance, 0);
        assert_eq!(choices.history, 1);
    }
}

#[test]
fn pressing_controls_preserves_their_bounds() {
    for (demo, name) in [
        ("button", "continue"),
        ("button-group", "redo"),
        ("switch", "auto-save"),
        ("tabs", "security"),
        ("dropdown", "view"),
    ] {
        let mut rt = runtime(demo);
        let (x, y) = rt.find(name).unwrap();
        let rest = rt.presented(name).unwrap().0;
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        for _ in 0..24 {
            rt.frame(1. / 60.);
            assert_eq!(rt.presented(name).unwrap().0, rest, "{demo} held");
        }
        rt.pointer_move(0., 0.);
        rt.pointer_up(0., 0.);
        rt.frame(0.5);
        assert_eq!(rt.presented(name).unwrap().0, rest, "{demo} released");
        assert!(!rt.state.choices.continued);
    }
}

#[test]
fn holding_a_button_changes_its_fill_until_release() {
    for (demo, label) in [("button", "Continue"), ("button-group", "Redo")] {
        let mut rt = runtime(demo);
        if demo == "button-group" {
            click(&mut rt, "undo");
        }
        let button = |rt: &Runtime<State>| rt.find_by_role("button", label).unwrap();
        let [x, y, w, h] = button(&rt).rect;
        let (x, y) = (x + w / 2., y + h / 2.);
        rt.pointer_move(x, y);
        rt.frame(0.5);
        let hover = button(&rt).effective_fill;
        rt.pointer_down(x, y);
        rt.frame(0.5);
        assert_ne!(button(&rt).effective_fill, hover, "{label}");
        rt.pointer_up(x, y);
        rt.frame(0.5);
        assert_eq!(button(&rt).effective_fill, hover, "{label}");
    }
}

#[test]
fn choices_respond_to_the_label_but_not_to_padding_or_other_rows() {
    let mut rt = runtime("switch");
    let [x, y, w, h] = rt.presented("auto-save").unwrap().0;
    assert!(h <= 18.);
    for (dx, dy) in [
        (-4., h / 2.),
        (w + 4., h / 2.),
        (w / 2., -3.),
        (w / 2., h + 3.),
    ] {
        rt.pointer_down(x + dx, y + dy);
        rt.pointer_up(x + dx, y + dy);
        rt.frame(0.);
        rt.frame(1. / 60.);
        assert!(!rt.state.choices.paused);
    }
    rt.pointer_down(x + w - 5., y + h / 2.);
    rt.pointer_up(x + w - 5., y + h / 2.);
    rt.frame(0.);
    rt.frame(1. / 60.);
    assert!(rt.state.choices.paused);
    let rt = runtime("checkbox");
    let documents = rt.presented("Documents").unwrap().0;
    let videos = rt.presented("Videos").unwrap().0;
    assert!(videos[2] < documents[2] && documents[3] <= 18.);
}

#[test]
fn loading_preserves_button_bounds_across_style_changes() {
    let mut rt = runtime("button");
    for position in [0, 1, 2] {
        rt.pointer_move(0., 0.);
        let bits = 3 | (1 << 3) | (position << 5);
        rt.update(move |s, tx| s.configure((s.demo, s.render), false, false, false, bits, tx));
        rt.frame(0.5);
        let button = rt.find_by_role("button", "Continue").unwrap();
        let [x, y, w, h] = button.rect;
        assert!((h - 24.).abs() < 0.1);
        assert!(button.effective_fill.is_none());
        let busy = bits | (1 << 7);
        rt.update(move |s, tx| s.configure((s.demo, s.render), false, false, false, busy, tx));
        rt.frame(0.5);
        let loading = rt.find_by_role("button", "Continue").unwrap();
        assert!(loading.busy && loading.focusable);
        assert_eq!(loading.rect, button.rect);
        let (sx, sy) = rt.find("continue-spinner").unwrap();
        assert!((sx - x - w / 2.).abs() <= 0.5 && (sy - y - h / 2.).abs() <= 0.5);
        click(&mut rt, "continue");
        assert!(!rt.state.choices.continued);
        rt.update(move |s, tx| s.configure((s.demo, s.render), false, false, true, busy, tx));
        rt.frame(0.);
        let disabled = rt.find_by_role("button", "Continue").unwrap();
        assert!(disabled.disabled && !disabled.busy && !disabled.focusable);
    }
}

#[test]
fn text_formats_combine_and_mute_is_separate() {
    let mut rt = runtime("toggle");
    click(&mut rt, "italic");
    click(&mut rt, "mute");
    let formats = &rt.state.choices.formats;
    let on = ["bold", "italic", "underline"].map(|key| formats.is_chosen(key));
    assert_eq!((on, rt.state.choices.muted), ([true, true, false], true));
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::End);
    key(&mut rt, Key::Enter);
    assert!(rt.state.choices.formats.is_chosen("underline"));
}

#[test]
fn the_range_pill_glides_from_the_pointer_and_the_keyboard() {
    let mut rt = runtime("segmented-control");
    let pill = |rt: &Runtime<State>, key: &str| {
        let found = rt.presented(&format!("range-pill-{key}"));
        found.map(|(rect, _)| rect[0])
    };
    let week = pill(&rt, "week").unwrap();
    click(&mut rt, "month");
    rt.frame(1. / 60.);
    assert_eq!(rt.state.choices.range, "month");
    rt.frame(1. / 60.);
    let mid = pill(&rt, "month").unwrap();
    rt.settle_all();
    rt.frame(0.);
    let month = pill(&rt, "month").unwrap();
    assert!(week < mid && mid < month, "{week} {mid} {month}");
    key(&mut rt, Key::Left);
    rt.frame(1. / 60.);
    rt.frame(1. / 60.);
    assert_eq!(rt.state.choices.range, "week");
    let back = pill(&rt, "week").unwrap();
    assert!(week < back && back < month, "{back}");
}
