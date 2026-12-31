use crate::support::{
    center, chord, click, close, fill, focused, held, node, point, press, rect, space,
};
use leno_rune::table::{cell_key, row_key, view_key};
use leno_rune_ui::table::{Cell, Change, Model, Range, Selection};
use leno_rune_ui::{ButtonKind, Controls, Table, Theme, theme};
use rune::{
    Cx, Direction, El, Env, Key, Mods, PhysicalKeyCode, Runtime, TouchPhase, clipboard, col, el,
    rune_a11y::{Live, Role, SortDirection},
};

struct App {
    style: Theme,
    dir: Direction,
    disabled: bool,
    keyed: bool,
    selection: Selection,
    size: [f32; 2],
    rows: Vec<(String, u32)>,
    model: Model,
    heard: Vec<Change>,
}

impl App {
    fn order(&mut self) {
        let sort = self.model.sort().clone();
        self.rows
            .sort_by(|a, b| match sort.column().map(String::as_str) {
                Some("name") => sort.apply(a.0.cmp(&b.0)),
                Some(_) => sort.apply(a.1.cmp(&b.1)),
                None => number(&a.0).cmp(&number(&b.0)),
            });
    }
}

fn number(name: &str) -> usize {
    name.trim_start_matches("row ").parse().unwrap_or_default()
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let table = Table::new(s.style, "t", "Files")
        .column("name", "Name")
        .column("kind", "Kind")
        .column_end("size", "Size")
        .share("name", 2.0)
        .sortable(&["name", "size"])
        .selection(s.selection)
        .disabled(s.disabled);
    let table = if s.keyed {
        table.row_key(|s: &App, row| {
            s.rows
                .get(row)
                .map_or_else(Default::default, |row| row.0.clone())
        })
    } else {
        table
    };
    let table = table.build(
        s.rows.len(),
        &s.model,
        |s: &App, cell| {
            let row = s.rows.get(cell.row);
            row.map_or_else(Default::default, |row| match cell.col {
                0 => row.0.clone(),
                1 => "file".into(),
                _ => row.1.to_string(),
            })
        },
        |s: &mut App| &mut s.model,
        |s: &mut App, change, _| {
            s.heard.push(change);
            if change == Change::Sort {
                s.order();
            }
        },
    );
    let [w, h] = s.size;
    col()
        .dir(s.dir)
        .child(el().key("before").size(20.0, 20.0).focusable(true))
        .child(col().w(w).h(h).child(table))
        .child(el().key("after").size(20.0, 20.0).focusable(true))
}

