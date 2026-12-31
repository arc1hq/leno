use leno_rune::{overlay, toast::EXIT};
use leno_rune_ui::{
    ButtonKind, Controls, Panel, Theme, dialog,
    panel::Popup,
    theme,
    theme::TOAST,
    toast::{Direction, Kind, Priority, Toast, Toaster, Toasts},
};
use rune::{Cx, El, Env, GesturePhase, Key, LiveRegion, Mods, Runtime, WheelEvent, col};

const LONG: &str = "The disk filled up halfway through the export. What was written until \
    then is kept, and the export continues once you free some space.";

struct App {
    toasts: Toasts,
    dialog: Popup,
    style: Theme,
    swipe: &'static [Direction],
    acted: Vec<String>,
}

fn toasts(s: &mut App) -> &mut Toasts {
    &mut s.toasts
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let page =
        Controls::new(s.style).button("page", "Page", ButtonKind::Outline, |_: &mut App, _| {});
    let dialog = Panel::new(s.style, "Edit", "Details", "Change the name.", "Done")
        .dialog(&s.dialog, |s: &mut App| &mut s.dialog);
    let toaster = Toaster::new(s.style)
        .swipe(s.swipe)
        .on_action(|s: &mut App, id, tx| {
            s.acted.push(id.to_owned());
            s.toasts.close(id, tx);
        })
        .build(&s.toasts, toasts);
    overlay::root(
        col()
            .w_full()
            .h_full()
            .items_start()
            .on_key_preview(|s: &mut App, key, tx| s.toasts.jump(key, tx))
            .child(page)
            .child(dialog)
            .child(toaster),
    )
}

fn sized(size: (f32, f32), motion: f32) -> Runtime<App> {
    let app = App {
        toasts: Toasts::new(),
        dialog: dialog("edit"),
        style: theme(false).with_motion_scale(motion),
        swipe: &[Direction::Down, Direction::Right],
        acted: Vec::new(),
    };
    let mut rt = Runtime::new(app, view, size, Env::default());
    rt.poll = Some(|s, _, tx| s.toasts.poll(tx));
    rt.frame(0.0);
    rt
}

fn runtime() -> Runtime<App> {
    sized((600.0, 500.0), 0.0)
}

fn add(rt: &mut Runtime<App>, toast: Toast) -> String {
    let mut id = String::new();
    rt.update(|s, tx| id = s.toasts.add(toast, tx));
    rt.frame(0.0);
    rt.frame(0.001);
    id
}

fn wait(rt: &mut Runtime<App>, seconds: f64) {
    rt.frame(seconds.max(0.001));
    rt.frame(0.0);
    rt.frame(0.0);
}

fn press(rt: &mut Runtime<App>, key: Key) {
    rt.key(key.into());
    rt.frame(0.0);
    rt.frame(0.001);
}

fn card(id: &str) -> String {
    format!("toast-{id}")
}

fn rect(rt: &Runtime<App>, key: &str) -> [f32; 4] {
    let presented = rt.presented(key);
    assert!(presented.is_some(), "{key} is missing");
    presented.unwrap_or_default().0
}

fn hover(rt: &mut Runtime<App>, id: &str) -> (f32, f32) {
    let [x, y, width, height] = rect(rt, &card(id));
    let at = (x + width / 2.0, y + height - 4.0);
    rt.pointer_move(at.0, at.1);
    rt.frame(0.0);
    rt.frame(0.0);
    at
}

fn away(rt: &mut Runtime<App>) {
    rt.pointer_move(5.0, 300.0);
    rt.frame(0.0);
    rt.frame(0.0);
}

#[test]
fn a_toast_sits_in_the_corner_and_closes_after_five_seconds() {
    let mut rt = runtime();
    let id = add(&mut rt, Toast::new("Saved"));
    let [x, y, width, height] = rect(&rt, &card(&id));
    assert_eq!(
        [x + width, y + height],
        [600.0 - TOAST.inset, 500.0 - TOAST.inset]
    );
    assert_eq!(width, TOAST.width);
    wait(&mut rt, 4.9);
    assert!(rt.state.toasts.is_open(&id));
    wait(&mut rt, 0.2);
    assert!(!rt.state.toasts.is_open(&id) && !rt.state.toasts.is_empty());
    wait(&mut rt, EXIT.as_secs() + 0.01);
    assert!(rt.state.toasts.is_empty());
    assert!(rt.presented(&card(&id)).is_none());
}

#[test]
fn a_narrow_window_keeps_the_stack_inside_both_edges() {
    let mut rt = sized((300.0, 500.0), 0.0);
    let id = add(&mut rt, Toast::new("Export stopped").description(LONG));
    let [x, _, width, height] = rect(&rt, &card(&id));
    assert_eq!([x, width], [TOAST.inset, 300.0 - 2.0 * TOAST.inset]);
    assert!(height > 80.0, "the text wraps: {height}");
}

