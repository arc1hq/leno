use gpui::{
    Bounds, Context, Entity, KeyUpEvent, Keystroke, Modifiers, MouseButton, Pixels, Point,
    TestAppContext, VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno_gpui_ui::{
    ColorPicker, Panel, Popup,
    color_picker::{Color, Event, Format, Model},
    theme,
    theme::DISABLED,
};

const BLUE: u32 = 0x3b_82_f6;
const RED: u32 = 0xef_44_44;

struct Fixture {
    model: Entity<Model>,
    opacity: bool,
    format: Format,
    disabled: bool,
    rtl: bool,
    /// Put back every color with less red than this.
    floor: f32,
    popup: Option<Popup>,
    events: Vec<Event>,
}

impl Render for Fixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let picker = ColorPicker::new(theme(false), "Fill")
            .opacity(self.opacity)
            .format(self.format)
            .disabled(self.disabled)
            .rtl(self.rtl)
            .swatches([
                ("Red", Color::packed(RED)),
                ("Blue", Color::packed(BLUE)),
                ("White", Color::WHITE),
            ])
            .build(&self.model, window, cx);
        let root = div().size_full().p(px(40.));
        let Some(popup) = &self.popup else {
            return root.child(div().w(px(228.)).child(picker));
        };
        let still = theme(false).with_motion_scale(0.);
        let panel = Panel::new(still, "Fill", "Fill color", "Pick a color.", "Done");
        root.child(panel.content(picker).build(popup, window, cx))
    }
}

struct App<'a> {
    view: Entity<Fixture>,
    model: Entity<Model>,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, change: impl FnOnce(&mut Fixture)) -> Self {
        let (view, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            let model = cx.new(|cx| Model::new("fill", Color::packed(BLUE), window, cx));
            cx.subscribe_in(
                &model,
                window,
                |this: &mut Fixture, model, event, window, cx| {
                    this.events.push(*event);
                    let color = model.read(cx).color();
                    if color.to_rgb()[0] < this.floor {
                        model.update(cx, |model, cx| {
                            model.set(Color::packed(BLUE), window, cx);
                        });
                    }
                },
            )
            .detach();
            cx.observe(&model, |_, _, cx| cx.notify()).detach();
            let mut fixture = Fixture {
                model,
                opacity: true,
                format: Format::Hex,
                disabled: false,
                rtl: false,
                floor: 0.,
                popup: None,
                events: Vec::new(),
            };
            change(&mut fixture);
            fixture
        });
        cx.simulate_resize(size(px(400.), px(480.)));
        cx.run_until_parked();
        let model = view.read_with(cx, |this, _| this.model.clone());
        Self { view, model, cx }
    }

    fn rect(&mut self, key: &'static str) -> Bounds<Pixels> {
        let bounds = self.cx.debug_bounds(key);
        assert!(bounds.is_some(), "{key} is missing");
        bounds.unwrap_or_default()
    }

    /// A point inside an element, by fractions from its left and top.
    fn within(&mut self, key: &'static str, x: f32, y: f32) -> Point<Pixels> {
        let rect = self.rect(key);
        rect.origin + point(rect.size.width * x, rect.size.height * y)
    }

    fn down(&mut self, at: Point<Pixels>) {
        self.cx
            .simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    }

    fn drag(&mut self, to: Point<Pixels>) {
        self.cx
            .simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    }

    fn up(&mut self, at: Point<Pixels>) {
        self.cx
            .simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    }

    fn click(&mut self, key: &'static str) {
        let at = self.within(key, 0.5, 0.5);
        self.down(at);
        self.up(at);
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
    }

    fn type_in(&mut self, text: &str) {
        self.click("fill-text");
        self.keys("secondary-a");
        self.cx.simulate_input(text);
    }

    fn color(&mut self) -> Color {
        self.model.read_with(self.cx, |model, _| model.color())
    }

    fn hex(&mut self) -> String {
        self.color().format(Format::Hex)
    }

    fn events(&mut self) -> Vec<Event> {
        self.view
            .update(self.cx, |this, _| std::mem::take(&mut this.events))
    }

    fn heard(&mut self) -> String {
        self.cx.simulate_accessibility_activation();
        self.cx
            .update(|window, _| window.debug_a11y_tree_json())
            .unwrap_or_default()
    }

    fn says(&mut self, text: &str) -> bool {
        self.heard().contains(text)
    }
}

