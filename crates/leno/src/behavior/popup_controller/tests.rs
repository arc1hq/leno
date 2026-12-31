use super::geometry::{
    Align, BoxTransform, Bridge, PlacementSide, arrow_offset, on_scrollbar, point_anchor,
};
use super::*;
use crate::behavior::hover::Part;
use crate::{Modal, Side};

type Controller = PopupController<u8, &'static str, u32>;
type Event = Input<u8, &'static str, u32>;
type Output = Effect<u8, &'static str, u32>;

fn popup(options: Options) -> Controller {
    let mut popup = Controller::new(options);
    for (key, payload) in [(1, "Ada"), (2, "Grace")] {
        popup.register(Trigger {
            key,
            payload: Some(payload),
            disabled: false,
        });
    }
    popup
}

fn press(key: u8) -> Event {
    Input::Interact(Interaction::Press(key, Source::Mouse))
}

fn enter(key: u8) -> Event {
    Input::Interact(Interaction::Enter {
        key,
        source: Source::Mouse,
        warm: false,
    })
}

fn open() -> Event {
    Input::Open(Open::default())
}
fn close() -> Event {
    Input::Close(Close::default())
}

fn no_effects(effects: &[Output]) {
    assert_eq!(effects, Vec::new());
}

#[test]
fn payload_precedes_open_and_switching_only_changes_payload() {
    let mut p = popup(Options::default());
    let effects = p.on(press(1), Ms(1));
    assert!(matches!(
        &effects[..],
        [
            Effect::Requested(Request::Payload {
                trigger: Some(1),
                payload: Some("Ada"),
                ..
            }),
            Effect::Requested(Request::Open {
                trigger: Some(1),
                payload: Some("Ada"),
                reason: Reason::TriggerPress,
                ..
            }),
            Effect::Changed(true),
            ..,
            Effect::Complete(true)
        ]
    ));
    let session = p.session();
    let effects = p.on(press(2), Ms(2));
    assert!(matches!(
        &effects[..],
        [
            Effect::Requested(Request::Payload {
                payload: Some("Grace"),
                ..
            }),
            Effect::Reposition
        ]
    ));
    assert_eq!(p.payload(), Some(&"Grace"));
    assert_eq!(p.session(), session);
    assert!(p.expanded(&2) && !p.expanded(&1));
    assert_eq!(p.on(Input::Focus, Ms(3)), [Effect::FocusTrigger(2)]);
    p.on(press(2), Ms(4));
    assert!(!p.is_open());
    assert_eq!(p.payload(), Some(&"Grace"));
}

#[test]
fn vetoed_payload_keeps_previous_data_but_moves_trigger() {
    let mut p = popup(Options::default());
    p.on(press(1), Ms(0));
    p.on_with(press(2), Ms(1), |request| {
        !matches!(request, Request::Payload { .. })
    });
    assert_eq!(p.active(), Some(&2));
    assert_eq!(p.payload(), Some(&"Ada"));
}

#[test]
fn canceled_open_announces_rollback_even_when_rollback_is_vetoed() {
    let mut p = popup(Options::default());
    p.on(press(1), Ms(0));
    p.on(close(), Ms(1));
    let mut heard = Vec::new();
    p.on_with(press(2), Ms(2), |request| {
        heard.push(request.clone());
        matches!(
            request,
            Request::Payload {
                payload: Some("Grace"),
                ..
            }
        )
    });
    assert!(matches!(
        &heard[..],
        [
            Request::Payload {
                trigger: Some(2),
                payload: Some("Grace"),
                ..
            },
            Request::Open {
                payload: Some("Grace"),
                ..
            },
            Request::Payload {
                trigger: Some(1),
                payload: Some("Ada"),
                ..
            }
        ]
    ));
    assert_eq!(p.active(), Some(&1));
    assert_eq!(p.payload(), Some(&"Ada"));
    assert!(!p.is_open());
    assert_eq!(p.session(), None);
}

