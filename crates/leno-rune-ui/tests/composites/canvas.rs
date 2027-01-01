use crate::support::{chord, click, fill, focused, node, press, rect};
use leno_rune_ui::{
    Canvas, Theme,
    canvas::{
        Background, Change, End, Event, Item, Limits, Mode, Model, Options, Port, Scene, Side,
    },
    theme,
};
use rune::{Cx, Direction, El, Env, Key, Mods, Runtime, Tx, col, el, rune_a11y::Role};

struct App {
    style: Theme,
    dir: Direction,
    model: Model,
    items: Vec<Item>,
    links: Vec<(End, End)>,
    options: Options,
    background: Background,
    controls: bool,
    accept: bool,
}

impl App {
    fn on(&mut self, event: Event, tx: &mut Tx) {
        let scene = Scene {
            items: &self.items,
            joins: &|from, to| from.port == "out" && to.port == "in",
        };
        let asked = self.model.on(event, &scene, tx);
        let Some(asked) = asked.filter(|_| self.accept) else {
            return;
        };
        for change in asked.accept(tx) {
            self.apply(change);
        }
    }

    fn apply(&mut self, change: Change) {
        match change {
            Change::Select(_) | Change::View(_) => {}
            Change::Move(moves) => {
                for (key, [x, y]) in moves {
                    for item in self.items.iter_mut().filter(|item| item.key == key) {
                        (item.rect[0], item.rect[1]) = (x, y);
                    }
                }
            }
            Change::Resize(key, rect) => {
                for item in self.items.iter_mut().filter(|item| item.key == key) {
                    item.rect = rect;
                }
            }
            Change::Link(from, to) => self.links.push((from, to)),
            Change::Delete(keys) => self.items.retain(|item| !keys.contains(&item.key)),
        }
    }
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let canvas = Canvas::new(s.style, "graph", "Filters")
        .options(s.options)
        .background(s.background)
        .controls(s.controls)
        .items(&s.items)
        .links(&s.links)
        .build(
            &s.model,
            |item| el().key(format!("{}-body", item.key)).size(20.0, 20.0),
            App::on,
        );
    col().dir(s.dir).size(600.0, 400.0).child(canvas)
}

fn open() -> Runtime<App> {
    open_on(Direction::Ltr)
}

