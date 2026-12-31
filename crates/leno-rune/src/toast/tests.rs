use super::*;
use rune::{Cx, Env, Mods, Runtime, col, el, row};

const STACK: Stack = Stack {
    width: 200.0,
    gap: 10.0,
    peek: 12.0,
    shrink: 0.1,
    travel: 1.0,
};
const HEIGHT: f32 = 40.0;

struct App {
    toasts: Toasts,
}

fn toasts(s: &mut App) -> &mut Toasts {
    &mut s.toasts
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let page = el().key("page").size(80.0, 30.0).label("Page");
    let page = col()
        .size(400.0, 300.0)
        .on_key_preview(|s: &mut App, key, tx| s.toasts.jump(key, tx))
        .child(crate::button::button(page, |_: &mut App, _| {}));
    let (placed, extent) = s.toasts.placed(STACK, HEIGHT);
    let cards = placed.iter().map(|placed| {
        let close = el().size(20.0, 20.0).label("Close");
        let body = row()
            .size(STACK.width, HEIGHT)
            .child(s.toasts.close_button(placed.id, close, toasts));
        let card = el().size(STACK.width, HEIGHT).label("card");
        let card = card.child(s.toasts.body(placed.id, body));
        let card = s.toasts.card(placed, card, &SWIPE, toasts);
        el().key(placed.id.to_owned())
            .absolute(0.0, extent + placed.pose.y - HEIGHT)
            .paint_order(placed.order)
            .live_offset(&s.toasts.offset(placed.id))
            .child(card)
    });
    let zone = s
        .toasts
        .zone(el().size(STACK.width, extent).children(cards), toasts);
    let region = el().absolute(200.0, 100.0).label("Messages").child(zone);
    crate::overlay::root(page.child(s.toasts.region(region, toasts)))
}

fn runtime() -> Runtime<App> {
    let app = App {
        toasts: Toasts::new(),
    };
    let mut rt = Runtime::new(app, view, (400.0, 300.0), Env::default());
    rt.poll = Some(|s, _, tx| s.toasts.poll(tx));
    rt.frame(0.0);
    rt
}

fn add(rt: &mut Runtime<App>, toast: Toast) -> String {
    let mut id = String::new();
    rt.update(|s, tx| id = s.toasts.add(toast, tx));
    wait(rt, 0.0);
    id
}

fn wait(rt: &mut Runtime<App>, seconds: f64) {
    rt.frame(seconds);
    rt.frame(0.0);
    rt.frame(0.0);
}

#[test]
fn a_toast_closes_on_time_then_stays_mounted_while_it_leaves() {
    let mut rt = runtime();
    assert!(rt.state.toasts.is_empty());
    let id = add(&mut rt, Toast::new("Saved").timeout(2.0));
    wait(&mut rt, 1.9);
    assert!(rt.state.toasts.is_open(&id));
    wait(&mut rt, 0.2);
    assert!(!rt.state.toasts.is_open(&id));
    let (placed, _) = rt.state.toasts.placed(STACK, HEIGHT);
    assert!(placed[0].closing && placed[0].away);
    wait(&mut rt, EXIT.as_secs());
    assert!(rt.state.toasts.is_empty());
}

#[test]
fn the_front_toast_is_painted_last_and_those_past_the_limit_take_no_input() {
    let mut rt = runtime();
    let ids: Vec<String> = ["One", "Two", "Three", "Four"]
        .map(|title| add(&mut rt, Toast::new(title)))
        .into();
    let (placed, _) = rt.state.toasts.placed(STACK, HEIGHT);
    assert_eq!(placed[0].id, ids[3]);
    assert!(placed.windows(2).all(|pair| pair[0].order > pair[1].order));
    let away: Vec<bool> = placed.iter().map(|placed| placed.away).collect();
    assert_eq!(away, [false, false, false, true]);
}

#[test]
fn the_pointer_holds_timers_and_a_drag_closes_the_toast() {
    let mut rt = runtime();
    let id = add(&mut rt, Toast::new("Saved"));
    let (x, y) = rt.find(&card_key(&id)).unwrap();
    rt.pointer_move(x, y);
    wait(&mut rt, 0.0);
    wait(&mut rt, 60.0);
    assert!(rt.state.toasts.expanded() && rt.state.toasts.is_open(&id));
    rt.pointer_down(x, y);
    rt.pointer_move(x + 20.0, y);
    rt.pointer_move(x + 70.0, y);
    rt.pointer_up(x + 70.0, y);
    wait(&mut rt, 0.0);
    assert!(!rt.state.toasts.is_open(&id));
}

#[test]
fn a_closed_toast_ignores_a_late_outcome() {
    let mut rt = runtime();
    let mut id = String::new();
    rt.update(|s, tx| id = s.toasts.loading(Toast::new("Saving"), tx));
    wait(&mut rt, 60.0);
    rt.click(&close_key(&id));
    rt.update(|s, tx| s.toasts.settle(&id, Toast::new("Saved"), tx));
    assert!(!rt.state.toasts.is_open(&id));
    wait(&mut rt, 1.0);
    assert!(rt.state.toasts.is_empty());
}

#[test]
fn only_a_plain_f6_with_an_open_toast_moves_focus() {
    let mut rt = runtime();
    rt.update(|_, tx| tx.focus("page", true));
    wait(&mut rt, 0.0);
    let press = |rt: &mut Runtime<App>, key: Key, shift| {
        let mut key = KeyEvent::from(key);
        key.mods = Mods {
            shift,
            ..Mods::default()
        };
        rt.key(key);
        wait(rt, 0.0);
    };
    press(&mut rt, Key::Function(6), false);
    assert_eq!(rt.presented_focus_key(), Some("page"));
    let id = add(&mut rt, Toast::new("Saved"));
    press(&mut rt, Key::Function(6), false);
    let card = card_key(&id);
    assert_eq!(rt.presented_focus_key(), Some(card.as_str()));
    wait(&mut rt, 60.0);
    press(&mut rt, Key::Escape, false);
    assert!(!rt.state.toasts.is_open(&id));
    assert_eq!(rt.presented_focus_key(), Some("page"));
}
