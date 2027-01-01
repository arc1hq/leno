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
    assert_eq!(list.wake_at(), Some(now.after(PATIENCE)));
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

fn page(items: Vec<u8>, has_more: bool) -> Page<u8> {
    Page { items, has_more }
}

#[test]
fn a_fast_answer_never_shows_a_loading_state() {
    let (mut list, _) = List::new(Options::default());
    let id = load(&list.follow(true, "", Ms(0)), "", 0);
    assert_eq!(list.notice(), Notice::None);
    list.on(Input::Complete(id, Ok(page(vec![], false))), Ms(100));
    assert_eq!(list.notice(), Notice::Empty);
    assert_eq!(list.on(Input::Wake, Ms(150)), []);

    // The last notice stays while the next answer is on its way.
    list.follow(true, "a", Ms(200));
    assert_eq!(list.notice(), Notice::Empty);
    let id = load(&list.on(Input::Wake, Ms(400)), "a", 0);
    assert_eq!(list.wake_at(), Some(Ms(550)));
    assert_eq!(list.on(Input::Wake, Ms(549)), []);
    assert_eq!(list.on(Input::Wake, Ms(550)), [Effect::Changed]);
    assert_eq!(list.notice(), Notice::Loading);
    list.follow(true, "ab", Ms(560));
    assert_eq!(list.notice(), Notice::Loading);
    assert_eq!(
        list.on(Input::Complete(id, Ok(page(vec![1], false))), Ms(570)),
        []
    );
    let id = load(&list.on(Input::Wake, Ms(760)), "ab", 0);
    list.on(Input::Complete(id, Ok(page(vec![1], false))), Ms(770));
    assert_eq!((list.notice(), list.wake_at()), (Notice::None, None));
}

#[test]
fn a_field_loads_once_it_opens_and_stops_once_it_closes() {
    let (mut list, _) = List::new(Options::default());
    assert_eq!(list.follow(false, "typed before", Ms(0)), []);
    let id = load(&list.follow(true, "", Ms(10)), "", 0);
    assert_eq!(list.follow(true, "", Ms(20)), []);
    assert_eq!(
        list.follow(false, "", Ms(30)),
        [Effect::Abort(id), Effect::Changed]
    );
    let id = load(&list.follow(true, "", Ms(40)), "", 0);
    list.on(Input::Complete(id, Ok(page(vec![1, 2], false))), Ms(50));
    assert_eq!(list.follow(false, "", Ms(60)), []);
    assert_eq!(list.follow(true, "", Ms(70)), []);
    assert_eq!(list.state().items, [1, 2]);

    assert_eq!(list.follow(true, "b", Ms(80)), [Effect::Changed]);
    assert_eq!(list.state().items, [1, 2]);
    let id = load(&list.on(Input::Wake, Ms(280)), "b", 0);
    list.on(Input::Complete(id, Ok(page(vec![2], false))), Ms(290));
    assert!(list.news().is_some());
    list.follow(false, "b", Ms(300));
    assert_eq!(list.news(), None);

    // The next search starts without the options of this one.
    let id = load(&list.follow(true, "", Ms(310)), "", 0);
    assert_eq!(list.state().items, [0; 0]);
    list.on(Input::Complete(id, Err("offline")), Ms(320));
    list.follow(false, "", Ms(330));
    load(&list.follow(true, "", Ms(340)), "", 0);
    assert_eq!(list.notice(), Notice::None);
    list.follow(false, "", Ms(350));
    assert_eq!(list.follow(true, "c", Ms(360)), [Effect::Changed]);
    load(&list.on(Input::Wake, Ms(560)), "c", 0);
}

#[test]
fn options_of_an_older_search_do_not_come_back_with_a_retry() {
    let (mut list, _) = List::new(Options::default());
    let id = load(&list.follow(true, "", Ms(0)), "", 0);
    list.on(Input::Complete(id, Ok(page(vec![1], false))), Ms(10));
    list.follow(true, "a", Ms(20));
    let id = load(&list.on(Input::Wake, Ms(220)), "a", 0);
    list.on(Input::Complete(id, Err("offline")), Ms(230));
    assert_eq!(list.state().items, [1]);
    list.on(Input::Retry, Ms(240));
    assert_eq!(list.state().items, [0; 0]);
}

#[test]
fn a_failed_list_offers_a_retry_among_its_options() {
    let rows = || vec![Row::Item(Item::new(1, "Lime"))];
    let shown = |notice: Notice| notice.rows(rows(), Item::new(0, "Try again")).len();
    assert_eq!(shown(Notice::Loading), 1);
    assert_eq!(shown(Notice::FailedMore), 2);
    assert_eq!(
        Notice::Failed.rows(rows(), Item::new(0, "Try again")),
        [Row::Item(Item::new(0, "Try again"))]
    );
}