#[test]
fn reopening_distinguishes_omission_from_clearing_and_moves_an_accepted_anchor() {
    let mut p = popup(Options::default());
    p.on(press(1), Ms(0));
    let anchor = Some(point_anchor([40.0, 20.0]));
    let replace = Input::Open(Open {
        payload: Payload::Set("New"),
        anchor,
        ..Open::default()
    });
    p.on_with(replace.clone(), Ms(1), |_| false);
    assert_eq!(p.anchor(), None);
    p.on(replace.clone(), Ms(2));
    assert_eq!(p.anchor(), anchor);
    assert_eq!(p.active(), Some(&1));
    no_effects(&p.on(replace, Ms(3)));
    no_effects(&p.on(open(), Ms(4)));
    assert_eq!(p.payload(), Some(&"New"));
    p.on(
        Input::Open(Open {
            payload: Payload::Clear,
            ..Open::default()
        }),
        Ms(5),
    );
    assert_eq!(p.payload(), None);
    p.on(press(2), Ms(6));
    assert_eq!(p.anchor(), None);
}

#[test]
fn controlled_requests_chain_until_tick_end_and_settle_once_when_synced() {
    let mut p = popup(Options {
        open: Some(false),
        default_open: true,
        ..Options::default()
    });
    assert!(!p.is_open());
    p.on(press(1), Ms(0));
    assert!(p.latest() && !p.is_open());
    let session = p.session().unwrap();
    no_effects(&p.on(Input::SetOpen(true, Reason::Imperative), Ms(0)));
    p.on(Input::EndTick, Ms(0));
    assert!(!p.latest());
    p.on(Input::Sync(true), Ms(2));
    assert_eq!(p.opener(), Opener::Pointer);
    let result = Close {
        value: Some(41),
        ..Close::new(Reason::EscapeKey, Source::Keyboard)
    };
    assert_eq!(
        p.on(Input::Close(result.clone()), Ms(3)),
        [Effect::Requested(Request::Close(result.clone()))]
    );
    assert!(p.is_open() && !p.latest());
    p.on(Input::EndTick, Ms(3));
    let effects = p.on(Input::Sync(false), Ms(8));
    assert!(effects.contains(&Effect::Settled(session, result)));
    assert!(effects.contains(&Effect::Complete(false)));
    no_effects(&p.on(Input::Sync(false), Ms(9)));
}

#[test]
fn toggle_reverses_a_pending_controlled_open() {
    let mut p = popup(Options {
        open: Some(false),
        ..Options::default()
    });
    p.on(open(), Ms(0));
    let session = p.session().unwrap();
    let asked = p.on(Input::Toggle(Reason::TriggerPress), Ms(0));
    assert!(matches!(&asked[..], [Effect::Requested(Request::Close(_))]));
    assert!(!p.latest());
    assert_eq!(
        p.on(Input::Sync(false), Ms(1)),
        [Effect::Settled(
            session,
            Close::new(Reason::TriggerPress, Source::Programmatic)
        )]
    );
}

#[test]
fn vetoed_close_does_not_leak_reason_value_or_focus_policy() {
    let mut p = popup(Options {
        open: Some(false),
        ..Options::default()
    });
    p.on(Input::Sync(true), Ms(0));
    let session = p.session().unwrap();
    let declined = Close {
        value: Some(99),
        focus: Some(ReturnMode::None),
        ..Close::new(Reason::OutsidePress, Source::Mouse)
    };
    p.on_with(Input::Close(declined), Ms(2), |_| false);
    assert!(p.latest());
    let effects = p.on(Input::Sync(false), Ms(4));
    assert!(effects.contains(&Effect::Settled(session, Close::default())));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::ReturnFocus(ReturnMode::Now, _)))
    );
}

#[test]
fn result_handles_abort_and_destroy_without_stale_callbacks() {
    let mut p = popup(Options::default());
    p.on(open(), Ms(0));
    let first = p.session().unwrap();
    assert!(
        p.on(Input::Abort(first), Ms(1))
            .contains(&Effect::Settled(first, Close::default()))
    );
    p.on(open(), Ms(2));
    let second = p.session().unwrap();
    assert_ne!(first, second);
    no_effects(&p.on(Input::Abort(first), Ms(3)));
    assert!(p.on(Input::Destroy, Ms(4)).contains(&Effect::Settled(
        second,
        Close::new(Cause::Unmount, Source::Programmatic)
    )));
    no_effects(&p.on(Input::Destroy, Ms(5)));
    no_effects(&p.on(open(), Ms(6)));
    assert!(!p.mounted());
}

