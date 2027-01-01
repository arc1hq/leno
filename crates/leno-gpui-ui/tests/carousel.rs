use std::time::Duration;

use gpui::{
    Bounds, Context, Entity, FocusHandle, KeyUpEvent, Keystroke, Modifiers, Pixels, Render,
    TestAppContext, VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno_gpui_ui::{
    Carousel,
    carousel::{Model, Pages},
    theme,
};

const WIDTH: f32 = 400.;
const SLIDE: f32 = 120.;
const EVERY: Duration = Duration::from_secs(5);
const SLIDES: [&str; 5] = ["slide-0", "slide-1", "slide-2", "slide-3", "slide-4"];

struct Fixture {
    root: FocusHandle,
    model: Model,
    pages: Pages,
    page: usize,
    vertical: bool,
    rtl: bool,
    autoplay: Option<Duration>,
    dots: bool,
}

impl Render for Fixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let style = theme(false).with_motion_scale(0.);
        let mut carousel = Carousel::new(style, "Photos", self.pages, self.page)
            .rtl(self.rtl)
            .dots(self.dots);
        if self.vertical {
            carousel = carousel.vertical(SLIDE);
        }
        if let Some(every) = self.autoplay {
            carousel = carousel.autoplay(every);
        }
        let turn = cx.listener(|this, page: &usize, _, cx| {
            this.page = *page;
            cx.notify();
        });
        let slide = |at: usize, _: &mut Window, _: &mut gpui::App| {
            div()
                .debug_selector(|| SLIDES.get(at).copied().unwrap_or_default().into())
                .h(px(SLIDE))
                .into_any_element()
        };
        let carousel = carousel.build("photos", &self.model, slide, turn, window, cx);
        div()
            .size_full()
            .track_focus(&self.root)
            .on_key_down(|event, window, cx| {
                if event.keystroke.key == "tab" {
                    window.focus_next(cx);
                }
            })
            .child(div().w(px(WIDTH)).child(carousel))
    }
}

struct App<'a> {
    view: Entity<Fixture>,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, pages: Pages, change: impl FnOnce(&mut Fixture)) -> Self {
        let (view, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            let root = cx.focus_handle();
            root.focus(window, cx);
            let mut fixture = Fixture {
                root,
                model: Model::new(cx),
                pages,
                page: 0,
                vertical: false,
                rtl: false,
                autoplay: None,
                dots: true,
            };
            change(&mut fixture);
            fixture
        });
        cx.simulate_resize(size(px(480.), px(480.)));
        cx.simulate_mouse_move(point(px(470.), px(470.)), None, Modifiers::default());
        cx.run_until_parked();
        Self { view, cx }
    }

    fn rect(&mut self, selector: &'static str) -> Bounds<Pixels> {
        let bounds = self.cx.debug_bounds(selector);
        assert!(bounds.is_some(), "{selector} is missing");
        bounds.unwrap_or_default()
    }

    fn click(&mut self, selector: &'static str) {
        let at = self.rect(selector).center();
        self.cx.simulate_click(at, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn keys(&mut self, keys: &'static str) {
        for key in keys.split(' ') {
            self.cx.simulate_keystrokes(key);
            if let Ok(keystroke) = Keystroke::parse(key) {
                self.cx.simulate_event(KeyUpEvent { keystroke });
            }
            self.cx.run_until_parked();
        }
    }

    fn page(&self) -> usize {
        self.view.read_with(self.cx, |this, _| this.page)
    }

    /// The accessibility tree without spaces.
    fn heard(&mut self) -> String {
        self.cx.simulate_accessibility_activation();
        self.cx
            .update(|window, _| window.debug_a11y_tree_json())
            .unwrap_or_default()
            .split_whitespace()
            .collect()
    }
}

#[gpui::test]
fn buttons_sit_beside_the_slides_and_turn_pages(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(5).view(2), |_| {});
    let control = px(theme(false).control().height);
    let previous = app.rect("photos-previous");
    assert_eq!(previous.left(), px(0.));
    assert_eq!(previous.size, size(control, control));
    assert_eq!(app.rect("photos-next").right(), px(WIDTH));
    let view = app.rect("photos-view");
    assert_eq!(view.left(), control + px(12.));
    assert_eq!(view.size.width, px(WIDTH) - (control + px(12.)) * 2.);

    app.click("photos-next");
    assert_eq!(app.page(), 1);
    assert_eq!(app.rect("slide-2").origin, view.origin, "no motion");
    assert_eq!(view.size.height, px(SLIDE));
    app.click("photos-previous");
    app.click("photos-previous");
    assert_eq!(app.page(), 0);
}

