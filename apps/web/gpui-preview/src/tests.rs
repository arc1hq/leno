use super::{Draft, Gallery};
use gpui::{KeyUpEvent, Keystroke, TestAppContext, VisualTestContext};

mod moving;

fn enter(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("enter");
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke {
            key: "enter".into(),
            ..Keystroke::default()
        },
    });
}

#[gpui::test]
fn discard_and_restore_keep_keyboard_focus_on_the_next_action(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        let gallery = Gallery::new("alert-dialog", window, cx);
        window.activate_window();
        gallery.popup.trigger_focus().focus(window, cx);
        gallery
    });
    enter(cx);
    cx.update(|window, cx| assert!(view.read(cx).popup.close_focus().is_focused(window)));
    cx.simulate_keystrokes("tab");
    enter(cx);
    cx.update(|window, cx| {
        let gallery = view.read(cx);
        assert_eq!(gallery.draft, Draft::Discarded);
        assert!(!gallery.popup.is_open());
        assert!(gallery.popup.trigger_focus().is_focused(window));
    });
    enter(cx);
    cx.update(|window, cx| {
        let gallery = view.read(cx);
        assert_eq!(gallery.draft, Draft::Editing);
        assert!(gallery.popup.trigger_focus().is_focused(window));
    });
    enter(cx);
    cx.update(|_, cx| assert!(view.read(cx).popup.is_open()));
}

#[gpui::test]
fn loading_blocks_activation_and_suspends_motion_without_losing_focus(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("button", window, cx));
    cx.update(gpui::Window::focus_next);
    cx.run_until_parked();
    let configure = |cx: &mut VisualTestContext, options, motion| {
        cx.update(|window, cx| {
            view.update(cx, |gallery, cx| {
                gallery.configure(
                    "button",
                    super::Settings {
                        theme: super::theme(false).with_motion_scale(motion),
                        disabled: false,
                        reset: false,
                        options,
                    },
                    window,
                    cx,
                );
            });
        });
        cx.run_until_parked();
    };
    let busy = (1 << 7) | (2 << 5) | 3;
    configure(cx, busy, 1.);
    enter(cx);
    assert!(!view.read_with(cx, |s, _| s.confirmed));
    assert!(cx.update(gpui::Window::simulate_next_frame) > 0);
    configure(cx, busy, 0.);
    cx.update(gpui::Window::simulate_next_frame);
    cx.run_until_parked();
    assert_eq!(cx.update(gpui::Window::simulate_next_frame), 0);
    configure(cx, 0, 1.);
    enter(cx);
    assert!(view.read_with(cx, |s, _| s.confirmed));
}

#[gpui::test]
fn changing_the_tab_variant_preserves_selection_and_arrow_navigation(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("tabs", window, cx));
    cx.update(gpui::Window::focus_next);
    cx.run_until_parked();
    cx.simulate_keystrokes("right");
    assert_eq!(
        view.read_with(cx, |s, _| s.choice.clone()).as_ref(),
        "security"
    );
    cx.update(|window, cx| {
        view.update(cx, |gallery, cx| {
            gallery.configure(
                "tabs",
                super::Settings {
                    theme: super::theme(false).with_motion_scale(0.),
                    disabled: false,
                    reset: false,
                    options: 1 << 8,
                },
                window,
                cx,
            );
        });
    });
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |s, _| s.choice.clone()).as_ref(),
        "security"
    );
    cx.simulate_keystrokes("right");
    assert_eq!(
        view.read_with(cx, |s, _| s.choice.clone()).as_ref(),
        "alerts"
    );
}

#[gpui::test]
fn inviting_without_a_role_focuses_the_select_until_one_is_chosen(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("field", window, cx));
    cx.update(gpui::Window::focus_next);
    cx.update(gpui::Window::focus_next);
    cx.run_until_parked();
    assert!(cx.debug_bounds("access-description").is_some());
    enter(cx);
    assert!(cx.debug_bounds("access-error").is_some());
    cx.update(|window, cx| {
        let gallery = view.read(cx);
        assert!(gpui::Focusable::focus_handle(&gallery.field, cx).is_focused(window));
    });
    cx.simulate_keystrokes("down");
    enter(cx);
    assert_eq!(
        view.read_with(cx, |s, _| s.choice.clone()).as_ref(),
        "Viewer"
    );
    assert!(cx.debug_bounds("access-error").is_none());
}