#[test]
fn refusal_reports_deliberate_attempts_and_ignores_focus_loss() {
    let mut p = popup(Options {
        dismissible: false,
        ..Options::default()
    });
    p.on(open(), Ms(0));
    for cause in [
        Cause::Back,
        Reason::EscapeKey.into(),
        Reason::Swipe.into(),
        Reason::OutsidePress.into(),
    ] {
        assert_eq!(
            p.on(Input::Close(Close::new(cause, Source::Touch)), Ms(1)),
            [Effect::DismissAttempt(cause, Source::Touch)]
        );
    }
    for cause in [Cause::WindowBlur, Reason::FocusOut.into()] {
        no_effects(&p.on(Input::Close(Close::new(cause, Source::Keyboard)), Ms(2)));
    }
    assert!(p.is_open());
    p.on(
        Input::Close(Close::new(Reason::ClosePress, Source::Mouse)),
        Ms(3),
    );
    assert!(!p.is_open());
}

fn animated() -> Controller {
    popup(Options {
        motion: Motion {
            enter: Ms(10),
            exit: Ms(20),
            backdrop_exit: Ms(30),
        },
        ..Options::default()
    })
}

#[test]
fn enter_and_exit_wait_for_completion_and_release_the_layer_at_close() {
    let mut p = animated();
    p.on(press(1), Ms(1));
    assert_eq!(p.wake_at(), Some(Ms(11)));
    no_effects(&p.on(Input::Wake, Ms(10)));
    assert_eq!(p.on(Input::Wake, Ms(11)), [Effect::Complete(true)]);
    let effects = p.on(close(), Ms(12));
    assert!(effects.contains(&Effect::ReleaseLayer));
    assert!(p.exiting() && !p.is_open() && p.mounted());
    assert!(p.controls(&1) && !p.expanded(&1));
    let animation = p.animation().unwrap();
    no_effects(&p.on(Input::Finished(animation, AnimationPart::Content), Ms(13)));
    assert_eq!(p.wake_at(), Some(Ms(42)));
    assert_eq!(
        p.on(Input::Finished(animation, AnimationPart::Backdrop), Ms(14)),
        [Effect::Complete(false)]
    );
    assert!(!p.mounted() && !p.controls(&1));
    no_effects(&p.on(Input::Wake, Ms(42)));
}

#[test]
fn reopening_cancels_exit_and_obsolete_completions() {
    let mut p = animated();
    p.on(open(), Ms(0));
    let entering = p.animation().unwrap();
    assert!(p.on(close(), Ms(2)).contains(&Effect::Cancel(entering)));
    let exiting = p.animation().unwrap();
    assert!(p.on(open(), Ms(3)).contains(&Effect::Cancel(exiting)));
    for old in [entering, exiting] {
        no_effects(&p.on(Input::Finished(old, AnimationPart::Content), Ms(4)));
    }
    assert_eq!(p.on(Input::Wake, Ms(13)), [Effect::Complete(true)]);
    assert!(p.is_open() && p.mounted());
    p.on(close(), Ms(14));
    no_effects(&p.on(Input::Wake, Ms(34)));
    assert_eq!(p.on(Input::Wake, Ms(44)), [Effect::Complete(false)]);
}

#[test]
fn late_content_and_unbinding_mid_exit_complete_once() {
    let mut p = animated();
    p.on(Input::Unbind, Ms(0));
    p.on(open(), Ms(1));
    assert!(p.mounted() && !p.showing());
    assert_eq!(p.wake_at(), None);
    p.on(Input::Bind, Ms(50));
    assert!(p.showing());
    assert_eq!(p.wake_at(), Some(Ms(60)));
    p.on(close(), Ms(60));
    let effects = p.on(Input::Unbind, Ms(61));
    assert!(matches!(
        &effects[..],
        [Effect::Cancel(_), Effect::Complete(false)]
    ));
    assert!(!p.mounted());
    no_effects(&p.on(Input::Wake, Ms(100)));
}

