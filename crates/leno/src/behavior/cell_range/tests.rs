use super::{
    Bounds, Cell, CellRange, Effect, Input, Nav, Reason, Selection, Side, by_cell_range,
    cells_to_text, text_to_cells,
};

const C: fn(usize, usize) -> Cell = Cell::new;

fn sheet() -> Selection {
    let mut sheet = Selection::new(5, 4);
    sheet.on(Input::Focus(C(1, 1)));
    sheet
}

fn rect(r: usize, c: usize, y: usize, x: usize) -> CellRange {
    CellRange {
        anchor: C(r, c),
        end: C(y, x),
    }
}

#[test]
fn keyboard_crosses_the_anchor_without_stealing_focus() {
    let mut s = sheet();
    assert!(s.contains(C(1, 1)));
    assert_eq!(s.edges(C(1, 1)), None);
    for nav in [Nav::Right, Nav::Down, Nav::Left, Nav::Left] {
        s.on(Input::Extend { nav, edge: false });
    }
    assert_eq!(s.range(), Some(rect(1, 1, 2, 0)));
    let effects = s.on(Input::Extend {
        nav: Nav::Down,
        edge: true,
    });
    assert_eq!(s.active(), Some(C(1, 1)));
    assert_eq!(effects[0], Effect::Reveal(C(4, 0)));
    assert_eq!(
        s.bounds(),
        Some(Bounds {
            top: 1,
            left: 0,
            bottom: 4,
            right: 1
        })
    );
    s.on(Input::Focus(C(2, 1)));
    assert_eq!(s.range(), None);
    assert_eq!(s.on(Input::Escape), []);
    s.rtl = true;
    s.on(Input::Extend {
        nav: Nav::Left,
        edge: true,
    });
    assert_eq!(s.range(), Some(rect(2, 1, 2, 3)));
    s.on(Input::Extend {
        nav: Nav::RowStart,
        edge: false,
    });
    assert_eq!(s.range(), Some(rect(2, 1, 2, 0)));
    s.on(Input::Extend {
        nav: Nav::RowEnd,
        edge: true,
    });
    assert_eq!(s.range(), Some(rect(2, 1, 4, 3)));
    s.on(Input::Escape);
    assert_eq!(s.active(), Some(C(2, 1)));
}

#[test]
fn shortcuts_report_bounds_and_veto_keeps_previous_range() {
    let mut s = sheet();
    s.on(Input::Extend {
        nav: Nav::Down,
        edge: false,
    });
    s.on(Input::Rows);
    assert_eq!(s.range(), Some(rect(1, 0, 2, 3)));
    s.on(Input::Escape);
    s.on(Input::Columns);
    assert_eq!(s.range(), Some(rect(0, 1, 4, 1)));
    assert_eq!(s.bounds().unwrap().message(), "5 rows by 1 column selected");
    assert_eq!(s.on_with(Input::All, |_, _| false), [Effect::Handled]);
    assert_eq!(s.range(), Some(rect(0, 1, 4, 1)));
    let bounds = Bounds {
        top: 0,
        left: 0,
        bottom: 4,
        right: 3,
    };
    assert_eq!(s.on(Input::All).last(), Some(&Effect::Announce(bounds)));
    assert_eq!(bounds.message(), "5 rows by 4 columns selected");
    assert_eq!(s.active(), Some(C(1, 1)));
}

#[test]
fn pointer_drag_shift_press_and_dimension_changes_keep_cells_in_bounds() {
    let mut s = sheet();
    s.on(Input::Press {
        cell: C(0, 0),
        shift: false,
    });
    assert!(s.dragging());
    assert_eq!(
        s.on(Input::Drag(C(2, 2))),
        [Effect::Changed {
            range: Some(rect(0, 0, 2, 2)),
            reason: Reason::Drag
        }]
    );
    s.on(Input::Release);
    assert_eq!(s.on(Input::Drag(C(1, 1))), []);
    s.on(Input::Press {
        cell: C(4, 1),
        shift: true,
    });
    assert_eq!(s.active(), Some(C(0, 0)));
    assert_eq!(s.range(), Some(rect(0, 0, 4, 1)));
    s.on(Input::Select(Some(rect(1, 1, 99, 99))));
    assert_eq!(s.edges(C(1, 1)), Some(vec![Side::Top, Side::Left]));
    assert_eq!(s.edges(C(4, 3)), Some(vec![Side::Right, Side::Bottom]));
    assert_eq!(s.edges(C(2, 2)), Some(vec![]));
    assert_eq!(s.edges(C(0, 0)), None);
    s.resize(0, 5);
    assert_eq!(s.on(Input::All), []);
    assert_eq!(s.bounds(), None);
}

