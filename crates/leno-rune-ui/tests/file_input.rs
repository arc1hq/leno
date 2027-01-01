use leno_rune_ui::{
    FileInput, FileItem,
    file_input::{Chosen, Model, Rules},
    theme,
};
use rune::{Cx, El, Env, FileHandle, Key, Runtime, col, rune_a11y::Role};

const AREA: (f32, f32) = (160.0, 60.0);

struct App {
    input: Model,
    rules: Rules,
    files: Vec<FileItem>,
    error: &'static str,
    disabled: bool,
    compact: bool,
    chosen: Vec<Chosen>,
    removed: Vec<String>,
    retried: Vec<String>,
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let field = FileInput::new("Photos")
        .description("PNG only.")
        .error(s.error)
        .disabled(s.disabled)
        .compact(s.compact)
        .rules(s.rules.clone())
        .files(s.files.iter().cloned())
        .on_remove(|s: &mut App, key, _| s.removed.push(key.to_owned()))
        .on_retry(|s: &mut App, key, _| s.retried.push(key.to_owned()))
        .build(theme(false), &s.input, |s, chosen, _| s.chosen.push(chosen));
    col().items_start().child(col().w(320.0).child(field))
}

fn runtime(change: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut app = App {
        input: Model::new("photos"),
        rules: Rules::new().accept("image/png").multiple(),
        files: Vec::new(),
        error: "",
        disabled: false,
        compact: false,
        chosen: Vec::new(),
        removed: Vec::new(),
        retried: Vec::new(),
    };
    change(&mut app);
    let mut rt = Runtime::new(app, view, (360.0, 480.0), Env::default());
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<App>) {
    for _ in 0..3 {
        rt.frame(1.0);
    }
}

fn edit(rt: &mut Runtime<App>, change: impl FnOnce(&mut App)) {
    rt.update(|s, _| change(s));
    settle(rt);
}

fn height(rt: &Runtime<App>, key: &str) -> f32 {
    let presented = rt.presented(key);
    assert!(presented.is_some(), "{key} is missing");
    presented.unwrap_or_default().0[3]
}

fn nodes(rt: &Runtime<App>, role: Role) -> Vec<rune::rune_a11y::Node> {
    let nodes = rt.accessibility_tree().nodes.into_iter();
    nodes
        .map(|(_, node)| node)
        .filter(|node| node.role() == role)
        .collect()
}

fn names(rt: &Runtime<App>, role: Role) -> Vec<String> {
    let nodes = nodes(rt, role);
    let names = nodes.iter().filter_map(|node| node.label());
    names.map(ToOwned::to_owned).collect()
}

fn files() -> Vec<FileItem> {
    vec![
        FileItem::new("a", "a.png").size(1_200_000),
        FileItem::new("b", "b.png").size(900).progress(Some(40.0)),
        FileItem::new("c", "c.png").failed("No connection"),
    ]
}

#[test]
fn the_area_names_the_button_and_tells_the_rules() {
    let mut rt = runtime(|_| {});
    assert_eq!(
        names(&rt, Role::Button),
        ["Drop files here, or click to browse"]
    );
    edit(&mut rt, |s| s.rules = Rules::new());
    assert_eq!(
        names(&rt, Role::Button),
        ["Drop a file here, or click to browse"]
    );
    let words = format!("{:?}", rt.accessibility_tree());
    assert!(words.contains("PNG only."));
    edit(&mut rt, |s| s.error = "Add a photo");
    let words = format!("{:?}", rt.accessibility_tree());
    assert!(words.contains("Add a photo") && !words.contains("PNG only."));
}

#[test]
fn the_label_focuses_the_button() {
    let mut rt = runtime(|_| {});
    rt.click("photos-choose-label");
    settle(&mut rt);
    assert_eq!(rt.presented_focus_key(), Some("photos-choose"));
    rt.key(Key::Enter.into());
    settle(&mut rt);
    assert!(rt.file_dialog().is_some());
}

#[test]
fn dropped_files_reach_the_app() {
    let mut rt = runtime(|_| {});
    let file = |name: &str| FileHandle::from_bytes(name, [0; 8]);
    rt.drop_file_handles(vec![file("a.png"), file("b.txt")], Some(AREA));
    settle(&mut rt);
    let chosen = &rt.state.chosen[0];
    assert_eq!(chosen.files[0].name(), "a.png");
    assert_eq!(chosen.refused[0].name, "b.txt");
}

#[test]
fn a_drag_tells_whether_the_files_fit() {
    let mut rt = runtime(|_| {});
    let said = |rt: &Runtime<App>, words: &str| {
        let shown = rt.elements();
        shown.iter().any(|it| it.text.as_deref() == Some(words))
    };
    rt.drag_files(vec!["/missing.png".into()], Some(AREA));
    settle(&mut rt);
    assert!(said(&rt, "This can’t be read as a file"));
    rt.drag_files(Vec::new(), None);
    settle(&mut rt);
    assert!(said(&rt, "Drop files here, or click to browse"));
    rt.drag_file_handles(Some(AREA));
    settle(&mut rt);
    assert!(said(&rt, "Drop to add"));
}

#[test]
fn each_file_tells_its_size_and_upload() {
    let rt = runtime(|s| s.files = files());
    assert_eq!(names(&rt, Role::List), ["Files"]);
    let rows = nodes(&rt, Role::ListItem);
    let told: Vec<_> = rows.iter().map(|row| row.description()).collect();
    assert_eq!(told, [Some("1.2 MB"), Some("900 bytes · Uploading"), None]);
    let bars = nodes(&rt, Role::ProgressIndicator);
    assert_eq!(bars[0].label(), Some("Uploading b.png"));
    assert_eq!(bars[0].numeric_value(), Some(40.0));
    assert_eq!(
        names(&rt, Role::Button)[1..],
        [
            "Remove a.png",
            "Remove b.png",
            "Try c.png again",
            "Remove c.png"
        ]
    );
    assert!(format!("{:?}", rt.accessibility_tree()).contains("No connection"));
}

#[test]
fn the_buttons_of_a_file_send_its_key() {
    let mut rt = runtime(|s| s.files = files());
    rt.click("photos-retry-c");
    settle(&mut rt);
    rt.click("photos-remove-a");
    settle(&mut rt);
    assert_eq!(rt.state.retried, ["c"]);
    assert_eq!(rt.state.removed, ["a"]);
}

#[test]
fn a_disabled_field_ignores_everything() {
    let mut rt = runtime(|s| {
        s.files = files();
        s.disabled = true;
    });
    rt.drop_file_handles(vec![FileHandle::from_bytes("a.png", [0; 8])], Some(AREA));
    rt.pointer_down(AREA.0, AREA.1);
    rt.pointer_up(AREA.0, AREA.1);
    settle(&mut rt);
    rt.key(Key::Tab.into());
    settle(&mut rt);
    assert_eq!(rt.presented_focus_key(), None);
    assert!(rt.file_dialog().is_none());
    assert_eq!(rt.state.chosen.len(), 0);
}

#[test]
fn a_compact_field_is_smaller() {
    let mut rt = runtime(|s| s.files = files());
    let regular = (height(&rt, "photos-area"), height(&rt, "photos-file-a"));
    edit(&mut rt, |s| s.compact = true);
    assert!(height(&rt, "photos-area") < regular.0);
    assert!(height(&rt, "photos-file-a") < regular.1);
}