#[test]
fn hover_waits_ignores_touch_and_preaborted_open_then_crosses_the_gap() {
    let mut p = popup(Options {
        preset: Preset::HoverCard,
        ..Options::default()
    });
    p.on(
        Input::Interact(Interaction::Enter {
            key: 1,
            source: Source::Touch,
            warm: false,
        }),
        Ms(0),
    );
    assert_eq!(p.wake_at(), None);
    p.on(enter(1), Ms(1));
    assert_eq!(
        p.on(
            Input::Open(Open {
                aborted: true,
                ..Open::default()
            }),
            Ms(3)
        ),
        [Effect::Unopened(Reason::Imperative, Source::Programmatic)]
    );
    assert_eq!(p.wake_at(), Some(Ms(601)));
    p.on(Input::Wake, Ms(601));
    assert_eq!(p.opener(), Opener::Hover);
    p.set_bridge([0.0, 0.0, 30.0, 20.0], [0.0, 60.0, 100.0, 50.0]);
    p.on(
        Input::Interact(Interaction::Leave(Part::Trigger, [30.0, 20.0])),
        Ms(603),
    );
    p.on(Input::Interact(Interaction::Move([40.0, 40.0])), Ms(604));
    assert!(p.tracking_pointer());
    p.on(Input::Interact(Interaction::EnterContent), Ms(610));
    assert!(!p.tracking_pointer());
    p.on(
        Input::Interact(Interaction::Leave(Part::Popup, [120.0, 100.0])),
        Ms(615),
    );
    assert_eq!(p.wake_at(), Some(Ms(915)));
    p.on(Input::Wake, Ms(915));
    assert!(!p.is_open());
}

#[test]
fn hover_switches_immediately_and_press_pins_until_next_press() {
    let mut p = popup(Options {
        hover: Some(Delays {
            open: Ms(5),
            close: Ms(2),
        }),
        ..Options::default()
    });
    p.on(enter(1), Ms(0));
    p.on(Input::Wake, Ms(5));
    p.on(enter(2), Ms(6));
    assert_eq!(p.payload(), Some(&"Grace"));
    p.on(press(2), Ms(8));
    p.on(
        Input::Interact(Interaction::Leave(Part::Trigger, [0.0, 0.0])),
        Ms(9),
    );
    assert_eq!(p.wake_at(), None);
    assert!(p.is_open());
    assert_eq!(p.opener(), Opener::Pointer);
    p.on(press(2), Ms(10));
    assert!(!p.is_open());
}

#[test]
fn window_blur_cancels_pending_hover_and_focus_opens() {
    for event in [
        enter(1),
        Input::Interact(Interaction::FocusTrigger(1, Source::Keyboard)),
    ] {
        let mut card = popup(Options {
            preset: Preset::HoverCard,
            ..Options::default()
        });
        card.on(event, Ms(0));
        assert_eq!(card.wake_at(), Some(Ms(600)));
        let blur = Input::Interact(Interaction::WindowBlur {
            external_frame: false,
        });
        no_effects(&card.on(blur, Ms(50)));
        assert_eq!(card.wake_at(), None);
        no_effects(&card.on(Input::Wake, Ms(600)));
        assert!(!card.is_open());
        assert_eq!(card.wake_at(), None);
        card.on(enter(1), Ms(700));
        card.on(Input::Wake, Ms(1300));
        assert!(card.is_open());
    }
}

#[test]
fn focus_delays_cancel_and_tooltip_opens_immediately_without_stealing_focus() {
    let mut card = popup(Options {
        preset: Preset::HoverCard,
        ..Options::default()
    });
    let focus = Input::Interact(Interaction::FocusTrigger(1, Source::Keyboard));
    card.on(focus.clone(), Ms(0));
    assert_eq!(card.wake_at(), Some(Ms(600)));
    card.on(
        Input::Interact(Interaction::Focus(FocusLocation::Outside)),
        Ms(100),
    );
    no_effects(&card.on(Input::Wake, Ms(600)));
    card.on(enter(2), Ms(701));
    card.register(Trigger {
        key: 2,
        payload: None,
        disabled: true,
    });
    no_effects(&card.on(Input::Wake, Ms(1301)));
    let mut tooltip = popup(Options {
        preset: Preset::Tooltip,
        ..Options::default()
    });
    let opened = tooltip.on(focus, Ms(1));
    assert!(tooltip.is_open());
    assert!(
        !opened
            .iter()
            .any(|effect| matches!(effect, Effect::InitialFocus(_)))
    );
    let closed = tooltip.on(Input::Interact(Interaction::Escape), Ms(2));
    assert!(
        !closed
            .iter()
            .any(|effect| matches!(effect, Effect::ReturnFocus(..)))
    );
}

