use leno_rune::overlay;
use leno_rune_ui::{
    Autocomplete, ButtonKind, Combobox, Command, Controls, Listbox, autocomplete, combobox,
    command::{self, Item as Entry},
    icons,
    listbox::{self, Item, Row},
    theme,
};
use rune::{Color, Cx, Direction, El, Env, Key, KeyEvent, Mods, Runtime, TouchPhase, col};

const TAGS: [&str; 5] = ["Bug", "Design", "Docs", "Infrastructure", "Research"];
const COLORS: [u32; 6] = [
    0x01_02_03, 0x11_12_13, 0x21_22_23, 0x31_32_33, 0x41_42_43, 0x51_52_53,
];

struct App {
    list: listbox::Model,
    tags: combobox::Model,
    command: command::Model,
    ran: Vec<String>,
    disabled: bool,
    restyled: bool,
    rtl: bool,
}

impl App {
    fn new(list: listbox::Model) -> Self {
        Self {
            list,
            tags: combobox::Model::multiple(vec!["bug".into(), "docs".into()]),
            command: command::Model::new(),
            ran: Vec::new(),
            disabled: false,
            restyled: false,
            rtl: false,
        }
    }
}

fn rows() -> [Row<'static, String>; 5] {
    TAGS.map(|label| Row::Item(Item::new(label.to_lowercase(), label).enabled(label != "Docs")))
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let t = theme(false).with_motion_scale(0.0);
    let restyled = s.restyled;
    let paint = COLORS.map(|color| {
        move |part: El| {
            if restyled {
                part.fill(Color::srgb(color))
            } else {
                part
            }
        }
    });
    let list = Listbox::new("list", "Kind")
        .disabled(s.disabled)
        .style_option(&paint[0])
        .build(t, &s.list, &rows(), |s: &mut App, event, tx| {
            s.list.on("list", event, &rows(), tx);
        });
    let tags = Combobox::new("tags", "Tags")
        .clear("Clear tags")
        .disabled(s.disabled)
        .style_box(&paint[1])
        .style_chip(&paint[2])
        .style_list(&paint[3])
        .build(
            t,
            &s.tags,
            &rows(),
            |s: &mut App| &mut s.tags,
            |s, input, tx| {
                s.tags.on("tags", input, &rows(), tx);
            },
        );
    let entries = [
        Entry::new("new", "New file")
            .icon(&icons::PLUS)
            .keys(&["⌘", "N"]),
        Entry::new("find", "Find").keywords("search"),
    ];
    let command = Command::new("command", "Commands")
        .style_box(&paint[4])
        .style_list(&paint[5])
        .build(
            t,
            &s.command,
            &entries,
            |s: &mut App| &mut s.command,
            |s, input, tx| {
                let entries = [
                    Entry::new("new", "New file"),
                    Entry::new("find", "Find").keywords("search"),
                ];
                let ran = s.command.on("command", input, &entries, tx);
                s.ran.extend(ran);
            },
        );
    let page = col().w(300.0).padding(10.0).children([tags, list, command]);
    let page = page.dir(if s.rtl {
        Direction::Rtl
    } else {
        Direction::Ltr
    });
    overlay::root(col().w_full().h_full().child(page))
}

type Rt = Runtime<App>;

fn runtime(app: App) -> Rt {
    let mut rt = Runtime::new(app, view, (400.0, 640.0), Env::default());
    rt.frame(0.0);
    rt
}

fn single() -> App {
    App::new(listbox::Model::single(Some("design".into())))
}

fn key(rt: &mut Rt, key: Key) {
    held(rt, key, Mods::default());
}

fn held(rt: &mut Rt, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(0.0);
    rt.frame(1.0);
}

fn focus(rt: &mut Rt, target: &'static str) {
    rt.update(move |_, tx| tx.focus(target, true));
    rt.frame(0.0);
}

#[test]
fn a_listbox_is_one_tab_stop_whose_arrows_choose() {
    let mut rt = runtime(single());
    let list = rt.find_by_role("listbox", "Kind").unwrap();
    assert_eq!(list.key.as_deref(), Some("list-list"));
    focus(&mut rt, "list-list");
    key(&mut rt, Key::Down);
    assert_eq!(rt.state.list.chosen(), ["infrastructure"], "skips Docs");
    key(&mut rt, Key::Text("b".into()));
    assert_eq!(rt.state.list.chosen(), ["bug"]);
    key(&mut rt, Key::End);
    assert_eq!(rt.state.list.chosen(), ["research"]);
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("command"));
    rt.click("list-option-design");
    assert_eq!(rt.state.list.chosen(), ["design"]);
    rt.click("list-option-docs");
    assert_eq!(rt.state.list.chosen(), ["design"]);
}

