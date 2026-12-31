use leno_rune::overlay;
use leno_rune_ui::{
    Command, CommandDialog, Menu, Panel, alert_dialog,
    command::{self, Palette},
    dialog, dropdown,
    dropdown::{Dropdown, Row},
    panel::Popup,
    popover, theme,
};
use rune::{Cx, El, Env, Key, Runtime, col, text};

struct Editor {
    actions: Dropdown,
    chosen: Vec<usize>,
    confirmation: Popup,
    removed: usize,
}

fn view(s: &Editor, _: &mut Cx<Editor>) -> El {
    let colors = theme(false);
    let menu = Menu::new(colors, "Tools").width(144.).view(
        &s.actions,
        |s: &mut Editor| &mut s.actions,
        |s, path, _| s.chosen = path.to_vec(),
    );
    let confirmation = Panel::new(
        colors,
        "Remove",
        "Remove file?",
        "This cannot be undone.",
        "Cancel",
    )
    .content(text("notes.md").key("filename"))
    .alert_dialog(
        &s.confirmation,
        |s: &mut Editor| &mut s.confirmation,
        "approve",
        "Remove",
        |s, _| {
            assert!(!s.confirmation.is_open());
            s.removed += 1;
        },
    );
    overlay::root(
        col()
            .w_full()
            .h_full()
            .padding(32.)
            .pl(200.)
            .items_start()
            .child(menu)
            .child(confirmation),
    )
}

fn runtime() -> Runtime<Editor> {
    let editor = Editor {
        actions: dropdown(
            "tools",
            vec![
                Row::label("Files"),
                Row::item("Copy").enabled(false),
                Row::separator(),
                Row::submenu("Export", vec![Row::item("Text"), Row::item("PDF")]),
            ],
        ),
        chosen: vec![],
        confirmation: alert_dialog("remove"),
        removed: 0,
    };
    let mut rt = Runtime::new(editor, view, (640., 480.), Env::default());
    rt.frame(0.);
    rt
}

fn press<S: 'static>(rt: &mut Runtime<S>, key: Key) {
    rt.key(key.into());
    rt.frame(0.);
    rt.settle_all();
    rt.frame(0.);
}

#[test]
fn menu_skips_inert_rows_and_reports_the_nested_action() {
    let mut rt = runtime();
    for key in [Key::Tab, Key::Down, Key::Right, Key::Down, Key::Enter] {
        press(&mut rt, key);
    }
    assert_eq!(rt.state.chosen, [3, 1]);
    assert!(!rt.state.actions.is_open());
    assert_eq!(rt.presented_focus_key(), Some("tools"));
}

#[test]
fn alert_mounts_custom_content_and_only_runs_confirmation_when_chosen() {
    let mut rt = runtime();
    for key in [Key::Tab, Key::Tab, Key::Enter] {
        press(&mut rt, key);
    }
    assert!(rt.find("filename").is_some());
    assert_eq!(rt.presented_focus_key(), Some("remove-close"));
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.removed, 0);
    assert!(rt.find("filename").is_none());
    assert_eq!(rt.presented_focus_key(), Some("remove-trigger"));
    for key in [Key::Enter, Key::Tab, Key::Enter] {
        press(&mut rt, key);
    }
    assert_eq!(rt.state.removed, 1);
    assert!(!rt.state.confirmation.is_open());
    assert_eq!(rt.portal_warnings(), Vec::<String>::new());
}

#[test]
fn a_controlled_dropdown_applies_only_accepted_changes() {
    let mut rt = runtime();
    rt.update(|s, _| {
        s.actions = dropdown("tools", vec![Row::checkbox("Pin", false)]).controlled(true);
    });
    rt.frame(0.);
    for key in [Key::Tab, Key::Down, Key::Enter] {
        press(&mut rt, key);
    }
    assert_eq!(rt.state.chosen, [0]);
    assert!(!rt.state.actions.rows()[0].checked);
    rt.update(|s, _| {
        assert!(s.actions.accept(&s.chosen));
    });
    rt.frame(0.);
    assert!(rt.state.actions.rows()[0].checked);
    assert!(rt.state.actions.is_open());
}