#[test]
fn hovering_fans_the_stack_out_and_pauses_every_timer() {
    let mut rt = runtime();
    let back = add(&mut rt, Toast::new("Export stopped").description(LONG));
    let front = add(&mut rt, Toast::new("Saved"));
    let (low, high) = (rect(&rt, &card(&front)), rect(&rt, &card(&back)));
    assert!(
        (low[1] - high[1] - TOAST.peek).abs() < 0.6,
        "{low:?} {high:?}"
    );
    assert!((high[2] - TOAST.width * (1.0 - TOAST.shrink)).abs() < 0.6);
    let seen = |rt: &Runtime<App>, text: &str| {
        let found = rt.elements();
        found
            .iter()
            .find(|e| e.text.as_deref() == Some(text))
            .unwrap()
            .opacity
    };
    assert_eq!(
        (seen(&rt, "Saved"), seen(&rt, "Export stopped")),
        (1.0, 0.0)
    );

    wait(&mut rt, 4.0);
    hover(&mut rt, &front);
    assert!(rt.state.toasts.expanded());
    let (low, high) = (rect(&rt, &card(&front)), rect(&rt, &card(&back)));
    assert!(
        (low[1] - high[1] - high[3] - TOAST.gap).abs() < 0.6,
        "{low:?} {high:?}"
    );
    assert_eq!(high[2], TOAST.width);
    assert!(high[3] > low[3] + 30.0);
    assert_eq!(seen(&rt, "Export stopped"), 1.0);
    wait(&mut rt, 30.0);
    assert!(rt.state.toasts.is_open(&back) && rt.state.toasts.is_open(&front));

    // The gap between two toasts is still part of the stack.
    rt.pointer_move(low[0] + 40.0, low[1] - TOAST.gap / 2.0);
    rt.frame(0.0);
    assert!(rt.state.toasts.expanded());
    away(&mut rt);
    assert!(!rt.state.toasts.expanded());
    wait(&mut rt, 1.1);
    assert!(!rt.state.toasts.is_open(&back) && !rt.state.toasts.is_open(&front));
}

#[test]
fn only_three_toasts_show_and_the_oldest_returns_when_one_closes() {
    let mut rt = runtime();
    let ids: Vec<String> = ["One", "Two", "Three", "Four"]
        .map(|title| add(&mut rt, Toast::new(title).timeout(0.0)))
        .into();
    let opacity = |rt: &Runtime<App>, id: &str| rt.presented(&card(id)).unwrap().1;
    assert_eq!(opacity(&rt, &ids[0]), 0.0);
    assert_eq!(opacity(&rt, &ids[1]), 1.0);
    rt.update(|s, tx| s.toasts.close(&ids[3], tx));
    wait(&mut rt, 0.0);
    assert_eq!(opacity(&rt, &ids[0]), 1.0);
    rt.update(|s, tx| s.toasts.close_all(tx));
    wait(&mut rt, 0.6);
    assert!(rt.state.toasts.is_empty());
}

#[test]
fn a_repeated_id_updates_in_place_and_restarts_the_timer() {
    let mut rt = runtime();
    let copied = |text: &str| Toast::new("Link copied").description(text).id("copy");
    assert_eq!(add(&mut rt, copied("Once.")), "copy");
    rt.take_announcements();
    wait(&mut rt, 4.0);
    add(&mut rt, copied("Twice."));
    assert_eq!(
        rt.take_announcements(),
        [("Link copied. Twice.".to_owned(), LiveRegion::Polite)]
    );
    let cards = rt.elements();
    let cards = cards
        .iter()
        .filter(|e| e.key.as_deref() == Some("toast-copy"));
    assert_eq!(cards.count(), 1);
    wait(&mut rt, 4.0);
    assert!(rt.state.toasts.is_open("copy"));
    wait(&mut rt, 1.1);
    assert!(!rt.state.toasts.is_open("copy"));
}

#[test]
fn loading_waits_until_it_settles_and_failures_interrupt() {
    let mut rt = runtime();
    let mut id = String::new();
    rt.update(|s, tx| id = s.toasts.loading(Toast::new("Saving"), tx));
    wait(&mut rt, 60.0);
    assert!(rt.state.toasts.is_open(&id));
    rt.take_announcements();
    let failed = Toast::new("Could not save")
        .kind(Kind::Error)
        .priority(Priority::High);
    rt.update(|s, tx| s.toasts.settle(&id, failed, tx));
    wait(&mut rt, 0.0);
    assert_eq!(rt.state.toasts.get(&id).unwrap().kind, Kind::Error);
    assert_eq!(
        rt.take_announcements(),
        [("Could not save".to_owned(), LiveRegion::Assertive)]
    );
    wait(&mut rt, 5.1);
    assert!(!rt.state.toasts.is_open(&id));
}