#[gpui::test]
fn dragging_the_square_sets_saturation_and_brightness_and_keeps_the_hue(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    let hue = app.color().hue();
    let at = app.within("fill-area", 0.25, 0.5);
    app.down(at);
    let color = app.color();
    assert!((color.saturation() - 0.25).abs() < 0.01 && (color.brightness() - 0.5).abs() < 0.01);
    assert_eq!(app.events(), [Event::Change]);
    // Down to black and then along to gray, where no hue shows.
    let corner = app.within("fill-area", 0., 1.);
    app.drag(corner);
    assert_eq!(app.hex(), "#000000");
    let back = app.within("fill-area", 1., 0.);
    app.drag(back);
    app.up(back);
    assert_eq!(app.color(), Color::hsv(hue, 1., 1.));
    assert_eq!(app.events().last(), Some(&Event::Commit));
}

#[gpui::test]
fn escape_puts_a_drag_back(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    for key in ["fill-area", "fill-hue", "fill-opacity"] {
        let at = app.within(key, 0.3, 0.5);
        app.down(at);
        assert_ne!(app.hex(), "#3b82f6", "{key}");
        app.keys("escape");
        app.up(at);
        assert_eq!(app.hex(), "#3b82f6", "{key}");
        assert!(!app.events().contains(&Event::Commit), "{key}");
    }
}

#[gpui::test]
fn every_part_is_reached_and_moved_from_the_keyboard(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    app.cx.update(Window::focus_next);
    app.keys("end pageup");
    assert!((app.color().saturation() - 1.).abs() < 0.001);
    assert!((app.color().brightness() - 1.).abs() < 0.001);
    app.cx.update(Window::focus_next);
    app.keys("home shift-right");
    assert!((app.color().hue() - 10.).abs() < 0.001);
    app.cx.update(Window::focus_next);
    app.keys("home");
    assert!(app.color().alpha() < 0.001);
    app.keys("end");
    app.cx.update(Window::focus_next);
    app.keys("secondary-a");
    app.cx.simulate_input("teal");
    app.keys("enter");
    assert_eq!(app.hex(), "#008080");
    app.cx.update(Window::focus_next);
    app.keys("right");
    assert_eq!(app.hex(), "#3b82f6", "one stop for all presets");
    app.events();
    app.keys("end");
    assert_eq!(app.hex(), "#ffffff");
    assert_eq!(app.events(), [Event::Change, Event::Commit]);
}

#[gpui::test]
fn typed_colors_settle_on_enter_or_when_focus_leaves(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    let hue = app.color().hue();
    app.type_in("rgb(128 128 128 / 50%)");
    assert_eq!(app.hex(), "#3b82f6", "not while typing");
    app.keys("enter");
    assert_eq!(app.hex(), "#80808080");
    assert!(
        (app.color().hue() - hue).abs() < 0.001,
        "gray keeps the hue"
    );
    assert_eq!(app.events(), [Event::Change, Event::Commit]);

    app.type_in("nothing");
    app.keys("enter");
    assert!(app.says("Enter a color, such as #3b82f6"));
    app.keys("x");
    assert!(!app.says("Enter a color, such as #3b82f6"));
    app.keys("escape");
    assert!(app.says("#80808080"));

    app.type_in("nothing");
    app.click("fill-swatch-0");
    assert_eq!(app.hex(), "#ef4444");
    assert!(
        !app.says("nothing"),
        "leaving drops a text that is no color"
    );
}

#[gpui::test]
fn without_opacity_a_typed_one_is_dropped(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |fixture| {
        fixture.opacity = false;
        fixture.format = Format::Rgb;
    });
    assert!(app.cx.debug_bounds("fill-opacity").is_none());
    assert!(app.says("rgb(59 130 246)"));
    app.type_in("#ff000080");
    app.keys("enter");
    assert_eq!(app.hex(), "#ff0000");
}

#[gpui::test]
fn the_app_can_refuse_a_color(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |fixture| fixture.floor = 0.2);
    let at = app.within("fill-area", 0.98, 0.9);
    app.down(at);
    assert_eq!(app.hex(), "#3b82f6");
    let to = app.within("fill-area", 0., 0.5);
    app.drag(to);
    app.up(to);
    assert_eq!(app.hex(), "#808080", "the same drag can go on");
}

#[gpui::test]
fn each_part_has_a_name_and_a_readable_value(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    let heard = app.heard();
    for part in [
        "Fill",
        "Saturation and brightness",
        "Saturation 76%, brightness 96%",
        "\"Hue\"",
        "217 degrees",
        "\"Opacity\"",
        "100%",
        "Color value",
        "Selected color",
        "Presets",
        "\"Red\"",
    ] {
        assert!(heard.contains(part), "{part} {heard}");
    }
}