#[test]
fn focus_return_skips_replaced_trigger_unless_it_was_the_only_one() {
    let mut p = popup(Options::default());
    p.on(press(1), Ms(0));
    p.unregister(&1);
    let targets = p.return_targets();
    assert_eq!(targets.trigger, None);
    assert_eq!(targets.resolve(None, None, Some(&3), |_| true), Some(&3));
    p.on(close(), Ms(1));
    p.on(open(), Ms(2));
    assert_eq!(p.return_targets().trigger, Some(2));
    assert_eq!(
        p.return_targets().resolve(Some(&4), None, None, |_| true),
        Some(&4)
    );
    p.on(close(), Ms(3));
    p.on(press(2), Ms(4));
    p.unregister(&2);
    p.register(Trigger {
        key: 5,
        payload: None,
        disabled: false,
    });
    assert_eq!(p.return_targets().trigger, Some(5));
}

#[test]
fn live_modal_changes_tab_and_lock_without_moving_focus() {
    let mut p = popup(Options {
        default_open: true,
        preset: Preset::Dialog,
        ..Options::default()
    });
    assert_eq!(p.opener(), Opener::Initial);
    assert!(
        p.on(Input::Bind, Ms(0))
            .contains(&Effect::InitialFocus(Initial::First))
    );
    assert!(p.policy().blocks_shortcuts());
    assert!(!p.policy().keep_trigger());
    let effects = p.on(Input::Modal(Some(Modal::TrapFocus.into())), Ms(1));
    assert_eq!(effects, [Effect::Layer(p.policy())]);
    assert_eq!(p.policy().tab, Tab::Trap);
    assert!(!p.policy().blocks_shortcuts());
    p.on(Input::Modal(Some(Modal::Off.into())), Ms(2));
    assert_eq!(p.policy().tab, Tab::Flow);
    no_effects(&p.on(
        Input::Interact(Interaction::Focus(FocusLocation::Outside)),
        Ms(3),
    ));
    no_effects(&p.on(
        Input::Interact(Interaction::WindowBlur {
            external_frame: true,
        }),
        Ms(4),
    ));
    assert!(p.is_open());
}

#[test]
fn presentation_resolves_per_open_and_respects_component_defaults() {
    let mut p = popup(Options {
        preset: Preset::Select,
        presentation: PresentationSetting::Auto,
        ..Options::default()
    });
    p.set_viewport(640.0, true);
    p.on(open(), Ms(1));
    assert_eq!(p.presentation(), Presentation::Sheet);
    assert_eq!(p.policy().modal, Modal::On.into());
    assert_eq!(p.position(), None);
    p.set_viewport(1200.0, true);
    assert_eq!(p.presentation(), Presentation::Sheet);
    p.on(close(), Ms(2));
    p.on(open(), Ms(3));
    assert_eq!(p.presentation(), Presentation::Popover);
    assert_eq!(p.policy().modal, ModalEffects::POINTER);
    p.on(
        Input::Interact(Interaction::Tab {
            from: TabStop::Item(0),
            count: 1,
            backwards: false,
        }),
        Ms(4),
    );
    assert!(!p.is_open());
    assert_eq!(
        Preset::DatePicker.modal(Presentation::Sheet),
        Modal::Off.into()
    );
    assert_eq!(
        Preset::TriggerMenu.presentation(PresentationSetting::Sheet, true),
        Presentation::Popover
    );
    assert_eq!(
        Preset::Dialog.name(Some(false), false),
        Some(Name::TriggerText)
    );
    assert_eq!(Preset::Popover.name(None, false), Some(Name::Trigger));
    assert_eq!(Preset::Popover.name(Some(true), true), Some(Name::Title));
}

