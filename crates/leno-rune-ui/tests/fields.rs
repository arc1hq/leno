use leno_rune_ui::{Input, InputEvent, Tabs, theme};
use rune::{Cx, El, Env, Key, Runtime, TextEdit, text};

fn key<S: 'static>(rt: &mut Runtime<S>, key: Key) {
    rt.key(key.into());
    rt.frame(0.0);
}

#[derive(Default)]
struct Draft {
    edit: TextEdit,
    changes: Vec<String>,
    disabled: bool,
}

fn editor(s: &Draft, _: &mut Cx<Draft>) -> El {
    Input::new("query", "Search")
        .clear("reset", "Reset search")
        .compact(true)
        .disabled(s.disabled)
        .build(
            theme(true),
            &s.edit,
            |s: &mut Draft| &mut s.edit,
            |s, event, _| {
                if event == InputEvent::Change {
                    s.changes.push(s.edit.text.clone());
                }
            },
        )
}

#[test]
fn label_and_keyboard_clear_target_the_same_editor() {
    let mut rt = Runtime::new(Draft::default(), editor, (180.0, 100.0), Env::default());
    rt.frame(0.0);
    let input = rt.find_by_role("textbox", "Search").unwrap();
    assert_eq!(input.key.as_deref(), Some("query"));
    assert!(rt.find("reset").is_none());
    rt.click("query-label");
    key(&mut rt, Key::Text("café".into()));
    assert!(rt.find_by_role("button", "Reset search").is_ok());
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("reset"));
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.changes, ["café", ""]);
    assert!(rt.find("reset").is_none());
    assert_eq!(rt.presented_focus_key(), Some("query"));
}

#[test]
fn a_disabled_filled_input_ignores_clear_and_edits_until_reenabled() {
    let mut rt = Runtime::new(Draft::default(), editor, (140.0, 100.0), Env::default());
    rt.frame(0.0);
    key(&mut rt, Key::Tab);
    rt.paste("A query longer than the available space");
    rt.frame(0.5);
    let [x, _, width, _] = rt.presented("reset").unwrap().0;
    assert!(x > 0.0 && x + width <= 140.0);
    let (x, y) = rt.find("reset").unwrap();
    rt.update(|s, _| s.disabled = true);
    rt.frame(0.5);
    assert!(rt.find("reset").is_none());
    assert!(rt.find_by_role("textbox", "Search").unwrap().disabled);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    key(&mut rt, Key::Text("!".into()));
    assert_eq!(rt.presented_focus_key(), None);
    assert_eq!(
        rt.state.edit.text,
        "A query longer than the available space"
    );
    rt.update(|s, _| s.disabled = false);
    rt.frame(0.5);
    rt.click("reset");
    assert_eq!(rt.state.edit.text, "");
    assert_eq!(rt.presented_focus_key(), Some("query"));
}

#[test]
fn missing_selection_uses_the_first_tab_for_focus_panel_and_indicator() {
    let mut rt = Runtime::new(
        String::from("removed"),
        |selected, _| {
            Tabs::new("account", "Account")
                .tab("profile", "Profile")
                .tab("privacy", "Privacy")
                .build(
                    theme(false),
                    selected,
                    |key| text(key).key(format!("{key}-content")),
                    |s: &mut String, next, _| next.clone_into(s),
                )
        },
        (240.0, 120.0),
        Env::default(),
    );
    rt.frame(0.5);
    assert!(rt.find_by_role("tablist", "Account").is_ok());
    assert!(rt.find_by_role("tabpanel", "Profile").is_ok());
    assert!(rt.find("profile-content").is_some());
    assert!(rt.find("privacy-content").is_none());
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("profile"));
    key(&mut rt, Key::Left);
    rt.frame(0.5);
    assert_eq!(rt.state, "privacy");
    assert!(rt.find_by_role("tabpanel", "Privacy").is_ok());
    assert!(rt.find("profile-content").is_none());
    let (line, _) = rt.find("account-underline").unwrap();
    let (tab, _) = rt.find("privacy").unwrap();
    assert!((line - tab).abs() < 1.0);
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("privacy-panel"));
}

