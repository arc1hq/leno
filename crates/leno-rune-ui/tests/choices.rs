use leno_rune_ui::{ButtonKind, Checked, Controls, Status, checkbox_group, radio_group, theme};
use rune::{Color, Env, Key, Runtime, col};

fn key<S: 'static>(rt: &mut Runtime<S>, key: Key) {
    rt.key(key.into());
    rt.frame(0.0);
}

#[test]
fn group_preserves_independent_focus_and_activation_policies() {
    let mut rt = Runtime::new(
        Vec::<&'static str>::new(),
        |_, _| {
            let controls = Controls::new(theme(true)).compact(true);
            let actions = [
                ("off", Status::Disabled),
                ("wait", Status::Busy),
                ("save", Status::Enabled),
            ]
            .map(|(name, status)| {
                controls.status(status).button(
                    name,
                    name,
                    ButtonKind::Outline,
                    move |s: &mut Vec<&'static str>, _| s.push(name),
                )
            });
            col()
                .items_start()
                .child(controls.button_group("Changes", actions))
        },
        (260.0, 90.0),
        Env::default(),
    );
    rt.frame(0.0);
    assert!(rt.find_by_role("group", "Changes").is_ok());
    let busy = rt.find_by_role("button", "wait").unwrap();
    assert!(busy.busy && busy.disabled && busy.focusable);
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("wait"));
    key(&mut rt, Key::Enter);
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("save"));
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state, ["save"]);
}

#[test]
fn switches_animate_independently_and_keep_hover_off_the_label() {
    const THUMB: u32 = 0xcf_ef_ea;
    let mut rt = Runtime::new(
        [false; 2],
        |values, _| {
            let mut paint = theme(true);
            paint.thumb = Color::srgb(THUMB);
            let controls = Controls::new(paint);
            col()
                .items_start()
                .gap(8.0)
                .children(
                    ["news", "tips"]
                        .into_iter()
                        .enumerate()
                        .map(|(index, name)| {
                            controls.switch(
                                name,
                                name,
                                values[index],
                                move |s: &mut [bool; 2], on, _| s[index] = on,
                            )
                        }),
                )
        },
        (260.0, 100.0),
        Env::default(),
    );
    rt.frame(0.0);
    let start = rt.find("news-thumb").unwrap().0;
    let neighbor = rt.find("tips-thumb").unwrap().0;
    let [x, y, w, h] = rt.presented("news").unwrap().0;
    let label = (x + w - 2.0, y + h / 2.0);
    rt.pointer_move(label.0, label.1);
    rt.frame(0.5);
    let item = rt.find_by_role("switch", "news").unwrap();
    assert!(item.effective_fill.is_none());
    let track = rt
        .elements()
        .into_iter()
        .find(|el| el.key.as_deref() == Some("news-track"))
        .unwrap();
    assert_eq!(track.effective_fill, Some(theme(true).well_hover));
    rt.pointer_down(label.0, label.1);
    rt.pointer_up(label.0, label.1);
    rt.frame(0.0);
    rt.frame(0.5);
    assert_eq!(rt.state, [true, false]);
    let elements = rt.elements();
    let thumb = |name: &str| {
        elements
            .iter()
            .find(|el| el.key.as_deref() == Some(name))
            .unwrap()
            .fill
    };
    assert_eq!(thumb("tips-thumb"), Color::srgb(THUMB));
    assert_eq!(thumb("news-thumb"), theme(true).on_accent);
    assert!(rt.find("news-thumb").unwrap().0 > start);
    assert!((rt.find("tips-thumb").unwrap().0 - neighbor).abs() < 0.1);
}

#[test]
fn controlled_choices_keep_group_labels_and_skip_blocked_options() {
    let mut rt = Runtime::new(
        (Checked::Mixed, 0_usize),
        |state, _| {
            let controls = Controls::new(theme(false));
            let all = controls.checkbox(
                "everything",
                "Everything",
                state.0,
                |s: &mut (Checked, usize), on, _| s.0 = on.into(),
            );
            let sizes =
                ["small", "medium", "large"]
                    .into_iter()
                    .enumerate()
                    .map(|(index, name)| {
                        controls.disabled(index == 1).radio(
                            name,
                            name,
                            state.1 == index,
                            move |s: &mut (Checked, usize), _| s.1 = index,
                        )
                    });
            col()
                .items_start()
                .gap(12.0)
                .child(checkbox_group("Items", [all]))
                .child(radio_group("Size", sizes))
        },
        (250.0, 180.0),
        Env::default(),
    );
    rt.frame(0.0);
    assert!(rt.find_by_role("group", "Items").is_ok());
    assert!(rt.find_by_role("checkbox", "Everything").is_ok());
    assert!(rt.find_by_role("radiogroup", "Size").is_ok());
    rt.click("everything");
    assert_eq!(rt.state.0, Checked::On);
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Down);
    assert_eq!(rt.presented_focus_key(), Some("large"));
    assert_eq!(rt.state.1, 2);
}