#[gpui::test]
fn right_to_left_swaps_the_buttons(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(3), |this| this.rtl = true);
    assert!(app.rect("photos-previous").left() > app.rect("photos-next").left());
    app.click("photos-next");
    assert_eq!(app.page(), 1);
}

#[gpui::test]
fn stacked_slides_have_the_height_they_are_given(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(3), |this| this.vertical = true);
    let view = app.rect("photos-view");
    assert_eq!(view.size.height, px(SLIDE));
    assert!(app.rect("photos-previous").bottom() < view.top());
    assert!(app.rect("photos-next").top() > view.bottom());
    app.click("photos-next");
    assert_eq!(app.rect("slide-1").top(), view.top());
}

#[gpui::test]
fn each_page_has_a_dot_with_its_name(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(5).view(2), |_| {});
    let tree = app.heard();
    for page in ["Slides1and2of5", "Slides3and4of5", "Slides4and5of5"] {
        let dot = format!(r#""label":"{page}""#);
        assert!(tree.contains(&dot), "{tree}");
    }
    assert!(tree.contains(r#""label":"Previousslide""#));
    app.view.update(app.cx, |this, cx| {
        this.dots = false;
        cx.notify();
    });
    app.cx.run_until_parked();
    assert!(!app.heard().contains(r#""role":"Tab""#));
}

#[gpui::test]
fn one_page_needs_no_controls(cx: &mut TestAppContext) {
    let pages = Pages::new(2).view(2);
    let mut app = App::new(cx, pages, |this| this.autoplay = Some(EVERY));
    assert!(!app.heard().contains(r#""role":"Button""#));
    assert_eq!(app.rect("photos-view").size.width, px(WIDTH));
}

#[gpui::test]
fn the_button_for_autoplay_says_what_it_does(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(3), |this| this.autoplay = Some(EVERY));
    assert!(app.heard().contains(r#""label":"Pauseslides""#));
    app.click("photos-play");
    assert!(app.heard().contains(r#""label":"Playslides""#));
}

#[gpui::test]
fn a_slide_that_takes_focus_shows_it(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(3), |_| {});
    let focus = |this: &Fixture| this.model.slide_focus(0);
    let slide = app.view.read_with(app.cx, |this, _| focus(this));
    app.keys("tab right");
    assert_eq!(app.page(), 1);
    assert!(app.cx.debug_bounds("slide-ring").is_none());
    app.cx.update(|window, cx| {
        if let Some(slide) = slide {
            slide.focus(window, cx);
        }
    });
    app.keys("end");
    assert_eq!(app.page(), 2);
    assert_eq!(app.rect("slide-ring"), app.rect("slide-2"));
}

#[gpui::test]
fn many_dots_stay_inside_a_narrow_carousel(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(SLIDES.len()), |_| {});
    let line = app.rect("photos-dots").size.height;
    app.view.update(app.cx, |this, cx| {
        this.pages = Pages::new(40);
        cx.notify();
    });
    app.cx.run_until_parked();
    let (dots, view) = (app.rect("photos-dots"), app.rect("photos-view"));
    assert!(
        dots.left() >= px(0.) && dots.right() <= px(WIDTH),
        "{dots:?}"
    );
    assert!(dots.top() > view.bottom() && dots.size.height > line);
}