#[test]
fn tab_wraps_in_traps_and_flows_to_and_from_the_trigger() {
    assert_eq!(
        Tab::Trap.action(TabStop::Popup, 0, false),
        TabAction::Focus(TabStop::Popup)
    );
    assert_eq!(
        Tab::Trap.action(TabStop::Item(0), 3, true),
        TabAction::Focus(TabStop::Item(2))
    );
    assert_eq!(
        Tab::Trap.action(TabStop::Item(2), 3, false),
        TabAction::Focus(TabStop::Item(0))
    );
    assert_eq!(
        Tab::Flow.action(TabStop::Trigger, 3, false),
        TabAction::Focus(TabStop::Item(0))
    );
    assert_eq!(
        Tab::Flow.action(TabStop::Item(0), 3, true),
        TabAction::Focus(TabStop::Trigger)
    );
    assert_eq!(
        Tab::Flow.action(TabStop::Item(2), 3, false),
        TabAction::AfterTrigger
    );
    assert_eq!(
        Tab::Native.action(TabStop::Item(2), 3, false),
        TabAction::Native
    );
}

#[test]
fn touch_focus_recovery_anchor_hiding_and_outside_focus() {
    let mut p = popup(Options::default());
    let opened = p.on(Input::Interact(Interaction::Press(1, Source::Touch)), Ms(0));
    assert!(opened.contains(&Effect::InitialFocus(Initial::Popup)));
    assert_eq!(
        p.on(
            Input::Interact(Interaction::Focus(FocusLocation::Lost)),
            Ms(1)
        ),
        [Effect::InitialFocus(Initial::Popup)]
    );
    let hidden = Input::Interact(Interaction::AnchorVisible(false));
    p.on_with(hidden.clone(), Ms(2), |_| false);
    no_effects(&p.on(hidden.clone(), Ms(3)));
    p.on(Input::Interact(Interaction::AnchorVisible(true)), Ms(4));
    p.on(hidden, Ms(5));
    assert!(!p.is_open());
    assert_eq!(outside_focus(Outside::Down, true, false), ReturnMode::None);
    assert_eq!(
        outside_focus(Outside::Down, true, true),
        ReturnMode::AfterRelease
    );
    assert_eq!(
        outside_focus(Outside::Release, false, false),
        ReturnMode::Now
    );
}

fn mouse(hit: Hit<u8>) -> Press<u8> {
    Press {
        hit,
        source: Source::Mouse,
        primary: true,
        point: [0.0; 2],
        focusable: false,
    }
}

#[test]
fn dialog_waits_for_release_and_guards_only_press_closed_backdrops() {
    let mut p = popup(Options {
        preset: Preset::Dialog,
        motion: Motion {
            exit: Ms(10),
            ..Motion::default()
        },
        ..Options::default()
    });
    p.on(open(), Ms(0));
    let layers = [p.surface(1, None).unwrap()];
    let mut router = PressRouter::default();
    let backdrop = mouse(Hit::Backdrop(1));
    let down = router.down(backdrop.clone(), &layers);
    assert!(down.consume);
    assert_eq!(down.dismiss, Vec::new());
    assert_eq!(
        router.up(&mouse(Hit::Content(1)), &layers),
        PressPlan::default()
    );
    router.down(backdrop.clone(), &layers);
    let up = router.up(&backdrop, &layers);
    assert_eq!(up.dismiss[0].1.phase, Outside::Release);
    p.on(
        Input::Interact(Interaction::Outside(up.dismiss[0].1)),
        Ms(1),
    );
    let exiting = [p.surface(1, None).unwrap()];
    assert!(router.click([0.0; 2], true, &exiting).consume);
    assert!(router.down(backdrop.clone(), &exiting).consume);
    assert!(!router.click([0.0; 2], false, &exiting).consume);
    p.on(open(), Ms(2));
    p.on(Input::Interact(Interaction::Escape), Ms(3));
    let exiting = [p.surface(1, None).unwrap()];
    assert_eq!(router.down(backdrop, &exiting), PressPlan::default());
}

