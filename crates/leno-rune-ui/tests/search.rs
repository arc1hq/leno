//! How a combobox, an autocomplete and a command list behave when the rows do
//! not fit. Every test runs on laid-out lists that scroll.

use leno_rune::{Reason, button, dialog, popover, popup::Popup};
use leno_rune_ui::{
    Autocomplete, Combobox, Command, CommandDialog, autocomplete, combobox,
    command::{self, Palette},
    listbox::{Item, Row},
    theme,
};
use rune::{Cx, El, Env, Ime, Key, KeyEvent, Mods, Runtime, Tx, col, el};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Combobox,
    Autocomplete,
    Command,
    Palette,
    /// A combobox in a dialog or a popover, and an autocomplete in a dialog.
    Nested,
    Popover,
    Free,
}

const NESTED: [Kind; 3] = [Kind::Nested, Kind::Popover, Kind::Free];

const FIELDS: [Kind; 3] = [Kind::Combobox, Kind::Autocomplete, Kind::Command];

struct App {
    kind: Kind,
    rows: Vec<Entry>,
    combobox: combobox::Model,
    free: autocomplete::Model,
    command: command::Model,
    palette: Palette,
    dialog: Popup,
    popover: Popup,
    ran: Vec<String>,
    backs: usize,
    /// Space over the field.
    above: f32,
}

const GROUPS: [&str; 6] = ["One", "Two", "Three", "Four", "Five", "Six"];
const FOODS: [&str; 3] = ["Apple", "Bread", "Cheese"];

/// A key, a label, whether it can be chosen and a group.
type Entry = (String, String, bool, usize);

fn rows(entries: &[Entry]) -> Vec<Row<'_, String>> {
    let mut rows = Vec::new();
    let mut last = None;
    for (key, label, enabled, group) in entries {
        if last != Some(group) {
            rows.push(Row::Label(*group));
            last = Some(group);
        }
        let item = Item::new(key.clone(), label).group(*group);
        rows.push(Row::Item(item.enabled(*enabled)));
    }
    rows
}

fn items(entries: &[Entry]) -> Vec<command::Item<'_>> {
    entries
        .iter()
        .map(|(key, label, enabled, group)| {
            command::Item::new(key.as_str(), label)
                .enabled(*enabled)
                .group(*group)
        })
        .collect()
}

impl App {
    fn new(kind: Kind) -> Self {
        let rows = (0..60)
            .map(|at| {
                let label = format!("{} {at}", FOODS[at % 3]);
                (at.to_string(), label, at % 7 != 3, at / 10)
            })
            .collect();
        Self {
            kind,
            rows,
            combobox: combobox::Model::single(None, &[]),
            free: autocomplete::Model::default(),
            command: command::Model::new(),
            palette: Palette::new("field"),
            dialog: dialog::new("outer").initial_focus("field"),
            popover: popover::new("outer").initial_focus("field"),
            ran: Vec::new(),
            backs: 0,
            above: 0.0,
        }
    }

    fn take(&mut self, input: combobox::Input<String>, tx: &mut Tx) {
        let shown = rows(&self.rows);
        if matches!(self.kind, Kind::Autocomplete | Kind::Free) {
            self.free.on("field", input, &shown, tx);
        } else if self.combobox.on("field", input, &shown, tx) {
            self.ran.extend(self.combobox.chosen().iter().cloned());
        }
    }

    fn run(&mut self, input: command::Input<String>, tx: &mut Tx) {
        self.backs += usize::from(input == command::Input::Back);
        let items = items(&self.rows);
        let ran = if self.kind == Kind::Palette {
            self.palette.on(input, &items, tx)
        } else {
            self.command.on("field", input, &items, tx)
        };
        self.ran.extend(ran);
    }

    fn arrived(&mut self, tx: &mut Tx) {
        match self.kind {
            Kind::Combobox | Kind::Autocomplete | Kind::Nested | Kind::Popover | Kind::Free => {
                self.take(combobox::Input::RowsChanged, tx);
            }
            Kind::Command | Kind::Palette => self.run(command::Input::RowsChanged, tx),
        }
    }