#[test]
fn a_listbox_with_several_choices_extends_and_selects_all() {
    let mut rt = runtime(App::new(listbox::Model::multiple(vec![])));
    let shift = Mods {
        shift: true,
        ..Mods::default()
    };
    focus(&mut rt, "list-list");
    key(&mut rt, Key::Text(" ".into()));
    assert_eq!(rt.state.list.chosen(), ["bug"]);
    held(&mut rt, Key::Down, shift);
    assert_eq!(rt.state.list.chosen(), ["bug", "design"]);
    let all = Mods {
        cmd: true,
        ..Mods::default()
    };
    held(&mut rt, Key::Command('a'), all);
    assert_eq!(rt.state.list.chosen().len(), 4);
    assert!(!rt.state.list.is_chosen("docs"));
}

#[test]
fn chips_name_their_buttons_and_follow_the_reading_direction() {
    let mut rt = runtime(App {
        rtl: true,
        ..single()
    });
    let left = |rt: &Rt, target: &str| rt.presented(target).unwrap().0[0];
    assert!(left(&rt, "tags-chip-bug") > left(&rt, "tags-chip-docs"));
    assert!(rt.find_by_role("button", "Remove Bug").is_ok());
    focus(&mut rt, "tags");
    key(&mut rt, Key::Right);
    assert_eq!(rt.state.tags.chip(), Some(1));
    key(&mut rt, Key::Right);
    assert_eq!(rt.state.tags.chip(), Some(0));
    key(&mut rt, Key::Left);
    key(&mut rt, Key::Left);
    assert_eq!(rt.state.tags.chip(), None);
    rt.click("tags-chip-bug");
    rt.frame(0.0);
    assert_eq!(rt.state.tags.chosen(), ["docs"]);
    rt.click("tags-clear");
    rt.frame(0.0);
    assert_eq!(rt.state.tags.chosen(), [""; 0]);
    assert!(rt.find("tags-clear").is_none());
    assert_eq!(rt.presented_focus_key(), Some("tags"));
}

#[test]
fn chips_wrap_inside_the_field_and_the_list_follows_its_width() {
    let mut rt = runtime(single());
    let all = TAGS.map(str::to_lowercase);
    rt.update(|s, _| s.tags.set(all.into(), &rows()));
    rt.frame(0.0);
    rt.frame(1.0);
    let [x, y, w, h] = rt.presented("tags-box").unwrap().0;
    assert!(h > 2.0 * theme(false).control().height, "{h}");
    for tag in TAGS {
        let chip = format!("tags-chip-{}", tag.to_lowercase());
        let [left, top, width, height] = rt.presented(&chip).unwrap().0;
        assert!(left > x && left + width < x + w, "{tag}");
        assert!(top > y && top + height < y + h, "{tag}");
    }
    focus(&mut rt, "tags");
    key(&mut rt, Key::Down);
    let [left, top, width, _] = rt.presented("tags-popup").unwrap().0;
    assert!((left - x).abs() < 1.0 && (width - w).abs() < 1.0);
    assert!((top - (y + h) - 4.0).abs() < 1.0, "{top} {}", y + h);
}

#[test]
fn a_press_beside_the_chips_opens_the_list() {
    let mut rt = runtime(single());
    let [x, y, _, h] = rt.presented("tags-box").unwrap().0;
    let (x, y) = (x + 2.0, y + h / 2.0);
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    rt.frame(1.0);
    assert!(rt.state.tags.is_open());
    assert_eq!(rt.presented_focus_key(), Some("tags"));
}

#[test]
fn a_command_shows_its_keys_and_runs_by_keyword() {
    let mut rt = runtime(single());
    let row = rt.find_by_role("option", "New file").unwrap();
    assert_eq!(row.key.as_deref(), Some("command-option-new"));
    assert!(format!("{:?}", rt.accessibility_tree()).contains("⌘ N"));
    focus(&mut rt, "command");
    for c in "sea".chars() {
        key(&mut rt, Key::Text(c.to_string()));
    }
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.ran, ["find"]);
}

#[test]
fn disabled_lists_ignore_presses_and_keys() {
    let mut rt = runtime(App {
        disabled: true,
        ..single()
    });
    for target in ["list-option-bug", "tags-chip-bug", "tags", "tags-toggle"] {
        rt.click(target);
        rt.frame(0.0);
        key(&mut rt, Key::Down);
    }
    assert_eq!(rt.state.list.chosen(), ["design"]);
    assert_eq!(rt.state.tags.chosen(), ["bug", "docs"]);
    assert!(!rt.state.tags.is_open());
    assert!(rt.find("tags-clear").is_none());
}

#[test]
fn list_part_hooks_reach_their_parts() {
    let mut rt = runtime(App {
        restyled: true,
        ..single()
    });
    focus(&mut rt, "tags");
    key(&mut rt, Key::Down);
    let elements = rt.elements();
    let counts = COLORS.map(|color| {
        let filled = elements.iter().filter(|e| e.fill == Color::srgb(color));
        filled.count()
    });
    assert_eq!(counts, [5, 1, 2, 1, 1, 1]);
}

struct Food {
    model: combobox::Model,
    free: Option<autocomplete::Model>,
    late: bool,
    escapes: usize,
}

