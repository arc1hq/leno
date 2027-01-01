use leno_rune::overlay;
use leno_rune_ui::{
    ColorPicker, Panel,
    color_picker::{Color, Event, Format, Model},
    panel::Popup,
    popover, theme,
};
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, Tx, col, rune_a11y::Node};

const BLUE: u32 = 0x3b_82_f6;
const RED: u32 = 0xef_44_44;

#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one option of the picker"
)]
struct App {
    model: Model,
    opacity: bool,
    disabled: bool,
    rtl: bool,
    shown: bool,
    /// Put back every color with less red than this.
    floor: f32,
    popup: Option<Popup>,
    saved: usize,
}

fn change(s: &mut App, event: Event, tx: &mut Tx) {
    if s.model.on(event, tx) {
        s.saved += 1;
    }
    if s.model.color().to_rgb()[0] < s.floor {
        s.model.set(Color::packed(BLUE));
    }
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let swatches = [
        ("Red", Color::packed(RED)),
        ("Blue", Color::packed(BLUE)),
        ("White", Color::WHITE),
    ];
    let root = col().w_full().h_full().padding(40.0).items_start();
    if !s.shown {
        return root;
    }
    let picker = ColorPicker::new(theme(false), "Fill")
        .opacity(s.opacity)
        .disabled(s.disabled)
        .rtl(s.rtl)
        .swatches(&swatches)
        .build(&s.model, |s: &mut App| &mut s.model, change);
    let Some(popup) = &s.popup else {
        return root.child(col().w(228.0).child(picker));
    };
    let still = theme(false).with_motion_scale(0.0);
    let panel = Panel::new(still, "Fill", "Fill color", "Pick a color.", "Done")
        .content(picker)
        .popover(popup, |s: &mut App| {
            s.popup.get_or_insert_with(|| popover("panel"))
        });
    overlay::root(root.child(panel))
}

struct Test(Runtime<App>);

impl Test {
    fn new(adjust: impl FnOnce(&mut App)) -> Self {
        let mut app = App {
            model: Model::new("fill", Color::packed(BLUE)),
            opacity: true,
            disabled: false,
            rtl: false,
            shown: true,
            floor: 0.0,
            popup: None,
            saved: 0,
        };
        adjust(&mut app);
        let mut rt = Runtime::new(app, view, (400.0, 480.0), Env::default());
        rt.frame(0.0);
        Self(rt)
    }

    /// A point inside an element, by fractions from its left and top.
    fn within(&self, key: &str, x: f32, y: f32) -> (f32, f32) {
        let presented = self.0.presented(key);
        assert!(presented.is_some(), "{key} is missing");
        let [left, top, w, h] = presented.unwrap_or_default().0;
        (left + w * x, top + h * y)
    }

    fn down(&mut self, (x, y): (f32, f32)) {
        self.drag((x, y));
        self.0.pointer_down(x, y);
        self.0.frame(0.0);
    }

    fn drag(&mut self, (x, y): (f32, f32)) {
        self.0.pointer_move(x, y);
        self.0.frame(0.0);
    }

    fn up(&mut self, (x, y): (f32, f32)) {
        self.0.pointer_up(x, y);
        self.0.frame(0.0);
    }

    fn click(&mut self, key: &str) {
        let at = self.within(key, 0.5, 0.5);
        self.down(at);
        self.up(at);
    }

    fn key(&mut self, key: Key) {
        self.0.key(key.into());
        self.0.frame(0.0);
    }

    fn keys(&mut self, keys: &[Key]) {
        for key in keys {
            self.key(key.clone());
        }
    }

    fn replace(&mut self, text: &str) {
        let mods = Mods {
            cmd: true,
            ..Mods::default()
        };
        self.0.key(KeyEvent {
            key: Key::Text("a".into()),
            mods,
        });
        self.0.paste(text);
        self.0.frame(0.0);
    }

    fn color(&self) -> Color {
        self.0.state.model.color()
    }

    fn hex(&self) -> String {
        self.color().format(Format::Hex)
    }

    fn node(&self, key: &str) -> Node {
        let nodes = self.0.accessibility_tree().nodes;
        let found = nodes
            .into_iter()
            .find(|(_, node)| node.author_id() == Some(key));
        assert!(found.is_some(), "{key} has no node");
        found.map_or_else(Node::default, |(_, node)| node)
    }

    fn written(&self) -> String {
        self.node("fill-text").value().unwrap_or_default().into()
    }
}

#[test]
fn dragging_the_square_sets_saturation_and_brightness_and_keeps_the_hue() {
    let mut app = Test::new(|_| {});
    let hue = app.color().hue();
    app.down(app.within("fill-area", 0.25, 0.5));
    let color = app.color();
    assert!((color.saturation() - 0.25).abs() < 0.01 && (color.brightness() - 0.5).abs() < 0.01);
    assert_eq!(app.0.state.saved, 0);
    // Down to black and then along to gray, where no hue shows.
    app.drag(app.within("fill-area", 0.0, 1.0));
    assert_eq!(app.hex(), "#000000");
    let back = app.within("fill-area", 1.0, 0.0);
    app.drag(back);
    app.up(back);
    assert_eq!(app.color(), Color::hsv(hue, 1.0, 1.0));
    assert_eq!(app.0.state.saved, 1);
    assert_eq!(app.0.presented_focus_key(), Some("fill-area-thumb"));
}