#[test]
fn nested_surfaces_protect_ancestors_and_ignore_persistent_and_scrollbar_hits() {
    let mut parent = popup(Options {
        preset: Preset::Dialog,
        ..Options::default()
    });
    let mut child = popup(Options {
        preset: Preset::Select,
        ..Options::default()
    });
    parent.on(open(), Ms(0));
    child.on(open(), Ms(0));
    let layers = [
        parent.surface(1, None).unwrap(),
        child.surface(2, Some(1)).unwrap(),
    ];
    let mut router = PressRouter::default();
    for hit in [
        Hit::Content(2),
        Hit::Trigger(2),
        Hit::Persistent,
        Hit::Scrollbar,
    ] {
        assert_eq!(router.down(mouse(hit), &layers), PressPlan::default());
    }
    let plan = router.down(mouse(Hit::Outside), &layers);
    assert!(plan.consume);
    assert!(matches!(&plan.dismiss[..], [(2, _)]));
    let touch = Press {
        source: Source::Touch,
        ..mouse(Hit::Outside)
    };
    assert_eq!(router.down(touch.clone(), &layers), PressPlan::default());
    assert_eq!(
        router.click([11.0, 0.0], true, &layers),
        PressPlan::default()
    );
    router.down(touch, &layers);
    assert!(matches!(
        &router.click([6.0, 8.0], true, &layers).dismiss[..],
        [(
            2,
            OutsidePress {
                source: Source::Touch,
                phase: Outside::Release,
                ..
            }
        )]
    ));
}

const SIZE: [f32; 2] = [200.0, 300.0];
const VIEWPORT: Rect = [0.0, 0.0, 1000.0, 800.0];

#[test]
fn placement_flips_shifts_and_stays_attached_when_scrolled_offscreen() {
    let position = Position::default();
    let place = |x, y| position.place([x, y, 80.0, 30.0], SIZE, VIEWPORT);
    let below = place(100.0, 100.0);
    assert_eq!(below.rect, [100.0, 134.0, 200.0, 300.0]);
    assert_eq!(below.origin, [0.0, -4.0]);
    assert_eq!(below.available, [984.0, 658.0]);
    assert_eq!(place(100.0, 700.0).side, Side::Top);
    assert_eq!(place(100.0, 700.0).rect, [100.0, 396.0, 200.0, 300.0]);
    assert_eq!(place(950.0, 100.0).rect, [792.0, 134.0, 200.0, 300.0]);
    assert_eq!(place(-600.0, 100.0).rect, [-520.0, 134.0, 200.0, 300.0]);
    let inside = position.place(VIEWPORT, SIZE, VIEWPORT);
    assert!(inside.inside);
    assert_eq!(inside.rect, [8.0, 492.0, 200.0, 300.0]);
    assert_eq!(inside.available, [984.0, 784.0]);
    let zoomed = position.place(
        [1100.0, 300.0, 80.0, 30.0],
        SIZE,
        [640.0, 200.0, 640.0, 400.0],
    );
    assert_eq!(zoomed.rect, [1072.0, 334.0, 200.0, 300.0]);
    assert_eq!(zoomed.available, [624.0, 258.0]);
}

#[test]
fn logical_sides_alignment_and_clamped_arrows_follow_direction() {
    let anchor = [500.0, 100.0, 80.0, 30.0];
    let rtl = Position {
        rtl: true,
        ..Position::default()
    };
    assert_eq!(
        rtl.place(anchor, SIZE, VIEWPORT).rect,
        [380.0, 134.0, 200.0, 300.0]
    );
    let side = Position {
        side: PlacementSide::Start,
        align: Align::End,
        ..rtl
    };
    assert_eq!(side.place(anchor, SIZE, VIEWPORT).side, Side::Right);
    assert_eq!(
        side.place([850.0, 100.0, 120.0, 30.0], SIZE, VIEWPORT).side,
        Side::Left
    );
    let popup = [100.0, 200.0, 200.0, 80.0];
    assert_eq!(
        [
            arrow_offset(anchor, popup, Side::Top, 6.0),
            arrow_offset([20.0, 220.0, 40.0, 20.0], popup, Side::Right, 6.0)
        ],
        [194.0, 30.0]
    );
}

#[test]
fn box_transform_separates_local_motion_from_ancestor_scale() {
    let transform = BoxTransform {
        origin: [50.0, 0.0],
        matrix: [[0.95, 0.0, 0.0], [0.0, 0.95, 8.0], [0.0, 0.0, 1.0]],
    };
    let (point, scale) =
        transform.untransformed([12.5, 28.0, 95.0, 47.5], [100.0, 50.0], [true; 2]);
    assert_eq!(point, [10.0, 20.0]);
    assert_eq!(scale, [1.0; 2]);
    let zoom = BoxTransform::default().untransformed(
        [150.0, 90.0, 300.0, 180.0],
        [200.0, 120.0],
        [false; 2],
    );
    assert_eq!(zoom, ([150.0, 90.0], [1.5; 2]));
}