    fn text(&self) -> &str {
        match self.kind {
            Kind::Combobox | Kind::Nested | Kind::Popover => &self.combobox.edit().text,
            Kind::Autocomplete | Kind::Free => &self.free.edit().text,
            Kind::Command => &self.command.edit().text,
            Kind::Palette => &self.palette.model().edit().text,
        }
    }

    /// Whether the panel around the field is open.
    fn outer(&self) -> bool {
        self.dialog.is_open() || self.popover.is_open()
    }

    fn highlight(&self) -> Option<String> {
        match self.kind {
            Kind::Combobox | Kind::Nested | Kind::Popover => self.combobox.highlight().cloned(),
            Kind::Autocomplete | Kind::Free => self.free.highlight().cloned(),
            Kind::Command => self.command.highlight(&items(&self.rows)),
            Kind::Palette => self.palette.model().highlight(&items(&self.rows)),
        }
    }
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let theme = theme(false);
    let combobox = |s: &App| {
        Combobox::new("field", "Food").groups(&GROUPS).build(
            theme,
            &s.combobox,
            &rows(&s.rows),
            |s: &mut App| &mut s.combobox,
            App::take,
        )
    };
    let free = |s: &App| {
        Autocomplete::new("field", "Food").groups(&GROUPS).build(
            theme,
            &s.free,
            &rows(&s.rows),
            |s: &mut App| &mut s.free,
            App::take,
        )
    };
    let inside = |field: El| col().w(320.0).padding(20.0).child(field);
    let body = match s.kind {
        Kind::Combobox => combobox(s),
        Kind::Autocomplete => free(s),
        Kind::Command => Command::new("field", "Food").groups(&GROUPS).build(
            theme,
            &s.command,
            &items(&s.rows),
            |s: &mut App| &mut s.command,
            App::run,
        ),
        Kind::Palette => {
            let open = el().key("open").size(80.0, 30.0);
            let open = button::button(open, |s: &mut App, tx| s.palette.open(tx));
            let command = Command::new("field", "Food").groups(&GROUPS);
            col().child(open).child(CommandDialog::new(command).build(
                theme,
                &s.palette,
                &items(&s.rows),
                |s: &mut App| &mut s.palette,
                App::run,
            ))
        }
        Kind::Nested | Kind::Free if s.dialog.is_open() => {
            let field = if s.kind == Kind::Free {
                free(s)
            } else {
                combobox(s)
            };
            s.dialog.surface(inside(field), |s: &mut App| &mut s.dialog)
        }
        Kind::Popover => {
            let open = el().size(80.0, 30.0);
            let trigger = s.popover.trigger(open, |s: &mut App| &mut s.popover);
            let shown = s.popover.is_open().then(|| {
                s.popover
                    .surface(inside(combobox(s)), |s: &mut App| &mut s.popover)
            });
            col().child(trigger).children(shown)
        }
        Kind::Nested | Kind::Free => el(),
    };
    leno_rune::overlay::root(
        col()
            .w_full()
            .h_full()
            .padding(20.0)
            .child(col().w(300.0).pt(s.above).child(body)),
    )
}

type Rt = Runtime<App>;

fn start(kind: Kind) -> Rt {
    let mut rt = Runtime::new(App::new(kind), view, (640.0, 700.0), Env::default());
    rt.frame(0.0);
    match kind {
        Kind::Palette => click(&mut rt, "open"),
        Kind::Nested | Kind::Free => {
            rt.update(|s, tx| s.dialog.open(tx));
            rt.frame(1.0);
        }
        Kind::Popover => {
            rt.update(|s, tx| s.popover.open(tx));
            rt.frame(1.0);
            rt.update(|_, tx| tx.focus("field", true));
        }
        Kind::Combobox | Kind::Autocomplete | Kind::Command => {
            rt.update(|_, tx| tx.focus("field", true));
        }
    }
    settle(&mut rt);
    rt
}

/// Start with every row in the list.
fn open(kind: Kind) -> Rt {
    let mut rt = start(kind);
    if !matches!(kind, Kind::Command | Kind::Palette) {
        key(&mut rt, Key::Down);
    }
    assert!(
        rt.presented("field-list").is_some(),
        "{kind:?} did not open"
    );
    rt
}