#[test]
fn escape_puts_a_drag_back() {
    let mut app = Test::new(|_| {});
    for key in ["fill-area", "fill-hue", "fill-opacity"] {
        let at = app.within(key, 0.3, 0.5);
        app.down(at);
        assert_ne!(app.hex(), "#3b82f6", "{key}");
        app.key(Key::Escape);
        app.up(at);
        assert_eq!(app.hex(), "#3b82f6", "{key}");
    }
    assert_eq!(app.0.state.saved, 0);
}

#[test]
fn every_part_is_reached_and_moved_from_the_keyboard() {
    let mut app = Test::new(|_| {});
    app.keys(&[Key::Tab, Key::End, Key::PageUp]);
    assert!((app.color().saturation() - 1.0).abs() < 0.001);
    assert!((app.color().brightness() - 1.0).abs() < 0.001);
    app.keys(&[Key::Tab, Key::Home, Key::PageUp]);
    assert!((app.color().hue() - 10.0).abs() < 0.001);
    app.keys(&[Key::Tab, Key::Home]);
    assert!(app.color().alpha() < 0.001);
    app.keys(&[Key::End, Key::Tab]);
    app.replace("teal");
    app.key(Key::Enter);
    assert_eq!(app.hex(), "#008080");
    app.keys(&[Key::Tab, Key::Right]);
    assert_eq!(app.hex(), "#3b82f6", "one stop for all presets");
    app.0.state.saved = 0;
    app.key(Key::End);
    assert_eq!(app.hex(), "#ffffff");
    assert_eq!(app.0.state.saved, 1);
}

#[test]
fn typed_colors_settle_on_enter_or_when_focus_leaves() {
    let mut app = Test::new(|_| {});
    let hue = app.color().hue();
    app.click("fill-text");
    app.replace("rgb(128 128 128 / 50%)");
    assert_eq!(app.hex(), "#3b82f6", "not while typing");
    app.key(Key::Enter);
    assert_eq!(app.hex(), "#80808080");
    assert!(
        (app.color().hue() - hue).abs() < 0.001,
        "gray keeps the hue"
    );
    assert_eq!(app.0.state.saved, 1);

    app.replace("nothing");
    app.key(Key::Enter);
    assert!(app.0.find("fill-text-error").is_some());
    assert!(app.node("fill-text").invalid().is_some());
    app.key(Key::Text("x".into()));
    assert!(app.0.find("fill-text-error").is_none());
    app.key(Key::Escape);
    assert_eq!(app.written(), "#80808080");

    app.replace("nothing");
    app.click("fill-swatch-0");
    assert_eq!(app.hex(), "#ef4444");
    assert_eq!(
        app.written(),
        "#ef4444",
        "leaving drops a text that is no color"
    );
    app.click("fill-text");
    app.replace("lime");
    app.key(Key::Tab);
    assert_eq!(app.hex(), "#00ff00");
}

#[test]
fn without_opacity_a_typed_one_is_dropped() {
    let mut app = Test::new(|app| {
        app.opacity = false;
        app.model.set_format(Format::Rgb);
    });
    assert!(app.0.find("fill-opacity").is_none());
    assert_eq!(app.written(), "rgb(59 130 246)");
    app.click("fill-text");
    app.replace("#ff000080");
    app.key(Key::Enter);
    assert_eq!(app.hex(), "#ff0000");
}

#[test]
fn the_app_can_refuse_a_color() {
    let mut app = Test::new(|app| app.floor = 0.2);
    app.down(app.within("fill-area", 0.98, 0.9));
    assert_eq!(app.hex(), "#3b82f6");
    let to = app.within("fill-area", 0.0, 0.5);
    app.drag(to);
    app.up(to);
    assert_eq!(app.hex(), "#808080", "the same drag can go on");
}

#[test]
fn each_part_has_a_name_and_a_readable_value() {
    let app = Test::new(|_| {});
    for (key, name, value) in [
        ("fill", "Fill", None),
        (
            "fill-area-thumb",
            "Saturation and brightness",
            Some("Saturation 76%, brightness 96%"),
        ),
        ("fill-hue-thumb-0", "Hue", Some("217 degrees")),
        ("fill-opacity-thumb-0", "Opacity", Some("100%")),
        ("fill-text", "Color value", Some("#3b82f6")),
        ("fill-preview", "Selected color", Some("#3b82f6")),
        ("fill-presets", "Presets", None),
        ("fill-swatch-0", "Red", None),
    ] {
        let node = app.node(key);
        assert_eq!(node.label(), Some(name), "{key}");
        assert_eq!(node.value(), value, "{key}");
    }
    assert!(app.node("fill-swatch-1").toggled().is_some());
}

