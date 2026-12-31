use super::*;
use crate::runtime;
use rune::{Env, Key, Runtime};

fn click(rt: &mut Runtime<State>, target: &str) {
    let (x, y) = rt.find(target).unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    rt.settle_all();
    rt.frame(0.0);
}

fn key(rt: &mut Runtime<State>, k: Key) {
    rt.key(k.into());
    rt.frame(0.0);
}

#[test]
fn view_menu_fits_below_the_trigger_and_keeps_the_selected_row() {
    let mut rt = crate::runtime_at_width("dropdown", 264.);
    click(&mut rt, "view");
    let [_, y, _, h] = rt.presented("view").unwrap().0;
    let [_, top, _, height] = rt.presented("view:panel:0").unwrap().0;
    assert!(
        top >= y + h && top + height <= 288.0,
        "Menu {top} + {height}, trigger {y} + {h}"
    );
    let [_, last, _, last_h] = rt.presented("view:item:0:3").unwrap().0;
    assert!(
        last + last_h <= top + height - 3.,
        "Last row {last} + {last_h}, menu {top} + {height}"
    );
    click(&mut rt, "view:item:0:1");
    assert!(rt.state.panels.menu.rows()[1].checked);
    assert!(!rt.state.panels.menu.is_open());
    assert_eq!(rt.presented_focus_key(), Some("view"));
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    assert!(rt.state.panels.menu.rows()[2].checked);
    assert!(!rt.state.panels.menu.rows()[1].checked);
}

#[test]
fn mobile_panels_fit_the_stage_and_restore_focus() {
    for &demo in crate::DEMOS
        .iter()
        .filter(|(slug, _)| matches!(*slug, "dialog" | "popover" | "alert-dialog"))
    {
        let slug = demo.0;
        let trigger = format!("{slug}-trigger");
        let mut state = State::new(demo);
        state.theme = crate::theme(true);
        let mut rt = Runtime::new(state, crate::view, (264., 288.), Env::default());
        rt.frame(0.1);
        click(&mut rt, &trigger);
        let [x, y, w, h] = rt.presented(slug).unwrap().0;
        assert!(
            x >= 0. && y >= 0. && x + w <= 264. && y + h <= 288.,
            "{slug}: {x}, {y}, {w}, {h}"
        );
        if slug == "popover" {
            let [_, ty, _, th] = rt.presented(&trigger).unwrap().0;
            let [_, by, _, bh] = rt.presented("popover-close").unwrap().0;
            assert!(
                by + bh <= y + h - 8.,
                "Button {by} + {bh}, popover {y} + {h}"
            );
            assert!(y >= ty + th, "Popover {y} + {h}, trigger {ty} + {th}");
        }
        assert_eq!(rt.portal_warnings(), Vec::<String>::new());
        click(&mut rt, &format!("{slug}-close"));
        assert_eq!(rt.presented_focus_key(), Some(trigger.as_str()));
    }
}

#[test]
fn confirmation_actions_fit_inside_the_dialog_at_both_densities() {
    let demo = crate::DEMOS
        .iter()
        .copied()
        .find(|(id, _)| *id == "alert-dialog")
        .unwrap();
    for width in [264.0, 319.0, 416.0, 712.0] {
        for compact in [true, false] {
            let mut state = State::new(demo);
            state.theme.density = leno_rune_ui::Density::new(compact);
            let mut rt = Runtime::new(state, crate::view, (width, 288.), Env::default());
            rt.frame(0.);
            click(&mut rt, "alert-dialog-trigger");
            let [x, y, w, h] = rt.presented("alert-dialog").unwrap().0;
            let [left, top, cancel_w, cancel_h] = rt.presented("alert-dialog-close").unwrap().0;
            let [right, bottom, discard_w, discard_h] = rt.presented("discard").unwrap().0;
            let [_, text_y, _, text_h] = rt.presented("alert-dialog-description").unwrap().0;
            assert!((x * 2. + w - width).abs() <= 1. && x >= 12.);
            assert!((w - (width * 0.9).min(384.)).abs() <= 1.);
            assert!(left >= x + 15. && left + cancel_w + 7. <= right);
            assert!((x + w - right - discard_w - 16.).abs() <= 1.);
            assert_eq!((top, cancel_h), (bottom, discard_h));
            assert!(text_y + text_h + 19. <= top && top + cancel_h <= y + h - 15.);
        }
    }
}

