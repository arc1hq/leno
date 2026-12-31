use leno_rune::overlay;
use leno_rune_ui::{
    Accordion, Avatar, Badge, ButtonKind, Collapsible, Controls, Input, Progress, ScrollArea,
    Select, Slider, Textarea, Theme, Toast, Toaster, Toasts, accordion, icons, scroll_area,
    select::{self, Item},
    slider::{self, Steps},
    theme,
};
use rune::{Color, Cx, El, Env, Key, Runtime, TextEdit, col, el};

const FORMATS: [Item<'static>; 2] = [
    Item {
        label: "Image",
        enabled: true,
        chosen: true,
    },
    Item {
        label: "Video",
        enabled: true,
        chosen: false,
    },
];

struct App {
    style: Theme,
    restyled: bool,
    volume: slider::Model,
    format: select::Model,
    name: TextEdit,
    note: TextEdit,
    toasts: Toasts,
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let tall = |height: f32| {
        let restyled = s.restyled;
        move |part: El| if restyled { part.h(height) } else { part }
    };
    let ui = Controls::new(s.style);
    let save = ui.style_label(&tall(41.0)).button(
        "save",
        "Save",
        ButtonKind::Primary,
        |_: &mut App, _| {},
    );
    let volume = Slider::new(s.style, "Volume")
        .style_track(&tall(42.0))
        .style_range(&tall(4.0))
        .style_thumb(&tall(43.0))
        .build(&s.volume, |s: &mut App, event, tx| {
            s.volume.on(event, tx);
        });
    let name = Input::new("name", "Name")
        .description("As printed")
        .style_label(&tall(44.0))
        .style_message(&tall(45.0))
        .style_box(&tall(46.0))
        .build(s.style, &s.name, |s: &mut App| &mut s.name, |_, _, _| {});
    let note = Textarea::new("note", "Note")
        .style_label(&tall(47.0))
        .style_box(&tall(120.0))
        .build(s.style, &s.note, |s: &mut App| &mut s.note, |_, _, _| {});
    let format = Select::new("format", "Format")
        .style_trigger(&tall(48.0))
        .style_list(&tall(140.0))
        .style_option(&tall(49.0))
        .build(s.style, &s.format, &FORMATS, |s: &mut App, input, tx| {
            select::update(&mut s.format, "format", &FORMATS, input, tx);
        });
    let toaster = Toaster::new(s.style)
        .style_title(&tall(50.0))
        .style_description(&tall(51.0))
        .style_card(&|card| if s.restyled { card.min_h(150.0) } else { card })
        .build(&s.toasts, |s: &mut App| &mut s.toasts);
    let page = col()
        .w(300.0)
        .items_start()
        .children([save, volume, name, note, format])
        .child(Progress::new(s.style, "Upload", Some(40.0)).build());
    overlay::root(col().w_full().h_full().child(page).child(toaster))
}

fn runtime(style: &Theme, restyled: bool) -> Runtime<App> {
    let app = App {
        style: style.with_motion_scale(0.0),
        restyled,
        volume: slider::Model::new("volume", Steps::new(0.0, 100.0, 1.0), [50.0]),
        format: select::Model::default(),
        name: TextEdit::default(),
        note: TextEdit::default(),
        toasts: Toasts::new(),
    };
    let mut rt = Runtime::new(app, view, (900.0, 800.0), Env::default());
    rt.update(|s, tx| {
        s.toasts
            .add(Toast::new("Saved").id("saved").description("To disk"), tx);
    });
    rt.frame(0.0);
    rt.frame(0.001);
    rt
}

fn rect(rt: &Runtime<App>, key: &str) -> [f32; 4] {
    let presented = rt.presented(key);
    assert!(presented.is_some(), "{key} is missing");
    presented.unwrap_or_default().0
}

fn near(rt: &Runtime<App>, key: &str, height: f32) {
    let [.., found] = rect(rt, key);
    assert!((found - height).abs() < 0.6, "{key}: {found}, not {height}");
}

fn open(rt: &mut Runtime<App>) {
    rt.update(|_, tx| tx.focus("format", true));
    rt.frame(0.0);
    rt.key(Key::Enter.into());
    rt.frame(0.0);
    rt.frame(0.001);
}

