use leno_rune_ui::{
    Density, Editable,
    editable::{Event, Model, Start},
    theme,
    theme::TYPE,
};
use rune::{Cx, El, Env, Key, Runtime, Tx, col, rune_a11y::Node};

struct App {
    edit: Model<()>,
    name: String,
    pending: bool,
    disabled: bool,
    large: bool,
    density: Density,
    saved: Vec<String>,
}

fn change(s: &mut App, event: Event<()>, tx: &mut Tx) {
    let check = |(): &(), text: &str| {
        if text.trim().is_empty() {
            Err("Enter a name".to_owned())
        } else {
            Ok(())
        }
    };
    if let Some(save) = s.edit.on(event, check, tx) {
        s.saved.push(save.text.clone());
        s.name = save.text;
        s.pending = true;
    }
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let mut text = Editable::new(theme(false), "name", "Project name")
        .placeholder("Untitled")
        .density(s.density)
        .disabled(s.disabled)
        .pending(s.pending);
    if s.large {
        text = text.font(TYPE.heading);
    }
    let text = text.build(&s.edit, (), &s.name, |s: &mut App| &mut s.edit, change);
    col()
        .w_full()
        .h_full()
        .padding(20.0)
        .items_start()
        .child(col().w(160.0).child(text))
}

struct Test(Runtime<App>);

impl Test {
    fn new(adjust: impl FnOnce(&mut App)) -> Self {
        let mut app = App {
            edit: Model::new("field"),
            name: "Quarterly planning for the whole team".into(),
            pending: false,
            disabled: false,
            large: false,
            density: Density::Regular,
            saved: Vec::new(),
        };
        adjust(&mut app);
        let mut rt = Runtime::new(app, view, (260.0, 120.0), Env::default());
        rt.frame(0.0);
        Self(rt)
    }

    fn rect(&self, key: &str) -> [f32; 4] {
        let presented = self.0.presented(key);
        assert!(presented.is_some(), "{key} is missing");
        presented.unwrap_or_default().0
    }

    fn keys(&mut self, keys: &[Key]) {
        for key in keys {
            self.0.key(key.clone().into());
            self.0.frame(0.0);
        }
    }

    fn open(&self) -> bool {
        self.0.state.edit.is_editing(&())
    }

    fn update(&mut self, change: impl FnOnce(&mut App)) {
        self.0.update(|app: &mut App, _| change(app));
        self.0.frame(0.0);
        self.0.frame(0.0);
    }

    fn node(&self, key: &str) -> Node {
        let nodes = self.0.accessibility_tree().nodes;
        let found = nodes
            .into_iter()
            .find(|(_, node)| node.author_id() == Some(key));
        assert!(found.is_some(), "{key} has no node");
        found.map_or_else(Node::default, |(_, node)| node)
    }
}

#[test]
fn the_box_keeps_its_place_and_size_when_it_opens() {
    for (density, large) in [
        (Density::Regular, false),
        (Density::Compact, false),
        (Density::Regular, true),
    ] {
        let mut app = Test::new(|app| {
            app.density = density;
            app.large = large;
        });
        let closed = app.rect("name");
        let text = app.rect("name-text");
        app.keys(&[Key::Tab, Key::Enter]);
        assert!(app.open());
        assert_eq!(app.0.presented_focus_key(), Some("field"));
        assert_eq!(app.rect("name-box"), closed);
        let field = app.rect("field");
        assert!((field[0] - text[0]).abs() < 0.01, "{field:?} {text:?}");
        let middle = |[_, y, _, h]: [f32; 4]| y + h / 2.0;
        assert!((middle(field) - middle(text)).abs() < 0.01);
    }
}

#[test]
fn a_saved_text_waits_and_keeps_focus() {
    let mut app = Test::new(|_| {});
    app.keys(&[Key::Tab, Key::Text("N".into()), Key::Text("ew".into())]);
    app.keys(&[Key::Enter]);
    assert_eq!(app.0.state.saved, ["New"]);
    assert_eq!(app.0.presented_focus_key(), Some("name"));
    assert_eq!(app.node("name").description(), Some("Saving"));
    app.keys(&[Key::Enter, Key::Text("x".into())]);
    assert!(!app.open(), "no edit while the last one is saved");
    app.update(|app| app.pending = false);
    app.keys(&[Key::Function(2)]);
    assert!(app.open(), "focus stayed on the text");
}

#[test]
fn a_refused_text_shows_why() {
    let mut app = Test::new(|_| {});
    app.keys(&[Key::Tab, Key::Enter, Key::Backspace, Key::Enter]);
    assert!(app.open());
    app.rect("name-error");
    assert!(app.node("field").invalid().is_some());
    app.keys(&[Key::Escape]);
    assert!(app.0.find("name-error").is_none());
    assert_eq!(app.0.presented_focus_key(), Some("name"));
}

#[test]
fn a_double_click_opens_and_a_press_elsewhere_saves() {
    let mut app = Test::new(|_| {});
    let [x, y, _, h] = app.rect("name");
    let (x, y) = (x + 30.0, y + h / 2.0);
    for _ in 0..2 {
        app.0.pointer_move(x, y);
        app.0.pointer_down(x, y);
        app.0.pointer_up(x, y);
        app.0.frame(0.01);
    }
    assert!(app.open());
    app.0.paste("Plan");
    app.0.frame(0.0);
    app.keys(&[Key::Tab]);
    assert_eq!(app.0.state.saved, ["Plan"]);
}

#[test]
fn the_text_has_a_role_a_name_and_a_value() {
    let mut app = Test::new(|app| app.name.clear());
    let node = app.node("name");
    assert_eq!(node.label(), Some("Project name"));
    assert_eq!(node.description(), Some("Press Enter to edit"));
    app.update(|app| {
        app.name = "Plan".into();
        app.disabled = true;
    });
    let node = app.node("name");
    assert_eq!(node.value(), Some("Plan"));
    assert!(node.is_disabled());
    app.keys(&[Key::Tab, Key::Enter]);
    assert!(!app.open());
}

#[test]
fn disabling_closes_an_open_field_without_a_save() {
    let mut app = Test::new(|_| {});
    app.0.update(|s: &mut App, tx| {
        let event = Event::Start {
            item: (),
            value: "Plan".into(),
            start: Start::Type('x'),
            key: "name".into(),
        };
        change(s, event, tx);
    });
    app.0.frame(0.0);
    assert!(app.open());
    app.update(|app| app.disabled = true);
    assert!(!app.open());
    assert_eq!(app.0.state.saved, Vec::<String>::new());
}