#[test]
fn right_to_left_mirrors_the_square_and_the_sliders() {
    let mut app = Test::new(|app| app.rtl = true);
    let at = app.within("fill-area", 0.0, 0.0);
    app.down(at);
    app.up(at);
    assert!((app.color().saturation() - 1.0).abs() < 0.001);
    let at = app.within("fill-hue", 0.0, 0.5);
    app.down(at);
    app.up(at);
    assert!((app.color().hue() - 360.0).abs() < 0.001);
    assert!(app.within("fill-swatch-0", 0.0, 0.0) > app.within("fill-swatch-1", 0.0, 0.0));
}

#[test]
fn the_thumb_is_centered_on_the_color() {
    let app = Test::new(|_| {});
    let color = app.color();
    let at = app.within("fill-area", color.saturation(), 1.0 - color.brightness());
    let thumb = app.within("fill-area-thumb", 0.5, 0.5);
    assert!((at.0 - thumb.0).abs() < 0.1 && (at.1 - thumb.1).abs() < 0.1);
}

#[test]
fn a_disabled_picker_is_inert() {
    let mut app = Test::new(|app| app.disabled = true);
    for key in [
        "fill-area",
        "fill-hue",
        "fill-opacity",
        "fill-text",
        "fill-swatch-0",
    ] {
        app.click(key);
    }
    app.keys(&[Key::Tab, Key::Right]);
    assert_eq!((app.hex().as_str(), app.0.state.saved), ("#3b82f6", 0));
    assert_eq!(app.0.presented_focus_key(), None);
}

#[test]
fn removing_the_picker_during_a_drag_leaves_a_usable_color() {
    let mut app = Test::new(|_| {});
    let at = app.within("fill-area", 0.3, 0.5);
    app.down(at);
    app.0.update(|s: &mut App, _| s.shown = false);
    app.0.frame(0.0);
    app.up(at);
    app.0.update(|s: &mut App, _| s.shown = true);
    app.0.frame(0.0);
    let to = app.within("fill-area", 0.9, 0.5);
    app.down(to);
    app.up(to);
    assert!((app.color().saturation() - 0.9).abs() < 0.01);
}

#[test]
fn escape_settles_the_picker_before_it_closes_a_popover() {
    let mut app = Test::new(|app| app.popup = Some(popover("panel")));
    app.keys(&[Key::Tab, Key::Enter]);
    app.0.frame(0.0);
    let open = |app: &Test| app.0.find("fill").is_some();
    assert!(open(&app));

    for key in ["fill-area", "fill-hue"] {
        let at = app.within(key, 0.3, 0.5);
        app.down(at);
        assert_ne!(app.hex(), "#3b82f6", "{key}");
        app.key(Key::Escape);
        app.up(at);
        assert_eq!((app.hex().as_str(), open(&app)), ("#3b82f6", true), "{key}");
    }

    app.click("fill-text");
    app.replace("nothing");
    app.key(Key::Escape);
    assert!(open(&app));
    app.key(Key::Escape);
    app.0.frame(0.1);
    assert!(!open(&app));
    assert_eq!(app.0.presented_focus_key(), Some("panel-trigger"));
}

#[test]
fn a_gray_typed_as_oklch_keeps_the_hue() {
    let mut app = Test::new(|_| {});
    let hue = app.color().hue();
    app.click("fill-text");
    for (typed, hex) in [
        ("oklch(0.7 0 0)", "#9e9e9e"),
        ("oklch(0 0.1 30)", "#000000"),
        ("oklch(1 0.2 30)", "#ffffff"),
    ] {
        app.replace(typed);
        app.key(Key::Enter);
        assert_eq!(app.hex(), hex);
        assert!((app.color().hue() - hue).abs() < 0.001, "{typed}");
    }
}

#[test]
fn saving_each_step_of_a_drag_in_8_bits_does_not_move_the_hue() {
    let mut app = Test::new(|_| {});
    let hue = app.color().hue();
    let at = app.within("fill-area", 0.5, 0.5);
    app.down(at);
    for y in [0.9, 0.97, 0.99, 1.0, 0.99, 0.97, 0.5] {
        app.drag(app.within("fill-area", 0.1, y));
        app.0.update(|s: &mut App, _| {
            let saved = s.model.color().to_packed();
            s.model.set(Color::packed(saved));
        });
        app.0.frame(0.0);
        assert!((app.color().hue() - hue).abs() < 0.001, "{y}");
    }
    app.up(at);
}

#[test]
fn a_picker_disabled_during_a_drag_works_again_later() {
    let mut app = Test::new(|_| {});
    let at = app.within("fill-area", 0.3, 0.5);
    app.down(at);
    app.0.update(|s: &mut App, _| s.disabled = true);
    app.0.frame(0.0);
    app.up(at);
    app.0.update(|s: &mut App, _| s.disabled = false);
    app.0.frame(0.0);
    let before = app.color();
    app.0
        .update(|_: &mut App, tx| tx.focus("fill-area-thumb", true));
    app.0.frame(0.0);
    app.key(Key::Left);
    assert!(app.color().saturation() < before.saturation(), "keys work");
}
