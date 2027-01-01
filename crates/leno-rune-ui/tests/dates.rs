#![cfg(test)]
//! DateInput and TimeInput.

use leno_rune_ui::{
    Controls, DateInput, Density, Input, TimeInput,
    button::ButtonKind,
    controls::ButtonSize,
    date_input::{Date, End, Event, Format, Model, Piece, Time, Value},
    theme,
};
use rune::{Cx, El, Env, Key, Runtime, TextEdit, Tx, a11y::Role, col, el};

#[expect(clippy::struct_excessive_bools, reason = "each one is a state to test")]
struct App {
    due: Model,
    at: Model,
    stay: [Model; 2],
    text: TextEdit,
    disabled: bool,
    read_only: bool,
    hidden: bool,
    mirrored: bool,
    error: &'static str,
    density: Density,
    opened: usize,
    wide: f32,
    log: Vec<String>,
}

type Rt = Runtime<App>;

fn date(text: &str) -> Date {
    text.parse().unwrap()
}

fn note(name: &'static str) -> impl Fn(&mut App, Event, &mut Tx) {
    move |s, event, _| {
        if let Event::Change(value) = event {
            let value = value.map(|value: Value| value.to_string());
            s.log.push(format!("{name} {}", value.unwrap_or_default()));
        }
    }
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let t = theme(false).with_density(s.density);
    let today = date("2026-10-16");
    let open = Controls::new(t).button_size(ButtonSize::Xs).button(
        "open",
        "Open",
        ButtonKind::Ghost,
        |s: &mut App, _| {
            s.opened += 1;
        },
    );
    let due = DateInput::new("due", "Due", today)
        .min(date("2026-10-16"))
        .max(date("2026-12-31"))
        .unavailable(|date| date == "2026-12-25".parse().unwrap())
        .description("A working day")
        .error(s.error)
        .required(true)
        .disabled(s.disabled)
        .read_only(s.read_only)
        .clear("due-clear", "Clear due date")
        .trailing(open);
    let due = if s.hidden {
        el()
    } else {
        due.build(t, &s.due, |s: &mut App| &mut s.due, note("due"))
    };
    let at = TimeInput::new("at", "At")
        .min(Time::new(9, 0, 0).unwrap())
        .build(t, &s.at, |s: &mut App| &mut s.at, note("at"));
    let [start, end] = &s.stay;
    let stay = DateInput::new("stay", "Stay", today)
        .ends("Arrival", "Departure")
        .clear("stay-clear", "Clear stay")
        .build_range(
            t,
            start,
            end,
            |s: &mut App, end| {
                let [first, last] = &mut s.stay;
                match end {
                    End::Start => first,
                    End::End => last,
                }
            },
            |s, end, event, tx| {
                let name = match end {
                    End::Start => "start",
                    End::End => "end",
                };
                note(name)(s, event, tx);
            },
        );
    let text = Input::new("text", "Text")
        .style_box(&|line| line.key("text-field"))
        .build(t, &s.text, |s: &mut App| &mut s.text, |_, _, _| {});
    let page = col().w(s.wide).px(20.0).py(20.0).gap(12.0);
    let page = page.children([due, at, stay, text]);
    let page = if s.mirrored {
        page.dir(rune::Direction::Rtl)
    } else {
        page
    };
    // The outermost box is always as wide as the window.
    col().items_start().child(page)
}

fn runtime() -> Rt {
    let app = App {
        due: Model::new(Format::date(), Some(date("2026-11-02").into())),
        at: Model::new(Format::time(), None),
        stay: [(); 2].map(|()| Model::new(Format::iso_date(), None)),
        text: TextEdit::new("x"),
        disabled: false,
        read_only: false,
        hidden: false,
        mirrored: false,
        error: "",
        density: Density::Regular,
        opened: 0,
        wide: 340.0,
        log: Vec::new(),
    };
    let mut rt = Runtime::new(app, view, (380.0, 480.0), Env::default());
    rt.frame(0.0);
    rt
}

fn set(rt: &mut Rt, change: impl FnOnce(&mut App)) {
    rt.update(|s, _| change(s));
    rt.frame(0.0);
    rt.frame(0.0);
}

fn press(rt: &mut Rt, key: Key) {
    rt.key(key.into());
    rt.frame(0.0);
}

fn write(rt: &mut Rt, text: &str) {
    for c in text.chars() {
        press(rt, Key::Text(c.to_string()));
    }
}

fn focus(rt: &mut Rt, key: &'static str) {
    rt.update(move |_, tx| tx.focus(key, true));
    rt.frame(0.0);
}

fn rect(rt: &Rt, key: &str) -> [f32; 4] {
    rt.presented(key)
        .unwrap_or_else(|| panic!("{key} is missing"))
        .0
}

