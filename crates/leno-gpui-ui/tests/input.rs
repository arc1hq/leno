use gpui::{
    Context, Entity, Focusable, KeyUpEvent, Keystroke, Modifiers, TestAppContext, Window, div,
    point, prelude::*, px,
};
use leno_gpui_ui::{Density, Editor, Input, InputEvent, theme};

struct Settings {
    name: Entity<Editor>,
    compact: bool,
    disabled: bool,
    events: Vec<InputEvent>,
}

impl Settings {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| Editor::new("", window, cx));
        cx.subscribe(&name, |settings, _, event: &InputEvent, _| {
            settings.events.push(*event);
        })
        .detach();
        Self {
            name,
            compact: false,
            disabled: false,
            events: Vec::new(),
        }
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(false).with_density(Density::new(self.compact));
        div().w(px(220.)).p(px(8.)).child(
            Input::new("name", "Format")
                .placeholder("Video")
                .clear("reset", "Clear name")
                .disabled(self.disabled)
                .build(t, &self.name, window, cx),
        )
    }
}

#[gpui::test]
fn clicking_the_label_and_clearing_keeps_editor_focus(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(Settings::new);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let label = cx.debug_bounds("name-label").unwrap().center();
    assert!(cx.debug_bounds("reset").is_none());
    cx.simulate_click(label, Modifiers::default());
    cx.simulate_keystrokes("a b enter");
    let clear = cx.debug_bounds("reset").unwrap();
    cx.simulate_click(clear.center(), Modifiers::default());
    assert!(cx.debug_bounds("reset").is_none());
    cx.update(|window, cx| {
        let settings = view.read(cx);
        assert_eq!(settings.name.read(cx).text(), "");
        assert!(settings.name.focus_handle(cx).is_focused(window));
        assert_eq!(
            settings.events,
            [
                InputEvent::Focus(true),
                InputEvent::Change,
                InputEvent::Change,
                InputEvent::Submit,
                InputEvent::Change,
            ]
        );
    });
    cx.simulate_keystrokes("secondary-z");
    view.read_with(cx, |settings, cx| {
        assert_eq!(settings.name.read(cx).text(), "ab");
    });
}

#[gpui::test]
fn padding_focus_and_clear_button_keyboard_handoff_survive_density_changes(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(Settings::new);
    let field = cx.debug_bounds("name-field").unwrap();
    assert_eq!(field.size.height, px(32.));
    cx.simulate_click(
        field.left_center() + point(px(3.), px(0.)),
        Modifiers::default(),
    );
    cx.simulate_keystrokes("x");
    view.update(cx, |view, cx| {
        view.compact = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(cx.debug_bounds("name-field").unwrap().size.height, px(28.));
    assert!(cx.debug_bounds("reset").is_some());
    cx.update(Window::focus_next);
    cx.run_until_parked();
    cx.update(|window, cx| assert!(!view.read(cx).name.focus_handle(cx).is_focused(window)));
    let keystroke =
        cx.update(|_, cx| Keystroke::parse_with_os("enter", cx.platform_info().os).unwrap());
    cx.simulate_keystrokes("enter");
    cx.simulate_event(KeyUpEvent { keystroke });
    cx.update(|window, cx| {
        let name = &view.read(cx).name;
        assert!(name.focus_handle(cx).is_focused(window));
        assert_eq!(name.read(cx).text(), "");
    });
}

#[gpui::test]
fn disabling_removes_the_clear_action_and_blocks_the_label(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(Settings::new);
    view.update_in(cx, |view, window, cx| {
        view.name
            .update(cx, |editor, cx| editor.set_text("Table", window, cx));
        view.disabled = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("reset").is_none());
    for selector in ["name-label", "name", "name-field"] {
        let center = cx.debug_bounds(selector).unwrap().center();
        cx.simulate_click(center, Modifiers::default());
        cx.simulate_keystrokes("x");
    }
    cx.update(|window, cx| {
        let name = &view.read(cx).name;
        assert!(!name.focus_handle(cx).is_focused(window));
        assert_eq!(name.read(cx).text(), "Table");
    });
}

#[gpui::test]
fn focus_border_overrides_hover_until_blur(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(Settings::new);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let t = theme(false);
    let painted = |cx: &mut gpui::VisualTestContext, color| {
        cx.update(|window, _| {
            window
                .painted_quads()
                .iter()
                .any(|quad| quad.border_color == color)
        })
    };
    let center = cx.debug_bounds("name").unwrap().center();
    assert!(painted(cx, t.field_edge));
    cx.simulate_mouse_move(center, None, Modifiers::default());
    assert!(painted(cx, t.field_hover));
    cx.simulate_click(center, Modifiers::default());
    assert!(painted(cx, t.field_focus));
    cx.simulate_mouse_move(point(px(1.), px(1.)), None, Modifiers::default());
    assert!(painted(cx, t.field_focus));
    cx.update(Window::blur);
    cx.run_until_parked();
    assert!(painted(cx, t.field_edge));
}

struct Search(Entity<Editor>);

impl Render for Search {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(220.)).p(px(8.)).child(
            Input::new("search", "Search")
                .style_box(|style| style.rounded(px(12.)))
                .build(theme(true), &self.0, window, cx),
        )
    }
}

#[gpui::test]
fn the_halo_goes_around_the_corners_and_leaves_the_field_alone(cx: &mut TestAppContext) {
    let (view, cx) =
        cx.add_window_view(|window, cx| Search(cx.new(|cx| Editor::new("", window, cx))));
    let field = cx.debug_bounds("search-field").unwrap();
    let halos = |cx: &mut gpui::VisualTestContext| {
        cx.update(|window, _| {
            let scale = window.scale_factor();
            let quads = window.painted_quads();
            let halos = quads.iter().filter(|quad| {
                let width = px(quad.bounds.size.width.as_f32() / scale);
                width > field.size.width && quad.border_widths.top.as_f32() > 0.
            });
            let look = |quad: &gpui::Quad| {
                let radius = quad.corner_radii.top_left.as_f32() / scale;
                (radius, quad.border_color, quad.background.is_transparent())
            };
            // GPUI draws the sides of a clear box one by one.
            let mut looks: Vec<_> = halos.map(look).collect();
            looks.dedup();
            looks
        })
    };
    assert_eq!(halos(cx), []);
    cx.update(|window, cx| view.read(cx).0.focus_handle(cx).focus(window, cx));
    cx.run_until_parked();
    assert_eq!(halos(cx), [(15., theme(true).field_ring, true)]);
}