#[test]
fn updates_are_announced_only_when_the_words_change() {
    let mut rt = runtime();
    let id = add(&mut rt, Toast::new("Uploading"));
    rt.take_announcements();
    rt.update(|s, tx| s.toasts.update(&id, |t| t.kind = Kind::Success, tx));
    assert_eq!(rt.take_announcements(), Vec::new());
    rt.update(|s, tx| s.toasts.update(&id, |t| t.title = "Uploaded".into(), tx));
    assert_eq!(rt.take_announcements().len(), 1);
    wait(&mut rt, 5.1);
    assert!(!rt.state.toasts.is_open(&id), "its timer kept running");
}

#[test]
fn the_action_and_close_buttons_work_by_name() {
    let mut rt = runtime();
    let id = add(&mut rt, Toast::new("Archived").action("Undo"));
    rt.click(&format!("toast-{id}-action"));
    wait(&mut rt, 0.0);
    assert_eq!(rt.state.acted, std::slice::from_ref(&id));
    assert!(!rt.state.toasts.is_open(&id));

    let id = add(&mut rt, Toast::new("Archived").description("It moved."));
    let tree = rt.accessibility_tree();
    let node = |key: &str| {
        let found = tree
            .nodes
            .iter()
            .find(|(_, node)| node.author_id() == Some(key));
        &found.unwrap().1
    };
    assert_eq!(node("toasts").label(), Some("Notifications"));
    let shown = node(&card(&id));
    assert_eq!(shown.label(), Some("Archived"));
    assert_eq!(shown.description(), Some("It moved."));
    let close = format!("toast-{id}-close");
    assert_eq!(node(&close).label(), Some("Close"));
    rt.click(&close);
    wait(&mut rt, 0.0);
    assert!(!rt.state.toasts.is_open(&id));
}

fn drag(rt: &mut Runtime<App>, id: &str, by: (f32, f32)) {
    let [x, y, _, height] = rect(rt, &card(id));
    let (x, y) = (x + 60.0, y + height / 2.0);
    rt.pointer_down(x, y);
    rt.frame(0.1);
    for part in [0.5, 1.0] {
        rt.pointer_move(x + by.0 * part, y + by.1 * part);
        rt.frame(0.3);
    }
    let [moved, ..] = rect(rt, &card(id));
    assert!(
        by.0 == 0.0 || (moved - (x - 60.0)).abs() > 1.0,
        "it follows"
    );
    rt.pointer_up(x + by.0, y + by.1);
    rt.frame(0.0);
    rt.frame(0.0);
}

#[test]
fn a_drag_dismisses_past_the_threshold_in_an_allowed_direction() {
    for (by, closes) in [
        ((60.0, 0.0), true),
        ((0.0, 60.0), true),
        ((20.0, 0.0), false),
        ((-90.0, 0.0), false),
    ] {
        let mut rt = runtime();
        let id = add(&mut rt, Toast::new("Saved").timeout(0.0));
        let before = rect(&rt, &card(&id));
        drag(&mut rt, &id, by);
        assert_eq!(!rt.state.toasts.is_open(&id), closes, "{by:?}");
        if !closes {
            assert_eq!(rect(&rt, &card(&id)), before, "{by:?} returns");
        }
    }
    let mut rt = runtime();
    rt.update(|s, _| s.swipe = &[Direction::Left]);
    let id = add(&mut rt, Toast::new("Saved").timeout(0.0));
    drag(&mut rt, &id, (-90.0, 0.0));
    assert!(!rt.state.toasts.is_open(&id));
}

#[test]
fn a_trackpad_swipe_dismisses_and_a_notched_wheel_does_not() {
    let mut rt = runtime();
    let id = add(&mut rt, Toast::new("Saved").timeout(0.0));
    let (x, y) = hover(&mut rt, &id);
    for _ in 0..4 {
        rt.wheel_event(WheelEvent::new(40.0, 0.0).at(x, y));
        rt.frame(0.1);
    }
    assert!(rt.state.toasts.is_open(&id));
    wait(&mut rt, 1.0);
    let fingers = |rt: &mut Runtime<App>, dx, phase| {
        rt.wheel_event(WheelEvent::new(dx, 0.0).at(x, y).phase(phase).precise(true));
        rt.frame(0.3);
    };
    fingers(&mut rt, 20.0, GesturePhase::Began);
    fingers(&mut rt, 40.0, GesturePhase::Moved);
    fingers(&mut rt, 0.0, GesturePhase::Ended);
    assert!(!rt.state.toasts.is_open(&id));
}

