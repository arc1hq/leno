#![cfg(test)]

use gpui::{
    Bounds, Context, Entity, Focusable, Pixels, Render, StyleRefinement, TestAppContext,
    VisualTestContext, Window, div, prelude::*, px, size,
};
use leno_gpui_ui::{
    Accordion, Autocomplete, Avatar, Badge, ButtonKind, Collapsible, Combobox, Command, Controls,
    Editor, Input, Kbd, Listbox, Meter, NumberInput, OtpInput, PasswordInput, ScrollArea, Select,
    Slider, Textarea, Theme, Toast, Toaster, Toasts, accordion,
    combobox::{self, Row},
    command, listbox, number_input, otp_input, scroll_area,
    select::{self, Item},
    slider::{self, Steps},
    theme,
};

struct Page {
    style: Theme,
    restyled: bool,
    volume: slider::Model,
    format: select::Model,
    name: Entity<Editor>,
    note: Entity<Editor>,
    toasts: Toasts,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let restyled = self.restyled;
        let tall = |height: f32| {
            move |part: StyleRefinement| {
                if restyled { part.h(px(height)) } else { part }
            }
        };
        let save = Controls::new(self.style)
            .button("save", "Save", ButtonKind::Primary, |_, _, _| {})
            .debug_selector(|| "save".into());
        let volume = Slider::new(self.style, "Volume")
            .style_track(tall(42.))
            .style_range(tall(5.))
            .style_thumb(tall(43.))
            .build(&self.volume, window, cx);
        let name = Input::new("name", "Name")
            .description("As printed")
            .style_label(tall(44.))
            .style_message(tall(45.))
            .style_box(tall(46.))
            .build(self.style, &self.name, window, cx);
        let note = Textarea::new("note", "Note")
            .style_label(tall(47.))
            .style_box(tall(120.))
            .build(self.style, &self.note, window, cx);
        let items = [Item::new("a", "Image"), Item::new("b", "Video")];
        let format = Select::new(self.style, "Format")
            .style_trigger(tall(48.))
            .style_list(tall(140.))
            .style_option(tall(49.))
            .build(&self.format, &items, Some("a"), |_, _, _| {}, window, cx);
        let toaster = Toaster::new(self.style)
            .style_title(tall(50.))
            .style_description(tall(51.))
            .style_card(|card| if restyled { card.min_h(px(150.)) } else { card })
            .build(&self.toasts, window, cx);
        div()
            .size_full()
            .child(
                div()
                    .w(px(300.))
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(save)
                    .child(volume)
                    .child(name)
                    .child(note)
                    .child(div().debug_selector(|| "format".into()).child(format)),
            )
            .child(toaster)
    }
}