#[test]
fn disabling_a_group_blocks_its_enabled_members_until_reenabled() {
    let mut rt = Runtime::new(
        (true, false),
        |state, _| {
            let ui = Controls::new(theme(false));
            let action = ui.button(
                "replace",
                "Replace",
                ButtonKind::Outline,
                |s: &mut (bool, bool), _| s.1 = true,
            );
            ui.disabled(state.0).button_group("Editing", [action])
        },
        (200., 80.),
        Env::default(),
    );
    rt.frame(0.);
    let (x, y) = rt.find("replace").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.);
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Enter);
    assert!(!rt.state.1);
    assert_eq!(rt.presented_focus_key(), None);
    rt.update(|state, _| state.0 = false);
    rt.frame(0.);
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Enter);
    assert!(rt.state.1);
}

#[test]
fn a_switch_reverses_from_its_visible_position_and_honors_reduced_motion() {
    let mut rt = Runtime::new(
        false,
        |state, _| {
            Controls::new(theme(false)).switch(
                "archive",
                "Archive",
                *state,
                |state: &mut bool, next, _| *state = next,
            )
        },
        (180., 60.),
        Env::default(),
    );
    rt.frame(0.);
    let x = |rt: &Runtime<bool>| rt.presented("archive-thumb").unwrap().0[0];
    let start = x(&rt);
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Text(" ".into()));
    rt.frame(1. / 30.);
    let mid = x(&rt);
    assert!(mid > start);
    key(&mut rt, Key::Text(" ".into()));
    assert!((mid - x(&rt)).abs() < 1.0);
    rt.settle_all();
    rt.frame(0.);
    assert!((start - x(&rt)).abs() < 0.5);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    key(&mut rt, Key::Text(" ".into()));
    let reduced = x(&rt);
    rt.settle_all();
    rt.frame(0.);
    assert!(reduced > mid && (reduced - x(&rt)).abs() < 0.5);
}

#[test]
fn a_disabled_switch_drops_its_custom_hover_fill_during_a_press() {
    use leno_rune_ui::theme::Color as Swatch;
    use leno_rune_ui::{Density, palette, theme::Palette};
    let mut rt = Runtime::new(
        (true, false),
        |state, _| {
            let colors = Palette::new(false).with_accent(
                Swatch::srgb(0x18_4e_49),
                Swatch::srgb(0x12_3c_38),
                Swatch::srgb(0xff_ff_ff),
            );
            Controls::new(palette(colors))
                .density(Density::Compact)
                .disabled(state.1)
                .switch("sync", "Sync", state.0, |s: &mut (bool, bool), next, _| {
                    s.0 = next;
                })
        },
        (180., 60.),
        Env::default(),
    );
    rt.frame(0.);
    let fill = |rt: &Runtime<(bool, bool)>| {
        rt.elements()
            .iter()
            .find(|e| e.key.as_deref() == Some("sync-track"))
            .unwrap()
            .effective_fill
    };
    let (x, y) = rt.find("sync-track").unwrap();
    rt.pointer_move(x, y);
    rt.frame(0.5);
    assert_eq!(fill(&rt), Some(Color::srgb(0x12_3c_38)));
    rt.pointer_down(x, y);
    rt.frame(0.);
    rt.update(|s, _| s.1 = true);
    rt.frame(0.5);
    rt.pointer_up(x, y);
    rt.frame(0.5);
    assert!(rt.state.0);
    assert_eq!(fill(&rt), Some(Color::srgb(0x18_4e_49)));
}

#[test]
fn standalone_choice_does_not_claim_the_full_width_of_a_stretched_column() {
    let mut rt = Runtime::new(
        false,
        |state, _| {
            col().w_full().child(Controls::new(theme(false)).switch(
                "sync",
                "Sync",
                *state,
                |next: &mut bool, value, _| *next = value,
            ))
        },
        (320., 80.),
        Env::default(),
    );
    rt.frame(0.);
    let [_, y, width, height] = rt.presented("sync").unwrap().0;
    let y = y + height / 2.;
    rt.pointer_move(300., y);
    rt.pointer_down(300., y);
    rt.pointer_up(300., y);
    rt.frame(0.);
    assert!(!rt.state, "full-width hit target {width}");
}

