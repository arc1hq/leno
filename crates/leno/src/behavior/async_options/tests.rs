use super::*;

type List = AsyncOptions<u8, &'static str>;

fn query(text: &str) -> Input<'_, u8, &'static str> {
    Input::Query {
        text,
        reason: Reason::InputChange,
        composing: false,
    }
}

fn load(effects: &[Effect], text: &str, expected: usize) -> Request {
    let Some(Effect::Load { id, query, page }) = effects.last() else {
        panic!("missing load")
    };
    assert_eq!((query.as_str(), *page), (text, expected));
    *id
}

fn complete(id: Request, value: u8) -> Input<'static, u8, &'static str> {
    Input::Complete(
        id,
        Ok(Page {
            items: vec![value],
            has_more: true,
        }),
    )
}

#[test]
fn debounce_supersedes_requests_and_ignores_late_answers() {
    let (mut list, initial) = List::new(Options::default());
    assert_eq!(initial, []);
    assert_eq!(list.on(query("a"), Ms(0)), [Effect::Changed]);
    assert_eq!(list.state().status, Status::Loading);
    assert_eq!(list.on(query("a"), Ms(100)), []);
    assert_eq!(list.wake_at(), Some(Ms(200)));
    let first = load(&list.on(Input::Wake, Ms(200)), "a", 0);
    assert_eq!(
        list.on(query("ab"), Ms(250)),
        [Effect::Abort(first), Effect::Changed]
    );
    list.on(query("abc"), Ms(350));
    assert_eq!(list.on(Input::Wake, Ms(450)), []);
    let latest = load(&list.on(Input::Wake, Ms(550)), "abc", 0);
    assert_eq!(list.on(complete(first, 1), Ms(560)), []);
    assert_eq!(list.on(Input::Complete(first, Err("stale")), Ms(570)), []);
    list.on(complete(latest, 2), Ms(600));
    assert_eq!(list.state().items, [2]);
    assert_eq!(list.on(complete(latest, 3), Ms(620)), []);
    list.on(query("abcd"), Ms(650));
    assert_eq!(list.state().items, [2]);
    assert_eq!(list.on(Input::Cancel, Ms(660)), [Effect::Changed]);
    assert_eq!(list.wake_at(), None);
    assert_eq!(list.state().status, Status::Idle);
}

#[test]
fn composition_and_non_search_changes() {
    let (mut list, _) = List::new(Options {
        debounce: Ms::ZERO,
        ..Options::default()
    });
    for (text, reason, expected) in [
        ("東京", Reason::InputChange, "東京"),
        ("Rome", Reason::ItemPress, ""),
        ("Mi", Reason::Imperative, "Mi"),
        ("Milan", Reason::ListNavigation, "Milan"),
        ("Milan", Reason::Close, ""),
    ] {
        let now = Ms(0);
        assert_eq!(
            list.on(
                Input::Query {
                    text,
                    reason,
                    composing: true
                },
                now
            ),
            []
        );
        assert_eq!(list.wake_at(), None);
        list.on(
            Input::Query {
                text,
                reason,
                composing: false,
            },
            now,
        );
        let id = load(&list.on(Input::Wake, now), expected, 0);
        list.on(Input::Complete(id, Ok(Vec::new().into())), now);
        assert_eq!(list.state().status, Status::Idle);
        assert_eq!(list.state().items, []);
    }
}

#[test]
fn minimum_uses_trimmed_utf16_and_also_applies_to_immediate_and_reload() {
    let (mut list, initial) = List::new(Options {
        query: "p ".into(),
        min_length: 2,
        immediate: true,
        ..Options::default()
    });
    assert_eq!(initial, [Effect::Changed]);
    let now = Ms(100);
    assert_eq!(list.on(Input::Reload, now), [Effect::Changed]);
    list.on(query(" 🍎 "), now);
    let id = load(&list.on(Input::Reload, now), " 🍎 ", 0);
    assert_eq!(list.wake_at(), None);
    list.on(complete(id, 1), now);
    let id = load(&list.on(Input::LoadMore, now), " 🍎 ", 1);
    assert_eq!(
        list.on(query(" p "), now),
        [Effect::Abort(id), Effect::Changed]
    );
    assert_eq!(
        list.state(),
        &State {
            query: " p ".into(),
            items: vec![],
            status: Status::Idle,
            error: None,
            has_more: false
        }
    );
}

#[test]
fn failed_and_cancelled_pages_retry_without_skipping() {
    let now = Ms(0);
    let (mut list, initial) = List::new(Options {
        immediate: true,
        query: "x".into(),
        ..Options::default()
    });
    let first = load(&initial, "x", 0);
    list.on(complete(first, 1), now);
    let second = load(&list.on(Input::LoadMore, now), "x", 1);
    assert_eq!(list.on(Input::LoadMore, now), []);
    list.on(Input::Complete(second, Err("offline")), now);
    assert_eq!(list.state().error, Some("offline"));
    assert_eq!(list.state().status, Status::Error);
    let retry = load(&list.on(Input::LoadMore, now), "x", 1);
    assert_eq!(list.state().error, None);
    list.on(complete(retry, 2), now);
    let third = load(&list.on(Input::LoadMore, now), "x", 2);
    assert_eq!(
        list.on(Input::Cancel, now),
        [Effect::Abort(third), Effect::Changed]
    );
    let retry = load(&list.on(Input::LoadMore, now), "x", 2);
    list.on(complete(retry, 3), now);
    list.on(query("y"), now);
    let id = load(&list.on(Input::Wake, Ms(200)), "y", 0);
    list.on(Input::Complete(id, Err("offline")), Ms(201));
    assert_eq!(list.state().items, [1, 2, 3]);
    let id = load(&list.on(Input::LoadMore, Ms(202)), "y", 0);
    list.on(Input::Complete(id, Ok(vec![4].into())), Ms(203));
    assert_eq!(list.state().items, [4]);
    assert_eq!(list.on(Input::LoadMore, Ms(204)), []);
}