fn build(selection: Selection, rows: usize, setup: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut app = App {
        style: theme(false).with_motion_scale(0.0),
        dir: Direction::Ltr,
        disabled: false,
        keyed: true,
        selection,
        size: [408.0, 400.0],
        rows: (0..rows)
            .map(|at| (format!("row {at}"), size(at)))
            .collect(),
        model: Model::new(),
        heard: Vec::new(),
    };
    setup(&mut app);
    let mut rt = Runtime::new(app, view, (500.0, 500.0), Env::default());
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

fn size(at: usize) -> u32 {
    u32::try_from(at * 7 % 11).unwrap_or_default()
}

fn cell(row: usize, col: usize) -> String {
    cell_key("t", Cell::new(row, col))
}

fn row(at: usize) -> String {
    row_key("t", at)
}

fn enter(rt: &mut Runtime<App>) {
    rt.update(|_, tx| tx.focus("before", true));
    rt.frame(0.0);
    press(rt, Key::Tab);
    assert_eq!(focused(rt), "t");
}

fn range(rt: &Runtime<App>) -> [usize; 4] {
    let range = rt.state.model.range();
    range.map_or([99; 4], |r: Range| [r.top, r.left, r.bottom, r.right])
}

fn picked(rt: &Runtime<App>) -> Vec<&str> {
    let mut keys: Vec<_> = rt.state.model.picked().iter().map(String::as_str).collect();
    keys.sort_unstable();
    keys
}

fn names(rt: &Runtime<App>) -> Vec<&str> {
    rt.state.rows.iter().map(|row| row.0.as_str()).collect()
}

const SHIFT: Mods = Mods::SHIFT;
const COMMAND: Mods = Mods::CMD;

#[test]
fn a_table_names_and_counts_its_parts() {
    let rt = build(Selection::None, 3, |_| {});
    let table = node(&rt, "t");
    assert_eq!((table.role(), table.label()), (Role::Table, Some("Files")));
    assert_eq!(
        (table.row_count(), table.column_count()),
        (Some(4), Some(3))
    );
    let one = node(&rt, &cell(1, 2));
    assert_eq!((one.role(), one.label()), (Role::Cell, Some("7")));
    assert_eq!(one.column_index(), Some(2));
    assert_eq!(node(&rt, &row(1)).row_index(), Some(2));
    let button = node(&rt, "t-sort-name");
    assert_eq!(
        (button.role(), button.label()),
        (Role::Button, Some("Name"))
    );

    let grid = build(Selection::Cell, 3, |_| {});
    assert_eq!(node(&grid, "t").role(), Role::Grid);
    assert!(node(&grid, "t").is_multiselectable());
    assert_eq!(node(&grid, &cell(0, 0)).role(), Role::GridCell);
}

#[test]
fn columns_line_up_and_share_the_width() {
    let rt = build(Selection::Cell, 3, |_| {});
    let m = rt.state.style.metrics.table;
    let [x, _, w, h] = rect(&rt, "t");
    assert!(
        close(w, 408.0) && close(h, m.inset * 2.0 + m.header + m.row * 3.0),
        "{h}"
    );
    let first = rect(&rt, &cell(0, 0));
    assert!(close(first[0], x + m.inset) && close(first[2], 200.0) && close(first[3], m.row));
    let second = rect(&rt, &cell(2, 1));
    assert!(close(second[0], first[0] + 200.0) && close(second[2], 100.0));

    let turned = build(Selection::Cell, 3, |s| s.dir = Direction::Rtl);
    let [x, _, w, _] = rect(&turned, "t");
    let first = rect(&turned, &cell(0, 0));
    assert!(close(first[0] + first[2], x + w - m.inset));
}

#[test]
fn a_heading_sorts_up_then_down_then_not_at_all() {
    let mut rt = build(Selection::Cell, 12, |_| {});
    let sorted = |rt: &Runtime<App>| {
        let tree = rt.accessibility_tree();
        let mut heads = tree
            .nodes
            .iter()
            .filter(|(_, n)| n.role() == Role::ColumnHeader);
        heads.find_map(|(_, node)| node.sort_direction())
    };
    assert_eq!(sorted(&rt), None);
    click(&mut rt, &cell(3, 0));
    chord(&mut rt, Key::Down, SHIFT);
    rt.state.heard.clear();
    click(&mut rt, "t-sort-size");
    assert_eq!(sorted(&rt), Some(SortDirection::Ascending));
    assert_eq!(names(&rt)[..3], ["row 0", "row 11", "row 8"]);
    assert_eq!(rt.state.heard, [Change::Sort, Change::Cells]);
    assert_eq!(
        range(&rt),
        [3, 0, 3, 0],
        "a range means nothing in a new order"
    );
    click(&mut rt, "t-sort-size");
    assert_eq!(sorted(&rt), Some(SortDirection::Descending));
    click(&mut rt, "t-sort-size");
    assert_eq!(sorted(&rt), None);
    assert_eq!(names(&rt)[..2], ["row 0", "row 1"]);

    rt.update(|_, tx| tx.focus("t-sort-name", true));
    rt.frame(0.0);
    press(&mut rt, Key::Enter);
    held(&mut rt, PhysicalKeyCode::Enter, Key::Enter);
    assert_eq!(
        sorted(&rt),
        Some(SortDirection::Ascending),
        "a held key acts once"
    );
    press(&mut rt, space());
    assert_eq!(sorted(&rt), Some(SortDirection::Descending));
    assert_eq!(focused(&rt), "t-sort-name");
}

#[test]
fn only_rows_in_view_are_built_and_the_header_stays() {
    let mut rt = build(Selection::Cell, 5000, |s| s.size = [408.0, 240.0]);
    let head = rect(&rt, "t-sort-name");
    assert!(rt.presented(&cell(0, 0)).is_some());
    assert!(rt.presented(&cell(200, 0)).is_none());
    let [_, _, _, h] = rect(&rt, "t");
    assert!(close(h, 240.0), "{h}");
    enter(&mut rt);
    chord(&mut rt, Key::End, COMMAND);
    for _ in 0..3 {
        rt.frame(0.1);
    }
    assert_eq!(rt.state.model.active(), Some(Cell::new(4999, 2)));
    let [_, y, _, h] = rect(&rt, &cell(4999, 2));
    let [_, top, _, tall] = rect(&rt, &view_key("t"));
    assert!(
        y >= top - 0.5 && y + h <= top + tall + 0.5,
        "{y} {top} {tall}"
    );
    assert_eq!(rect(&rt, "t-sort-name"), head);
    assert!(rt.presented(&cell(0, 0)).is_none());
    click(&mut rt, "t-sort-size");
    rt.frame(0.1);
    let shown = (0..5000)
        .filter(|at| rt.presented(&cell(*at, 0)).is_some())
        .count();
    assert!(
        (1..40).contains(&shown),
        "{shown} rows after sorting while scrolled"
    );
}

#[test]
fn cells_move_and_extend_from_the_keyboard() {
    let mut rt = build(Selection::Cell, 8, |_| {});
    enter(&mut rt);
    assert_eq!(range(&rt), [0, 0, 0, 0], "Tab lights the first cell");
    let steps: [(Key, Mods, [usize; 4]); 16] = [
        (Key::Down, Mods::default(), [1, 0, 1, 0]),
        (Key::Right, Mods::default(), [1, 1, 1, 1]),
        (Key::Right, SHIFT, [1, 1, 1, 2]),
        (Key::Down, SHIFT, [1, 1, 2, 2]),
        (Key::Escape, Mods::default(), [1, 1, 1, 1]),
        (Key::Text(" ".into()), SHIFT, [1, 0, 1, 2]),
        (Key::Left, Mods::default(), [1, 0, 1, 0]),
        (
            Key::Command(' '),
            Mods {
                ctrl: true,
                ..Mods::default()
            },
            [0, 0, 7, 0],
        ),
        (Key::Command('a'), COMMAND, [0, 0, 7, 2]),
        (Key::End, Mods::default(), [1, 2, 1, 2]),
        (Key::Home, Mods::default(), [1, 0, 1, 0]),
        (Key::Down, COMMAND, [7, 0, 7, 0]),
        (Key::Right, COMMAND, [7, 2, 7, 2]),
        (Key::Home, COMMAND, [0, 0, 0, 0]),
        (Key::Up, Mods::default(), [0, 0, 0, 0]),
        (Key::PageDown, Mods::default(), [7, 0, 7, 0]),
    ];
    for (at, (key, mods, wanted)) in steps.into_iter().enumerate() {
        chord(&mut rt, key.clone(), mods);
        assert_eq!(range(&rt), wanted, "step {at}, {key:?}");
    }
    let active = rt
        .accessibility_tree()
        .nodes
        .into_iter()
        .find(|(_, n)| n.author_id() == Some("t"));
    assert!(active.is_some_and(|(_, node)| node.active_descendant().is_some()));
}

#[test]
fn right_to_left_turns_the_arrows_and_the_pointer() {
    let mut rt = build(Selection::Cell, 4, |s| s.dir = Direction::Rtl);
    enter(&mut rt);
    press(&mut rt, Key::Left);
    assert_eq!(range(&rt), [0, 1, 0, 1]);
    chord(&mut rt, Key::Left, SHIFT);
    assert_eq!(range(&rt), [0, 1, 0, 2]);
    for col in 0..3 {
        click(&mut rt, &cell(2, col));
        assert_eq!(range(&rt), [2, col, 2, col]);
    }
}

#[test]
fn a_drag_selects_cells_and_a_cancelled_one_gives_them_back() {
    let mut rt = build(Selection::Cell, 8, |_| {});
    let (from, to) = (center(&rt, &cell(1, 0)), center(&rt, &cell(3, 1)));
    rt.pointer_move(from.0, from.1);
    rt.pointer_down(from.0, from.1);
    rt.frame(0.0);
    assert_eq!(focused(&rt), "t");
    point(&mut rt, to);
    assert_eq!(range(&rt), [1, 0, 3, 1]);
    assert!(rt.state.model.dragging());
    // Out of the table and back.
    point(&mut rt, (to.0, -50.0));
    assert_eq!(range(&rt), [0, 0, 1, 1]);
    point(&mut rt, to);
    rt.pointer_up(to.0, to.1);
    rt.frame(0.0);
    assert!(!rt.state.model.dragging());
    assert_eq!(range(&rt), [1, 0, 3, 1]);
    assert!(rt.state.heard.iter().all(|change| *change == Change::Cells));

    rt.pointer_down(from.0, from.1);
    let at = center(&rt, &cell(7, 2));
    point(&mut rt, at);
    assert_eq!(range(&rt), [1, 0, 7, 2]);
    press(&mut rt, Key::Escape);
    assert_eq!(range(&rt), [1, 0, 3, 1], "Escape gives the last range back");
    let at = center(&rt, &cell(5, 2));
    point(&mut rt, at);
    assert_eq!(range(&rt), [1, 0, 3, 1]);
    rt.pointer_up(0.0, 0.0);
    rt.frame(0.0);

    let to = center(&rt, &cell(5, 2));
    rt.pointer_move(to.0, to.1);
    click_with(&mut rt, &cell(5, 2), SHIFT);
    assert_eq!(range(&rt), [1, 0, 5, 2], "Shift keeps the first corner");
}

fn click_with(rt: &mut Runtime<App>, key: &str, mods: Mods) {
    let (x, y) = center(rt, key);
    rt.pointer_move(x, y);
    rt.physical_input(rune::PhysicalInput::Modifiers(mods));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.physical_input(rune::PhysicalInput::Modifiers(Mods::default()));
    rt.frame(0.0);
}

#[test]
fn a_drag_held_past_the_edge_scrolls() {
    let mut rt = build(Selection::Cell, 200, |s| s.size = [408.0, 240.0]);
    let (x, y) = center(&rt, &cell(1, 0));
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(0.0);
    let [_, top, _, tall] = rect(&rt, &view_key("t"));
    point(&mut rt, (x, top + tall + 30.0));
    let first = range(&rt)[2];
    for _ in 0..30 {
        rt.frame(0.05);
    }
    assert!(range(&rt)[2] > first + 3, "{:?} from {first}", range(&rt));
    rt.pointer_up(x, top + tall + 30.0);
    rt.frame(0.0);
    let end = range(&rt);
    for _ in 0..5 {
        rt.frame(0.05);
    }
    assert_eq!(range(&rt), end);
}

#[test]
fn a_finger_scrolls_up_and_down_and_selects_sideways() {
    let mut rt = build(Selection::Cell, 200, |s| s.size = [408.0, 240.0]);
    let (x, y) = center(&rt, &cell(3, 0));
    rt.touch(1, TouchPhase::Started, x, y, 0.0);
    for step in 1..=8_u8 {
        let far = f32::from(step) * 10.0;
        rt.touch(1, TouchPhase::Moved, x, y - far, f64::from(step) * 0.016);
        rt.frame(0.016);
    }
    rt.touch(1, TouchPhase::Ended, x, y - 80.0, 0.15);
    rt.frame(0.016);
    assert_eq!(rt.state.model.active(), None, "scrolling selects nothing");
    assert!(rt.state.model.area().offset()[1] > 20.0);
}

#[test]
fn copying_writes_the_range() {
    let mut rt = build(Selection::Cell, 5, |_| {});
    let board = clipboard::memory();
    rt.use_clipboard(&board);
    let copied = || board.text().map(|text| text.to_string());
    enter(&mut rt);
    chord(&mut rt, Key::Command('c'), COMMAND);
    assert_eq!(copied().as_deref(), Some("row 0"));
    click(&mut rt, &cell(1, 0));
    chord(&mut rt, Key::Right, SHIFT);
    chord(&mut rt, Key::Down, SHIFT);
    chord(&mut rt, Key::Command('c'), COMMAND);
    assert_eq!(copied().as_deref(), Some("row 1\tfile\nrow 2\tfile"));
}

#[test]
fn rows_are_picked_one_by_one_or_in_a_range() {
    let mut rt = build(Selection::Row, 8, |_| {});
    click(&mut rt, &row(2));
    assert_eq!(picked(&rt), ["row 2"]);
    assert_eq!(focused(&rt), "t");
    click_with(&mut rt, &row(4), COMMAND);
    assert_eq!(picked(&rt), ["row 2", "row 4"]);
    click_with(&mut rt, &row(6), SHIFT);
    assert_eq!(picked(&rt), ["row 2", "row 4", "row 5", "row 6"]);
    click_with(&mut rt, &row(3), SHIFT);
    assert_eq!(picked(&rt), ["row 2", "row 3", "row 4"]);
    click(&mut rt, &row(0));
    assert_eq!(picked(&rt), ["row 0"]);
    assert_eq!(node(&rt, &row(0)).is_selected(), Some(true));
    assert_eq!(node(&rt, &row(1)).is_selected(), Some(false));
    for _ in 0..3 {
        rt.frame(0.1);
    }
    assert_eq!(fill(&rt, &row(0)), Some(rt.state.style.pressed));
    click(&mut rt, "t-sort-size");
    click(&mut rt, "t-sort-size");
    assert_eq!(picked(&rt), ["row 0"], "a pick follows its row");
    let at = names(&rt).iter().position(|name| *name == "row 0").unwrap();
    assert_eq!(node(&rt, &row(at)).is_selected(), Some(true));

    let mut plain = build(Selection::Row, 8, |s| s.keyed = false);
    click(&mut plain, &row(2));
    assert_eq!(picked(&plain), ["2"]);
    plain.state.heard.clear();
    click(&mut plain, "t-sort-size");
    assert!(
        picked(&plain).is_empty(),
        "a number does not follow its row"
    );
    assert_eq!(plain.state.heard, [Change::Sort, Change::Rows]);
    click(&mut plain, "t-sort-size");
    assert_eq!(plain.state.heard.len(), 3, "nothing was left to clear");
}

#[test]
fn rows_are_picked_from_the_keyboard() {
    let mut rt = build(Selection::Row, 8, |s| s.model.pick(["row 3"]));
    enter(&mut rt);
    assert_eq!(
        rt.state.model.active(),
        Some(Cell::new(3, 0)),
        "Tab goes to the picked row"
    );
    press(&mut rt, Key::Down);
    assert_eq!(picked(&rt), ["row 3"], "moving picks nothing");
    press(&mut rt, space());
    held(&mut rt, PhysicalKeyCode::Space, space());
    assert_eq!(picked(&rt), ["row 3", "row 4"], "a held Space acts once");
    chord(&mut rt, Key::Down, SHIFT);
    chord(&mut rt, Key::Down, SHIFT);
    assert_eq!(picked(&rt), ["row 3", "row 4", "row 5", "row 6"]);
    chord(&mut rt, Key::Up, SHIFT);
    assert_eq!(picked(&rt), ["row 3", "row 4", "row 5"]);
    chord(&mut rt, Key::Command('a'), COMMAND);
    assert_eq!(picked(&rt).len(), 8);
    press(&mut rt, Key::Escape);
    assert_eq!(picked(&rt), [""; 0]);
    press(&mut rt, Key::End);
    assert_eq!(rt.state.model.active(), Some(Cell::new(7, 0)));
    chord(&mut rt, Key::Up, COMMAND);
    assert_eq!(rt.state.model.active(), Some(Cell::new(0, 0)));
}

#[test]
fn hover_lights_a_row_only_when_the_pointer_moves() {
    let mut rt = build(Selection::Row, 50, |s| s.size = [408.0, 240.0]);
    let lit = |rt: &mut Runtime<App>, at: usize| {
        for _ in 0..4 {
            rt.frame(0.1);
        }
        fill(rt, &row(at)) == Some(rt.state.style.item_highlight)
    };
    let at = center(&rt, &row(1));
    point(&mut rt, at);
    assert!(lit(&mut rt, 1));
    press(&mut rt, Key::Tab);
    rt.wheel(at.0, at.1, -80.0);
    rt.frame(0.1);
    let shown = (0..8).filter(|at| lit(&mut rt, *at)).count();
    assert!(shown <= 1);
    assert!(!lit(&mut rt, 3), "the pointer did not move");
    point(&mut rt, (at.0, 490.0));
    assert!((0..8).all(|at| !lit(&mut rt, at)));
}

#[test]
fn a_disabled_table_does_nothing() {
    let mut rt = build(Selection::Cell, 5, |s| s.disabled = true);
    click(&mut rt, &cell(1, 1));
    click(&mut rt, "t-sort-name");
    assert_eq!(range(&rt), [99; 4]);
    assert_eq!(rt.state.model.sort().column(), None);
    rt.update(|_, tx| tx.focus("before", true));
    rt.frame(0.0);
    press(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "after");
    assert!(node(&rt, "t").is_disabled());
}

#[test]
fn an_empty_table_says_so() {
    let mut rt = build(Selection::Cell, 0, |_| {});
    let empty = node(&rt, "empty");
    assert_eq!(
        (empty.label(), empty.live()),
        (Some("No rows"), Some(Live::Polite))
    );
    enter(&mut rt);
    press(&mut rt, Key::Down);
    chord(&mut rt, Key::Command('a'), COMMAND);
    assert_eq!(range(&rt), [99; 4]);
}

#[test]
fn a_selection_survives_rows_that_go_away() {
    let mut rt = build(Selection::Cell, 8, |_| {});
    click(&mut rt, &cell(5, 1));
    chord(&mut rt, Key::Down, SHIFT);
    rt.update(|s, _| s.rows.truncate(3));
    rt.frame(0.0);
    rt.frame(0.0);
    press(&mut rt, Key::Up);
    assert_eq!(range(&rt), [1, 1, 1, 1]);
    rt.update(|s, _| s.rows.clear());
    rt.frame(0.0);
    press(&mut rt, Key::Up);
    chord(&mut rt, Key::Command('c'), COMMAND);
    assert!(rt.presented("empty").is_some());
    rt.update(|s, _| s.rows.push(("row 0".into(), 1)));
    rt.frame(0.0);
    press(&mut rt, Key::Down);
    assert_eq!(range(&rt), [0, 1, 0, 1]);
}

#[test]
fn a_plain_table_scrolls_from_the_keyboard() {
    let mut rt = build(Selection::None, 50, |s| s.size = [408.0, 240.0]);
    rt.frame(0.0);
    rt.update(|_, tx| tx.focus("t-sort-size", true));
    rt.frame(0.0);
    press(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), view_key("t"));
    click(&mut rt, &row(1));
    assert_eq!(range(&rt), [99; 4]);
    let short = build(Selection::None, 2, |_| {});
    assert!(
        !short
            .accessibility_tree()
            .nodes
            .iter()
            .any(|(_, node)| node.author_id() == Some(&view_key("t"))
                && node.supports_action(rune::rune_a11y::Action::Focus))
    );
}

