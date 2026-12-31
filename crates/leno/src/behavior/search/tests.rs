use super::{PAUSE, Search};
use crate::util::time::Ms;

enum Step {
    Typed(u64, &'static str, Option<u64>),
    Tick(u64),
    Landed,
}

use Step::{Landed, Tick, Typed};

type Searching = (
    &'static str,
    Vec<Step>,
    &'static str,
    &'static str,
    Option<u64>,
);

fn searching() -> Vec<Searching> {
    vec![
        (
            "before anything is typed everyone is asked for",
            vec![],
            "",
            "",
            None,
        ),
        (
            "typed text waits for the pause",
            vec![Typed(100, "gra", Some(300))],
            "",
            "",
            Some(300),
        ),
        (
            "a tick just before the pause ends asks nothing",
            vec![Typed(100, "gra", Some(300)), Tick(299)],
            "",
            "",
            Some(300),
        ),
        (
            "a tick when the pause ends asks for the text",
            vec![Typed(100, "gra", Some(300)), Tick(300)],
            "gra",
            "",
            None,
        ),
        (
            "a late tick still asks",
            vec![Typed(100, "gra", Some(300)), Tick(5_000)],
            "gra",
            "",
            None,
        ),
        (
            "typing more starts the pause again",
            vec![
                Typed(100, "gr", Some(300)),
                Typed(250, "gra", Some(450)),
                Tick(300),
            ],
            "",
            "",
            Some(450),
        ),
        (
            "and asks for the latest text once it ends",
            vec![
                Typed(100, "gr", Some(300)),
                Typed(250, "gra", Some(450)),
                Tick(449),
                Tick(450),
            ],
            "gra",
            "",
            None,
        ),
        (
            "spaces around the text are dropped",
            vec![Typed(0, "  gra ", Some(200)), Tick(200)],
            "gra",
            "",
            None,
        ),
        (
            "only spaces count as no text",
            vec![Typed(0, "   ", None)],
            "",
            "",
            None,
        ),
    ]
}

fn changing() -> Vec<Searching> {
    vec![
        (
            "clearing the text asks for everyone at once",
            vec![
                Typed(100, "gra", Some(300)),
                Tick(300),
                Typed(400, "", None),
            ],
            "",
            "",
            None,
        ),
        (
            "clearing while the pause runs cancels the wait",
            vec![
                Typed(100, "gra", Some(300)),
                Typed(200, " ", None),
                Tick(300),
            ],
            "",
            "",
            None,
        ),
        (
            "typing the text already asked for asks nothing new",
            vec![
                Typed(100, "gra", Some(300)),
                Tick(300),
                Typed(400, "grace", Some(600)),
                Typed(450, "gra", None),
                Tick(600),
            ],
            "gra",
            "",
            None,
        ),
        (
            "an answer that lands makes the asked text the one shown",
            vec![Typed(100, "gra", Some(300)), Tick(300), Landed],
            "gra",
            "gra",
            None,
        ),
        (
            "the text shown stays while the next one is asked for",
            vec![
                Typed(100, "gra", Some(300)),
                Tick(300),
                Landed,
                Typed(400, "grace", Some(600)),
                Tick(600),
            ],
            "grace",
            "gra",
            None,
        ),
        (
            "landing before the pause ends shows what was asked, not what is typed",
            vec![Typed(100, "gra", Some(300)), Landed],
            "",
            "",
            Some(300),
        ),
    ]
}

#[test]
fn a_search_is_asked_once_typing_pauses() {
    assert_eq!(PAUSE, Ms(200));
    for (name, steps, asked, shown, due) in searching().into_iter().chain(changing()) {
        let mut search = Search::default();
        for step in steps {
            match step {
                Typed(now, text, wake) => {
                    assert_eq!(search.typed(Ms(now), text), wake.map(Ms), "{name}: wake");
                    assert_eq!(search.due(), wake.map(Ms), "{name}: due once typed");
                }
                Tick(now) => search.follow(Ms(now)),
                Landed => search.landed(),
            }
        }
        assert_eq!((search.asked(), search.shown()), (asked, shown), "{name}");
        assert_eq!(search.due(), due.map(Ms), "{name}: still due");
    }
}