fn open<'a>(
    style: &Theme,
    restyled: bool,
    cx: &'a mut TestAppContext,
) -> &'a mut VisualTestContext {
    let (page, cx) = cx.add_window_view(|window, cx| {
        window.activate_window();
        Page {
            style: style.with_motion_scale(0.),
            restyled,
            volume: slider::Model::new("volume", Steps::new(0., 100., 1.), [50.], cx),
            format: select::Model::new("format", cx),
            name: cx.new(|cx| Editor::new("", window, cx)),
            note: cx.new(|cx| Editor::multiline("", window, cx)),
            toasts: Toasts::new(cx),
        }
    });
    cx.simulate_resize(size(px(900.), px(800.)));
    page.update_in(cx, |page, window, cx| {
        let toast = Toast::new("Saved").id("saved").description("To disk");
        page.toasts.add(toast, cx);
        page.format.focus_handle(cx).focus(window, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx
}

fn rect(cx: &mut VisualTestContext, key: &'static str) -> Bounds<Pixels> {
    let bounds = cx.debug_bounds(key);
    assert!(bounds.is_some(), "{key} is missing");
    bounds.unwrap_or_default()
}

#[gpui::test]
fn theme_metrics_resize_components(cx: &mut TestAppContext) {
    let mut style = theme(false);
    style.metrics.slider.thumb = 20.;
    style.metrics.toast.width = 420.;
    style.metrics.regular.control.height = 40.;
    style.metrics.regular.select_row = 36.;
    let cx = open(&style, false, cx);
    let thumb = rect(cx, "volume-thumb-0-face");
    assert_eq!(thumb.size, size(px(20.), px(20.)));
    assert_eq!(thumb.center().x, px(150.));
    for (key, height) in [("save", 40.), ("format", 40.), ("format:option:0", 36.)] {
        assert_eq!(rect(cx, key).size.height, px(height), "{key}");
    }
    assert_eq!(rect(cx, "toast-saved").size.width, px(420.));
}

#[gpui::test]
fn every_part_hook_reaches_its_part(cx: &mut TestAppContext) {
    let cx = open(&theme(false), true, cx);
    for (key, height) in [
        ("volume-range", 5.),
        ("volume-thumb-0-face", 43.),
        ("name-label", 44.),
        ("name-description", 45.),
        ("name-field", 46.),
        ("note-label", 47.),
        ("note-field", 120.),
        ("format", 48.),
        ("format:list", 140.),
        ("format:option:1", 49.),
        ("toast-saved", 150.),
    ] {
        assert_eq!(rect(cx, key).size.height, px(height), "{key}");
    }
}

#[gpui::test]
fn untouched_parts_keep_their_defaults(cx: &mut TestAppContext) {
    let cx = open(&theme(false), false, cx);
    for (key, height) in [
        ("volume-range", 4.),
        ("volume-thumb-0-face", 12.),
        ("name-field", 32.),
        ("format", 32.),
        ("format:option:1", 28.),
    ] {
        assert_eq!(rect(cx, key).size.height, px(height), "{key}");
    }
}

struct Parts {
    cities: scroll_area::Model,
}

impl Render for Parts {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tall = |height: f32| move |part: StyleRefinement| part.h(px(height));
        let style = theme(false).with_motion_scale(0.);
        let badge = Badge::new(style, "Paid")
            .icon(div())
            .style_label(tall(31.))
            .style_icon(tall(32.));
        let meter = Meter::new(style, "Storage", 50.)
            .style_track(tall(33.))
            .style_bar(tall(34.))
            .build("storage", window, cx);
        let codes = Collapsible::new(style, "Codes", true)
            .style_trigger(tall(35.))
            .style_panel(tall(36.))
            .build("codes", div(), |_, _, _| {}, window, cx);
        let list = Accordion::new(style)
            .item("a", "First", div())
            .style_trigger(tall(37.))
            .build(
                "list",
                &accordion::Model::single(),
                |_, _, _| {},
                window,
                cx,
            );
        let area = ScrollArea::new(style)
            .style_thumb(|thumb| thumb.w(px(9.)))
            .build(&self.cities, div().h(px(400.)), window, cx);
        div()
            .w(px(200.))
            .child(badge.build())
            .child(Kbd::new(style, &["K"]).style_key(tall(38.)).build())
            .child(Avatar::new(style, "Ada").style_fallback(tall(39.)).build())
            .child(meter)
            .child(codes)
            .child(list)
            .child(div().size(px(90.)).child(area))
    }
}

#[gpui::test]
fn hooks_reach_the_parts_of_smaller_controls(cx: &mut TestAppContext) {
    let (page, cx) = cx.add_window_view(|_, cx| Parts {
        cities: scroll_area::Model::new("cities", cx),
    });
    cx.simulate_resize(size(px(400.), px(600.)));
    let area = rect(cx, "cities").center();
    cx.simulate_mouse_move(area, None, gpui::Modifiers::default());
    page.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    for (key, height) in [
        ("badge-label", 31.),
        ("badge-icon", 32.),
        ("meter-track", 33.),
        ("meter-bar", 34.),
        ("codes:trigger", 35.),
        ("codes:panel", 36.),
        ("list-a:trigger", 37.),
        ("key-0", 38.),
        ("avatar-fallback", 39.),
    ] {
        assert_eq!(rect(cx, key).size.height, px(height), "{key}");
    }
    assert_eq!(rect(cx, "cities-thumb-y").size.width, px(9.));
}

struct Entries {
    text: Entity<Editor>,
    count: Entity<number_input::Model>,
    code: Entity<otp_input::Model>,
    tags: Entity<combobox::Model>,
    words: Entity<combobox::Model>,
    palette: Entity<command::Model>,
    fixed: listbox::Model,
}

impl Render for Entries {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tall = |height: f32| move |part: StyleRefinement| part.h(px(height));
        let style = theme(false).with_motion_scale(0.);
        let rows = [
            Row::Item(combobox::Item::new("a".to_owned(), "Ash")),
            Row::Item(combobox::Item::new("b".to_owned(), "Birch")),
        ];
        let secret = PasswordInput::new("secret", "Password")
            .style_label(tall(21.))
            .style_box(tall(41.))
            .build(style, &self.text, false, |_, _, _| {}, window, cx);
        let count = NumberInput::new("count", "Count")
            .style_box(tall(42.))
            .build(style, &self.count, window, cx);
        let code = OtpInput::new("code", "Code")
            .description("From your email")
            .style_message(tall(22.))
            .style_box(tall(51.))
            .style_slot(tall(43.))
            .build(style, &self.code, window, cx);
        let fixed = Listbox::new("fixed", "Trees")
            .style_list(tall(90.))
            .style_option(tall(23.))
            .build(style, &self.fixed, &rows, |_, _, _| {}, window, cx);
        let tags = Combobox::new("tags", "Tags")
            .style_box(tall(44.))
            .style_chip(tall(25.))
            .style_list(tall(91.))
            .style_option(tall(26.))
            .build(style, &self.tags, &rows, window, cx);
        let words = Autocomplete::new("words", "Words")
            .style_label(tall(27.))
            .style_box(tall(45.))
            .build(style, &self.words, &rows, window, cx);
        let items = [command::Item::new("run", "Run")];
        let palette = Command::new("palette", "Commands")
            .style_box(tall(46.))
            .style_list(tall(92.))
            .style_option(tall(29.))
            .build(style, &self.palette, &items, window, cx);
        div()
            .w(px(300.))
            .children([secret, count, code])
            .child(fixed)
            .children([tags, words])
            .child(palette)
    }
}