fn settle(rt: &mut Rt) {
    rt.frame(0.0);
    rt.settle_all();
    rt.frame(1.0);
}

fn key(rt: &mut Rt, key: Key) {
    held(rt, key, Mods::default());
}

fn held(rt: &mut Rt, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    settle(rt);
}

fn typed(rt: &mut Rt, text: &str) {
    for c in text.chars() {
        key(rt, Key::Text(c.to_string()));
    }
}

#[expect(clippy::unwrap_used, reason = "a missing row fails the test")]
fn click(rt: &mut Rt, target: &str) {
    let (x, y) = rt.find(target).unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

fn option(key: &str) -> String {
    format!("field-option-{key}")
}

/// Where the row starts and ends within the view of the list.
#[expect(clippy::unwrap_used, reason = "a missing list or row fails the test")]
fn span(rt: &Rt, target: &str) -> (f32, f32) {
    let [_, top, _, height] = rt.presented("field-list").unwrap().0;
    let [_, y, _, h] = rt.presented(target).unwrap().0;
    (y - top, height - (y - top + h))
}

#[track_caller]
fn assert_shown(rt: &Rt, key: &str) {
    let (above, below) = span(rt, &option(key));
    assert!(
        above >= -0.5 && below >= -0.5,
        "{:?} row {key}: {above} {below}",
        rt.state.kind
    );
}

#[track_caller]
fn assert_top(rt: &Rt) {
    let (above, _) = span(rt, "field-start");
    assert!(above.abs() <= 1.0, "list starts at {above}");
}

/// The best match is the first row, at the top of the list. It is lit unless
/// the text is free.
#[track_caller]
fn assert_best(rt: &Rt, key: &str) {
    assert_top(rt);
    assert_shown(rt, key);
    let lit = (rt.state.kind != Kind::Autocomplete).then(|| key.to_owned());
    assert_eq!(rt.state.highlight(), lit, "{:?}", rt.state.kind);
}

#[expect(clippy::unwrap_used, reason = "a missing list fails the test")]
fn wheel(rt: &mut Rt, dy: f32) {
    let (x, y) = rt.find("field-list").unwrap();
    rt.wheel(x, y, dy);
    settle(rt);
}

#[track_caller]
fn assert_scrolled(rt: &Rt) {
    assert!(
        span(rt, "field-start").0 < -100.0,
        "the list did not scroll"
    );
}

#[test]
fn typing_and_clearing_go_back_to_the_best_match() {
    for kind in FIELDS {
        for by_wheel in [true, false] {
            let mut rt = open(kind);
            if by_wheel {
                wheel(&mut rt, -600.0);
            } else {
                for _ in 0..30 {
                    key(&mut rt, Key::Down);
                }
            }
            assert_scrolled(&rt);
            typed(&mut rt, "b");
            assert_best(&rt, "1");
            wheel(&mut rt, -300.0);
            assert_scrolled(&rt);
            key(&mut rt, Key::Backspace);
            assert_top(&rt);
            assert_shown(&rt, "0");
            // An emptied field has no choice, and Return must not pick one.
            if kind != Kind::Command {
                assert_eq!(rt.state.highlight(), None);
                key(&mut rt, Key::Down);
            }
            assert_eq!(rt.state.highlight().as_deref(), Some("0"));
        }
    }
}

#[test]
fn an_open_list_keeps_its_side_as_results_come_and_go() {
    let near = |rt: &Rt| {
        let [_, top, _, height] = rt.presented("field-popup").unwrap().0;
        let [_, field, _, _] = rt.presented("field-box").unwrap().0;
        (field - (top + height), height)
    };
    for kind in [Kind::Combobox, Kind::Autocomplete] {
        let mut rt = start(kind);
        rt.update(|s, _| s.above = 480.0);
        settle(&mut rt);
        key(&mut rt, Key::Down);
        let (gap, tall) = near(&rt);
        assert!(gap > 0.0, "{kind:?} opened below");
        typed(&mut rt, "bread 4");
        let (kept, short) = near(&rt);
        assert!(short < tall && (kept - gap).abs() < 1.0, "{kind:?} {kept}");
        key(&mut rt, Key::Escape);
        rt.update(|s, _| s.above = 0.0);
        settle(&mut rt);
        key(&mut rt, Key::Down);
        assert!(near(&rt).0 < 0.0, "{kind:?} opened above");
    }
}

#[test]
fn a_long_list_has_a_bar_that_drags_without_closing_it() {
    for kind in FIELDS {
        let mut rt = open(kind);
        let [x, y, w, h] = rt.presented("field-list-bar-y").unwrap().0;
        let [left, _, width, _] = rt.presented("field-option-0").unwrap().0;
        assert!(x + w > left + width, "{kind:?} bar is over the rows");
        let (x, y) = (x + w / 2.0, y + 10.0);
        rt.pointer_move(x, y);
        settle(&mut rt);
        rt.pointer_down(x, y);
        rt.pointer_move(x, y + h / 2.0);
        settle(&mut rt);
        assert_scrolled(&rt);
        rt.pointer_up(x, y + h / 2.0);
        settle(&mut rt);
        assert_eq!(rt.presented_focus_key(), Some("field"), "{kind:?}");
        typed(&mut rt, "bread 4");
        assert_best(&rt, "4");
        assert!(rt.presented("field-list-bar-y").is_none(), "{kind:?}");
    }
}

#[test]
fn a_shorter_list_is_never_blank_and_grows_back_from_its_top() {
    for kind in FIELDS {
        let mut rt = open(kind);
        wheel(&mut rt, -2000.0);
        assert_scrolled(&rt);
        typed(&mut rt, "bread 4");
        assert_best(&rt, "4");
        for _ in 0.."read 4".len() {
            key(&mut rt, Key::Backspace);
            assert_top(&rt);
        }
        assert_best(&rt, "1");
    }
}

#[test]
fn a_clear_and_an_arrow_key_in_one_frame_show_the_lit_row() {
    let mut rt = open(Kind::Command);
    typed(&mut rt, "b");
    rt.key(Key::Backspace.into());
    rt.key(Key::Up.into());
    settle(&mut rt);
    assert_eq!(rt.state.highlight().as_deref(), Some("58"));
    assert_shown(&rt, "58");
}

#[test]
fn arrow_keys_keep_the_lit_row_in_view_with_its_heading() {
    for kind in FIELDS {
        let mut rt = open(kind);
        while rt.state.highlight().as_deref() != Some("0") {
            key(&mut rt, Key::Down);
        }
        let enabled = |at: &usize| at % 7 != 3;
        let mut order: Vec<_> = (1..60).filter(enabled).collect();
        let down = order.len();
        order.extend((0..58).rev().filter(enabled));
        for (step, at) in order.iter().enumerate() {
            key(&mut rt, if step < down { Key::Down } else { Key::Up });
            assert_eq!(rt.state.highlight(), Some(at.to_string()), "{kind:?}");
            assert_shown(&rt, &at.to_string());
            if (at / 10 * 10..*at).all(|before| !enabled(&before)) {
                let (above, _) = span(&rt, &format!("field-head-{at}"));
                assert!(above >= 0.0, "{kind:?} heading of {at} at {above}");
            }
        }
        assert_top(&rt);
        key(&mut rt, Key::Up);
        if kind == Kind::Autocomplete {
            assert_eq!(rt.state.highlight(), None);
            key(&mut rt, Key::Up);
        }
        assert_shown(&rt, "58");
        key(&mut rt, Key::Down);
        if kind == Kind::Autocomplete {
            key(&mut rt, Key::Down);
        }
        assert_eq!(rt.state.highlight().as_deref(), Some("0"));
        assert_top(&rt);
    }
}

#[test]
fn a_resting_pointer_never_lights_a_row() {
    for kind in FIELDS {
        let mut rt = open(kind);
        let (x, y) = rt.find(&option("5")).unwrap();
        let lit = rt.state.highlight();
        rt.pointer_move(x, y);
        settle(&mut rt);
        assert_eq!(rt.state.highlight(), lit, "{kind:?} lit on arrival");
        for _ in 0..12 {
            key(&mut rt, Key::Down);
            let lit = rt.state.highlight();
            rt.pointer_move(x, y);
            settle(&mut rt);
            assert_eq!(rt.state.highlight(), lit, "{kind:?} lit at rest");
        }
        typed(&mut rt, "b");
        rt.pointer_move(x, y);
        settle(&mut rt);
        assert_best(&rt, "1");
        rt.pointer_move(x, y + 1.0);
        settle(&mut rt);
        let lit = rt.state.highlight();
        assert!(lit.is_some() && lit.as_deref() != Some("1"), "{kind:?}");
        assert_top(&rt);
    }
}

#[test]
fn a_list_that_opens_under_the_pointer_lights_its_first_row() {
    let mut rt = start(Kind::Combobox);
    rt.pointer_move(150.0, 150.0);
    settle(&mut rt);
    key(&mut rt, Key::Down);
    rt.pointer_move(150.0, 150.0);
    settle(&mut rt);
    assert_eq!(rt.state.highlight().as_deref(), Some("0"));
}

#[test]
fn lighting_a_clipped_row_with_the_pointer_does_not_scroll() {
    for kind in FIELDS {
        let mut rt = open(kind);
        wheel(&mut rt, -210.0);
        let before = span(&rt, "field-start").0;
        let [x, top, w, h] = rt.presented("field-list").unwrap().0;
        for y in [top + 6.0, top + h - 6.0, top + 7.0] {
            rt.pointer_move(x + w / 2.0, y);
            settle(&mut rt);
        }
        assert!((span(&rt, "field-start").0 - before).abs() < 0.5);
    }
}

#[test]
fn opening_shows_a_choice_far_down() {
    for by_press in [true, false] {
        let mut rt = Runtime::new(
            App::new(Kind::Combobox),
            view,
            (640.0, 700.0),
            Env::default(),
        );
        let model = combobox::Model::single(Some("47".into()), &rows(&rt.state.rows));
        rt.state.combobox = model;
        rt.frame(0.0);
        if by_press {
            click(&mut rt, "field");
        } else {
            rt.update(|_, tx| tx.focus("field", true));
            key(&mut rt, Key::Down);
        }
        assert_eq!(rt.state.highlight().as_deref(), Some("47"));
        assert_shown(&rt, "47");
        assert_scrolled(&rt);
    }
}

#[test]
fn composition_owns_the_keys_and_filtering_waits_for_it() {
    for kind in FIELDS {
        let mut rt = open(kind);
        let lit = rt.state.highlight();
        rt.ime(Ime::Preedit("b".into(), None, vec![]));
        settle(&mut rt);
        assert!(rt.presented(&option("0")).is_some(), "{kind:?} filtered");
        for pressed in [Key::Down, Key::Enter, Key::Escape, Key::Backspace] {
            key(&mut rt, pressed);
            assert_eq!(rt.state.highlight(), lit, "{kind:?}");
            assert!(rt.presented("field-list").is_some(), "{kind:?} closed");
        }
        assert_eq!(rt.state.ran.len(), 0);
        rt.ime(Ime::Commit("b".into()));
        settle(&mut rt);
        assert_eq!(rt.state.text(), "b");
        assert_best(&rt, "1");
    }
}

#[test]
fn holding_an_arrow_repeats_and_holding_return_runs_once() {
    for kind in FIELDS {
        let mut rt = open(kind);
        key(&mut rt, Key::Down);
        let from = rt.state.highlight();
        for _ in 0..3 {
            rt.repeat_key(Key::Down.into());
            settle(&mut rt);
        }
        assert_ne!(rt.state.highlight(), from);
        key(&mut rt, Key::Enter);
        let (ran, text) = (rt.state.ran.clone(), rt.state.text().to_owned());
        for _ in 0..3 {
            rt.repeat_key(Key::Enter.into());
            settle(&mut rt);
        }
        assert_eq!(rt.state.ran, ran);
        assert_eq!(rt.state.text(), text);
        if kind == Kind::Autocomplete {
            assert!(text.starts_with("Cheese"), "{text}");
        } else {
            assert_eq!(ran.len(), 1, "{kind:?}");
        }
    }
}

#[test]
fn control_n_and_p_move_like_the_arrow_keys() {
    let mac = |letter: char| (Key::Text(letter.into()), Mods::CTRL);
    let other = |letter: char| (Key::Command(letter), Mods::CTRL | Mods::CMD);
    for kind in FIELDS {
        for press in [&mac as &dyn Fn(char) -> (Key, Mods), &other] {
            let mut rt = open(kind);
            key(&mut rt, Key::Down);
            let from = rt.state.highlight();
            let (n, mods) = press('n');
            held(&mut rt, n, mods);
            assert_ne!(rt.state.highlight(), from, "{kind:?}");
            let (p, mods) = press('p');
            held(&mut rt, p, mods);
            assert_eq!(rt.state.highlight(), from, "{kind:?}");
            assert_eq!(rt.state.text(), "");
        }
    }
}

#[test]
fn alt_arrows_jump_between_groups() {
    let alt = Mods {
        alt: true,
        ..Mods::default()
    };
    let mut rt = open(Kind::Command);
    for (pressed, lit) in [
        (Key::Down, "11"),
        (Key::Down, "20"),
        (Key::Down, "30"),
        (Key::Up, "20"),
    ] {
        held(&mut rt, pressed, alt);
        assert_eq!(rt.state.highlight().as_deref(), Some(lit));
        assert_shown(&rt, lit);
        assert!(span(&rt, &format!("field-head-{lit}")).0 >= 0.0);
    }
}

fn replace(rt: &mut Rt, keys: impl IntoIterator<Item = usize>) {
    let rows = keys
        .into_iter()
        .map(|at| (at.to_string(), format!("Bread {at}"), true, 0))
        .collect();
    rt.update(|s, tx| {
        s.rows = rows;
        s.arrived(tx);
    });
    settle(rt);
}

#[test]
fn late_rows_keep_an_untouched_highlight_first_and_a_moved_one_on_its_key() {
    for kind in [Kind::Combobox, Kind::Command] {
        let mut rt = open(kind);
        replace(&mut rt, 100..160);
        assert_best(&rt, "100");
        replace(&mut rt, (90..160).rev());
        assert_best(&rt, "159");
        for _ in 0..3 {
            key(&mut rt, Key::Down);
        }
        assert_eq!(rt.state.highlight().as_deref(), Some("156"));
        replace(&mut rt, 100..160);
        assert_eq!(rt.state.highlight().as_deref(), Some("156"), "{kind:?}");
        replace(&mut rt, 100..150);
        assert_best(&rt, "100");
        replace(&mut rt, []);
        key(&mut rt, Key::Enter);
        assert_eq!(rt.state.ran, [""; 0]);
        assert_eq!(rt.state.highlight(), None);
        assert!(rt.presented("field-list").is_some(), "{kind:?} closed");
        replace(&mut rt, 0..60);
        assert_best(&rt, "0");
    }
}

#[test]
fn rows_from_a_server_are_not_matched_again() {
    let mut rt = Runtime::new(
        App::new(Kind::Command),
        view,
        (640.0, 700.0),
        Env::default(),
    );
    rt.state.command = command::Model::new().matching(command::Matching::External);
    rt.frame(0.0);
    rt.update(|_, tx| tx.focus("field", true));
    settle(&mut rt);
    wheel(&mut rt, -600.0);
    typed(&mut rt, "zz");
    assert_best(&rt, "0");
    replace(&mut rt, 40..99);
    assert_best(&rt, "40");
}

#[test]
fn a_press_on_a_row_picks_it_and_focus_stays_in_the_text() {
    for kind in FIELDS {
        let mut rt = open(kind);
        click(&mut rt, &option("5"));
        assert_eq!(rt.presented_focus_key(), Some("field"), "{kind:?}");
        if kind == Kind::Autocomplete {
            assert_eq!(rt.state.text(), "Cheese 5");
        } else {
            assert_eq!(rt.state.ran, ["5"], "{kind:?}");
        }
    }
}

#[test]
fn disabled_matches_are_drawn_but_never_lit_or_run() {
    for kind in FIELDS {
        let mut rt = open(kind);
        typed(&mut rt, "bread 10");
        assert!(rt.presented(&option("10")).is_some());
        assert_eq!(rt.state.highlight(), None, "{kind:?}");
        let text = rt.state.text().to_owned();
        click(&mut rt, &option("10"));
        key(&mut rt, Key::Down);
        if kind != Kind::Autocomplete {
            key(&mut rt, Key::Enter);
        }
        assert_eq!(rt.state.highlight(), None, "{kind:?}");
        assert_eq!(rt.state.ran, [""; 0], "{kind:?}");
        assert_eq!(rt.state.text(), text);
        assert_eq!(rt.presented_focus_key(), Some("field"));
    }
}

#[test]
fn a_press_on_a_row_keeps_the_panel_around_the_field_open() {
    for kind in NESTED {
        let mut rt = open(kind);
        // Row 7 lies below the panel, which holds only the field.
        let [_, top, _, height] = rt.presented("outer").unwrap().0;
        assert!(rt.find(&option("7")).unwrap().1 > top + height);
        click(&mut rt, &option("7"));
        assert!(rt.state.outer(), "{kind:?} closed");
        assert_eq!(rt.state.text(), "Bread 7");
        assert_eq!(rt.presented_focus_key(), Some("field"));
        key(&mut rt, Key::Down);
        wheel(&mut rt, -100.0);
        assert!(rt.state.outer(), "{kind:?} closed");
        for _ in 0..2 {
            rt.pointer_move(620.0, 690.0);
            rt.pointer_down(620.0, 690.0);
            rt.pointer_up(620.0, 690.0);
            settle(&mut rt);
        }
        assert!(!rt.state.outer(), "{kind:?} ignores a press outside");
    }
}

#[test]
fn a_touch_on_a_row_keeps_the_panel_around_the_field_open() {
    for kind in NESTED {
        let mut rt = open(kind);
        let (x, y) = rt.find(&option("7")).unwrap();
        touch(&mut rt, x, y);
        assert!(rt.state.outer(), "{kind:?} closed");
        assert_eq!(rt.state.text(), "Bread 7");
        for _ in 0..2 {
            touch(&mut rt, 620.0, 690.0);
        }
        assert!(!rt.state.outer(), "{kind:?} ignores a touch outside");
    }
}

fn touch(rt: &mut Rt, x: f32, y: f32) {
    rt.touch(1, rune::TouchPhase::Started, x, y, 0.0);
    settle(rt);
    rt.touch(1, rune::TouchPhase::Ended, x, y, 0.05);
    settle(rt);
}

#[test]
fn escape_closes_the_list_before_the_panel() {
    for kind in NESTED {
        let mut rt = open(kind);
        typed(&mut rt, "b");
        key(&mut rt, Key::Escape);
        assert!(rt.presented("field-list").is_none());
        assert!(rt.state.outer(), "{kind:?}");
        // Free text stays. A combobox without a choice drops what it searched.
        let kept = if kind == Kind::Free { "b" } else { "" };
        assert_eq!(rt.state.text(), kept);
        key(&mut rt, Key::Escape);
        assert_eq!(rt.state.text(), kept);
        assert!(!rt.state.outer(), "{kind:?}");
    }

    let mut rt = open(Kind::Palette);
    typed(&mut rt, "b");
    key(&mut rt, Key::Escape);
    assert!(!rt.state.palette.is_open());
}

#[test]
fn typing_after_a_press_replaces_the_chosen_label() {
    let mut rt = Runtime::new(
        App::new(Kind::Combobox),
        view,
        (640.0, 700.0),
        Env::default(),
    );
    let model = combobox::Model::single(Some("47".into()), &rows(&rt.state.rows));
    rt.state.combobox = model;
    rt.frame(0.0);
    assert_eq!(rt.state.text(), "Cheese 47");
    click(&mut rt, "field");
    typed(&mut rt, "b");
    assert_eq!(rt.state.text(), "b");
    assert_best(&rt, "1");
}

#[test]
fn assistive_technology_hears_the_empty_text_and_only_mounted_rows() {
    fn active(rt: &Rt) -> Option<String> {
        let tree = rt.accessibility_tree();
        let id = tree
            .nodes
            .iter()
            .find_map(|(_, node)| node.active_descendant())?;
        let row = tree.nodes.iter().find(|(at, _)| *at == id);
        let (_, row) = row.expect("the active descendant is mounted");
        Some(row.author_id().unwrap_or_default().to_owned())
    }
    for (kind, empty) in [
        (Kind::Combobox, "No matches"),
        (Kind::Command, "No commands found"),
    ] {
        let mut rt = open(kind);
        assert_eq!(active(&rt).as_deref(), Some("field-option-0"));
        for _ in 0..20 {
            key(&mut rt, Key::Down);
            assert_eq!(active(&rt), rt.state.highlight().map(|key| option(&key)));
        }
        typed(&mut rt, "zzz");
        assert_eq!(active(&rt), None);
        let status = rt.find_all_by_role("status", empty);
        assert_eq!(status.len(), 1, "{kind:?}");
    }
    let mut rt = open(Kind::Autocomplete);
    let expanded = |rt: &Rt| rt.find_by_role("combobox", "Food").unwrap().expanded;
    assert_eq!(expanded(&rt), Some(true));
    typed(&mut rt, "zzz");
    assert!(rt.presented("field-list").is_none());
    assert_eq!(expanded(&rt), Some(false), "no list is drawn");
}

#[test]
fn backspace_in_an_empty_command_field_goes_back_once() {
    let mut rt = open(Kind::Command);
    typed(&mut rt, "b");
    key(&mut rt, Key::Backspace);
    assert_eq!(rt.state.backs, 0);
    key(&mut rt, Key::Backspace);
    rt.repeat_key(Key::Backspace.into());
    settle(&mut rt);
    assert_eq!(rt.state.backs, 1);
}

#[test]
fn a_palette_hangs_from_the_top_third_and_fits_a_short_window() {
    let mut rt = open(Kind::Palette);
    let [x, y, w, h] = rt.presented("field-dialog").unwrap().0;
    let metrics = theme(false).metrics.command;
    assert!((y - 700.0 * metrics.top).abs() <= 1.0, "{y}");
    assert!((w - metrics.width).abs() <= 1.0 && (x + w / 2.0 - 320.0).abs() <= 1.0);
    assert!(y + h < 700.0);
    key(&mut rt, Key::Up);
    assert_shown(&rt, "58");

    let mut rt = Runtime::new(
        App::new(Kind::Palette),
        view,
        (264.0, 288.0),
        Env::default(),
    );
    rt.frame(0.0);
    click(&mut rt, "open");
    let [x, y, w, h] = rt.presented("field-dialog").unwrap().0;
    assert!(x > 0.0 && x + w < 264.0 && y + h < 288.0, "{x} {y} {w} {h}");
    key(&mut rt, Key::Up);
    assert_shown(&rt, "58");
    rt.update(|s, tx| s.dialog.close(Reason::Imperative, tx));
}

#[test]
fn a_palette_opens_and_closes_at_once() {
    let mut rt = start(Kind::Palette);
    for open in [false, true] {
        rt.update(|s, tx| s.palette.toggle(tx));
        rt.frame(0.0);
        for part in ["field-dialog", "field-dialog-backdrop"] {
            let shown = rt.presented(part).map(|(_, opacity)| opacity);
            assert_eq!(shown, open.then_some(1.0), "{part}");
        }
    }
}

/// Run with `--release --ignored --nocapture` for real numbers.
#[test]
#[ignore = "a measurement"]
fn typing_over_two_thousand_rows() {
    for kind in FIELDS {
        let mut rt = open(kind);
        rt.update(|s, tx| {
            s.rows = (0..2000)
                .map(|at| {
                    let label = format!("{} {at}", FOODS[at % 3]);
                    (at.to_string(), label, true, at / 400)
                })
                .collect();
            s.arrived(tx);
        });
        settle(&mut rt);
        for text in ["b", "r", "e"] {
            let from = std::time::Instant::now();
            rt.key(Key::Text(text.into()).into());
            rt.frame(1.0 / 60.0);
            println!("{kind:?} {text}: {:?}", from.elapsed());
        }
        for _ in 0..3 {
            let from = std::time::Instant::now();
            rt.key(Key::Backspace.into());
            rt.frame(1.0 / 60.0);
            println!("{kind:?} backspace: {:?}", from.elapsed());
        }
        let from = std::time::Instant::now();
        rt.key(Key::Down.into());
        rt.frame(1.0 / 60.0);
        println!("{kind:?} down: {:?}", from.elapsed());
    }
}