#[test]
fn f6_enters_the_stack_and_escape_closes_toasts_until_focus_returns() {
    let mut rt = runtime();
    let older = add(&mut rt, Toast::new("One").timeout(0.0));
    let newer = add(&mut rt, Toast::new("Two").timeout(0.0));
    press(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("page"));
    press(&mut rt, Key::Function(6));
    assert!(rt.state.toasts.expanded());
    assert_eq!(rt.presented_focus_key(), Some(card(&newer).as_str()));
    press(&mut rt, Key::Escape);
    assert!(!rt.state.toasts.is_open(&newer) && rt.state.toasts.is_open(&older));
    assert_eq!(rt.presented_focus_key(), Some(card(&older).as_str()));
    press(&mut rt, Key::Escape);
    assert!(!rt.state.toasts.is_open(&older));
    assert_eq!(rt.presented_focus_key(), Some("page"));
}

#[test]
fn tab_past_either_end_of_the_stack_returns_to_the_page() {
    let mut rt = runtime();
    let older = add(&mut rt, Toast::new("One").timeout(0.0));
    add(&mut rt, Toast::new("Two").timeout(0.0));
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Function(6));
    for _ in 0..3 {
        press(&mut rt, Key::Tab);
    }
    let close = format!("toast-{older}-close");
    assert_eq!(rt.presented_focus_key(), Some(close.as_str()));
    press(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("page"));
    assert!(!rt.state.toasts.expanded());

    press(&mut rt, Key::Function(6));
    let mut back = rune::KeyEvent::from(Key::Tab);
    back.mods = Mods {
        shift: true,
        ..Mods::default()
    };
    rt.key(back);
    rt.frame(0.0);
    rt.frame(0.0);
    assert_eq!(rt.presented_focus_key(), Some("page"));
}

#[test]
fn an_inactive_window_holds_the_timers() {
    let mut rt = runtime();
    let id = add(&mut rt, Toast::new("Saved"));
    wait(&mut rt, 3.0);
    rt.update(|s, tx| s.toasts.window(false, tx));
    wait(&mut rt, 60.0);
    assert!(rt.state.toasts.is_open(&id));
    rt.update(|s, tx| s.toasts.window(true, tx));
    wait(&mut rt, 2.1);
    assert!(!rt.state.toasts.is_open(&id));
}

#[test]
fn toasts_slide_in_and_out_unless_motion_is_off_or_reduced() {
    let offset = |rt: &mut Runtime<App>| {
        let id = add(rt, Toast::new("Saved").timeout(0.0));
        rt.frame(0.016);
        let [_, y, _, height] = rect(rt, &card(&id));
        (id, y + height - (500.0 - TOAST.inset))
    };
    let mut rt = sized((600.0, 500.0), 1.0);
    let (id, start) = offset(&mut rt);
    assert!(start > 20.0, "{start}");
    rt.settle_all();
    rt.frame(0.0);
    rt.update(|s, tx| s.toasts.close(&id, tx));
    rt.frame(0.0);
    rt.frame(0.1);
    let opacity = rt.presented(&card(&id)).unwrap().1;
    assert!((0.01..0.99).contains(&opacity), "{opacity}");

    assert_eq!(offset(&mut runtime()).1, 0.0);
    let mut rt = sized((600.0, 500.0), 1.0);
    rt.set_system_reduced_motion(true);
    assert_eq!(offset(&mut rt).1, 0.0);
}

#[test]
fn an_open_dialog_keeps_toasts_visible_above_it() {
    let mut rt = runtime();
    rt.click("edit-trigger");
    wait(&mut rt, 0.0);
    let id = add(&mut rt, Toast::new("Saved"));
    let order = |key: &str| {
        let shown = rt.elements();
        shown
            .iter()
            .position(|e| e.key.as_deref() == Some(key))
            .unwrap()
    };
    assert!(order(&card(&id)) > order("edit"));
    wait(&mut rt, 5.1);
    assert!(!rt.state.toasts.is_open(&id));
    assert_eq!(rt.portal_warnings(), Vec::<String>::new());
    assert_eq!(leno_rune::toast::EXIT.as_secs(), EXIT.as_secs());
}

#[test]
fn the_region_is_as_tall_as_its_stack_so_it_fits_a_short_window() {
    let mut rt = runtime();
    let id = add(&mut rt, Toast::new("Saved"));
    wait(&mut rt, 1.0);
    let (region, card) = (rect(&rt, "toasts"), rect(&rt, &card(&id)));
    assert!((region[1] - card[1]).abs() < 0.6 && (region[3] - card[3]).abs() < 0.6);
}
