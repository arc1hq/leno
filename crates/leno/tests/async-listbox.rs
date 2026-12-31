use leno::Ms;
use leno::behavior::async_options::{AsyncOptions, Effect, Input, Options, Reason, Request};
use leno::behavior::choice::Choice;
use leno::behavior::collection::{Collection, Item};
use leno::behavior::listbox::{self, Edge, Event, Focus, Listbox, Policy};
use leno::behavior::roving::Modifiers;

fn request(effects: &[Effect]) -> Option<Request> {
    let Some(Effect::Load { id, .. }) = effects.last() else {
        return None;
    };
    Some(*id)
}

#[test]
fn delayed_options_resolve_pending_highlight_without_moving_focus_or_selecting() {
    let (mut loader, initial) = AsyncOptions::<Item<'_, u8>>::new(Options {
        immediate: true,
        ..Options::default()
    });
    let stale = request(&initial).unwrap();
    let mut list = Listbox::stopping().with_focus(Focus::Virtual);
    let mut selected = Choice::single(None);
    list.update(Event::Place(Edge::First), &Collection::new());
    loader.on(
        Input::Query {
            text: "t",
            reason: Reason::InputChange,
            composing: false,
        },
        Ms(10),
    );
    let now = loader.wake_at().unwrap();
    let latest = request(&loader.on(Input::Wake, now)).unwrap();
    let items = vec![
        Item::new(1).label("Team").enabled(false),
        Item::new(2).label("Table"),
    ];
    loader.on(Input::Complete(latest, Ok(items.into())), now);
    let old = vec![Item::new(3).label("Script")];
    assert_eq!(loader.on(Input::Complete(stale, Ok(old.into())), now), []);
    let rows = loader.state().items.iter().cloned().collect();
    let update = list.update(Event::RowsChanged, &rows);
    assert_eq!(update.focus, None);
    assert_eq!(list.active_descendant(&rows), Some(&2));
    assert_eq!(selected.value(), []);
    let chosen = list.select(
        listbox::Input::Activate,
        &rows,
        &mut selected,
        Policy::default(),
        Modifiers::default(),
        |_| true,
    );
    assert!(chosen.selection_changed);
    assert_eq!(selected.value(), [2]);
}
