use std::time::Duration;

use super::super::{Gallery, samples, theme, uploads::Stage};
use super::{click, configure, enter};
use gpui::{Entity, TestAppContext, VisualTestContext};
use leno_gpui_ui::primitives::async_options::Notice;

fn open<'a>(
    cx: &'a mut TestAppContext,
    slug: &'static str,
) -> (Entity<Gallery>, &'a mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        window.activate_window();
        Gallery::new(slug, window, cx)
    });
    cx.simulate_resize(gpui::size(gpui::px(640.), gpui::px(408.)));
    configure(&view, cx, slug, false);
    cx.update(gpui::Window::focus_next);
    cx.run_until_parked();
    (view, cx)
}

/// Like `configure`, with motion and options.
pub fn choose(view: &Entity<Gallery>, cx: &mut VisualTestContext, options: u32, motion: f32) {
    cx.update(|window, cx| {
        view.update(cx, |gallery, cx| {
            let slug = gallery.slug;
            let settings = super::super::Settings {
                theme: theme(false).with_motion_scale(motion),
                disabled: false,
                reset: false,
                options,
            };
            gallery.configure(slug, settings, window, cx);
        });
    });
    cx.run_until_parked();
}

pub fn wait(cx: &mut VisualTestContext, seconds: u64) {
    for _ in 0..seconds * 10 {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
    }
}

fn type_text(cx: &mut VisualTestContext, text: &str) {
    cx.simulate_input(text);
    cx.run_until_parked();
}

#[gpui::test]
fn people_are_mentioned_and_a_command_runs_only_at_the_start(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "trigger-menu");
    let text = |cx: &VisualTestContext| {
        view.read_with(cx, |s, cx| s.chats.comment.read(cx).value().label())
    };
    let ran = |cx: &VisualTestContext| view.read_with(cx, |s, _| s.chats.ran);
    type_text(cx, "/");
    type_text(cx, "m");
    enter(cx);
    cx.run_until_parked();
    assert_eq!(ran(cx), samples::ACTIONS[3].3);
    assert_eq!(text(cx), "");
    type_text(cx, "@");
    type_text(cx, "gr");
    enter(cx);
    type_text(cx, "/");
    assert_eq!(ran(cx), "");
    assert!(text(cx).starts_with("@Grace Hopper"), "{}", text(cx));
    let active = |cx: &VisualTestContext| {
        view.read_with(cx, |s, cx| s.chats.menu.read(cx).active().is_some())
    };
    assert!(!active(cx));
    type_text(cx, " ");
    type_text(cx, "@");
    assert!(active(cx));
    configure(&view, cx, "trigger-menu", true);
    assert!(!active(cx));
}

#[gpui::test]
fn people_and_tags_become_tokens(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "token-input");
    cx.simulate_keystrokes("end");
    for (sign, name) in [("#", "bu"), ("@", "ada")] {
        type_text(cx, sign);
        type_text(cx, name);
        enter(cx);
    }
    let stored = view.read_with(cx, |s, cx| s.chats.filter.read(cx).value().encode());
    assert!(stored.starts_with(samples::FILTER), "{stored}");
    assert!(stored.contains("(tag:bug)") && stored.contains("(person:ada)"));
}

/// The chat with its text in focus and no files, which hold a message back.
fn chat(cx: &mut TestAppContext) -> (Entity<Gallery>, &mut VisualTestContext) {
    let (view, cx) = open(cx, "composer");
    view.update(cx, |s, cx| {
        s.chats.files.files.clear();
        cx.notify();
    });
    cx.run_until_parked();
    click(cx, "message-text");
    (view, cx)
}

#[gpui::test]
fn a_message_is_answered_in_words_until_someone_stops_it(cx: &mut TestAppContext) {
    let (view, cx) = chat(cx);
    let said = |cx: &VisualTestContext, at: usize| {
        view.read_with(cx, |s, _| s.chats.messages[at].1.to_string())
    };
    let answering = |cx: &VisualTestContext| view.read_with(cx, |s, _| s.chats.answer.is_some());
    type_text(cx, "Hi ");
    type_text(cx, "@");
    type_text(cx, "al");
    enter(cx);
    assert!(!answering(cx));
    enter(cx);
    assert!(said(cx, 1).starts_with("Hi Alan Turing"), "{}", said(cx, 1));
    assert!(answering(cx));
    wait(cx, 2);
    let begun = said(cx, 2);
    assert!(!begun.is_empty() && samples::ANSWER.starts_with(&begun));
    click(cx, "message-send");
    assert!(!answering(cx));
    let stopped = said(cx, 2);
    wait(cx, 1);
    assert_eq!(said(cx, 2), stopped);

    type_text(cx, "Again");
    enter(cx);
    wait(cx, 8);
    assert_eq!(said(cx, 4), samples::ANSWER);
    assert!(!answering(cx));
}

#[gpui::test]
fn enter_adds_a_line_when_the_option_says_so(cx: &mut TestAppContext) {
    let (view, cx) = chat(cx);
    choose(&view, cx, 1 << 16, 0.);
    type_text(cx, "One");
    enter(cx);
    type_text(cx, "two");
    view.read_with(cx, |s, cx| {
        assert_eq!(s.chats.messages.len(), 1);
        let text = s.chats.composer.editor().read(cx).value();
        assert_eq!(text.encode(), "One\ntwo");
    });
}

#[gpui::test]
fn an_attachment_uploads_and_a_failed_one_is_retried(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "composer");
    let stages = |cx: &VisualTestContext| {
        view.read_with(cx, |s, _| {
            s.chats
                .files
                .files
                .iter()
                .map(|f| f.stage)
                .collect::<Vec<_>>()
        })
    };
    wait(cx, 1);
    assert_eq!(stages(cx)[0], Stage::Runs(28), "nothing moves at rest");
    choose(&view, cx, 0, 1.);
    wait(cx, 3);
    assert_eq!(stages(cx), [Stage::Done, Stage::Failed]);
    click(cx, "message-file-file-1-retry");
    wait(cx, 4);
    assert_eq!(stages(cx), [Stage::Done, Stage::Done]);
    assert!(view.read_with(cx, |s, _| s.uploading.is_none()));
}

#[gpui::test]
fn tags_load_as_people_type_and_a_failed_search_is_tried_again(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "combobox");
    let chosen = |cx: &VisualTestContext| {
        view.read_with(cx, |s, cx| s.entry.tags.read(cx).chosen().to_vec())
    };
    type_text(cx, "sec");
    wait(cx, 2);
    cx.simulate_keystrokes("down");
    enter(cx);
    assert_eq!(chosen(cx), ["design", "docs", "security"]);
    type_text(cx, "err");
    wait(cx, 2);
    assert!(view.read_with(cx, |s, cx| s.entry.found.read(cx).notice()
        == Notice::Failed));
    cx.simulate_keystrokes("up");
    enter(cx);
    wait(cx, 2);
    let names = view.read_with(cx, |s, cx| {
        let items = s.entry.found.read(cx).state().items.clone();
        items
            .iter()
            .map(|(_, name)| name.clone())
            .collect::<Vec<_>>()
    });
    assert_eq!(names, ["Errors"]);
}