#[test]
fn changed_cells_include_moving_edges_without_repainting_the_interior() {
    let ranges = [
        None,
        Some(rect(0, 0, 0, 0)),
        Some(rect(2, 3, 1, 1)),
        Some(rect(0, 0, 3, 3)),
        Some(rect(3, 1, 0, 1)),
        Some(rect(0, 1, 3, 3)),
        Some(rect(1, 0, 1, 3)),
    ];
    for old in ranges {
        for new in ranges {
            let mut seen = vec![];
            by_cell_range(old, new, |cell| seen.push(cell));
            for row in 0..4 {
                for col in 0..4 {
                    let at = C(row, col);
                    let attrs = |range: Option<CellRange>| range.and_then(|r| r.bounds().edges(at));
                    assert_eq!(
                        seen.iter().filter(|c| **c == at).count(),
                        usize::from(attrs(old) != attrs(new))
                    );
                }
            }
        }
    }
}

#[test]
fn clipboard_handles_unicode_tabs_quotes_and_trailing_windows_newlines() {
    let mut s = sheet();
    s.on(Input::Select(Some(rect(0, 0, 1, 1))));
    let text = s.text(|cell| {
        if cell == C(1, 1) {
            "a \"b\"\tc".into()
        } else {
            format!("{}{}", cell.row, cell.col)
        }
    });
    assert_eq!(text, "00\t01\n10\t\"a \"\"b\"\"\tc\"");
    let rows = vec![vec!["第一", "line\nbreak", "\t"], vec!["\"", "\r", ""]];
    assert_eq!(text_to_cells(&cells_to_text(&rows)), rows);
    assert_eq!(text_to_cells("1\t2\r\n3\t4\r\n"), [["1", "2"], ["3", "4"]]);
    assert_eq!(text_to_cells(""), [[""]]);
    assert_eq!(text_to_cells("1\n\"\"\"\""), [["1"], ["\""]]);
    assert_eq!(text_to_cells("1\n\"\""), [["1"]]);
}

#[test]
fn grid_navigation_skips_disabled_cells_while_extending_preserves_the_anchor() {
    use crate::behavior::grid::{Arrow, Grid, Key, KeyEvent};
    let grid = Grid::new(5, 4).disabled(&|cell| cell.col == 2);
    let mut s = sheet();
    let mut event = KeyEvent::new(Key::Arrow(Arrow::Left));
    event.rtl = true;
    event.modifiers.shift = true;
    s.keydown(&grid, event);
    assert_eq!(s.range(), Some(rect(1, 1, 1, 2)));
    event.modifiers.command = true;
    s.keydown(&grid, event);
    assert_eq!(s.range(), Some(rect(1, 1, 1, 3)));
    event.modifiers.shift = false;
    assert_eq!(s.keydown(&grid, event), []);
    event.modifiers.command = false;
    assert!(s.keydown(&grid, event).contains(&Effect::Focus(C(1, 3))));
    assert_eq!(s.range(), None);
    assert_eq!(s.active(), Some(C(1, 3)));
    s.select_rows(3, 0);
    assert_eq!(s.range(), Some(rect(3, 0, 0, 3)));
    s.select_columns(2, 2);
    assert_eq!(s.range(), Some(rect(0, 2, 4, 2)));
    s.select_all();
    assert_eq!(s.range(), Some(rect(0, 0, 4, 3)));
}