#[test]
fn narrow_tabs_keep_full_accessible_names_and_click_targets_in_both_sizes() {
    for compact in [false, true] {
        let mut rt = Runtime::new(
            (compact, String::from("overview")),
            |(compact, selected), _| {
                Tabs::new("settings", "Settings")
                    .tab("overview", "Account overview")
                    .tab("notifications", "Notification preferences")
                    .compact(*compact)
                    .build(
                        theme(*compact),
                        selected,
                        |key| text(key),
                        |s: &mut (bool, String), next, _| next.clone_into(&mut s.1),
                    )
            },
            (164.0, 120.0),
            Env::default(),
        );
        rt.frame(0.5);
        let tab = rt.find_by_role("tab", "Notification preferences").unwrap();
        let [x, _, width, _] = tab.rect;
        assert!(x > 0.0 && width > 0.0 && x + width <= 164.0);
        rt.click("notifications");
        assert_eq!(rt.state.1, "notifications");
        assert!(
            rt.find_by_role("tabpanel", "Notification preferences")
                .is_ok()
        );
    }
}

#[test]
fn pressing_the_field_inset_focuses_the_editor() {
    let mut rt = Runtime::new(Draft::default(), editor, (180.0, 100.0), Env::default());
    rt.frame(0.0);
    let [x, y, _, h] = rt.presented("query").unwrap().0;
    rt.pointer_move(x - 4.0, y + h / 2.0);
    assert_eq!(rt.cursor(), rune::Cursor::Text);
    rt.pointer_down(x - 4.0, y + h / 2.0);
    rt.pointer_up(x - 4.0, y + h / 2.0);
    rt.frame(0.0);
    key(&mut rt, Key::Text("w".into()));
    assert_eq!(rt.state.edit.text, "w");
    assert_eq!(rt.state.changes, ["w"]);
}

#[test]
fn tab_indicators_travel_while_the_new_panel_mounts_immediately() {
    use leno_rune_ui::TabVariant;
    for variant in [TabVariant::Line, TabVariant::Pill] {
        let mut rt = Runtime::new(
            (variant, String::from("a")),
            |(style, selected), _| {
                Tabs::new("motion", "Motion")
                    .variant(*style)
                    .tab("a", "A")
                    .tab("b", "Long B")
                    .tab("c", "Third")
                    .build(
                        theme(false),
                        selected,
                        |value| text(value),
                        |s: &mut (TabVariant, String), next, _| next.clone_into(&mut s.1),
                    )
            },
            (280., 130.),
            Env::default(),
        );
        rt.frame(0.);
        let x = |runtime: &Runtime<(TabVariant, String)>, id: &str| {
            let key = if variant == TabVariant::Pill {
                format!("motion-pill-{id}")
            } else {
                "motion-underline".to_owned()
            };
            runtime.presented(&key).unwrap().0[0]
        };
        let start = x(&rt, "a");
        let (px, py) = rt.find("c").unwrap();
        rt.pointer_down(px, py);
        rt.pointer_up(px, py);
        rt.frame(1. / 60.);
        assert_eq!(rt.state.1, "c");
        assert!(rt.find("c-panel").is_some());
        let first = x(&rt, "c");
        rt.frame(1. / 60.);
        let second = x(&rt, "c");
        for _ in 2..6 {
            rt.frame(1. / 60.);
        }
        let at_100ms = x(&rt, "c");
        for _ in 6..18 {
            rt.frame(1. / 60.);
        }
        let at_300ms = x(&rt, "c");
        rt.settle_all();
        rt.frame(0.);
        let end = x(&rt, "c");
        assert!(
            (at_300ms - end).abs() < 0.001,
            "{variant:?} {at_300ms} {end}"
        );
        let progress = (at_100ms - start) / (end - start);
        assert!((0.82..0.94).contains(&progress), "{variant:?} {progress}");
        assert!(
            start <= first && first < second && second < end,
            "{variant:?} {start} {first} {second} {end}"
        );
        key(&mut rt, Key::Left);
        assert_eq!(rt.state.1, "b");
        rt.frame(1. / 60.);
        let returning = x(&rt, "b");
        assert!(start < returning && returning < end);
        key(&mut rt, Key::Right);
        let reversed = x(&rt, "c");
        assert!(
            (reversed - returning).abs() < 1.,
            "{variant:?} {returning} {reversed}"
        );
        assert!(rt.find("c-panel").is_some());
        for _ in 0..18 {
            rt.frame(1. / 60.);
        }
        assert!((x(&rt, "c") - end).abs() < 0.001);
        rt.set_system_reduced_motion(true);
        rt.frame(0.);
        key(&mut rt, Key::Home);
        assert!((x(&rt, "a") - start).abs() < 1.);
    }
}

