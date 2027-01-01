use crate::{State, runtime, runtime_at_width};
use leno_rune_ui::table::Cell;
use rune::{Key, Mods, Runtime};

fn click(rt: &mut Runtime<State>, target: &str) {
    let (x, y) = rt.find(target).unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.1);
}

fn press(rt: &mut Runtime<State>, key: Key) {
    rt.key(key.into());
    rt.frame(0.1);
}

#[test]
fn undo_and_redo_take_turns() {
    let mut rt = runtime("toolbar");
    click(&mut rt, "italic");
    assert!(rt.state.choices.formats.is_chosen(&"italic".to_owned()));
    click(&mut rt, "redo");
    assert!(!rt.state.workspace.undone);
    click(&mut rt, "undo");
    assert!(rt.state.workspace.undone);
    click(&mut rt, "redo");
    assert!(!rt.state.workspace.undone);
}

#[test]
fn the_files_pane_hides_from_the_keyboard() {
    let mut rt = runtime("resizable");
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Enter);
    assert!(rt.state.workspace.panes.collapsed(0));
    press(&mut rt, Key::Enter);
    assert!(!rt.state.workspace.panes.collapsed(0));
}

#[test]
fn a_file_is_selected_inside_its_folder() {
    let mut rt = runtime("tree");
    let row = |key| leno_rune::tree::row_key("files", key);
    assert!(rt.find(&row("src/main.rs")).is_some());
    click(&mut rt, &row("src"));
    assert!(rt.find(&row("src/main.rs")).is_none());
    click(&mut rt, &row("README.md"));
    assert_eq!(rt.state.workspace.files.selection(), Some("README.md"));
}

#[test]
fn a_file_moves_into_another_folder() {
    let mut rt = runtime("tree");
    let space = || Key::Text(" ".into());
    for key in [Key::Tab, Key::End, space(), Key::Right, Key::Enter] {
        press(&mut rt, key);
    }
    let archive = rt
        .state
        .workspace
        .paths
        .iter()
        .find(|item| item.label == "archive");
    let inside = archive
        .and_then(|item| item.children.as_deref())
        .unwrap_or_default();
    assert_eq!(inside.len(), 1);
    assert_eq!(inside[0].value, "README.md");
}

#[test]
fn invoices_sort_by_value_and_return_to_their_order() {
    let mut rt = runtime_at_width("table", 264.0);
    let first = |rt: &Runtime<State>| rt.state.workspace.rows[0].0;
    click(&mut rt, "invoices-sort-Total");
    assert_eq!(first(&rt), "INV-102");
    click(&mut rt, "invoices-sort-Total");
    assert_eq!(first(&rt), "INV-101");
    click(&mut rt, "invoices-sort-Total");
    assert_eq!(first(&rt), "INV-104");
    click(&mut rt, "invoices-cell-1-0");
    rt.key(rune::KeyEvent {
        key: Key::Right,
        mods: Mods::SHIFT,
    });
    rt.frame(0.1);
    let range = rt.state.workspace.invoices.range().unwrap();
    assert!(range.contains(Cell::new(1, 1)) && !range.contains(Cell::new(0, 0)));
    for key in ["invoices", "invoices-cell-4-2"] {
        let [x, y, w, h] = rt.presented(key).unwrap().0;
        assert!(
            x >= 0.0 && x + w <= 264.0 && y >= 0.0 && y + h <= 288.0,
            "{key}"
        );
    }
}