fn open_on(dir: Direction) -> Runtime<App> {
    let limits = Limits {
        min: [40.0, 40.0],
        ..Limits::default()
    };
    let app = App {
        style: theme(false),
        dir,
        model: Model::new(),
        items: vec![
            Item::new("a", "Source", [20.0, 60.0, 100.0, 60.0]).port(Port::new(
                "out",
                "image",
                Side::Right,
            )),
            Item::new("b", "Filter", [220.0, 60.0, 100.0, 60.0])
                .resizable(limits)
                .port(Port::new("in", "input", Side::Left)),
            Item::new("far", "Far", [3000.0, 60.0, 100.0, 60.0]),
        ],
        links: vec![],
        options: Options::default(),
        background: Background::Dots,
        controls: true,
        accept: true,
    };
    let mut rt = Runtime::new(app, view, (600.0, 400.0), Env::default());
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

fn down(rt: &mut Runtime<App>, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(0.0);
}

fn slide(rt: &mut Runtime<App>, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.frame(0.0);
}

fn up(rt: &mut Runtime<App>, x: f32, y: f32) {
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn update(rt: &mut Runtime<App>, change: impl FnOnce(&mut App)) {
    rt.update(|s, _| change(s));
    rt.frame(0.0);
    rt.frame(0.0);
}

fn has(rt: &Runtime<App>, key: &str) -> bool {
    rt.presented(key).is_some()
}

#[test]
fn people_move_link_and_resize_what_they_see() {
    let mut rt = open();
    // Each test moves things clear of the guides.
    update(&mut rt, |s| s.options.align = 0.0);
    assert!(!has(&rt, "graph-item-far"));
    down(&mut rt, 60.0, 90.0);
    slide(&mut rt, 70.0, 110.0);
    assert_eq!(rect(&rt, "graph-item-a"), [30.0, 80.0, 100.0, 60.0]);
    up(&mut rt, 70.0, 110.0);
    assert_eq!(rt.state.items[0].rect[1], 80.0);

    assert_eq!(rect(&rt, "graph-a-out"), [125.0, 105.0, 10.0, 10.0]);
    down(&mut rt, 130.0, 110.0);
    slide(&mut rt, 214.0, 92.0);
    assert!(has(&rt, "graph-lines"));
    let accent = rt.state.style.accent;
    assert_eq!(fill(&rt, "graph-b-in"), Some(accent));
    up(&mut rt, 214.0, 92.0);
    assert!(!has(&rt, "graph-lines"));
    assert_eq!(
        rt.state.links,
        [(End::new("a", "out"), End::new("b", "in"))]
    );

    down(&mut rt, 350.0, 200.0);
    slide(&mut rt, 280.0, 100.0);
    assert_eq!(rect(&rt, "graph-lasso"), [280.0, 100.0, 70.0, 100.0]);
    up(&mut rt, 280.0, 100.0);
    down(&mut rt, 320.0, 120.0);
    slide(&mut rt, 360.0, 150.0);
    up(&mut rt, 360.0, 150.0);
    assert_eq!(rt.state.items[1].rect, [220.0, 60.0, 140.0, 90.0]);
}

#[test]
fn a_mode_says_what_its_keys_do() {
    let mut rt = open();
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Right);
    assert_eq!(rect(&rt, "graph-focus"), rect(&rt, "graph-item-b"));
    assert!(!has(&rt, "graph-hint"));
    for (key, mods, mode) in [
        (Key::Enter, Mods::NONE, Mode::Move),
        (Key::Enter, Mods::SHIFT, Mode::Resize),
        (Key::Text("c".into()), Mods::NONE, Mode::Link),
    ] {
        if mode == Mode::Link {
            press(&mut rt, Key::Left);
        }
        chord(&mut rt, key, mods);
        assert_eq!(rt.state.model.view().mode(), Some(mode));
        assert!(has(&rt, "graph-hint"), "{mode:?}");
        press(&mut rt, Key::Escape);
        assert!(!has(&rt, "graph-hint"), "{mode:?}");
    }
    for key in [Key::Right, Key::Enter, Key::Down, Key::Enter] {
        press(&mut rt, key);
    }
    assert_eq!(rt.state.items[1].rect[1], 61.0);
}

#[test]
fn zoom_buttons_share_one_stop_and_leave_the_surface_alone() {
    let mut rt = open();
    let percent = |rt: &Runtime<App>| rt.state.model.view().percent();
    click(&mut rt, "graph-zoom-in");
    assert_eq!(percent(&rt), 125.0);
    let actual = node(&rt, "graph-zoom-actual");
    assert_eq!(actual.role(), Role::Button);
    assert_eq!(actual.label(), Some("125%, zoom to 100%"));
    let bar = node(&rt, "graph-zoom");
    assert_eq!((bar.role(), bar.label()), (Role::Toolbar, Some("Zoom")));
    click(&mut rt, "graph-zoom-actual");
    assert_eq!(percent(&rt), 100.0);
    click(&mut rt, "graph-zoom-out");
    assert_eq!(percent(&rt), 80.0);
    click(&mut rt, "graph-zoom-fit");
    assert!(has(&rt, "graph-item-far"));
    assert!(percent(&rt) < 30.0);
    // The arrows move between the buttons, not between the items.
    assert_eq!(focused(&rt), "graph-zoom-fit");
    for key in [Key::Left, Key::Left, Key::Left] {
        press(&mut rt, key);
    }
    assert_eq!(focused(&rt), "graph-zoom-out");
    press(&mut rt, Key::Enter);
    assert!(percent(&rt) < 20.0);
    assert_eq!(rt.state.model.view().selection().len(), 0);
    update(&mut rt, |s| s.controls = false);
    rt.frame(1.0);
    assert!(!has(&rt, "graph-zoom"));
}

#[test]
fn a_refused_or_read_only_canvas_changes_nothing() {
    let mut rt = open();
    let start = rt.state.items.clone();
    let attempt = |rt: &mut Runtime<App>| {
        down(rt, 60.0, 90.0);
        slide(rt, 90.0, 150.0);
        up(rt, 90.0, 150.0);
        chord(rt, Key::Right, Mods::ALT);
        press(rt, Key::Delete);
    };
    update(&mut rt, |s| s.accept = false);
    attempt(&mut rt);
    assert_eq!(rt.state.items, start);
    let view = rt.state.model.view();
    assert_eq!(view.rect(&rt.state.items[0])[0], 20.0);
    update(&mut rt, |s| {
        s.accept = true;
        s.options.read_only = true;
        s.background = Background::Plain;
        s.style = theme(true);
    });
    attempt(&mut rt);
    assert_eq!(rt.state.items, start);
    assert_eq!(rt.state.model.view().selection(), ["a"]);
}

#[test]
fn removing_the_current_item_keeps_the_keyboard_on_the_canvas() {
    let mut rt = open();
    for key in [Key::Tab, Key::Right, Key::Enter, Key::Right] {
        press(&mut rt, key);
    }
    update(&mut rt, |s| drop(s.items.remove(1)));
    press(&mut rt, Key::Left);
    assert!(!has(&rt, "graph-hint"));
    assert_eq!(focused(&rt), "graph");
    press(&mut rt, Key::Left);
    assert_eq!(rt.state.model.view().selection(), ["a"]);
}

#[test]
fn a_page_that_reads_from_the_right_keeps_canvas_coordinates() {
    let mut rt = open_on(Direction::Rtl);
    update(&mut rt, |s| s.options.align = 0.0);
    assert_eq!(rect(&rt, "graph-item-a")[0], 20.0);
    assert_eq!(rect(&rt, "graph-a-out")[0], 115.0);
    down(&mut rt, 60.0, 90.0);
    slide(&mut rt, 80.0, 90.0);
    assert_eq!(rect(&rt, "graph-item-a")[0], 40.0);
    up(&mut rt, 80.0, 90.0);
    down(&mut rt, 330.0, 130.0);
    slide(&mut rt, 300.0, 100.0);
    assert_eq!(rect(&rt, "graph-lasso")[0], 300.0);
    // The zoom buttons follow the page.
    assert!(rect(&rt, "graph-zoom")[0] > 300.0);
}