#[gpui::test]
fn a_comment_keeps_lines_until_it_is_posted(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("textarea", window, cx));
    cx.update(gpui::Window::focus_next);
    cx.simulate_input("Tighten");
    cx.simulate_keystrokes("enter");
    let text =
        |cx: &VisualTestContext| view.read_with(cx, |s, cx| s.comment.read(cx).text().to_owned());
    assert_eq!(text(cx), "Tighten\n");
    cx.simulate_keystrokes("ctrl-enter");
    assert_eq!(text(cx), "");
    assert!(view.read_with(cx, |s, _| s.confirmed));
}

#[gpui::test]
fn keyboard_focus_moves_the_hint_and_escape_hides_it(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        window.activate_window();
        Gallery::new("tooltip", window, cx)
    });
    let active = |cx: &VisualTestContext| view.read_with(cx, |s, _| s.hint.active());
    cx.update(gpui::Window::focus_next);
    for (key, name) in [("tab", "italic"), ("shift-tab", "bold")] {
        cx.simulate_keystrokes(key);
        assert_eq!(active(cx).as_deref(), Some(name));
    }
    cx.simulate_keystrokes("escape");
    assert_eq!(active(cx), None);
}

#[gpui::test]
fn saving_settles_one_toast_and_then_it_expires(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        window.activate_window();
        Gallery::new("toast", window, cx)
    });
    cx.update(gpui::Window::focus_next);
    cx.update(gpui::Window::focus_next);
    cx.run_until_parked();
    enter(cx);
    enter(cx);
    let toasts = view.read_with(cx, |s, _| s.toasts.clone());
    assert!(toasts.is_open("#1") && !toasts.is_open("#2"));
    assert!(view.read_with(cx, |s, _| s.saving.is_some()));
    let advance = |cx: &mut VisualTestContext, seconds| {
        cx.executor()
            .advance_clock(std::time::Duration::from_secs_f64(seconds));
        cx.run_until_parked();
    };
    advance(cx, super::samples::SAVE_SECONDS);
    assert!(toasts.is_open("#1"));
    assert!(view.read_with(cx, |s, _| s.saving.is_none()));
    advance(cx, 5.1);
    assert!(!toasts.is_open("#1"));
}

#[gpui::test]
fn sliders_move_from_the_keyboard_and_stop_when_disabled(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("slider", window, cx));
    cx.update(gpui::Window::focus_next);
    cx.run_until_parked();
    cx.simulate_keystrokes("right tab left tab end");
    view.read_with(cx, |s, _| {
        assert_eq!(s.volume.values(), [45.]);
        assert_eq!(s.price.values(), [90., 500.]);
    });
    cx.update(|window, cx| {
        view.update(cx, |gallery, cx| {
            let settings = super::Settings {
                theme: super::theme(false),
                disabled: true,
                reset: false,
                options: 0,
            };
            gallery.configure("slider", settings, window, cx);
        });
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("left");
    assert_eq!(view.read_with(cx, |s, _| s.price.values()), [90., 500.]);
}

fn configure(view: &gpui::Entity<Gallery>, cx: &mut VisualTestContext, slug: &str, disabled: bool) {
    cx.update(|window, cx| {
        view.update(cx, |gallery, cx| {
            let settings = super::Settings {
                theme: super::theme(false).with_motion_scale(0.),
                disabled,
                reset: false,
                options: 0,
            };
            gallery.configure(slug, settings, window, cx);
        });
    });
    cx.run_until_parked();
}

#[gpui::test]
fn every_demo_settles_without_motion_whether_or_not_disabled(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("button", window, cx));
    cx.simulate_resize(gpui::size(gpui::px(320.), gpui::px(320.)));
    cx.simulate_accessibility_activation();
    for &(slug, _) in super::DEMOS {
        for disabled in [false, true] {
            configure(&view, cx, slug, disabled);
            assert_eq!(view.read_with(cx, |s, _| s.slug), slug);
            cx.update(gpui::Window::focus_next);
            cx.run_until_parked();
        }
        cx.update(gpui::Window::simulate_next_frame);
        cx.run_until_parked();
        // A still skeleton pulses in place.
        let waiting = cx.update(gpui::Window::simulate_next_frame);
        assert!(waiting == 0 || slug == "skeleton", "{slug} never settles");
    }
}