#[test]
fn selecting_leaves_nothing_moving() {
    let mut rt = build(Selection::Cell, 8, |_| {});
    enter(&mut rt);
    chord(&mut rt, Key::Command('a'), COMMAND);
    for _ in 0..8 {
        rt.frame(0.1);
    }
    assert!(!rt.animating());
}

#[test]
fn a_small_window_keeps_the_rows_reachable() {
    let mut rt = build(Selection::Cell, 20, |s| s.size = [120.0, 130.0]);
    let [_, _, w, h] = rect(&rt, "t");
    assert!(close(w, 120.0) && close(h, 130.0), "{w} {h}");
    enter(&mut rt);
    press(&mut rt, Key::PageDown);
    chord(&mut rt, Key::Down, COMMAND);
    rt.frame(0.1);
    rt.frame(0.1);
    let [_, y, _, tall] = rect(&rt, &cell(19, 0));
    let [_, top, _, view] = rect(&rt, &view_key("t"));
    assert!(y >= top - 0.5 && y + tall <= top + view + 0.5);
}

struct Custom {
    model: Model,
    selection: Selection,
    opened: usize,
    escaped: usize,
}

fn custom(s: &Custom, _: &mut Cx<Custom>) -> El {
    let t = theme(false).with_motion_scale(0.0);
    let table = Table::new(t, "t", "Files")
        .column("name", "Name")
        .column("open", "Open")
        .selection(s.selection)
        .draw_cell(move |_: &Custom, cell| {
            (cell.col == 1).then(|| {
                let key = format!("open-{}", cell.row);
                let ui = Controls::new(t);
                ui.button(&key, "Open", ButtonKind::Ghost, |s: &mut Custom, _| {
                    s.opened += 1;
                })
            })
        })
        .style_header(|title| title.key("title"))
        .style_row(move |row| row.fill(t.success))
        .style_cell(|cell| cell.px(3.0))
        .build(
            2,
            &s.model,
            |_, cell| format!("cell {}", cell.row),
            |s: &mut Custom| &mut s.model,
            |_, _, _| {},
        );
    col()
        .w_full()
        .chain_on_key(|s: &mut Custom, event, _| {
            let escape = event.key == Key::Escape;
            s.escaped += usize::from(escape);
            escape
        })
        .child(table)
}

