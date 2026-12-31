use super::{Nav, Step, Way, step};
use crate::behavior::collection::{Collection, Item};

fn cells(count: usize, off: &[usize]) -> Collection<'static, usize> {
    (0..count)
        .map(|at| Item::new(at).enabled(!off.contains(&at)))
        .collect()
}

#[test]
fn a_move_lands_on_a_reachable_cell_or_leaves_the_grid_for_the_host() {
    let week = cells(21, &[9, 16]);
    let cases = [
        (8, Nav::Right, Step::To(10)),
        (10, Nav::Left, Step::To(8)),
        (3, Nav::Down, Step::To(10)),
        (2, Nav::Down, Step::Out(Nav::Down)),
        (2, Nav::Up, Step::Out(Nav::Up)),
        (19, Nav::Down, Step::Out(Nav::Down)),
        (20, Nav::Right, Step::Out(Nav::Right)),
        (0, Nav::Left, Step::Out(Nav::Left)),
        (12, Nav::RowStart, Step::To(7)),
        (8, Nav::RowEnd, Step::To(13)),
        (3, Nav::First, Step::To(0)),
        (3, Nav::Last, Step::To(20)),
        (3, Nav::Page(Way::Back), Step::Out(Nav::Page(Way::Back))),
        (
            3,
            Nav::BigPage(Way::Ahead),
            Step::Out(Nav::BigPage(Way::Ahead)),
        ),
    ];
    for (at, nav, want) in cases {
        assert_eq!(step(&week, 7, at, nav), want, "{nav:?} from {at}");
    }
}

#[test]
fn a_disabled_row_is_jumped_and_a_row_with_nothing_reachable_keeps_its_place() {
    let grid = cells(21, &[7, 8, 9, 10, 11, 12, 13]);
    assert_eq!(step(&grid, 7, 3, Nav::Down), Step::To(17));
    assert_eq!(step(&grid, 7, 17, Nav::Up), Step::To(3));
    assert_eq!(step(&grid, 7, 10, Nav::RowEnd), Step::To(10));
}

use super::{Arrow, Cell, Grid, GridFocus, Key, KeyEvent, Reason, by_cell};

fn row(index: usize) -> Cell {
    Cell::new(index, 0)
}

fn arrow(direction: Arrow) -> KeyEvent {
    KeyEvent::new(Key::Arrow(direction))
}

#[test]
fn first_allowed_is_cached_until_the_rules_change() {
    let calls = std::cell::Cell::new(0);
    let skip = std::cell::Cell::new(50);
    let disabled = |cell: Cell| {
        calls.set(calls.get() + 1);
        cell.row < skip.get()
    };
    let mut grid = Grid::new(100, 4).disabled(&disabled);
    let focus = GridFocus::<usize>::new();
    for r in 0..100 {
        for c in 0..4 {
            let cell = Cell::new(r, c);
            assert_eq!(focus.tab_index(&grid, cell) == 0, cell == row(50));
            assert!(!focus.is_active(cell));
        }
    }
    assert_eq!(calls.get(), 201);
    skip.set(3);
    grid.invalidate();
    assert_eq!(grid.first(), Some(row(3)));
    assert_eq!(Grid::new(usize::MAX, 0).first(), None);
    assert_eq!(Grid::new(0, usize::MAX).last(), None);
}

#[test]
fn navigation_uses_the_first_allowed_cell_and_handles_edges_without_wrapping() {
    let grid = Grid::new(100, 4).disabled(&|cell| cell == row(0) || cell.row == 1);
    let mut focus = GridFocus::<usize>::new();
    let first = Cell::new(0, 1);
    focus.bind(1, first);
    let start = focus.keydown(&grid, arrow(Arrow::Left), Some(&1)).unwrap();
    assert_eq!(start.reveal, first);
    assert!(start.changed());
    let same = focus.keydown(&grid, arrow(Arrow::Up), Some(&1)).unwrap();
    assert!(!same.changed());
    assert_eq!(same.focus, None);
    let mut down = arrow(Arrow::Down);
    down.modifiers.shift = true;
    let moved = focus.keydown(&grid, down, Some(&1)).unwrap();
    assert_eq!(moved.from, Some(first));
    assert_eq!(moved.reason, Reason::ListNavigation);
    assert!(moved.shift);
    assert_eq!(moved.reveal, Cell::new(2, 1));
    assert_eq!(focus.tab_index(&grid, first), -1);
    assert_eq!(focus.tab_index(&grid, moved.reveal), 0);
    assert_eq!(focus.focus(&grid, row(1), None), None);
    assert_eq!(focus.focus(&grid, row(100), None), None);
    assert_eq!(focus.active(), Some(moved.reveal));
}