#[gpui::test]
fn sections_open_from_the_keyboard_and_the_first_starts_open(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("accordion", window, cx));
    configure(&view, cx, "accordion", false);
    let open = |cx: &VisualTestContext| view.read_with(cx, |s, _| s.questions.open().to_vec());
    assert_eq!(open(cx), ["trial"]);
    cx.update(gpui::Window::focus_next);
    cx.update(gpui::Window::focus_next);
    cx.run_until_parked();
    enter(cx);
    assert_eq!(open(cx), ["seats"]);
    configure(&view, cx, "accordion", true);
    enter(cx);
    assert_eq!(open(cx), ["seats"]);

    configure(&view, cx, "collapsible", false);
    cx.update(gpui::Window::focus_next);
    cx.run_until_parked();
    assert!(cx.debug_bounds("recovery:panel").is_some());
    enter(cx);
    assert!(cx.debug_bounds("recovery:panel").is_none());
}

#[gpui::test]
fn toggles_and_segments_answer_the_keyboard_until_disabled(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("toggle", window, cx));
    configure(&view, cx, "toggle", false);
    cx.update(gpui::Window::focus_next);
    cx.run_until_parked();
    enter(cx);
    cx.simulate_keystrokes("tab right");
    enter(cx);
    view.read_with(cx, |s, _| {
        assert!(s.active);
        assert_eq!(s.formats.value(), ["bold", "italic"]);
    });

    configure(&view, cx, "segmented-control", false);
    cx.update(gpui::Window::focus_next);
    cx.run_until_parked();
    cx.simulate_keystrokes("right");
    let chosen = |cx: &VisualTestContext| view.read_with(cx, |s, _| s.choice.clone());
    assert_eq!(chosen(cx).as_ref(), "month");
    configure(&view, cx, "segmented-control", true);
    cx.simulate_keystrokes("left");
    assert_eq!(chosen(cx).as_ref(), "month");
}

#[gpui::test]
fn the_city_list_scrolls_to_its_end(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("scroll-area", window, cx));
    cx.run_until_parked();
    cx.update(gpui::Window::focus_next);
    cx.run_until_parked();
    cx.simulate_keystrokes("end");
    view.read_with(cx, |s, _| {
        let reach = s.cities.bar(super::Orientation::Vertical).reach();
        assert!(reach > 100.);
        assert!((s.cities.offset(super::Orientation::Vertical) - reach).abs() < 0.1);
    });
}

#[gpui::test]
fn the_shortcut_opens_the_palette_and_a_command_shows_its_name(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("button", window, cx));
    cx.simulate_resize(gpui::size(gpui::px(700.), gpui::px(600.)));
    let open = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, cx| view.entry.palette.read(cx).is_open())
    };
    configure(&view, cx, "tabs", false);
    cx.simulate_keystrokes("secondary-k");
    cx.run_until_parked();
    assert!(!open(cx), "another demo took the shortcut");
    configure(&view, cx, "command", false);
    cx.simulate_keystrokes("secondary-k");
    cx.run_until_parked();
    assert!(open(cx));
    cx.simulate_keystrokes("secondary-k");
    cx.run_until_parked();
    assert!(!open(cx));
    let button = cx.debug_bounds("search-commands").unwrap_or_default();
    cx.simulate_click(button.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert!(open(cx));
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    assert!(!open(cx));
    let ran = view.read_with(cx, |view, _| view.entry.ran.clone());
    let names = super::samples::COMMANDS.map(|(_, items)| items);
    assert!(
        names
            .iter()
            .flat_map(|items| *items)
            .any(|item| ran == item.1)
    );
    configure(&view, cx, "command", true);
    cx.simulate_keystrokes("secondary-k");
    cx.run_until_parked();
    assert!(!open(cx), "a disabled demo opened");
}

#[gpui::test]
fn leaving_a_demo_closes_its_list(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("button", window, cx));
    cx.simulate_resize(gpui::size(gpui::px(700.), gpui::px(600.)));
    configure(&view, cx, "combobox", false);
    let field = cx.debug_bounds("tags-toggle").unwrap_or_default();
    cx.simulate_click(field.center(), gpui::Modifiers::default());
    chats::wait(cx, 2);
    assert!(cx.debug_bounds("tags:list").is_some());
    configure(&view, cx, "listbox", false);
    configure(&view, cx, "combobox", false);
    assert!(cx.debug_bounds("tags:list").is_none());
}

fn click(cx: &mut VisualTestContext, name: &'static str) {
    let bounds = cx.debug_bounds(name).unwrap_or_default();
    cx.simulate_click(bounds.center(), gpui::Modifiers::default());
    cx.run_until_parked();
}

fn focus_first(cx: &mut VisualTestContext) {
    cx.update(gpui::Window::focus_next);
    cx.run_until_parked();
}