#[gpui::test]
fn right_to_left_mirrors_the_square_and_the_sliders(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |fixture| fixture.rtl = true);
    let at = app.within("fill-area", 0., 0.);
    app.down(at);
    app.up(at);
    assert!((app.color().saturation() - 1.).abs() < 0.001);
    let at = app.within("fill-hue", 0., 0.5);
    app.down(at);
    app.up(at);
    assert!((app.color().hue() - 360.).abs() < 0.001);
}

#[gpui::test]
fn a_disabled_picker_is_inert(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |fixture| fixture.disabled = true);
    for key in [
        "fill-area",
        "fill-hue",
        "fill-opacity",
        "fill-text",
        "fill-swatch-0",
    ] {
        app.click(key);
    }
    app.cx.update(Window::focus_next);
    app.keys("right");
    assert_eq!((app.hex().as_str(), app.events()), ("#3b82f6", vec![]));
}

#[gpui::test]
fn escape_settles_the_picker_before_it_closes_a_popover(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    let popup = app.view.update_in(app.cx, |this, window, cx| {
        let popup = Popup::popover("panel", cx);
        popup.trigger_focus().focus(window, cx);
        this.popup = Some(popup.clone());
        cx.notify();
        popup
    });
    app.cx.run_until_parked();
    app.keys("enter");
    app.cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke {
            key: "enter".into(),
            ..Keystroke::default()
        },
    });
    app.cx.run_until_parked();
    assert!(popup.is_open());

    for key in ["fill-area", "fill-hue"] {
        let at = app.within(key, 0.3, 0.5);
        app.down(at);
        assert_ne!(app.hex(), "#3b82f6", "{key}");
        app.keys("escape");
        app.up(at);
        assert_eq!(
            (app.hex().as_str(), popup.is_open()),
            ("#3b82f6", true),
            "{key}"
        );
    }

    app.type_in("nothing");
    app.keys("escape");
    assert!(popup.is_open());
    app.keys("escape");
    assert!(!popup.is_open());
    app.cx
        .update(|window, _| assert!(popup.trigger_focus().is_focused(window)));
}

#[gpui::test]
fn a_gray_typed_as_oklch_keeps_the_hue(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    let hue = app.color().hue();
    for (typed, hex) in [
        ("oklch(0.7 0 0)", "#9e9e9e"),
        ("oklch(0 0.1 30)", "#000000"),
        ("oklch(1 0.2 30)", "#ffffff"),
    ] {
        app.type_in(typed);
        app.keys("enter");
        assert_eq!(app.hex(), hex);
        assert!((app.color().hue() - hue).abs() < 0.001, "{typed}");
    }
}

#[gpui::test]
fn saving_each_step_of_a_drag_in_8_bits_does_not_move_the_hue(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    let hue = app.color().hue();
    let at = app.within("fill-area", 0.5, 0.5);
    app.down(at);
    for y in [0.9, 0.97, 0.99, 1., 0.99, 0.97, 0.5] {
        let to = app.within("fill-area", 0.1, y);
        app.drag(to);
        app.model.update_in(app.cx, |model, window, cx| {
            model.set(Color::packed(model.color().to_packed()), window, cx);
        });
        assert!((app.color().hue() - hue).abs() < 0.001, "{y}");
    }
    app.up(at);
}

#[gpui::test]
fn a_picker_disabled_during_a_drag_works_again_later(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    let at = app.within("fill-area", 0.3, 0.5);
    app.down(at);
    for disabled in [true, false] {
        app.view.update(app.cx, |this, cx| {
            this.disabled = disabled;
            cx.notify();
        });
        app.cx.run_until_parked();
        app.up(at);
    }
    let before = app.color();
    app.cx.update(Window::blur);
    app.cx.update(Window::focus_next);
    app.keys("left");
    assert!(app.color().saturation() < before.saturation(), "keys work");
}

#[gpui::test]
fn one_veil_dims_the_disabled_square(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |fixture| fixture.disabled = true);
    let area = app.rect("fill-area");
    let veil = theme(false).bg.alpha(1. - DISABLED);
    let (quads, scale) = app
        .cx
        .update(|window, _| (window.painted_quads(), window.scale_factor()));
    let over = quads.iter().filter(|quad| {
        quad.bounds.map(|part| px(part.0 / scale)) == area && quad.background == veil.into()
    });
    assert!(over.count() > 0);
}