fn click_at(rt: &mut Rt, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn click(rt: &mut Rt, key: &str) {
    let (x, y) = rt.find(key).unwrap();
    click_at(rt, x, y);
}

fn shown(model: &Model) -> String {
    let names = &leno_rune_ui::date_input::ENGLISH;
    let pieces = model.pieces(names).into_iter();
    let text = pieces.map(|piece| match piece {
        Piece::Text(text) => text,
        Piece::Segment(segment) if segment.active => format!("[{}]", segment.text),
        Piece::Segment(segment) => segment.text,
    });
    text.collect()
}

fn tree(rt: &Rt) -> String {
    format!("{:?}", rt.accessibility_tree())
}

fn log(rt: &mut Rt) -> Vec<String> {
    std::mem::take(&mut rt.state.log)
}

#[test]
fn a_field_sits_like_an_input_and_keeps_its_width() {
    let mut rt = runtime();
    for density in [Density::Regular, Density::Compact] {
        set(&mut rt, |s| s.density = density);
        rt.frame(1.0);
        let size = |key| {
            let [_, _, width, height] = rect(&rt, key);
            [width, height]
        };
        assert_eq!(size("text-field"), size("due-field"));
        assert_eq!(size("text-field"), size("stay-field"));
    }
    focus(&mut rt, "at");
    let places = |rt: &Rt| ["at-hour", "at-minute", "at-period"].map(|key| rect(rt, key));
    let empty = places(&rt);
    for text in ["1", "130", "p"] {
        write(&mut rt, text);
        assert_eq!(places(&rt), empty, "after {text}");
    }
    let [hour, minute, period] = empty;
    assert!(hour[0] + hour[2] < minute[0] && minute[0] + minute[2] < period[0]);
    assert_eq!(shown(&rt.state.at), "11:30 [PM]");
    assert_eq!(log(&mut rt), ["at 23:30:00"]);
}

#[test]
fn a_press_on_the_label_or_the_box_reaches_a_part() {
    let mut rt = runtime();
    click(&mut rt, "due-label");
    assert_eq!(shown(&rt.state.due), "[11]/02/2026");
    let (x, y) = rt.find("due-year").unwrap();
    click_at(&mut rt, x + 40.0, y);
    assert_eq!(shown(&rt.state.due), "11/02/[2026]");
    click(&mut rt, "due-day");
    assert_eq!(shown(&rt.state.due), "11/[02]/2026");
}

#[test]
fn the_end_of_the_field_holds_a_button_of_the_app() {
    let mut rt = runtime();
    click(&mut rt, "open");
    assert_eq!(rt.state.opened, 1);
    assert_eq!(shown(&rt.state.due), "11/02/2026");
    let [clear, _, clear_width, _] = rect(&rt, "due-clear");
    let [open, _, open_width, _] = rect(&rt, "open");
    let [field, _, field_width, _] = rect(&rt, "due-field");
    assert!(clear + clear_width <= open && open + open_width <= field + field_width);
}

#[test]
fn clearing_empties_the_field_and_gives_it_focus() {
    let mut rt = runtime();
    click(&mut rt, "due-clear");
    assert_eq!(shown(&rt.state.due), "[mm]/dd/yyyy");
    assert_eq!(log(&mut rt), ["due "]);
    assert!(rt.find("due-clear").is_none());
    write(&mut rt, "3");
    assert!(rt.find("due-clear").is_some());
    set(&mut rt, |s| s.read_only = true);
    assert!(rt.find("due-clear").is_none());
}

#[test]
fn a_value_out_of_reach_explains_itself() {
    let mut rt = runtime();
    focus(&mut rt, "due");
    write(&mut rt, "1015");
    let early = tree(&rt).contains("Enter 10/16/2026");
    assert!(!early, "nobody is told off while typing");
    for (typed, error) in [
        ("10152026", "Enter 10/16/2026 or later."),
        ("01012027", "Enter 12/31/2026 or earlier."),
        ("12252026", "This date is not available."),
    ] {
        focus(&mut rt, "due");
        write(&mut rt, typed);
        focus(&mut rt, "at");
        assert!(tree(&rt).contains(error), "{error}");
        let nodes = rt.accessibility_tree().nodes;
        let group = nodes.iter().find(|(_, n)| n.author_id() == Some("due"));
        let group = &group.unwrap().1;
        assert_eq!(group.role(), Role::Group);
        assert_eq!(group.label(), Some("Due"));
        assert_eq!(group.description(), Some(error));
        assert!(group.is_required() && group.invalid().is_some());
        focus(&mut rt, "due");
    }
    set(&mut rt, |s| s.error = "Ask first.");
    assert!(tree(&rt).contains("Ask first."));
    focus(&mut rt, "at");
    write(&mut rt, "8");
    focus(&mut rt, "due");
    assert!(tree(&rt).contains("Enter a full time."));
    focus(&mut rt, "at");
    write(&mut rt, "800a");
    focus(&mut rt, "due");
    assert!(tree(&rt).contains("Enter 09:00 AM or later."));
}

#[test]
fn a_range_reads_as_one_control() {
    let mut rt = runtime();
    click(&mut rt, "stay-label");
    write(&mut rt, "2026110220261101");
    assert_eq!(shown(&rt.state.stay[0]), "2026-11-02");
    assert_eq!(shown(&rt.state.stay[1]), "2026-11-[01]");
    assert_eq!(log(&mut rt), ["start 2026-11-02", "end 2026-11-01"]);
    focus(&mut rt, "due");
    let all = tree(&rt);
    for part in ["Arrival", "Departure", "Enter 2026-11-02 or later."] {
        assert!(all.contains(part), "{part}");
    }
    click(&mut rt, "stay-end-day");
    press(&mut rt, Key::Up);
    assert_eq!(shown(&rt.state.stay[1]), "2026-11-[02]");
    for _ in 0..3 {
        press(&mut rt, Key::Left);
    }
    assert_eq!(shown(&rt.state.stay[0]), "2026-11-[02]");
    click(&mut rt, "stay-clear");
    assert_eq!(shown(&rt.state.stay[0]), "[yyyy]-mm-dd");
    assert_eq!(shown(&rt.state.stay[1]), "yyyy-mm-dd");
}

#[test]
fn a_disabled_or_removed_field_lets_go() {
    let mut rt = runtime();
    click(&mut rt, "due-day");
    set(&mut rt, |s| s.disabled = true);
    assert_eq!(shown(&rt.state.due), "11/02/2026");
    click(&mut rt, "due-day");
    click(&mut rt, "due-label");
    assert_eq!(shown(&rt.state.due), "11/02/2026");
    assert!(rt.find("due-clear").is_none());
    set(&mut rt, |s| s.disabled = false);
    click(&mut rt, "due-day");
    write(&mut rt, "1");
    set(&mut rt, |s| s.hidden = true);
    assert_eq!(log(&mut rt), ["due 2026-11-01"]);
}

#[test]
fn a_mirrored_layout_keeps_numbers_from_left_to_right() {
    let mut rt = runtime();
    let lefts = |rt: &Rt| ["due-month", "due-day", "due-year"].map(|key| rect(rt, key)[0]);
    set(&mut rt, |s| s.mirrored = true);
    rt.frame(1.0);
    let [month, day, year] = lefts(&rt);
    assert!(month < day && day < year);
    let arabic = Format::new("d\u{200f}/M\u{200f}/y").unwrap();
    set(&mut rt, |s| s.due.set_format(arabic));
    rt.frame(1.0);
    let [month, day, year] = lefts(&rt);
    assert!(year < month && month < day);
    focus(&mut rt, "due-day");
    press(&mut rt, Key::Left);
    assert_eq!(rt.presented_focus_key(), Some("due-month"));
}

#[test]
fn a_pasted_range_fills_both_ends_and_other_text_says_so() {
    let mut rt = runtime();
    let plain = |model: &Model| shown(model).replace(['[', ']'], "");
    for key in ["stay-start-month", "stay-end-day"] {
        focus(&mut rt, key);
        rt.paste("Nov 2 \u{2013} Nov 5, 2026");
        rt.frame(0.0);
        assert_eq!(plain(&rt.state.stay[0]), "2026-11-02");
        assert_eq!(plain(&rt.state.stay[1]), "2026-11-05");
        click(&mut rt, "stay-clear");
    }
    // One field has no place for two dates.
    focus(&mut rt, "due");
    rt.paste("11/03/2026 - 11/04/2026");
    rt.frame(0.0);
    assert_eq!(shown(&rt.state.due), "[11]/02/2026");
    assert!(tree(&rt).contains("The pasted text is not a date."));
    press(&mut rt, Key::Up);
    assert!(!tree(&rt).contains("pasted text"));
}

#[test]
fn a_narrow_field_scrolls_to_the_part_with_focus() {
    let mut rt = runtime();
    set(&mut rt, |s| s.wide = 190.0);
    let right = |[left, _, width, _]: [f32; 4]| left + width;
    focus(&mut rt, "stay-start-year");
    write(&mut rt, "2026110220261105");
    rt.frame(0.0);
    let [field, ..] = rect(&rt, "stay-field");
    let day = rect(&rt, "stay-end-day");
    assert!(day[0] > field && right(day) <= rect(&rt, "stay-clear")[0]);
    for _ in 0..5 {
        press(&mut rt, Key::Left);
    }
    rt.frame(0.0);
    let year = rect(&rt, "stay-start-year");
    assert!(year[0] > field);
    for _ in 0..5 {
        press(&mut rt, Key::Right);
    }
    rt.frame(0.0);
    assert!(rect(&rt, "stay-start-year")[0] < field);
    focus(&mut rt, "due");
    rt.frame(0.0);
    assert_eq!(rect(&rt, "stay-start-year"), year, "it goes back");
}