#[test]
fn disabled_triggers_ignore_presses() {
    for (slug, key) in [
        ("dropdown", "view"),
        ("popover", "popover-trigger"),
        ("dialog", "dialog-trigger"),
        ("alert-dialog", "alert-dialog-trigger"),
    ] {
        let mut rt = runtime(slug);
        rt.update(|s, _| s.disabled = true);
        rt.frame(0.);
        click(&mut rt, key);
        let panels = &rt.state.panels;
        assert!(!panels.menu.is_open());
        assert!(!panels.guide.is_open());
        assert!(!panels.details.is_open());
        assert!(!panels.alert.is_open());
    }
}

#[test]
fn alert_needs_confirmation_and_can_be_undone() {
    let mut rt = runtime("alert-dialog");
    click(&mut rt, "alert-dialog-trigger");
    assert_eq!(rt.presented_focus_key(), Some("alert-dialog-close"));
    rt.pointer_down(8., 8.);
    rt.pointer_up(8., 8.);
    rt.frame(0.);
    assert!(rt.state.panels.alert.is_open());
    click(&mut rt, "discard");
    assert!(rt.state.panels.discarded);
    assert!(!rt.state.panels.alert.is_open());
    assert_eq!(rt.presented_focus_key(), Some("restore"));
    click(&mut rt, "restore");
    assert_eq!(rt.presented_focus_key(), Some("alert-dialog-trigger"));
    assert!(!rt.state.panels.discarded);
}

fn start_open(slug: &str, trigger: &str) -> Runtime<State> {
    let mut rt = runtime(slug);
    let (x, y) = rt.find(trigger).unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1. / 60.);
    rt
}

#[test]
fn dialogs_scale_from_the_center_and_settle_quickly() {
    for slug in ["dialog", "alert-dialog"] {
        let mut rt = start_open(slug, &format!("{slug}-trigger"));
        let ([x, y, w, h], alpha) = rt.presented(slug).unwrap();
        assert!((x * 2. + w - 640.).abs() < 1. && (y * 2. + h - 288.).abs() < 1.);
        assert!((364.0..384.0).contains(&w) && alpha > 0.);
        for _ in 0..6 {
            rt.frame(1. / 60.);
        }
        let ([_, _, width, _], opacity) = rt.presented(slug).unwrap();
        assert!(width > w && opacity > 0.96);
    }
}

#[test]
fn anchored_panels_scale_from_the_trigger_edge() {
    for (slug, trigger, panel) in [
        ("dropdown", "view", "view:panel:0"),
        ("popover", "popover-trigger", "popover"),
    ] {
        let mut rt = start_open(slug, trigger);
        let ([left, top, w, _], opacity) = rt.presented(panel).unwrap();
        rt.settle_all();
        rt.frame(0.);
        let ([x, y, width, _], _) = rt.presented(panel).unwrap();
        assert!(
            w < width && (top - y).abs() < 1. && opacity < 1.,
            "{slug} {left} {top} {w} {opacity} -> {x} {y} {width}"
        );
        let delta = if slug == "dropdown" {
            left - x
        } else {
            left + w / 2. - x - width / 2.
        };
        assert!(delta.abs() < 1.);
    }
}

#[test]
fn keyboard_highlight_follows_the_active_menu_item_and_restores_trigger_focus() {
    let mut rt = runtime("dropdown");
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Down);
    rt.settle_all();
    rt.frame(0.);
    let panel = "view:panel:0";
    assert_eq!(rt.presented_focus_key(), Some(panel));
    let highlighted = rt
        .elements()
        .into_iter()
        .filter(|node| node.effective_fill == Some(rt.state.theme.item_highlight))
        .map(|node| node.key)
        .collect::<Vec<_>>();
    assert_eq!(highlighted, [Some("view:item:0:1".to_owned())]);
    key(&mut rt, Key::Escape);
    assert_eq!(rt.presented_focus_key(), Some("view"));
}

#[test]
fn a_resting_pointer_opens_one_hint_and_its_neighbor_opens_at_once() {
    let mut rt = runtime("tooltip");
    let (x, y) = rt.find("bold").unwrap();
    rt.pointer_move(x, y);
    rt.frame(0.);
    assert_eq!(rt.state.panels.hint.active(), None);
    rt.frame(0.7);
    assert_eq!(rt.state.panels.hint.active(), Some("bold"));
    let (x, y) = rt.find("italic").unwrap();
    rt.pointer_move(x, y);
    rt.frame(0.);
    assert_eq!(rt.state.panels.hint.active(), Some("italic"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.);
    assert_eq!(rt.state.panels.hint.active(), None);
    assert_eq!(rt.state.panels.styles, [false, true]);
}