#[test]
fn cells_hold_controls_and_take_styles() {
    for selection in [Selection::Cell, Selection::Row] {
        let app = Custom {
            model: Model::new(),
            selection,
            opened: 0,
            escaped: 0,
        };
        let mut rt = Runtime::new(app, custom, (400.0, 300.0), Env::default());
        rt.frame(0.0);
        rt.frame(0.1);
        assert_eq!(fill(&rt, &row(0)), Some(theme(false).success));
        assert!(rt.presented("title").is_some());
        click(&mut rt, "open-1");
        assert_eq!(rt.state.opened, 1);
        assert_eq!(rt.state.model.active(), None, "the button took the press");
        press(&mut rt, space());
        assert_eq!((rt.state.opened, focused(&rt)), (2, "open-1"));

        click(&mut rt, &cell(0, 0));
        press(&mut rt, Key::Down);
        chord(&mut rt, Key::Down, SHIFT);
        chord(&mut rt, Key::Up, SHIFT);
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.escaped, 0, "Escape clears the selection first");
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.escaped, 1);
    }
}

#[test]
fn a_table_disabled_during_a_drag_lets_go() {
    let mut rt = build(Selection::Cell, 5, |_| {});
    let (from, to) = (center(&rt, &cell(1, 0)), center(&rt, &cell(3, 1)));
    rt.pointer_move(from.0, from.1);
    rt.pointer_down(from.0, from.1);
    rt.frame(0.0);
    point(&mut rt, to);
    rt.update(|s, _| s.disabled = true);
    rt.frame(0.0);
    rt.pointer_up(to.0, to.1);
    rt.frame(0.0);
    rt.update(|s, _| s.disabled = false);
    rt.frame(0.0);
    assert!(!rt.state.model.dragging());
    let held = range(&rt);
    point(&mut rt, from);
    assert_eq!(range(&rt), held);
}
