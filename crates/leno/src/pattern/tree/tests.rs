use super::{Event, Input, Tree};
use crate::Ms;
use crate::behavior::roving::Nav;
use crate::behavior::tree_collection::{TreeItemData, tree_from_paths};

fn files() -> Vec<TreeItemData> {
    tree_from_paths(&["app/ui/button.rs", "app/main.rs", "docs/", "readme.md"])
}

fn at(key: &str) -> Tree<String> {
    let mut tree = Tree::new().opened(["app".to_owned()]);
    tree.set_highlight(key.to_owned());
    tree
}

fn lit(tree: &Tree<String>) -> &str {
    tree.highlight().map_or("", String::as_str)
}

#[test]
fn in_opens_then_enters_a_branch() {
    let mut tree = at("app/ui");
    let events = tree.on(Input::In, &files());
    assert_eq!(events, [Event::Opened("app/ui".into(), true)]);
    assert_eq!(lit(&tree), "app/ui");
    tree.on(Input::In, &files());
    assert_eq!(lit(&tree), "app/ui/button.rs");
    assert_eq!(tree.on(Input::In, &files()), []);
}

#[test]
fn out_closes_then_leaves_a_branch() {
    let mut tree = at("app/main.rs");
    tree.on(Input::Out, &files());
    assert_eq!(lit(&tree), "app");
    let events = tree.on(Input::Out, &files());
    assert_eq!(events, [Event::Opened("app".into(), false)]);
    assert_eq!(tree.on(Input::Out, &files()), []);
}

#[test]
fn an_empty_folder_opens_and_has_nothing_to_enter() {
    let mut tree = at("docs");
    assert_eq!(tree.on(Input::In, &files()).len(), 1);
    assert_eq!(tree.on(Input::In, &files()), []);
    assert_eq!(lit(&tree), "docs");
}

#[test]
fn arrows_cross_levels_and_stop_at_the_ends() {
    let mut tree = at("app/main.rs");
    tree.on(Input::Nav(Nav::Next), &files());
    assert_eq!(lit(&tree), "docs");
    tree.on(Input::Nav(Nav::Last), &files());
    tree.on(Input::Nav(Nav::Next), &files());
    assert_eq!(lit(&tree), "readme.md");
}

#[test]
fn closing_over_the_highlight_moves_it_to_the_branch() {
    let mut tree = at("app/ui").opened(["app".into(), "app/ui".into()]);
    tree.set_highlight("app/ui/button.rs".into());
    tree.on(Input::Toggle("app".into()), &files());
    assert_eq!(lit(&tree), "app");

    let mut tree = Tree::new();
    tree.set_highlight("app/ui/button.rs".to_owned());
    tree.on(Input::Nav(Nav::Next), &files());
    assert_eq!(lit(&tree), "docs");
}

#[test]
fn typing_finds_a_visible_row() {
    let mut tree = at("app");
    tree.on(Input::Type { c: 'm', now: Ms(0) }, &files());
    assert_eq!(lit(&tree), "app/main.rs");
    tree.on(
        Input::Type {
            c: 'b',
            now: Ms(5_000),
        },
        &files(),
    );
    assert_eq!(lit(&tree), "app/main.rs");
}

#[test]
fn a_disabled_row_is_skipped_and_stays_closed() {
    let mut files = files();
    files[0].disabled = true;
    let mut tree = Tree::new();
    tree.on(Input::Enter, &files);
    assert_eq!(lit(&tree), "docs");
    assert_eq!(tree.on(Input::Toggle("app".into()), &files), []);
    assert_eq!(tree.on(Input::Press("app".into()), &files), []);
}

#[test]
fn a_star_opens_the_branches_beside_the_row() {
    let mut tree = Tree::new();
    tree.set_highlight("readme.md".to_owned());
    let events = tree.on(Input::OpenSiblings, &files());
    assert_eq!(
        events,
        [
            Event::Opened("app".into(), true),
            Event::Opened("docs".into(), true)
        ]
    );
    assert_eq!(tree.on(Input::OpenSiblings, &files()), []);
}

#[test]
fn a_removed_row_gives_up_the_highlight() {
    let mut tree = at("gone.txt");
    tree.on(Input::Enter, &files());
    assert_eq!(lit(&tree), "app");
}
