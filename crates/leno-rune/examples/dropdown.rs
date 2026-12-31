use leno::Reason;
use leno_rune::menu::{self, Act, Event, Menu, Opened, Row};
use rune::tok::{self, type_};
use rune::{Align, AppSpec, Cx, El, Side, Tx, col, row, text};

const TRIGGER: &str = "view";
const POPUP: &str = "view-menu";
const SIZE: (f32, f32) = (420.0, 340.0);

struct State {
    menu: Menu,
    rows: Vec<Row>,
    selected: usize,
}

impl State {
    fn new() -> Self {
        Self {
            menu: Menu::default(),
            rows: vec![
                Row::item("List"),
                Row::item("Grid").enabled(false),
                Row::item("Columns"),
                Row::item("Gallery"),
            ],
            selected: 0,
        }
    }

    fn close(&mut self, reason: Reason, tx: &mut Tx) {
        self.menu.close(reason);
        tx.focus(TRIGGER, true);
    }

    fn handle(&mut self, event: Event, tx: &mut Tx) {
        match event {
            Event::Open(how) => {
                self.menu = Menu::below(TRIGGER, how);
                tx.focus_when_shown(POPUP, false);
            }
            Event::Dismiss(reason) => self.close(reason, tx),
            Event::Input(input) => {
                for act in self.menu.on(input, &self.rows, &[]) {
                    if let Act::Choose { at, close, .. } = act {
                        self.selected = at;
                        if close {
                            self.close(Reason::ItemPress, tx);
                        }
                    }
                }
            }
        }
    }
}

fn view(state: &State, _: &mut Cx<State>) -> El {
    let theme = tok::theme(false);
    let current = &state.rows[state.selected].label;
    let button = row()
        .key(TRIGGER)
        .label(format!("View, {current}"))
        .size(196.0, 38.0)
        .press(theme.text.alpha(0.08))
        .px(12.0)
        .center_y()
        .radius(9.0)
        .fill(theme.card)
        .border(1.0, theme.card_border)
        .child(
            text(current.clone())
                .font(type_::TITLE)
                .color(theme.text)
                .grow(1.0),
        )
        .child(text("⌄").color(theme.text_secondary));
    let root = col()
        .w_full()
        .h_full()
        .items_center()
        .pt(56.0)
        .gap(12.0)
        .fill(theme.bg)
        .child(text("View").font(type_::LABEL).color(theme.text_secondary))
        .child(menu::trigger(button, state.menu.is_open(), State::handle));
    if !state.menu.is_open() {
        return root;
    }
    let active = state.menu.highlight(0, &state.rows);
    let mut panel = col()
        .key(POPUP)
        .label("View")
        .anchored_fit(TRIGGER, Side::Bottom, Align::Start, 6.0)
        .w(196.0)
        .padding(5.0)
        .radius(10.0)
        .shadow(5.0, 16.0, theme.shadow_soft)
        .fill(theme.card)
        .border(1.0, theme.card_border);
    if let Some(at) = active {
        panel = panel.active_descendant(format!("view-{at}"));
    }
    for (at, entry) in state.rows.iter().enumerate() {
        let color = if entry.enabled {
            theme.text
        } else {
            theme.text_secondary
        };
        let mut item = row()
            .key(format!("view-{at}"))
            .h(34.0)
            .w_full()
            .center_y()
            .px(8.0)
            .radius(6.0)
            .child(text(entry.label.clone()).font(type_::BODY).color(color));
        if active == Some(at) {
            item = item.fill(theme.control_off);
        }
        panel = panel.child(menu::item(item, 0, at, entry, State::handle));
    }
    leno_rune::overlay::mount(
        leno_rune::overlay::root(root),
        menu::surface(panel, 0, State::handle),
    )
}

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[("open", |state| {
            state.menu = Menu::below(TRIGGER, Opened::First);
        })],
        ..AppSpec::new("Leno · Dropdown", SIZE, State::new, view)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Key, KeyEvent, Runtime};

    fn runtime() -> Runtime<State> {
        let mut rt = Runtime::new(State::new(), view, SIZE, Env::default());
        rt.frame(0.0);
        rt
    }

    fn key(rt: &mut Runtime<State>, key: Key) {
        rt.key(KeyEvent::from(key));
        rt.frame(0.0);
    }

    fn click(rt: &mut Runtime<State>, target: &str) {
        let (x, y) = rt.find(target).unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
    }

    #[test]
    fn keyboard_skips_disabled_items_and_returns_focus_after_selection() {
        let mut rt = runtime();
        key(&mut rt, Key::Tab);
        key(&mut rt, Key::Down);
        assert!(rt.find(POPUP).is_some());
        assert_eq!(rt.portal_warnings(), Vec::<String>::new());
        key(&mut rt, Key::Down);
        key(&mut rt, Key::Enter);
        assert_eq!(rt.state.selected, 2);
        assert!(rt.find(POPUP).is_none());
        key(&mut rt, Key::Up);
        assert_eq!(rt.state.menu.highlight(0, &rt.state.rows), Some(3));
        key(&mut rt, Key::Escape);
        assert_eq!(rt.state.menu.reason(), Reason::EscapeKey);
        assert_eq!(rt.state.selected, 2);
    }

    #[test]
    fn clicking_outside_dismisses_without_choosing_the_hovered_item() {
        let mut rt = runtime();
        click(&mut rt, TRIGGER);
        let (x, y) = rt.find("view-2").unwrap();
        rt.pointer_move(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.menu.highlight(0, &rt.state.rows), Some(2));
        rt.pointer_down(12.0, 12.0);
        rt.pointer_up(12.0, 12.0);
        rt.frame(0.0);
        assert_eq!(rt.state.menu.reason(), Reason::OutsidePress);
        assert!(rt.find(POPUP).is_none());
        assert_eq!(rt.state.selected, 0);
    }

    #[test]
    fn pointer_and_typeahead_reach_the_same_menu() {
        let mut rt = runtime();
        click(&mut rt, TRIGGER);
        click(&mut rt, "view-1");
        assert!(rt.state.menu.is_open());
        click(&mut rt, "view-2");
        assert_eq!(rt.state.selected, 2);
        click(&mut rt, TRIGGER);
        key(&mut rt, Key::Text("g".into()));
        key(&mut rt, Key::Enter);
        assert_eq!(rt.state.selected, 3);
        assert_eq!(rt.state.menu.reason(), Reason::ItemPress);
    }
}