#[test]
fn unavailable_tabs_can_be_discovered_without_selecting_them() {
    use leno_rune_ui::{Density, TabVariant};
    let mut rt = Runtime::new(
        String::from("write"),
        |selected, _| {
            Tabs::new("views", "Views")
                .density(Density::Compact)
                .variant(TabVariant::Pill)
                .tab("write", "Write")
                .tab_enabled("locked", "Locked", false)
                .tab("read", "Read")
                .build(
                    theme(false),
                    selected,
                    |value| text(value),
                    |state: &mut String, next, _| next.clone_into(state),
                )
        },
        (280., 130.),
        Env::default(),
    );
    rt.frame(0.);
    let locked = rt.find_by_role("tab", "Locked").unwrap();
    assert!(locked.disabled && locked.focusable);
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Right);
    assert_eq!(rt.presented_focus_key(), Some("locked"));
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state, "write");
    key(&mut rt, Key::Right);
    assert_eq!(rt.state, "read");
    rt.click("locked");
    assert_eq!(rt.state, "read");
    rt.update(|s, _| "locked".clone_into(s));
    rt.frame(0.);
    assert!(rt.find("write-panel").is_some());
    assert!(rt.find("locked-panel").is_none());
}

#[test]
fn manual_rtl_tabs_obey_edges_and_wait_for_keyboard_activation() {
    use leno_rune_ui::tabs::Activation;
    let mut rt = Runtime::new(
        String::from("first"),
        |selected, _| {
            Tabs::new("manual", "Manual")
                .activation(Activation::Manual)
                .looping(false)
                .rtl(true)
                .tab("first", "First")
                .tab("second", "Second")
                .tab("second", "Duplicate")
                .build(
                    theme(false),
                    selected,
                    |key| text(key),
                    |selected: &mut String, next, _| next.clone_into(selected),
                )
        },
        (300., 140.),
        Env::default(),
    );
    rt.frame(0.);
    assert!(rt.find_by_role("tab", "Duplicate").is_err());
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Right);
    assert_eq!(rt.presented_focus_key(), Some("first"));
    key(&mut rt, Key::Left);
    assert_eq!(rt.presented_focus_key(), Some("second"));
    assert_eq!(rt.state, "first");
    key(&mut rt, Key::Left);
    assert_eq!(rt.presented_focus_key(), Some("second"));
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state, "second");
    assert!(rt.find("second-panel").is_some());
}