#[gpui::test]
fn hooks_reach_the_parts_of_fields_with_lists(cx: &mut TestAppContext) {
    let (page, cx) = cx.add_window_view(|window, cx| {
        window.activate_window();
        Entries {
            text: cx.new(|cx| Editor::new("", window, cx)),
            count: cx.new(|cx| number_input::Model::new(None, window, cx)),
            code: cx.new(|cx| otp_input::Model::new(window, cx)),
            tags: cx.new(|cx| combobox::Model::multiple(vec!["a".into()], window, cx)),
            words: cx.new(|cx| combobox::Model::free_text("", window, cx)),
            palette: cx.new(|cx| command::Model::new(window, cx)),
            fixed: listbox::Model::single(None, cx),
        }
    });
    cx.simulate_resize(size(px(400.), px(900.)));
    page.update_in(cx, |page, window, cx| {
        page.tags.focus_handle(cx).focus(window, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    for (key, height) in [
        ("secret-label", 21.),
        ("secret-field", 41.),
        ("count-field", 42.),
        ("code-description", 22.),
        ("code", 51.),
        ("code-slot-0", 43.),
        ("fixed", 90.),
        ("fixed:option:a", 23.),
        ("tags-field", 44.),
        ("tags-chip-0", 25.),
        ("tags:list", 91.),
        ("tags:option:b", 26.),
        ("words-label", 27.),
        ("words-field", 45.),
        ("palette-list", 92.),
        ("palette:option:run", 29.),
    ] {
        assert_eq!(rect(cx, key).size.height, px(height), "{key}");
    }
    let (tray, list) = (rect(cx, "palette-tray"), rect(cx, "palette-list"));
    let inset = tray.bottom() - list.bottom();
    assert_eq!(list.top() - tray.top(), px(46.) + inset * 2.);
}
