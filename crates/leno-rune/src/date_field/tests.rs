use super::*;
use crate::listbox::tests::{click, key as press, runtime};
use rune::{Cx, Ime, Mods, Runtime, a11y::Action, clipboard, col, el, text};

struct State {
    start: Model,
    end: Model,
    rules: Rules,
    paired: bool,
    hidden: bool,
    refuses: bool,
    log: Vec<String>,
}

fn day(text: &str) -> Value {
    Value::from(text.parse::<Date>().unwrap())
}

fn report(name: &'static str) -> impl Fn(&mut State, Event, &mut Tx) {
    move |s, event, _| {
        s.log.push(match event {
            Event::Change(Some(value)) => format!("{name} {value}"),
            Event::Change(None) => format!("{name} none"),
            Event::Focus(on) => format!("{name} focus {on}"),
            Event::Submit => format!("{name} submit"),
        });
        if s.refuses && matches!(event, Event::Change(_)) {
            s.end.set(Some(day("2026-11-02")));
        }
    }
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let font = TextStyle::new(14.0, 400.0);
    let mut start = DateField::new("start", s.rules.clone(), |s| &mut s.start, report("start"));
    let mut end = DateField::new("end", s.rules.clone(), |s| &mut s.end, report("end"));
    if s.paired {
        DateField::pair(&mut start, &mut end);
    }
    let draw = |field: &DateField<State>, model: &Model, name: &str| {
        let pieces = model.pieces(s.rules.words()).into_iter();
        let pieces = pieces.map(|piece| match piece {
            Piece::Text(between) => text(between).a11y_hidden(),
            Piece::Segment(segment) => {
                let face = el()
                    .size(40.0, 20.0)
                    .child(text(segment.text.clone()).font(font));
                field.segment(model, &segment, font, face)
            }
        });
        field.control(row().gap(10.0).children(pieces)).label(name)
    };
    let rows = [
        draw(&start, &s.start, "Start"),
        draw(&end, &s.end, "End"),
        field_clear(&end),
    ];
    let rows = rows.into_iter().filter(|_| !s.hidden);
    let page = col().key("page").px(20.0).py(20.0).w(300.0).children(rows);
    DateField::beside(&[&start, &end], &[&s.start, &s.end], page)
}

fn field_clear(field: &DateField<State>) -> El {
    let face = el().key("clear").size(20.0, 20.0).label("Clear");
    DateField::clear(&[field], face)
}

fn app() -> Runtime<State> {
    runtime(
        State {
            start: Model::new(Format::date(), None),
            end: Model::new(Format::date(), Some(day("2026-11-02"))),
            rules: Rules::new("2026-10-16".parse().unwrap()),
            paired: true,
            hidden: false,
            refuses: false,
            log: Vec::new(),
        },
        view,
    )
}

fn focus(rt: &mut Runtime<State>, key: &'static str) {
    rt.update(move |_, tx| tx.focus(key, true));
    rt.frame(0.0);
}

fn typed(rt: &mut Runtime<State>, text: &str) {
    for c in text.chars() {
        press(rt, Key::Text(c.to_string()));
    }
}

fn keys<const N: usize>(rt: &mut Runtime<State>, all: [Key; N]) {
    for key in all {
        press(rt, key);
    }
}

fn command(rt: &mut Runtime<State>, key: Key) {
    let mods = Mods {
        cmd: true,
        ..Mods::default()
    };
    rt.key(KeyEvent { mods, key });
    rt.frame(0.0);
}

fn shown(model: &Model) -> String {
    let pieces = model.pieces(&ENGLISH).into_iter();
    let text = pieces.map(|piece| match piece {
        Piece::Text(text) => text,
        Piece::Segment(segment) if segment.active => format!("[{}]", segment.text),
        Piece::Segment(segment) => segment.text,
    });
    text.collect()
}

fn log(rt: &mut Runtime<State>) -> Vec<String> {
    std::mem::take(&mut rt.state.log)
}

#[test]
fn typing_fills_the_parts_and_goes_on_into_the_end() {
    let mut rt = app();
    assert_eq!(shown(&rt.state.start), "mm/dd/yyyy");
    focus(&mut rt, "start");
    typed(&mut rt, "1");
    assert_eq!(shown(&rt.state.start), "[1]/dd/yyyy");
    typed(&mut rt, "/5/2026");
    assert_eq!(shown(&rt.state.start), "01/05/2026");
    assert_eq!(shown(&rt.state.end), "[11]/02/2026");
    assert_eq!(rt.presented_focus_key(), Some("end-month"));
    let log = log(&mut rt);
    assert_eq!(log.first().unwrap(), "start focus true");
    assert!(log.contains(&"start 2026-01-05".to_owned()), "{log:?}");
    assert!(log.contains(&"start focus false".to_owned()), "{log:?}");
    assert!(log.contains(&"end focus true".to_owned()), "{log:?}");
    assert_eq!(log.len(), 4);
    press(&mut rt, Key::Left);
    assert_eq!(shown(&rt.state.start), "01/05/[2026]");
    rt.update(|s, _| s.paired = false);
    rt.frame(0.0);
    press(&mut rt, Key::Right);
    assert_eq!(shown(&rt.state.start), "01/05/[2026]");
}