#[test]
fn vertical_tabs_match_the_panel_edge_and_move_between_rows() {
    use leno_rune_ui::{Orientation, TabVariant};

    for variant in [TabVariant::Line, TabVariant::Pill] {
        for (compact, rtl, width, rail) in [(false, false, 248., 96.), (true, true, 232., 88.)] {
            let mut rt = Runtime::new(
                (variant, compact, rtl, String::from("profile")),
                |(variant, compact, rtl, selected), _| {
                    Tabs::new("settings", "Settings")
                        .orientation(Orientation::Vertical)
                        .variant(*variant)
                        .compact(*compact)
                        .rtl(*rtl)
                        .tab("profile", "Profile")
                        .tab("security", "Security and account recovery")
                        .tab("alerts", "Alerts")
                        .build(
                            theme(false),
                            selected,
                            |key| text(key),
                            |s: &mut (TabVariant, bool, bool, String), next, _| {
                                next.clone_into(&mut s.3);
                            },
                        )
                },
                (width, 130.),
                Env::default(),
            );
            rt.frame(0.);
            let strip = rt.find_by_role("tablist", "Settings").unwrap().rect;
            let panel = rt.find_by_role("tabpanel", "Profile").unwrap().rect;
            let first = rt.presented("profile").unwrap().0;
            let middle = rt
                .find_by_role("tab", "Security and account recovery")
                .unwrap()
                .rect;
            let last = rt.presented("alerts").unwrap().0;
            assert!((strip[2] - rail).abs() < 0.1, "{strip:?}");
            assert!((panel[2] - (width - rail - 16.)).abs() < 0.1, "{panel:?}");
            let gap = if rtl {
                strip[0] - panel[0] - panel[2]
            } else {
                panel[0] - strip[0] - strip[2]
            };
            assert!((gap - 16.).abs() < 0.1, "{strip:?} {panel:?}");
            assert!(first[1] + first[3] <= middle[1] && middle[1] + middle[3] <= last[1]);
            let indicator = |key| match variant {
                TabVariant::Line => String::from("settings-underline"),
                TabVariant::Pill => format!("settings-pill-{key}"),
            };
            let initial = rt.presented(&indicator("profile")).unwrap().0;
            let expected_edge = if rtl {
                first[0]
            } else {
                first[0] + first[2] - initial[2]
            };
            assert!(
                (initial[0] - expected_edge).abs() < 0.5,
                "{first:?} {initial:?}"
            );
            key(&mut rt, Key::Tab);
            key(&mut rt, Key::Right);
            assert_eq!(rt.presented_focus_key(), Some("profile"));
            key(&mut rt, Key::Down);
            assert_eq!(rt.state.3, "security");
            assert!(rt.find("security-panel").is_some());
            rt.frame(1. / 60.);
            let moving = rt.presented(&indicator("security")).unwrap().0;
            assert!(
                initial[1] < moving[1] && moving[1] < middle[1],
                "{initial:?} {moving:?} {middle:?}"
            );
            rt.settle_all();
            rt.frame(0.);
            let end = rt.presented(&indicator("security")).unwrap().0;
            assert!((middle[1] - end[1]).abs() < 0.5 && (middle[3] - end[3]).abs() < 0.5);
            rt.set_system_reduced_motion(true);
            rt.frame(0.);
            key(&mut rt, Key::Up);
            assert_eq!(rt.state.3, "profile");
            assert_eq!(rt.presented(&indicator("profile")).unwrap().0, initial);
        }
    }
}

#[test]
fn vertical_manual_tabs_respect_disabled_states_and_commit_on_enter() {
    use leno_rune_ui::{Orientation, tabs::Activation};
    let mut rt = Runtime::new(
        (false, String::from("first")),
        |(disabled, selected), _| {
            Tabs::new("manual", "Manual")
                .orientation(Orientation::Vertical)
                .activation(Activation::Manual)
                .looping(false)
                .tab("first", "First")
                .tab_enabled("unavailable", "Unavailable", false)
                .tab("last", "Last")
                .disabled(*disabled)
                .build(
                    theme(false),
                    selected,
                    |key| text(key),
                    |s: &mut (bool, String), next, _| next.clone_into(&mut s.1),
                )
        },
        (232., 140.),
        Env::default(),
    );
    rt.frame(0.);
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Up);
    assert_eq!(rt.presented_focus_key(), Some("first"));
    key(&mut rt, Key::Down);
    assert_eq!(rt.presented_focus_key(), Some("unavailable"));
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.1, "first");
    key(&mut rt, Key::Down);
    assert_eq!(rt.presented_focus_key(), Some("last"));
    assert_eq!(rt.state.1, "first");
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.1, "last");
    let first = rt.find("first").unwrap();
    rt.update(|s, _| s.0 = true);
    rt.frame(0.);
    rt.pointer_down(first.0, first.1);
    rt.pointer_up(first.0, first.1);
    rt.frame(0.);
    assert_eq!(rt.state.1, "last");
}