#[test]
fn an_rtl_submenu_opens_to_the_left_and_restores_the_parent() {
    let mut rt = runtime();
    rt.update(|s, _| {
        s.actions = dropdown(
            "tools",
            vec![Row::submenu("Export", vec![Row::item("Text")])],
        )
        .rtl(true);
    });
    rt.frame(0.);
    for key in [Key::Tab, Key::Down, Key::Left] {
        press(&mut rt, key);
    }
    let [x, _, _, _] = rt.presented("tools:panel:0").unwrap().0;
    let [nested, _, width, _] = rt.presented("tools:panel:1").unwrap().0;
    assert!(nested + width <= x + 5., "{nested}, {width}, {x}");
    press(&mut rt, Key::Right);
    assert!(rt.find("tools:panel:1").is_none());
    assert_eq!(rt.presented_focus_key(), Some("tools:panel:0"));
    press(&mut rt, Key::Escape);
    assert_eq!(rt.presented_focus_key(), Some("tools"));
}

#[test]
fn escape_closes_the_nested_menu_before_its_dialog() {
    let mut rt = Runtime::new(
        Editor {
            actions: dropdown("tools", vec![Row::item("Copy")]),
            chosen: vec![],
            confirmation: dialog("editor"),
            removed: 0,
        },
        |s, _| {
            let colors = theme(false);
            let menu = Menu::new(colors, "Tools").view(
                &s.actions,
                |s: &mut Editor| &mut s.actions,
                |s, path, _| s.chosen = path.to_vec(),
            );
            let dialog = Panel::new(colors, "Open", "Editor", "File settings", "Close")
                .content(menu)
                .dialog(&s.confirmation, |s: &mut Editor| &mut s.confirmation);
            overlay::root(col().w_full().h_full().center().child(dialog))
        },
        (480., 400.),
        Env::default(),
    );
    rt.frame(0.);
    for key in [Key::Tab, Key::Enter, Key::Tab, Key::Down] {
        press(&mut rt, key);
    }
    assert!(rt.state.confirmation.is_open() && rt.state.actions.is_open());
    assert_eq!(rt.presented_focus_key(), Some("tools:panel:0"));
    press(&mut rt, Key::Escape);
    assert!(rt.state.confirmation.is_open());
    assert!(!rt.state.actions.is_open());
    assert_eq!(rt.presented_focus_key(), Some("tools"));
    press(&mut rt, Key::Escape);
    assert!(!rt.state.confirmation.is_open());
    assert_eq!(rt.presented_focus_key(), Some("editor-trigger"));
    assert_eq!(rt.portal_warnings(), Vec::<String>::new());
}

#[test]
fn view_motion_applies_to_the_dialog_and_backdrop_but_keeps_explicit_transitions() {
    for custom in [false, true] {
        let popup = dialog("edit");
        let popup = if custom {
            popup.transition(rune::Transition::opacity())
        } else {
            popup
        };
        let mut rt = Runtime::new(
            popup,
            |popup, _| {
                let colors = theme(false).with_motion_scale(0.);
                let dialog = Panel::new(colors, "Edit", "Details", "Name", "Close")
                    .dialog(popup, |state: &mut Popup| state);
                overlay::root(col().w_full().h_full().child(dialog))
            },
            (480., 360.),
            Env::default(),
        );
        rt.frame(0.);
        press(&mut rt, Key::Tab);
        rt.key(Key::Enter.into());
        rt.frame(0.);
        assert!(rt.state.is_open());
        assert!(rt.presented("edit-backdrop").unwrap().1 > 0.99);
        let opacity = rt.presented("edit-title").unwrap().1;
        if custom {
            assert!(opacity < 0.01);
        } else {
            assert!(opacity > 0.99, "{opacity}");
        }
    }
}