#[test]
fn a_digit_typed_twice_counts_twice() {
    let mut rt = app();
    focus(&mut rt, "end");
    typed(&mut rt, "11112222");
    assert_eq!(rt.state.end.value(), Some(day("2222-11-11")));
    focus(&mut rt, "end");
    for _ in 0..2 {
        rt.ime(Ime::Commit("1".into()));
        rt.frame(0.0);
        rt.frame(0.0);
    }
    assert_eq!(shown(&rt.state.end), "11/[11]/2222");
}

#[test]
fn keys_step_erase_and_submit() {
    let mut rt = app();
    focus(&mut rt, "end");
    keys(&mut rt, [Key::Up, Key::Right, Key::End]);
    assert_eq!(shown(&rt.state.end), "12/[31]/2026");
    log(&mut rt);
    press(&mut rt, Key::Backspace);
    assert_eq!(shown(&rt.state.end), "12/[dd]/2026");
    press(&mut rt, Key::Backspace);
    assert_eq!(shown(&rt.state.end), "[12]/dd/2026");
    press(&mut rt, Key::Right);
    typed(&mut rt, "3");
    press(&mut rt, Key::Enter);
    assert_eq!(log(&mut rt), ["end none", "end 2026-12-03", "end submit"]);
    command(&mut rt, Key::Backspace);
    assert_eq!(shown(&rt.state.end), "mm/[dd]/yyyy");
}

#[test]
fn the_clipboard_takes_and_gives_a_whole_date() {
    let board = clipboard::memory();
    let mut rt = app();
    rt.use_clipboard(&board);
    focus(&mut rt, "end-day");
    command(&mut rt, Key::Text("c".into()));
    let copied = || board.content().unwrap().text().to_owned();
    assert_eq!(copied(), "11/02/2026");
    rt.paste("2027-03-04");
    rt.frame(0.0);
    assert_eq!(shown(&rt.state.end), "03/[04]/2027");
    rt.paste("soon");
    rt.frame(0.0);
    assert_eq!(shown(&rt.state.end), "03/[04]/2027");
    command(&mut rt, Key::Text("x".into()));
    assert_eq!(copied(), "03/04/2027");
    assert_eq!(shown(&rt.state.end), "mm/[dd]/yyyy");
}

#[test]
fn a_press_lands_on_the_nearest_part() {
    let mut rt = app();
    click(&mut rt, "start-day");
    assert_eq!(shown(&rt.state.start), "mm/[dd]/yyyy");
    let click_at = |rt: &mut Runtime<State>, x, y| {
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
    };
    let (x, y) = rt.find("end-year").unwrap();
    click_at(&mut rt, x + 60.0, y);
    assert_eq!(shown(&rt.state.end), "11/02/[2026]");
    let (x, y) = rt.find("end-day").unwrap();
    click_at(&mut rt, x + 22.0, y);
    assert_eq!(shown(&rt.state.end), "11/[02]/2026");
}

#[test]
fn an_input_method_composes_one_part_and_commits_once() {
    let mut rt = app();
    focus(&mut rt, "end");
    rt.ime(Ime::Preedit("１".into(), None, vec![]));
    rt.frame(0.0);
    assert_eq!(shown(&rt.state.end), "[１]/02/2026");
    press(&mut rt, Key::Up);
    assert!(shown(&rt.state.end).contains('１'), "keys wait for it");
    rt.ime(Ime::Commit("１２".into()));
    rt.frame(0.0);
    assert_eq!(shown(&rt.state.end), "12/[02]/2026");
    rt.ime(Ime::Preedit("7".into(), None, vec![]));
    rt.frame(0.0);
    focus(&mut rt, "start");
    assert_eq!(shown(&rt.state.start), "[mm]/dd/yyyy");
    assert_eq!(shown(&rt.state.end), "12/07/2026", "leaving keeps it");
    rt.ime(Ime::Commit("2027-01-31".into()));
    rt.frame(0.0);
    assert!(rt.next_wake().is_some(), "one more frame moves focus on");
    rt.frame(0.0);
    assert_eq!(
        shown(&rt.state.start),
        "01/31/2027",
        "autofill sends it whole"
    );
}

