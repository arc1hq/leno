use gpui::{
    Bounds, Context, Entity, Focusable, Pixels, SharedString, TestAppContext, VisualTestContext,
    Window, div, prelude::*, px,
};
use leno_gpui_ui::{
    Density, Editable,
    editable::{Model, Save, Start},
    theme,
    theme::TYPE,
};

struct Fixture {
    edit: Entity<Model<()>>,
    name: SharedString,
    pending: bool,
    disabled: bool,
    large: bool,
    density: Density,
    saved: Vec<SharedString>,
}

impl Render for Fixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = Editable::new(theme(false), "name", "Project name")
            .placeholder("Untitled")
            .density(self.density)
            .disabled(self.disabled)
            .pending(self.pending)
            .when_large(self.large)
            .build(&self.edit, (), self.name.clone(), window, cx);
        div()
            .size_full()
            .p(px(20.))
            .child(div().w(px(160.)).child(text))
    }
}

trait Large {
    fn when_large(self, large: bool) -> Self;
}

impl Large for Editable {
    fn when_large(self, large: bool) -> Self {
        if large { self.font(TYPE.heading) } else { self }
    }
}

struct App<'a> {
    view: Entity<Fixture>,
    edit: Entity<Model<()>>,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, change: impl FnOnce(&mut Fixture)) -> Self {
        let (view, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            let edit = cx.new(|cx| Model::new(window, cx));
            edit.update(cx, |edit, _| {
                edit.set_check(|(), text, _| {
                    if text.trim().is_empty() {
                        Err("Enter a name".into())
                    } else {
                        Ok(())
                    }
                });
            });
            cx.subscribe(&edit, |this: &mut Fixture, _, save: &Save<()>, cx| {
                this.saved.push(save.text.clone());
                this.name = save.text.clone();
                this.pending = true;
                cx.notify();
            })
            .detach();
            cx.observe(&edit, |_, _, cx| cx.notify()).detach();
            let mut fixture = Fixture {
                edit,
                name: "Quarterly planning for the whole team".into(),
                pending: false,
                disabled: false,
                large: false,
                density: Density::Regular,
                saved: Vec::new(),
            };
            change(&mut fixture);
            fixture
        });
        cx.run_until_parked();
        let edit = view.read_with(cx, |this, _| this.edit.clone());
        Self { view, edit, cx }
    }

    fn rect(&mut self, key: &'static str) -> Bounds<Pixels> {
        let bounds = self.cx.debug_bounds(key);
        assert!(bounds.is_some(), "{key} is missing");
        bounds.unwrap_or_default()
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
    }

    fn update(&mut self, change: impl FnOnce(&mut Fixture)) {
        self.view.update(self.cx, |this, cx| {
            change(this);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn open(&mut self) -> bool {
        self.edit.read_with(self.cx, |edit, _| edit.is_editing(&()))
    }

    fn in_field(&mut self) -> bool {
        let focus = self.edit.read_with(self.cx, Model::focus_handle);
        self.cx.update(|window, _| focus.is_focused(window))
    }

    fn heard(&mut self) -> String {
        self.cx.simulate_accessibility_activation();
        self.cx
            .update(|window, _| window.debug_a11y_tree_json())
            .unwrap_or_default()
    }
}

#[gpui::test]
fn the_box_keeps_its_place_and_size_when_it_opens(cx: &mut TestAppContext) {
    for (density, large) in [
        (Density::Regular, false),
        (Density::Compact, false),
        (Density::Regular, true),
    ] {
        let mut app = App::new(cx, |fixture| {
            fixture.density = density;
            fixture.large = large;
        });
        let closed = app.rect("name-box");
        app.cx.update(Window::focus_next);
        app.keys("enter");
        assert!(app.open() && app.in_field());
        assert_eq!(app.rect("name-box"), closed);
        let control = theme(false).with_density(density).control();
        let field = app.rect("name");
        assert_eq!(field.left(), closed.left() + px(control.padding + 1.));
        assert_eq!(field.center().y, closed.center().y);
    }
}

#[gpui::test]
fn a_saved_text_waits_and_keeps_focus(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    app.cx.update(Window::focus_next);
    app.keys("N e w enter");
    assert_eq!(
        app.view.read_with(app.cx, |this, _| this.saved.clone()),
        ["New"]
    );
    assert!(app.heard().contains("Saving"));
    app.keys("enter x");
    assert!(!app.open(), "no edit while the last one is saved");
    app.update(|this| this.pending = false);
    app.keys("f2");
    assert!(app.open(), "focus stayed on the text");
}

#[gpui::test]
fn a_refused_text_shows_why(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    app.cx.update(Window::focus_next);
    app.keys("enter backspace enter");
    assert!(app.open());
    app.rect("name-error");
    assert!(app.heard().contains("Invalid: Enter a name"));
    app.keys("escape");
    assert!(app.cx.debug_bounds("name-error").is_none());
}

#[gpui::test]
fn the_text_has_a_role_a_name_and_a_value(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |this| this.name = "".into());
    let heard = app.heard();
    for part in [
        "TextInput",
        "Project name",
        "Untitled",
        "Press Enter to edit",
    ] {
        assert!(heard.contains(part), "{part} {heard}");
    }
    app.update(|this| {
        this.name = "Plan".into();
        this.disabled = true;
    });
    let heard = app.heard();
    for part in ["Plan", "Disabled"] {
        assert!(heard.contains(part), "{part} {heard}");
    }
    app.cx.update(Window::focus_next);
    app.keys("enter");
    assert!(!app.open());
}

#[gpui::test]
fn disabling_closes_an_open_field_without_a_save(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    app.edit.clone().update_in(app.cx, |edit, window, cx| {
        edit.start((), "Plan", Start::Type('x'), window, cx);
    });
    app.cx.run_until_parked();
    assert!(app.open());
    app.update(|this| this.disabled = true);
    assert!(!app.open());
    assert!(app.view.read_with(app.cx, |this, _| this.saved.is_empty()));
}