#[test]
fn oversized_content_keeps_panel_actions_in_view() {
    for anchored in [false, true] {
        let popup = if anchored {
            popover("edit")
        } else {
            dialog("edit")
        };
        let mut rt = Runtime::new(
            (popup, anchored),
            |(popup, anchored), _| {
                let panel = Panel::new(
                    theme(false).with_motion_scale(0.),
                    "Edit",
                    "Details",
                    "Name",
                    "Done",
                )
                .content(col().h(520.).w_full().child(text("History")));
                let control = if *anchored {
                    panel.popover(popup, |s: &mut (Popup, bool)| &mut s.0)
                } else {
                    panel.dialog(popup, |s: &mut (Popup, bool)| &mut s.0)
                };
                overlay::root(
                    col()
                        .w_full()
                        .h_full()
                        .padding(8.)
                        .items_center()
                        .child(control),
                )
            },
            (236., 208.),
            Env::default(),
        );
        rt.frame(0.);
        press(&mut rt, Key::Tab);
        press(&mut rt, Key::Enter);
        let [x, y, w, h] = rt.presented("edit").unwrap().0;
        let [left, top, width, height] = rt.presented("edit-close").unwrap().0;
        assert!(
            y >= 0. && y + h <= 208.,
            "anchored={anchored} bounds={x},{y} {w}×{h}"
        );
        assert!(
            x <= left && y <= top && left + width <= x + w && top + height <= y + h,
            "anchored={anchored} bounds={x},{y} {w}×{h}, close={left},{top} {width}×{height}"
        );
        rt.pointer_down(left + width / 2., top + height / 2.);
        rt.pointer_up(left + width / 2., top + height / 2.);
        rt.frame(0.);
        assert!(!rt.state.0.is_open());
    }
}

#[test]
fn disabled_dialog_trigger_ignores_pointer_and_keyboard() {
    let mut rt = Runtime::new(
        dialog("edit"),
        |popup, _| {
            let panel = Panel::new(theme(false), "Edit", "Details", "Name", "Done")
                .disabled(true)
                .dialog(popup, |s: &mut Popup| s);
            overlay::root(col().w_full().h_full().center().child(panel))
        },
        (360., 240.),
        Env::default(),
    );
    rt.frame(0.);
    press(&mut rt, Key::Tab);
    assert_ne!(rt.presented_focus_key(), Some("edit-trigger"));
    let (x, y) = rt.find("edit-trigger").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.);
    assert!(!rt.state.is_open());
}

#[test]
fn held_enter_cannot_cancel_or_confirm_a_new_alert() {
    let mut rt = runtime();
    for key in [Key::Tab, Key::Tab, Key::Enter] {
        press(&mut rt, key);
    }
    for action in ["remove-close", "approve"] {
        assert_eq!(rt.presented_focus_key(), Some(action));
        rt.physical_key_input(
            rune::PhysicalInput::Key {
                key: rune::PhysicalKeyCode::Enter,
                mods: rune::Mods::default(),
                pressed: true,
                repeat: true,
                text: None,
                consumed_mods: rune::Mods::default(),
            },
            Key::Enter.into(),
            None,
        );
        rt.frame(0.);
        assert!(
            rt.state.confirmation.is_open(),
            "Repeated Return activated {action}"
        );
        assert_eq!(rt.state.removed, 0);
        press(&mut rt, Key::Tab);
    }
}

#[test]
fn dialogs_appear_and_leave_at_once_with_motion_off() {
    type Still = (Popup, Palette);
    fn view(s: &Still, _: &mut Cx<Still>) -> El {
        let t = theme(false).with_motion_scale(0.0);
        let panel = Panel::new(t, "Open", "Title", "Text", "Close");
        let items = [command::Item::new("new", "New file")];
        let command = CommandDialog::new(Command::new("commands", "Commands"));
        overlay::root(
            col()
                .w_full()
                .h_full()
                .child(panel.dialog(&s.0, |s: &mut Still| &mut s.0))
                .child(command.build(t, &s.1, &items, |s: &mut Still| &mut s.1, |_, _, _| {})),
        )
    }
    let models = (dialog("dialog"), Palette::new("commands"));
    let mut rt = Runtime::new(models, view, (640., 480.), Env::default());
    rt.frame(0.);
    for key in ["dialog", "commands-dialog"] {
        let palette = key != "dialog";
        rt.update(move |s, tx| {
            if palette {
                s.1.open(tx);
            } else {
                s.0.open(tx);
            }
        });
        rt.frame(0.);
        rt.frame(0.016);
        let shown = rt.presented(key).map(|(_, opacity)| opacity);
        assert!(
            shown.is_some_and(|opacity| opacity > 0.99),
            "{key} {shown:?}"
        );
        rt.key(Key::Escape.into());
        rt.frame(0.);
        rt.frame(0.016);
        assert!(rt.presented(key).is_none(), "{key} is still leaving");
    }
}