#[test]
fn an_error_waits_for_focus_to_leave_and_stays_until_it_is_right() {
    let mut rt = app();
    rt.update(|s, _| {
        s.rules.max = Some(day("2026-11-10"));
        s.paired = false;
    });
    focus(&mut rt, "end-day");
    typed(&mut rt, "15");
    let problems = |rt: &Runtime<State>| {
        [&rt.state.start, &rt.state.end].map(|model| model.problem(&rt.state.rules))
    };
    assert_eq!(problems(&rt), [None, None]);
    focus(&mut rt, "start");
    assert_eq!(problems(&rt), [None, Some(Problem::AfterMax)]);
    typed(&mut rt, "2");
    assert_eq!(problems(&rt), [None, Some(Problem::AfterMax)]);
    focus(&mut rt, "end-day");
    assert_eq!(
        problems(&rt),
        [Some(Problem::Partial), Some(Problem::AfterMax)]
    );
    press(&mut rt, Key::Up);
    assert_eq!(problems(&rt)[1], Some(Problem::AfterMax));
    typed(&mut rt, "05");
    assert_eq!(problems(&rt)[1], None);
}

#[test]
fn a_refused_change_goes_back() {
    let mut rt = app();
    rt.update(|s, _| s.refuses = true);
    focus(&mut rt, "end-day");
    press(&mut rt, Key::Up);
    assert_eq!(shown(&rt.state.end), "11/[02]/2026");
    typed(&mut rt, "3");
    press(&mut rt, Key::Right);
    assert_eq!(shown(&rt.state.end), "11/02/[2026]");
}

#[test]
fn a_locked_field_shows_its_parts_and_a_disabled_one_takes_no_focus() {
    let board = clipboard::memory();
    let mut rt = app();
    rt.use_clipboard(&board);
    rt.update(|s, _| s.rules.status = Status::ReadOnly);
    focus(&mut rt, "end");
    keys(&mut rt, [Key::Up, Key::Right, Key::Backspace]);
    typed(&mut rt, "5");
    command(&mut rt, Key::Text("c".into()));
    assert_eq!(shown(&rt.state.end), "11/[02]/2026");
    assert_eq!(board.content().unwrap().text(), "11/02/2026");
    log(&mut rt);
    rt.update(|s, _| s.rules.status = Status::Disabled);
    rt.frame(0.0);
    rt.frame(0.0);
    assert_eq!(shown(&rt.state.end), "11/02/2026");
    assert_eq!(log(&mut rt), ["end focus false"]);
    click(&mut rt, "end-day");
    focus(&mut rt, "end");
    assert_eq!(shown(&rt.state.end), "11/02/2026");
}

#[test]
fn a_part_that_goes_away_settles_the_field() {
    let mut rt = app();
    rt.update(|s, _| s.end.set_format(Format::date_time()));
    focus(&mut rt, "end-minute");
    assert_eq!(shown(&rt.state.end), "11/02/2026, 12:[00] AM");
    rt.update(|s, _| s.end.set_format(Format::iso_date()));
    rt.frame(0.0);
    rt.frame(0.0);
    assert_eq!(shown(&rt.state.end), "2026-11-02");
    focus(&mut rt, "end");
    assert_eq!(shown(&rt.state.end), "[2026]-11-02");
    log(&mut rt);
    typed(&mut rt, "1");
    rt.update(|s, _| s.hidden = true);
    rt.frame(0.0);
    rt.frame(0.0);
    assert_eq!(log(&mut rt), ["end 2001-11-02", "end focus false"]);
}

#[test]
fn clearing_gives_focus_to_the_first_part() {
    let mut rt = app();
    focus(&mut rt, "end-year");
    log(&mut rt);
    click(&mut rt, "clear");
    assert_eq!(shown(&rt.state.end), "[mm]/dd/yyyy");
    assert_eq!(log(&mut rt), ["end none"]);
}

#[test]
fn every_part_is_a_named_spin_button_in_a_named_group() {
    let mut rt = app();
    let tree = rt.accessibility_tree();
    let node = |key: &str| {
        let mut nodes = tree.nodes.iter().map(|(_, node)| node);
        nodes
            .find(|node| node.author_id() == Some(key))
            .unwrap()
            .clone()
    };
    assert_eq!(node("end").role(), rune::a11y::Role::Group);
    assert_eq!(node("end").label(), Some("End"));
    let month = node("end-month");
    assert_eq!(month.role(), rune::a11y::Role::SpinButton);
    assert_eq!(month.label(), Some("month"));
    assert_eq!(month.value(), Some("November"));
    assert_eq!(month.numeric_value(), Some(11.0));
    assert_eq!(month.max_numeric_value(), Some(12.0));
    let empty = node("start-day");
    assert_eq!(empty.description(), Some("empty"));
    assert_eq!(empty.numeric_value(), None);
    assert_eq!(empty.min_numeric_value(), Some(1.0));
    assert!(rt.accessibility_action("end-day", Action::Increment, None));
    rt.frame(0.0);
    assert_eq!(shown(&rt.state.end), "11/[03]/2026");
}