#[gpui::test]
fn leaving_or_disabling_a_demo_closes_its_panel(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("button", window, cx));
    cx.simulate_resize(gpui::size(gpui::px(700.), gpui::px(600.)));
    cx.update(|window, _| window.activate_window());
    let open = |cx: &mut VisualTestContext| {
        view.read_with(cx, |s, _| {
            let drawers = [&s.popup, &s.map.places];
            drawers.iter().any(|drawer| drawer.is_open())
                || s.clip.is_open()
                || s.menus.open().is_some()
                || s.card.is_open()
        })
    };
    for (slug, key) in [
        ("drawer", "enter"),
        ("context-menu", "shift-f10"),
        ("menubar", "down"),
    ] {
        for disable in [false, true] {
            configure(&view, cx, slug, false);
            focus_first(cx);
            if key == "enter" {
                enter(cx);
            } else {
                cx.simulate_keystrokes(key);
            }
            cx.run_until_parked();
            assert!(open(cx), "{slug} never opened");
            configure(&view, cx, if disable { slug } else { "badge" }, disable);
            assert!(!open(cx), "{slug} stayed open");
            configure(&view, cx, "badge", false);
        }
    }
    configure(&view, cx, "hover-card", false);
    let focus = |cx: &mut VisualTestContext| {
        cx.simulate_keystrokes("f13");
        cx.update(gpui::Window::blur);
        focus_first(cx);
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(2));
        cx.run_until_parked();
        open(cx)
    };
    assert!(focus(cx), "the card never opened");
    configure(&view, cx, "hover-card", true);
    assert!(!open(cx) && !focus(cx), "a disabled card opened");
    configure(&view, cx, "hover-card", false);
    assert!(focus(cx));
    configure(&view, cx, "badge", false);
    assert!(!open(cx));
}

#[gpui::test]
fn menus_report_the_action_and_keep_their_checks(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("context-menu", window, cx));
    cx.simulate_resize(gpui::size(gpui::px(700.), gpui::px(600.)));
    configure(&view, cx, "context-menu", false);
    focus_first(cx);
    cx.simulate_keystrokes("shift-f10 down");
    enter(cx);
    assert_eq!(view.read_with(cx, |s, _| s.ran.clone()).as_ref(), "Copy");

    configure(&view, cx, "menubar", false);
    focus_first(cx);
    let before = view.read_with(cx, |s, _| s.shown);
    cx.simulate_keystrokes("end down down");
    enter(cx);
    view.read_with(cx, |s, _| {
        assert_eq!(s.shown, [before[0], !before[1]]);
        assert_eq!(s.menus.open(), Some(2), "a check leaves its menu open");
    });
}

#[gpui::test]
fn undo_hands_its_focus_to_redo(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("toolbar", window, cx));
    cx.simulate_resize(gpui::size(gpui::px(700.), gpui::px(600.)));
    configure(&view, cx, "toolbar", false);
    let before = view.read_with(cx, |s, _| s.history);
    focus_first(cx);
    cx.simulate_keystrokes("right right right");
    enter(cx);
    assert_ne!(view.read_with(cx, |s, _| s.history), before);
    // Undo is spent, so focus sits on Redo.
    enter(cx);
    assert_eq!(view.read_with(cx, |s, _| s.history), before);
}

#[gpui::test]
fn the_invoices_sort_and_copy_what_is_shown(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("table", window, cx));
    cx.simulate_resize(gpui::size(gpui::px(700.), gpui::px(600.)));
    configure(&view, cx, "table", false);
    click(cx, "invoices-sort-Total");
    click(cx, "invoices-cell-0-1");
    cx.simulate_keystrokes("shift-right secondary-c");
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("Harbor Bakery\t$95"));
}

#[gpui::test]
fn files_open_and_the_pane_hides_from_the_keyboard(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("tree", window, cx));
    cx.simulate_resize(gpui::size(gpui::px(700.), gpui::px(600.)));
    configure(&view, cx, "tree", false);
    focus_first(cx);
    cx.simulate_keystrokes("home down");
    let lit = view.read_with(cx, |s, _| s.files.highlight());
    assert!(lit.is_some());
    cx.simulate_keystrokes("end");
    assert_eq!(
        view.read_with(cx, |s, _| s.files.highlight()).as_deref(),
        Some("README.md")
    );
    enter(cx);
    assert!(view.read_with(cx, |s, _| s.files.is_selected("README.md")));

    configure(&view, cx, "resizable", false);
    focus_first(cx);
    enter(cx);
    assert!(view.read_with(cx, |s, _| s.panes.is_collapsed(0)));
    enter(cx);
    assert!(!view.read_with(cx, |s, _| s.panes.is_collapsed(0)));
}

mod chats;
mod dates;
mod journey;
mod map;
mod media;
mod values;