#[test]
fn theme_metrics_resize_components() {
    let mut style = theme(false);
    let plain = runtime(&style, false);
    near(&plain, "volume-thumb-0-face", 12.0);
    style.metrics.slider.thumb = 20.0;
    style.metrics.toast.width = 420.0;
    style.metrics.regular.control.height = 40.0;
    style.metrics.regular.select_row = 36.0;
    let mut rt = runtime(&style, false);
    near(&rt, "volume-thumb-0-face", 20.0);
    near(&rt, "save", 40.0);
    near(&rt, "format", 40.0);
    assert!((rect(&rt, "toast-saved")[2] - 420.0).abs() < 0.6);
    let [x, _, width, _] = rect(&rt, "volume-thumb-0-face");
    assert!((x + width / 2.0 - 150.0).abs() < 0.6);
    open(&mut rt);
    near(&rt, "format-option-0", 36.0);
}

#[test]
fn every_part_hook_reaches_its_part() {
    let mut plain = runtime(&theme(false), false);
    let mut rt = runtime(&theme(false), true);
    near(&rt, "volume-thumb-0-face", 43.0);
    near(&rt, "volume-thumb-0-track", 42.0);
    near(&rt, "name-label", 44.0);
    near(&rt, "name-description", 45.0);
    near(&rt, "note-label", 47.0);
    near(&rt, "format", 48.0);
    near(&rt, "toast-saved", 150.0);
    let bottom = |rt: &Runtime<App>, key: &str| {
        let [_, y, _, height] = rect(rt, key);
        y + height
    };
    let box_height = rect(&rt, "name-description")[1] - bottom(&rt, "name-label");
    assert!((box_height - 46.0 - 12.0).abs() < 1.1, "{box_height}");
    for rt in [&mut plain, &mut rt] {
        open(rt);
    }
    near(&plain, "format-option-1", 28.0);
    near(&rt, "format-option-1", 49.0);
    near(&rt, "format-list", 140.0);
}

#[test]
fn restyled_controls_still_work() {
    let mut rt = runtime(&theme(false), true);
    for _ in 0..2 {
        rt.key(Key::Tab.into());
        rt.frame(0.0);
    }
    rt.key(Key::Right.into());
    rt.frame(0.0);
    assert_eq!(rt.state.volume.values, [51.0]);
}

#[test]
fn hooks_on_display_and_disclosure_parts_reach_them() {
    const COLORS: [u32; 6] = [
        0x01_02_03, 0x11_12_13, 0x21_22_23, 0x31_32_33, 0x41_42_43, 0x51_52_53,
    ];
    let mut rt = Runtime::new(
        scroll_area::Model::new(),
        |area: &scroll_area::Model, _| {
            let t = theme(false).with_motion_scale(0.0);
            let [label, icon, fallback, trigger, panel, thumb] =
                COLORS.map(|color| move |part: El| part.fill(Color::srgb(color)));
            let mut open = accordion::Model::single();
            open.on(&"item".into(), accordion::Input::Open);
            let badge = Badge::new(t, "Paid")
                .icon(&icons::CHECK)
                .style_label(&label)
                .style_icon(&icon)
                .build();
            let details = Collapsible::new(t, "Details", true)
                .style_trigger(&trigger)
                .style_panel(&panel)
                .build("details", el(), |_: &mut scroll_area::Model, _, _| {});
            let list = Accordion::new(t)
                .item("item", "Item", el())
                .style_trigger(&trigger)
                .style_panel(&panel)
                .build("list", &open, |_: &mut scroll_area::Model, _, _| {});
            let scroll =
                ScrollArea::new(t)
                    .style_thumb(&thumb)
                    .build("area", area, el().size(50.0, 300.0));
            col()
                .w(200.0)
                .child(badge)
                .child(Avatar::new(t, "Ada").style_fallback(&fallback).build())
                .child(details)
                .child(list)
                .child(el().size(100.0, 100.0).child(scroll))
        },
        (300.0, 500.0),
        Env::default(),
    );
    for _ in 0..3 {
        rt.frame(0.1);
    }
    let counts = COLORS.map(|color| {
        let elements = rt.elements();
        elements
            .iter()
            .filter(|e| e.fill == Color::srgb(color))
            .count()
    });
    assert_eq!(counts, [1, 1, 1, 2, 2, 1]);
}