#[test]
fn row_grid_and_page_keys_move_through_virtual_rows_and_partial_corners() {
    let mut grid = Grid::new(100, 4).disabled(&|cell| {
        (cell.row == 0 && cell.col < 2) || (cell.row == 99 && cell.col > 0) || cell.row == 10
    });
    let mut focus = GridFocus::<usize>::new();
    for (key, command, target) in [
        (Key::End, false, Cell::new(0, 3)),
        (Key::PageDown, false, Cell::new(11, 3)),
        (Key::Home, false, row(11)),
        (Key::PageUp, false, row(1)),
        (Key::End, true, row(99)),
        (Key::Home, true, Cell::new(0, 2)),
    ] {
        let mut event = KeyEvent::new(key);
        event.modifiers.command = command;
        assert_eq!(focus.keydown(&grid, event, None).unwrap().reveal, target);
    }
    grid.page_size = usize::MAX;
    assert_eq!(
        grid.destination(row(3), Nav::Page(Way::Ahead)),
        Some(row(99))
    );
    assert_eq!(grid.destination(row(3), Nav::Page(Way::Back)), Some(row(1)));
}

#[test]
fn rtl_only_flips_horizontal_arrows_and_shortcuts_are_left_alone() {
    let mut event = arrow(Arrow::Right);
    event.rtl = true;
    assert_eq!(Nav::from_event(event), Some(Nav::Left));
    event.key = Key::Arrow(Arrow::Down);
    assert_eq!(Nav::from_event(event), Some(Nav::Down));
    event.modifiers.command = true;
    assert_eq!(Nav::from_event(event), None);
    event.key = Key::Home;
    event.modifiers.alt = true;
    assert_eq!(Nav::from_event(event), None);
    event.modifiers.alt = false;
    event.prevented = true;
    assert_eq!(Nav::from_event(event), None);
    let mut focus = GridFocus::<usize>::new();
    let grid = Grid::new(2, 2).disabled(&|_| true);
    assert_eq!(focus.keydown(&grid, arrow(Arrow::Right), None), None);
}

#[test]
fn by_cell_notifies_both_addresses_or_requests_a_full_refresh() {
    let mut calls = Vec::new();
    assert!(by_cell(None, Some(row(1)), |cell| calls.push(cell)));
    assert!(by_cell(Some(row(1)), None, |cell| calls.push(cell)));
    assert_eq!(calls, Vec::<Cell>::new());
    assert!(!by_cell(Some(row(1)), Some(row(2)), |cell| calls.push(cell)));
    assert_eq!(calls, [row(1), row(2)]);
}

#[test]
fn latest_bind_wins_and_keyed_elements_follow_their_rendered_coordinates() {
    let grid = Grid::new(3, 1);
    let mut focus = GridFocus::new();
    focus.bind('a', row(0));
    focus.bind('b', row(0));
    focus.bind('a', row(0));
    assert_eq!(focus.focus(&grid, row(0), None).unwrap().focus, Some('a'));
    focus.set_place(&'a', row(1));
    assert_eq!(focus.place_of(&'a'), Some(row(1)));
    assert_eq!(focus.element_at(row(0)), Some(&'b'));
    assert_eq!(
        focus
            .keydown(&grid, arrow(Arrow::Down), Some(&'b'))
            .unwrap()
            .focus,
        Some('a')
    );
    focus.set_connected(&'a', false);
    assert_eq!(focus.focus(&grid, row(1), None).unwrap().focus, None);
    focus.set_connected(&'a', true);
    assert_eq!(focus.after_bind(None), Some('a'));
    assert_eq!(focus.after_bind(None), None);
}

fn waiting() -> GridFocus<usize> {
    let grid = Grid::new(100, 1);
    let mut focus = GridFocus::new();
    focus.bind(4, row(4));
    let press = focus
        .focus_with(&grid, row(4), None, Reason::ItemPress, false)
        .unwrap();
    assert_eq!(press.reason, Reason::ItemPress);
    focus.focus(&grid, row(5), Some(&4));
    focus
}