#[test]
fn bridge_and_scrollbar_omit_unrelated_points() {
    let bridge = Bridge::new([0.0, 0.0, 20.0, 20.0], [100.0, 100.0, 20.0, 20.0], 4.0);
    assert!(bridge.contains([55.0, 55.0]));
    assert!(!bridge.contains([10.0, 100.0]));
    let scrollbar = |x| on_scrollbar([x, 10.0], [2.0, 2.0, 98.0, 98.0], [12.0, 2.0, 88.0, 98.0]);
    assert!(scrollbar(8.0));
    assert!(!scrollbar(1.0));
    assert!(!scrollbar(22.0));
}

#[test]
fn nested_hover_and_escape_routing_skip_exits_and_preserve_ancestors() {
    let options = Options {
        hover: Some(Delays::default()),
        motion: Motion {
            exit: Ms(10),
            ..Motion::default()
        },
        ..Options::default()
    };
    let mut outer = popup(options);
    let mut inner = popup(options);
    outer.on(enter(1), Ms(0));
    inner.on(enter(2), Ms(1));
    let stack = [
        outer.surface(1, None).unwrap(),
        inner.surface(2, Some(1)).unwrap(),
    ];
    assert_eq!(Surface::escape_target(&stack, |key| *key != 2), Some(&1));
    assert_eq!(Surface::back_target(&stack), Some(&2));
    assert_eq!(Surface::displaced_by_hover(&stack, &3, Some(&1)), [&2]);
    assert_eq!(
        Surface::displaced_by_hover(&stack, &3, Some(&2)),
        Vec::<&i32>::new()
    );
    inner.on(close(), Ms(2));
    let stack = [
        outer.surface(1, None).unwrap(),
        inner.surface(2, Some(1)).unwrap(),
    ];
    assert_eq!(Surface::escape_target(&stack, |_| true), Some(&1));
    assert_eq!(Surface::back_target(&stack), Some(&1));
}

#[test]
fn pressing_a_pending_controlled_hover_pins_it_before_the_owner_syncs() {
    let mut p = popup(Options {
        open: Some(false),
        hover: Some(Delays::default()),
        ..Options::default()
    });
    p.on(enter(1), Ms(0));
    assert_eq!(p.opener(), Opener::Hover);
    no_effects(&p.on(press(1), Ms(1)));
    assert!(p.latest());
    p.on(Input::Sync(true), Ms(2));
    assert_eq!(p.opener(), Opener::Pointer);
    p.on(
        Input::Interact(Interaction::Leave(Part::Trigger, [0.0, 0.0])),
        Ms(3),
    );
    assert!(p.latest());
}

#[test]
fn dismissal_cancels_delayed_open_before_the_first_frame() {
    for dismissal in [
        close(),
        Input::SetOpen(false, Reason::Imperative),
        Input::Interact(Interaction::Escape),
    ] {
        for origin in [
            enter(1),
            Input::Interact(Interaction::FocusTrigger(1, Source::Keyboard)),
        ] {
            let mut card = popup(Options {
                preset: Preset::HoverCard,
                ..Options::default()
            });
            card.on(origin, Ms::ZERO);
            assert_eq!(card.wake_at(), Some(Ms(600)));
            no_effects(&card.on(dismissal.clone(), Ms(100)));
            assert_eq!(card.wake_at(), None);
            no_effects(&card.on(Input::Wake, Ms(600)));
            assert!(!card.is_open());
        }
    }
}

#[test]
fn disabling_a_trigger_then_reenabling_it_does_not_resume_an_old_open() {
    for origin in [
        enter(1),
        Input::Interact(Interaction::FocusTrigger(1, Source::Keyboard)),
    ] {
        let mut card = popup(Options {
            preset: Preset::HoverCard,
            ..Options::default()
        });
        card.on(origin, Ms::ZERO);
        for disabled in [true, false] {
            card.register(Trigger {
                key: 1,
                payload: Some("Ada"),
                disabled,
            });
        }
        no_effects(&card.on(Input::Wake, Ms(600)));
        assert!(!card.is_open());
        card.on(enter(1), Ms(700));
        card.on(Input::Wake, Ms(1300));
        assert!(card.is_open());
    }
}