fn food(s: &Food, _: &mut Cx<Food>) -> El {
    let t = theme(false).with_motion_scale(0.0);
    let rows = served(s.late);
    let field = match &s.free {
        Some(free) => Autocomplete::new("food", "Food").clear("Clear").build(
            t,
            free,
            &rows,
            |s: &mut Food| s.free.get_or_insert_default(),
            |s, input, tx| {
                let rows = served(s.late);
                let free = s.free.get_or_insert_default();
                free.on("food", input, &rows, tx);
            },
        ),
        None => Combobox::new("food", "Food").clear("Clear").build(
            t,
            &s.model,
            &rows,
            |s: &mut Food| &mut s.model,
            |s, input, tx| {
                let rows = served(s.late);
                s.model.on("food", input, &rows, tx);
            },
        ),
    };
    let field = field.on_escape(|s: &mut Food, _| s.escapes += 1);
    let after =
        Controls::new(t).button("after", "After", ButtonKind::Outline, |_: &mut Food, _| {});
    let page = col().w(300.0).padding(10.0).child(field).child(after);
    overlay::root(col().w_full().h_full().child(page))
}

fn served(late: bool) -> Vec<Row<'static, String>> {
    if late { Vec::new() } else { rows().to_vec() }
}

fn eats(chosen: Option<&str>, free: Option<&str>, late: bool) -> Runtime<Food> {
    let model = combobox::Model::single(chosen.map(Into::into), &served(late));
    let state = Food {
        model,
        free: free.map(autocomplete::Model::new),
        late,
        escapes: 0,
    };
    let mut rt = Runtime::new(state, food, (400.0, 640.0), Env::default());
    rt.frame(0.0);
    rt.update(|_, tx| tx.focus("food", true));
    rt.frame(0.0);
    rt
}

fn hit(rt: &mut Runtime<Food>, key: Key) {
    rt.key(key.into());
    rt.frame(0.0);
    rt.frame(1.0);
}

#[test]
fn tab_out_of_an_unfinished_search_reaches_the_next_control() {
    let mut rt = eats(None, None, false);
    hit(&mut rt, Key::Text("d".into()));
    assert!(rt.find("food-clear").is_some());
    hit(&mut rt, Key::Tab);
    assert_eq!(rt.state.model.text(), "");
    assert_eq!(rt.presented_focus_key(), Some("after"));
}

#[test]
fn suggestions_that_are_not_drawn_leave_escape_alone() {
    let mut rt = eats(None, Some(""), false);
    hit(&mut rt, Key::Text("q".into()));
    assert!(rt.find("food-popup").is_none());
    hit(&mut rt, Key::Escape);
    assert_eq!(rt.state.escapes, 1);
    hit(&mut rt, Key::Backspace);
    hit(&mut rt, Key::Text("d".into()));
    assert!(rt.find("food-popup").is_some());
    hit(&mut rt, Key::Escape);
    assert_eq!(rt.state.escapes, 1, "an open list takes it");
}

#[test]
fn rows_that_come_late_name_the_choice() {
    let mut rt = eats(Some("design"), None, true);
    assert_eq!(rt.state.model.text(), "");
    rt.update(|s, tx| {
        s.late = false;
        s.model
            .on("food", combobox::Input::RowsChanged, &served(false), tx);
    });
    rt.frame(0.0);
    assert_eq!(rt.state.model.edit().text, "Design");
}

#[test]
fn a_touch_in_the_focused_field_is_left_to_the_editor_and_selects_the_label() {
    for (chosen, end) in [(Some("design"), 6), (None, 0)] {
        let mut rt = eats(chosen, None, false);
        let (x, y) = rt.find("food").unwrap();
        for _ in 0..2 {
            rt.events.clear();
            rt.touch(1, TouchPhase::Started, x, y, 0.0);
            rt.frame(0.0);
            rt.touch(1, TouchPhase::Ended, x, y, 0.05);
            rt.frame(1.0);
            let claims = |event: &String| event.starts_with("input press");
            assert!(!rt.events.iter().any(claims), "{chosen:?}");
            assert!(rt.state.model.is_open());
            assert_eq!(rt.state.model.edit().range(), (0, end));
            hit(&mut rt, Key::Escape);
        }
        hit(&mut rt, Key::Text("d".into()));
        assert_eq!(rt.state.model.edit().range(), (1, 1), "{chosen:?}");
    }
}

#[test]
fn a_shortcut_with_backspace_leaves_the_chips() {
    let mut rt = runtime(single());
    focus(&mut rt, "tags");
    key(&mut rt, Key::Left);
    key(&mut rt, Key::Left);
    assert_eq!(rt.state.tags.chip(), Some(0));
    let cmd = Mods {
        cmd: true,
        ..Mods::default()
    };
    held(&mut rt, Key::Backspace, cmd);
    assert_eq!(rt.state.tags.chosen(), ["bug", "docs"]);
}