#[test]
fn newer_moves_and_interruptions_cancel_pending_focus_and_restore_a_connected_stop() {
    let grid = Grid::new(100, 1);
    let mut focus = waiting();
    focus.interrupt(Some(&99));
    assert_eq!(focus.active(), Some(row(4)));
    focus.bind(5, row(5));
    assert_eq!(focus.after_bind(Some(&99)), None);
    let mut focus = waiting();
    focus.unbind(&4);
    focus.interrupt(None);
    assert_eq!(focus.active(), None);
    let mut focus = waiting();
    focus.keydown(&grid, arrow(Arrow::Down), Some(&4));
    assert_eq!(focus.active(), Some(row(6)));
    focus.bind(5, row(5));
    assert_eq!(focus.after_bind(Some(&4)), None);
    focus.focus(&grid, row(4), Some(&4));
    focus.bind(6, row(6));
    assert_eq!(focus.after_bind(Some(&4)), None);
    let mut focus = waiting();
    focus.destroy();
    focus.bind(5, row(5));
    assert_eq!(focus.after_bind(None), None);
}

#[test]
fn a_render_blur_or_disconnected_source_keeps_the_wait_but_a_late_blur_cancels() {
    let mut focus = waiting();
    focus.blur_settled(&4, true, None);
    focus.next_task();
    focus.blur_settled(&4, false, None);
    focus.bind(5, row(5));
    focus.bind(6, row(5));
    assert_eq!(focus.after_bind(None), Some(6));
    let mut focus = waiting();
    focus.next_task();
    focus.blur_settled(&4, true, None);
    assert_eq!(focus.pending(), None);
    assert_eq!(focus.active(), Some(row(4)));
}

#[test]
fn page_keys_reach_the_last_available_cell_before_a_disabled_edge() {
    let grid = Grid::new(10, 1).disabled(&|cell| !(2..=7).contains(&cell.row));
    assert_eq!(
        grid.destination(row(4), Nav::Page(Way::Ahead)),
        Some(row(7))
    );
    assert_eq!(grid.destination(row(4), Nav::Page(Way::Back)), Some(row(2)));
}

#[test]
fn an_interrupted_virtual_move_restores_the_actual_tab_stop() {
    let grid = Grid::new(100, 1);
    let mut focus = waiting();
    focus.keydown(&grid, arrow(Arrow::Down), Some(&4));
    focus.interrupt(Some(&99));
    assert_eq!(focus.active(), Some(row(4)));

    let mut focus = waiting();
    focus.bind(8, row(8));
    assert_eq!(focus.after_bind(Some(&8)), None);
    assert_eq!(focus.active(), Some(row(8)));
    assert_eq!(focus.tab_index(&grid, row(8)), 0);
    assert_eq!(focus.pending(), None);
}

#[test]
fn a_disconnected_replacement_cannot_hide_a_connected_cell() {
    let mut focus = GridFocus::new();
    focus.bind('a', row(0));
    focus.bind('b', row(0));
    focus.set_connected(&'b', false);
    assert_eq!(focus.element_at(row(0)), Some(&'a'));
    focus.set_connected(&'b', true);
    assert_eq!(focus.element_at(row(0)), Some(&'b'));
}

#[test]
fn destroying_a_grid_clears_its_tab_stop_before_reuse() {
    let mut focus = waiting();
    focus.destroy();
    assert_eq!(focus.active(), None);
    assert_eq!(focus.tab_index(&Grid::new(1, 1), row(0)), 0);
}

#[test]
fn grid_changes_keep_an_enabled_tab_stop_and_navigation_origin() {
    let mut focus = GridFocus::<usize>::new();
    focus.set_active(Some(row(4)));
    for grid in [
        Grid::new(3, 1),
        Grid::new(5, 1).disabled(&|cell| cell == row(4)),
    ] {
        assert_eq!(focus.tab_index(&grid, row(4)), -1);
        assert_eq!(focus.tab_index(&grid, row(0)), 0);
        let mut moved = focus.clone();
        assert_eq!(
            moved
                .keydown(&grid, arrow(Arrow::Down), None)
                .unwrap()
                .reveal,
            row(1)
        );
    }
}

#[test]
fn an_unhandled_key_releases_a_deferred_move_at_the_current_element() {
    let mut focus = waiting();
    assert_eq!(
        focus.keydown(&Grid::new(100, 1), KeyEvent::new(Key::Other), Some(&4)),
        None
    );
    assert_eq!(focus.pending(), None);
    assert_eq!(focus.active(), Some(row(4)));
}
