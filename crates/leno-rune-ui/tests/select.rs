use leno_rune::overlay;
use leno_rune_ui::{
    select::{Item, Model, Select, update},
    theme,
};
use rune::{Cx, El, Env, Key, Runtime, col};

#[derive(Default)]
struct Form {
    model: Model,
    disabled: bool,
    selected: usize,
    labels: Vec<String>,
}

fn items(labels: &[String], selected: usize) -> Vec<Item<'_>> {
    labels
        .iter()
        .enumerate()
        .map(|(i, text)| Item {
            label: text,
            enabled: i != 1,
            chosen: selected == i,
        })
        .collect()
}

fn view(form: &Form, _: &mut Cx<Form>) -> El {
    let control = Select::new("format", "Format")
        .width(158.0)
        .disabled(form.disabled)
        .build(
            theme(true),
            &form.model,
            &items(&form.labels, form.selected),
            |s: &mut Form, input, tx| {
                let options = items(&s.labels, s.selected);
                if let Some(index) = update(&mut s.model, "format", &options, input, tx) {
                    s.selected = index;
                }
            },
        );
    overlay::root(col().w_full().h_full().center().child(control))
}

fn press(rt: &mut Runtime<Form>, key: Key) {
    rt.key(key.into());
    rt.frame(0.);
    rt.settle_all();
    rt.frame(0.);
}

#[test]
fn moving_past_disabled_rows_scrolls_the_active_option_into_view() {
    let form = Form {
        labels: (0..20)
            .map(|i| format!("A long name for a format number {i}"))
            .collect(),
        ..Form::default()
    };
    let mut rt = Runtime::new(form, view, (275., 555.), Env::default());
    rt.frame(0.);
    for key in [Key::Tab, Key::Enter, Key::Down] {
        press(&mut rt, key);
    }
    assert_eq!(rt.state.model.highlight(), Some(2));
    press(&mut rt, Key::End);
    assert_eq!(rt.state.model.highlight(), Some(19));
    let [x, y, w, h] = rt.presented("format-list").unwrap().0;
    let [left, top, width, height] = rt.presented("format-option-19").unwrap().0;
    assert!(left >= x && left + width <= x + w + 1.);
    assert!(
        top >= y && top + height <= y + h + 1.,
        "{top} + {height} > {y} + {h}"
    );
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.selected, 19);
    assert_eq!(rt.presented_focus_key(), Some("format"));
    assert_eq!(rt.portal_warnings(), Vec::<String>::new());
}

#[test]
fn empty_select_has_no_active_tab_stop_or_popup() {
    let mut rt = Runtime::new(Form::default(), view, (275., 288.), Env::default());
    rt.frame(0.);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Enter);
    assert!(!rt.state.model.is_open());
    assert_ne!(rt.presented_focus_key(), Some("format"));
    assert!(rt.find_by_role("combobox", "Format").unwrap().disabled);
}

#[test]
fn reconciliation_reveals_the_same_key_and_closes_an_empty_list() {
    use leno_rune_ui::select::reconcile;
    let form = Form {
        labels: (0..16).map(|i| format!("Format {i}")).collect(),
        ..Form::default()
    };
    let mut rt = Runtime::new(form, view, (275., 555.), Env::default());
    rt.frame(0.);
    for key in [Key::Tab, Key::Enter, Key::Down] {
        press(&mut rt, key);
    }
    rt.update(|form, tx| {
        let old = form.labels.clone();
        form.labels.swap(2, 15);
        let next = items(&form.labels, form.selected);
        assert_eq!(
            reconcile(&mut form.model, "format", &old, &form.labels, &next, tx),
            Some(15)
        );
    });
    rt.frame(0.);
    rt.settle_all();
    rt.frame(0.);
    assert_eq!(rt.state.model.highlight(), Some(15));
    let [_, y, _, h] = rt.presented("format-list").unwrap().0;
    let [_, top, _, height] = rt.presented("format-option-15").unwrap().0;
    assert!(top >= y && top + height <= y + h + 1.);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.labels[rt.state.selected], "Format 2");
    press(&mut rt, Key::Enter);
    assert!(rt.state.model.is_open());
    rt.update(|form, tx| {
        let old = std::mem::take(&mut form.labels);
        assert_eq!(
            reconcile(&mut form.model, "format", &old, &[], &[], tx),
            None
        );
    });
    rt.frame(0.);
    assert!(!rt.state.model.is_open());
    rt.update(|form, _| form.labels.push("Video".to_owned()));
    rt.frame(0.);
    assert!(rt.find("format-list").is_none());
}

#[test]
fn disabling_an_open_select_dismisses_without_committing_the_highlight() {
    let form = Form {
        labels: vec!["Video".into(), "Audio".into(), "Text".into()],
        ..Form::default()
    };
    let mut rt = Runtime::new(form, view, (275., 288.), Env::default());
    rt.frame(0.);
    for key in [Key::Tab, Key::Enter, Key::Down] {
        press(&mut rt, key);
    }
    assert_eq!(rt.state.model.highlight(), Some(2));
    let (x, y) = rt.find("format-option-2").unwrap();
    rt.pointer_move(x, y);
    assert_eq!(rt.cursor(), rune::Cursor::Default);
    rt.update(|s, _| s.disabled = true);
    rt.frame(0.);
    assert!(!rt.state.model.is_open());
    assert_eq!(rt.state.selected, 0);
    assert!(rt.find_by_role("combobox", "Format").unwrap().disabled);
    rt.update(|s, _| s.disabled = false);
    rt.frame(0.);
    assert!(rt.find("format-list").is_none());
    rt.click("format");
    rt.frame(0.);
    assert!(rt.state.model.is_open());
    assert_eq!(rt.state.model.highlight(), Some(0));
}

#[test]
fn keyboard_focus_uses_the_field_border_before_the_popup_opens() {
    let form = Form {
        labels: vec!["Viewer".into(), "Editor".into(), "Admin".into()],
        ..Form::default()
    };
    let mut rt = Runtime::new(form, view, (275., 288.), Env::default());
    rt.set_srgb_blend(false);
    rt.frame(0.);
    let focused = |rt: &Runtime<Form>| {
        let border = theme(true).field_focus.premul(1.);
        rt.instances().iter().any(|item| {
            item.border
                .iter()
                .zip(border)
                .all(|(value, expected)| (value - expected).abs() < 0.001)
        })
    };
    assert!(!focused(&rt));
    press(&mut rt, Key::Tab);
    assert!(!rt.state.model.is_open());
    assert!(focused(&rt));
    let (x, y) = rt.find("format").unwrap();
    rt.pointer_move(x, y);
    rt.frame(0.5);
    assert!(focused(&rt));
}
