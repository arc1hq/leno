use leno_rune::overlay;
use leno_rune_ui::{
    Menu, dropdown,
    dropdown::{Dropdown, Row},
    theme,
};
use rune::{Cursor, Env, Key, Runtime, col};

#[test]
fn disabling_the_open_menu_hides_rows_but_preserves_the_named_trigger() {
    let mut rt = Runtime::new(
        (dropdown("format", vec![Row::item("Video")]), false),
        |state, _| {
            let control = Menu::new(theme(false), "Format")
                .value("Table")
                .disabled(state.1)
                .view(&state.0, |s: &mut (Dropdown, bool)| &mut s.0, |_, _, _| {});
            overlay::root(col().w_full().h_full().center().child(control))
        },
        (320., 360.),
        Env::default(),
    );
    rt.frame(0.);
    rt.click("format");
    rt.frame(0.);
    rt.settle_all();
    rt.frame(0.);
    let (x, y) = rt.find("format:item:0:0").unwrap();
    rt.pointer_move(x, y);
    assert_eq!(rt.cursor(), Cursor::Default);
    rt.update(|state, _| state.1 = true);
    rt.frame(0.);
    assert!(!rt.state.0.is_open());
    assert!(rt.find_by_role("button", "Format, Table").unwrap().disabled);
    rt.key(Key::Tab.into());
    rt.key(Key::Down.into());
    rt.frame(0.);
    assert!(!rt.state.0.is_open());
    rt.update(|state, _| state.1 = false);
    rt.frame(0.);
    assert!(rt.find("format:panel:0").is_none());
    rt.click("format");
    rt.frame(0.);
    assert!(rt.state.0.is_open());
}

#[test]
fn a_long_menu_that_opens_at_its_last_row_shows_it() {
    let rows = (0..30).map(|at| Row::item(format!("Row {at}"))).collect();
    let mut rt = Runtime::new(
        dropdown("long", rows),
        |menu, _| {
            let control = Menu::new(theme(false), "Rows").view(menu, |s| s, |_, _, _| {});
            overlay::root(col().w_full().h_full().child(control))
        },
        (320., 240.),
        Env::default(),
    );
    rt.frame(0.);
    rt.update(|_, tx| tx.focus("long", true));
    rt.frame(0.);
    rt.key(Key::Up.into());
    rt.frame(0.);
    rt.settle_all();
    rt.frame(1.);
    assert_eq!(rt.state.menu().highlight(0, rt.state.rows()), Some(29));
    let [_, top, _, tall] = rt.presented("long:panel:0").unwrap().0;
    let [_, y, _, h] = rt.presented("long:item:0:29").unwrap().0;
    assert!(y >= top && y + h <= top + tall, "{y} {h} in {top} {tall}");
}