#[test]
fn busy_buttons_keep_their_size_name_and_focus_without_activating() {
    use leno_rune_ui::{ButtonSize, icons};

    for size in [
        ButtonSize::Default,
        ButtonSize::Xs,
        ButtonSize::Sm,
        ButtonSize::Lg,
    ] {
        let palette = theme(false);
        let mut rt = Runtime::new(
            (Status::Enabled, 0_u32, size),
            |s, _| {
                let button = Controls::new(theme(false))
                    .button_size(s.2)
                    .status(s.0)
                    .button_with_trailing_icon(
                        "save",
                        "Save",
                        ButtonKind::Secondary,
                        &icons::CHECK,
                        |s: &mut (Status, u32, ButtonSize), _| s.1 += 1,
                    );
                col().items_start().child(button)
            },
            (220.0, 72.0),
            Env::default(),
        );
        rt.frame(0.);
        let initial = rt.find_by_role("button", "Save").unwrap();
        assert_eq!(initial.effective_fill, Some(palette.soft));
        assert!((initial.rect[3] - size.metrics(&palette).height).abs() < 0.1);
        key(&mut rt, Key::Tab);
        rt.update(|s, _| s.0 = Status::Busy);
        rt.frame(0.);
        let busy = rt.find_by_role("button", "Save").unwrap();
        assert!(busy.busy && busy.disabled && busy.focused);
        assert_eq!(initial.rect, busy.rect);
        let [x, y, w, h] = busy.rect;
        let (sx, sy) = rt.find("save-spinner").unwrap();
        assert!(
            (sx - x - w / 2.).abs() <= 0.5 && (sy - y - h / 2.).abs() <= 0.5,
            "{sx} {sy} {:?}",
            busy.rect
        );
        key(&mut rt, Key::Enter);
        rt.click("save");
        assert_eq!(rt.state.1, 0);
        rt.update(|s, _| s.0 = Status::Enabled);
        rt.frame(0.);
        rt.click("save");
        assert_eq!(rt.state.1, 1);
    }
}

#[test]
fn spinner_wakes_only_while_motion_is_enabled() {
    for (scale, reduced) in [(1., false), (1., true), (0., false)] {
        let mut rt = Runtime::new(
            (scale, reduced),
            |s, cx| {
                cx.reduced_motion(s.1);
                Controls::new(theme(true).with_motion_scale(s.0))
                    .status(Status::Busy)
                    .button(
                        "save",
                        "Save",
                        ButtonKind::Primary,
                        |_: &mut (f32, bool), _| {},
                    )
            },
            (90.0, 32.0),
            Env::default(),
        );
        rt.frame(0.);
        assert!(rt.find("save-spinner").is_some());
        assert_eq!(rt.wake_deadline().is_some(), !reduced && scale > 0.);
    }
}

#[test]
fn link_underlines_on_hover_without_moving_the_label() {
    let mut rt = Runtime::new(
        (),
        |(), _| {
            col()
                .items_start()
                .child(Controls::new(theme(false)).button(
                    "open",
                    "Open",
                    ButtonKind::Link,
                    |(): &mut (), _| {},
                ))
        },
        (200., 64.),
        Env::default(),
    );
    rt.frame(0.);
    let initial = rt.find_by_role("button", "Open").unwrap();
    assert_eq!(initial.effective_fill, None);
    let (x, y) = rt.find("open").unwrap();
    rt.pointer_move(x, y);
    rt.frame(0.4);
    let hovered = rt.find_by_role("button", "Open").unwrap();
    assert_eq!(initial.rect, hovered.rect);
    let underline = rt
        .elements()
        .into_iter()
        .find(|el| el.effective_fill == Some(theme(false).accent))
        .unwrap();
    assert!(underline.rect[2] > 12. && underline.rect[3] <= 1.);
    rt.pointer_move(130., 60.);
    rt.frame(0.4);
    assert!(
        !rt.elements()
            .iter()
            .any(|el| el.effective_fill == Some(theme(false).accent))
    );
}

#[test]
fn joined_actions_keep_a_single_divider_when_either_side_is_disabled() {
    let paint = theme(false);
    let mut rt = Runtime::new(
        0,
        |disabled, _| {
            let ui = Controls::new(theme(false));
            let action = |id, index| {
                ui.disabled(*disabled == index).button(
                    id,
                    id,
                    ButtonKind::Outline,
                    |_: &mut i32, _| {},
                )
            };
            col()
                .items_start()
                .child(ui.button_group("History", [action("Undo", 1), action("Redo", 2)]))
        },
        (240.0, 80.0),
        Env::default(),
    );
    let mut seam = None;
    for disabled in 0..=2 {
        rt.update(|state, _| *state = disabled);
        rt.frame(0.0);
        rt.frame(0.5);
        let left = rt.find_by_role("button", "Undo").unwrap().rect;
        let right = rt.find_by_role("button", "Redo").unwrap().rect;
        let edges: Vec<_> = rt
            .elements()
            .into_iter()
            .filter(|item| item.effective_fill == Some(paint.key_edge))
            .map(|item| item.rect)
            .collect();
        assert_eq!(edges.len(), 1);
        let divider = edges[0];
        assert_eq!(divider, [left[0] + left[2], left[1], 1.0, left[3]]);
        assert_eq!(right[0], divider[0] + divider[2]);
        assert_eq!(divider, *seam.get_or_insert(divider));
    }
}