#[test]
fn a_request_that_crashed_offers_a_retry_without_an_error() {
    let (mut list, _) = List::new(Options::default());
    let id = load(&list.follow(true, "", Ms(0)), "", 0);
    list.on(Input::Wake, Ms(150));
    assert_eq!(list.notice(), Notice::Loading);
    assert_eq!(list.on(Input::Fail(id), Ms(200)), [Effect::Changed]);
    assert_eq!(list.on(Input::Fail(id), Ms(200)), []);
    assert_eq!(list.notice(), Notice::Failed);
    assert_eq!(list.state().error, None);
    assert_eq!(list.news().map(|(_, news)| news), Some(News::Failed));
    assert_eq!(list.wake_at(), None);
    let id = load(&list.on(Input::Retry, Ms(300)), "", 0);
    list.on(complete(id, 1), Ms(310));
    let id = load(&list.on(Input::NearEnd, Ms(320)), "", 1);
    list.on(Input::Fail(id), Ms(330));
    assert_eq!(list.notice(), Notice::FailedMore);
    assert_eq!(list.state().items, [1]);
}

#[test]
fn the_end_asks_for_each_page_once_and_leaves_a_failed_one_to_a_retry() {
    let (mut list, _) = List::new(Options::default());
    let id = load(&list.follow(true, "", Ms(0)), "", 0);
    let end = || Input::NearEnd;
    assert_eq!(list.on(end(), Ms(1)), []);
    list.on(
        Input::Complete(id, Ok(page(vec![1, 2, 3, 4, 5], true))),
        Ms(2),
    );
    let id = load(&list.on(end(), Ms(4)), "", 1);
    assert_eq!(list.on(end(), Ms(5)), []);
    assert_eq!(list.on(Input::Wake, Ms(154)), [Effect::Changed]);
    assert_eq!(list.notice(), Notice::LoadingMore);
    list.on(Input::Complete(id, Err("offline")), Ms(160));
    assert_eq!(list.notice(), Notice::FailedMore);
    assert_eq!(list.on(end(), Ms(161)), []);

    let id = load(&list.on(Input::Retry, Ms(200)), "", 1);
    assert_eq!(list.notice(), Notice::LoadingMore);
    assert_eq!(list.on(Input::Retry, Ms(201)), []);
    // A page with nothing in it does not ask for the next one by itself.
    list.on(Input::Complete(id, Ok(page(vec![], true))), Ms(210));
    assert_eq!(list.on(end(), Ms(211)), []);
    list.follow(true, "x", Ms(220));
    let id = load(&list.on(Input::Wake, Ms(420)), "x", 0);
    list.on(
        Input::Complete(id, Ok(page(vec![1, 2, 3, 4, 5], true))),
        Ms(430),
    );
    load(&list.on(end(), Ms(431)), "x", 1);
}

#[test]
fn a_failed_first_page_retries_from_the_start() {
    let (mut list, _) = List::new(Options::default());
    let id = load(&list.follow(true, "", Ms(0)), "", 0);
    list.on(Input::Complete(id, Err("offline")), Ms(10));
    assert_eq!(list.notice(), Notice::Failed);
    let id = load(&list.on(Input::Retry, Ms(20)), "", 0);
    assert_eq!((list.notice(), list.wake_at()), (Notice::Loading, None));
    list.on(Input::Complete(id, Ok(page(vec![1], false))), Ms(30));
    assert_eq!(list.news(), Some((3, News::Results(1))));
}

#[test]
fn news_counts_results_of_a_search_and_of_anything_someone_waited_for() {
    let (mut list, _) = List::new(Options {
        min_length: 1,
        ..Options::default()
    });
    assert_eq!(list.follow(true, "", Ms(0)), [Effect::Changed]);
    assert_eq!((list.notice(), list.news()), (Notice::None, None));
    list.follow(true, "a", Ms(0));
    let id = load(&list.on(Input::Wake, Ms(200)), "a", 0);
    list.on(Input::Complete(id, Ok(page(vec![1, 2], true))), Ms(210));
    assert_eq!(list.news(), Some((1, News::Results(2))));
    let id = load(&list.on(Input::LoadMore, Ms(220)), "a", 1);
    list.on(Input::Wake, Ms(370));
    assert_eq!(list.news(), Some((2, News::Loading)));
    list.on(Input::Complete(id, Ok(page(vec![3], false))), Ms(380));
    assert_eq!(list.news(), Some((3, News::Results(3))));
    list.follow(true, "", Ms(390));
    assert_eq!(list.news(), None);
}
