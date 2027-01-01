use super::*;
use crate::Ms;
use crate::behavior::trigger::{Rule, Trigger};

const TOKEN: usize = OBJECT.len_utf8();

fn alice() -> Token {
    Token::new("mention", "alice", "@Alice")
}

fn file() -> Token {
    Token::new("file", "src/a.ts", "a.ts")
}

/// Text with a token for each `$`.
fn value(text: &str, tokens: &[Token]) -> TokenText {
    let mut out = TokenText::new();
    let mut tokens = tokens.iter().cloned();
    for (index, part) in text.split('$').enumerate() {
        if index > 0 {
            out.push_token(tokens.next().unwrap());
        }
        out.push_text(part);
    }
    out
}

#[test]
fn a_token_is_one_object_in_the_text() {
    let value = value("hi $ and $", &[alice(), file()]);
    assert_eq!(value.text(), "hi \u{fffc} and \u{fffc}");
    assert_eq!(value.label(), "hi @Alice and a.ts");
    assert_eq!(value.token_at(3), Some(&alice()));
    assert_eq!(value.token_at(4), None);
    let places: Vec<_> = value.tokens().map(|(at, _)| at).collect();
    assert_eq!(places, [3, 3 + TOKEN + 5]);
    let pieces: Vec<_> = value.pieces().collect();
    assert_eq!(
        pieces,
        [
            Piece::Text("hi "),
            Piece::Token(&alice()),
            Piece::Text(" and "),
            Piece::Token(&file()),
        ]
    );
    assert_eq!(TokenText::from("a\u{fffc}b").text(), "ab");
}

#[test]
fn a_range_that_touches_a_token_covers_all_of_it() {
    let mut text = value("ab$cd", &[alice()]);
    assert_eq!(text.slice(1..3), value("b$", &[alice()]));
    assert_eq!(text.slice(3..4), value("$", &[alice()]));
    assert_eq!(text.slice(2..2), TokenText::new());
    assert_eq!(text.slice(4..99), value("$cd", &[alice()]));
    assert_eq!(text.tokens_in(0..2), []);
    let edit = text.replace(1..3, "X".into());
    assert_eq!((edit.range, text.text()), (1..2 + TOKEN, "aXcd"));
}

#[test]
fn a_word_motion_stops_at_tokens_and_passes_just_the_token_next_to_it() {
    let text = value("one $two three", &[alice()]);
    let after = 4 + TOKEN;
    for (from, way, to) in [
        (after + 9, Way::Back, after + 4),
        (after + 3, Way::Back, after),
        (after, Way::Back, 4),
        (4, Way::Back, 0),
        (4, Way::Ahead, after),
        (after, Way::Ahead, after + 3),
        (after + 3, Way::Ahead, after + 9),
        (0, Way::Back, 0),
    ] {
        assert_eq!(text.word(from, way), to, "{from} {way:?}");
    }
    let lines = TokenText::from("one \n two");
    assert_eq!(lines.word(3, Way::Ahead), 4);
    assert_eq!(lines.word(4, Way::Ahead), 5);
}

#[test]
fn a_line_motion_stops_at_the_edge_and_then_passes_the_break() {
    let text = TokenText::from("one\ntwo");
    assert_eq!(text.line(7, Way::Back), 4);
    assert_eq!(text.line(4, Way::Back), 3);
    assert_eq!(text.line(0, Way::Ahead), 3);
    assert_eq!(text.line(3, Way::Ahead), 4);
    assert_eq!(text.line(5, Way::Ahead), 7);
}

#[test]
fn tokens_are_written_as_links_and_read_back() {
    let text = value("Summarize $ for $", &[file(), alice()]);
    let encoded = "Summarize [@a.ts](file:src/a.ts) for [@@Alice](mention:alice)";
    assert_eq!(text.encode(), encoded);
    assert_eq!(TokenText::decode(encoded), text);

    let odd = value("$", &[Token::new("file", "a (copy).ts", "[draft] a\\b")]);
    assert_eq!(TokenText::decode(&odd.encode()), odd);
}

#[test]
fn text_that_looks_like_a_token_stays_text() {
    let text = TokenText::from("see [@x](y:z) and \\[@q](r:s)");
    assert_eq!(TokenText::decode(&text.encode()), text);
    for broken in ["[@open](type:val", "[@a](b c:d)", "[@a](:d)", "[@a]", "[@"] {
        assert_eq!(TokenText::decode(broken), broken.into());
    }
}

#[test]
fn any_value_survives_encoding() {
    let mut seed = 42_u64;
    let mut next = |below: u64| {
        seed = (seed * 1_103_515_245 + 12_345) % (1 << 31);
        (seed >> 8) % below
    };
    let alphabet = [
        "a", "b", " ", "\n", "[", "]", "(", ")", "@", "\\", ":", "é", "山", "[@", "\\[@",
    ];
    for _ in 0..3000 {
        let mut text = || {
            let count = next(8);
            (0..count)
                .map(|_| alphabet[usize::try_from(next(15)).unwrap()])
                .collect::<String>()
        };
        let mut value = TokenText::new();
        for _ in 0..3 {
            value.push_text(&text());
            value.push_token(Token::new("skill-run", text(), text()));
        }
        value.push_text(&text());
        assert_eq!(TokenText::decode(&value.encode()), value, "{value:?}");
    }
}

#[test]
fn a_hostile_paste_is_read_in_one_pass() {
    for text in ["[@", "[@a](", "[@a](b:"] {
        let text = text.repeat(50_000);
        assert_eq!(TokenText::decode(&text), text.as_str().into());
    }
    let slashes = TokenText::from(format!("{}x[@", "\\".repeat(200_000)).as_str());
    assert_eq!(TokenText::decode(&slashes.encode()), slashes);
}

fn caret(at: usize) -> Input<'static> {
    Input::Select(Selection::caret(at))
}

fn select(anchor: usize, head: usize) -> Input<'static> {
    Input::Select(Selection { anchor, head })
}

/// Runs inputs one after another, without a pause between them.
fn run(editor: &mut TokenEditor, inputs: impl IntoIterator<Item = Input<'static>>) {
    for input in inputs {
        editor.on(input, Ms(0));
    }
}

fn editor(text: &str, tokens: &[Token]) -> TokenEditor {
    TokenEditor::new(value(text, tokens))
}

fn labels(tokens: &[Token]) -> Vec<&str> {
    tokens.iter().map(|token| token.label.as_str()).collect()
}

#[test]
fn backspace_removes_one_token_as_a_step_of_its_own() {
    let mut editor = editor("hi $", &[alice()]);
    let end = 3 + TOKEN;
    let change = editor.on(Input::Delete { to: end - 1 }, Ms(0)).unwrap();
    assert_eq!(change.edit.range, 3..end);
    assert_eq!(labels(&change.removed), ["@Alice"]);
    editor.on(Input::Delete { to: 2 }, Ms(1));
    assert_eq!(editor.value().text(), "hi");
    editor.on(Input::Undo, Ms(2));
    assert_eq!(editor.value().label(), "hi ");
    let change = editor.on(Input::Undo, Ms(3)).unwrap();
    assert_eq!(labels(&change.added), ["@Alice"]);
    assert_eq!(editor.selection(), Selection::caret(end));
}

#[test]
fn a_cautious_backspace_selects_the_token_first() {
    let mut editor = editor("$", &[alice()]).deletion(Deletion::SelectFirst);
    assert_eq!(editor.on(Input::Delete { to: 0 }, Ms(0)), None);
    assert_eq!(editor.selection().range(), 0..TOKEN);
    assert!(editor.on(Input::Delete { to: 0 }, Ms(0)).is_some());
    assert!(editor.value().is_empty());
}

#[test]
fn typing_undoes_word_by_word_and_restores_the_caret() {
    let mut editor = TokenEditor::new("");
    for text in ["o", "n", "e", " ", "t", "w"] {
        editor.on(Input::Type(text), Ms(0));
    }
    run(&mut editor, [caret(0), Input::Type("x")]);
    let mut seen = vec![];
    while editor.on(Input::Undo, Ms(0)).is_some() {
        seen.push((editor.value().text().to_owned(), editor.selection().head));
    }
    let expected = [("one tw", 0), ("one ", 4), ("", 0)];
    assert_eq!(seen, expected.map(|(text, at)| (text.to_owned(), at)));
    editor.on(Input::Redo, Ms(0));
    assert_eq!(editor.value().text(), "one ");
    assert!(editor.can_redo());
}

#[test]
fn a_copied_token_pastes_as_another_one() {
    let mut editor = editor("$ x", &[alice()]);
    run(&mut editor, [select(0, 1)]);
    assert_eq!(
        editor.selection().range(),
        0..0,
        "an end inside a token snaps back"
    );
    run(&mut editor, [select(0, TOKEN)]);
    let copied = editor.selected().unwrap();
    assert_eq!(copied.label(), "@Alice");
    run(
        &mut editor,
        [
            caret(TOKEN),
            Input::Paste(TokenText::decode(&copied.encode())),
        ],
    );
    assert_eq!(editor.value().label(), "@Alice@Alice x");
    let ids: Vec<_> = editor
        .value()
        .tokens()
        .map(|(_, token)| token.id())
        .collect();
    assert_ne!(ids[0], ids[1]);
    assert!(!ids.contains(&0));
    assert_eq!(editor.on(Input::Paste(TokenText::new()), Ms(0)), None);
}

#[test]
fn cutting_removes_the_selection() {
    let mut editor = editor("a$b", &[alice()]);
    run(&mut editor, [select(1 + TOKEN, 1)]);
    let change = editor.on(Input::Cut, Ms(0)).unwrap();
    assert_eq!(change.reason, Reason::Cut);
    assert_eq!((editor.value().text(), editor.caret()), ("ab", Some(1)));
    assert_eq!(editor.on(Input::Cut, Ms(0)), None);
}

#[test]
fn dragging_a_token_keeps_its_identity() {
    let mut editor = editor("one $ two", &[alice()]);
    let id = editor.value().token_at(4).unwrap().id();
    run(&mut editor, [select(4, 4 + TOKEN)]);
    assert_eq!(editor.on(Input::Move { to: 4 }, Ms(0)), None);
    let end = editor.value().text().len();
    let change = editor.on(Input::Move { to: end }, Ms(0)).unwrap();
    assert_eq!(editor.value().label(), "one  two@Alice");
    assert_eq!(editor.value().range_of(id), Some(8..8 + TOKEN));
    assert!(change.added.is_empty() && change.removed.is_empty());
    run(&mut editor, [select(8, 8 + TOKEN), Input::Move { to: 0 }]);
    assert_eq!(editor.value().label(), "@Aliceone  two");
    assert_eq!(editor.caret(), Some(TOKEN));
}

#[test]
fn a_menu_choice_ends_after_exactly_one_space() {
    for (after, expected, caret) in [
        ("", "@Alice ", TOKEN + 1),
        (" bye", "@Alice bye", TOKEN + 1),
        (".", "@Alice .", TOKEN + 1),
        ("\nbye", "@Alice\nbye", TOKEN),
    ] {
        let mut editor = TokenEditor::new(format!("@al{after}").as_str());
        let token = alice();
        let change = editor.on(Input::Insert { range: 0..3, token }, Ms(0));
        assert_eq!(labels(&change.unwrap().added), ["@Alice"]);
        assert_eq!(editor.value().label(), expected);
        assert_eq!(editor.caret(), Some(caret));
    }
}

#[test]
fn a_trigger_reads_the_same_offsets() {
    let mut mentions = Trigger::new([Rule::new("@")]);
    let mut editor = editor("$", &[file()]);
    for text in ["@", "a", "l"] {
        let change = editor.on(Input::Type(text), Ms(0)).unwrap();
        let text = editor.value().text();
        mentions.edited(&change.edit, text, editor.caret(), change.reason.by_user());
    }
    assert_eq!(mentions.active().unwrap().query, "al");
    let range = mentions.take().unwrap().range;
    let token = alice();
    let change = editor.on(Input::Insert { range, token }, Ms(0)).unwrap();
    let text = editor.value().text();
    mentions.edited(&change.edit, text, editor.caret(), change.reason.by_user());
    assert_eq!(editor.value().label(), "a.ts@Alice ");
    assert_eq!(mentions.active(), None);

    let change = editor.on(Input::Undo, Ms(0)).unwrap();
    let text = editor.value().text();
    mentions.edited(&change.edit, text, editor.caret(), change.reason.by_user());
    assert_eq!(editor.value().label(), "a.ts@al");
    assert_eq!(mentions.active(), None, "undo opens nothing");
}

fn compose(text: &'static str) -> Input<'static> {
    Input::Compose {
        range: None,
        text,
        selected: None,
    }
}

#[test]
fn a_composition_is_one_step_once_it_ends() {
    let mut editor = editor("a$", &[alice()]);
    run(
        &mut editor,
        [select(1, 1 + TOKEN), compose("に"), compose("にほ")],
    );
    assert_eq!(editor.value().text(), "aにほ");
    assert_eq!(editor.composing(), Some(1..7));
    assert_eq!(editor.caret(), None);
    assert_eq!(editor.on(Input::Undo, Ms(0)), None);
    let change = editor.on(Input::Type("日本"), Ms(0)).unwrap();
    assert_eq!(change.edit.range, 1..1 + TOKEN);
    assert_eq!(labels(&change.removed), ["@Alice"]);
    assert_eq!((editor.value().text(), editor.composing()), ("a日本", None));
    editor.on(Input::Undo, Ms(0));
    assert_eq!(editor.value().label(), "a@Alice");
    assert_eq!(editor.selection().range(), 1..1 + TOKEN);
}

#[test]
fn a_composition_can_be_kept_or_dropped() {
    let mut editor = TokenEditor::new("a");
    run(&mut editor, [compose("に")]);
    assert_eq!(editor.on(Input::Cancel, Ms(0)), None);
    assert_eq!((editor.value().text(), editor.caret()), ("a", Some(1)));
    run(&mut editor, [compose("に")]);
    assert!(editor.on(Input::Commit, Ms(0)).is_some());
    assert_eq!(editor.value().text(), "aに");
}

#[test]
fn a_refused_edit_changes_nothing() {
    let mut editor = editor("$", &[alice()]);
    run(&mut editor, [Input::Type("x")]);
    let before = editor.clone();
    for input in [
        Input::Delete { to: 0 },
        Input::Undo,
        Input::Paste("y".into()),
    ] {
        assert_eq!(editor.on_if(input, Ms(0), |_, _| false), None);
        assert_eq!(editor.value(), before.value());
        assert_eq!(editor.selection(), before.selection());
        assert!(editor.can_undo() && !editor.can_redo());
    }
    run(&mut editor, [compose("に")]);
    editor.on_if(Input::Commit, Ms(0), |_, _| false);
    assert_eq!(editor.value(), before.value());
}

#[test]
fn a_value_from_outside_is_a_step_and_the_same_value_is_not() {
    let mut editor = editor("Plan $", &[alice()]);
    run(&mut editor, [caret(2)]);
    assert_eq!(editor.set(value("Plan $", &[alice()])), None);
    assert_eq!(editor.caret(), Some(2));
    let change = editor.set("Later").unwrap();
    assert_eq!(labels(&change.removed), ["@Alice"]);
    assert_eq!(editor.caret(), Some(5));
    editor.on(Input::Undo, Ms(0));
    assert_eq!(editor.value().label(), "Plan @Alice");
}

#[test]
fn a_file_that_finishes_loading_is_finished_in_the_history_too() {
    let mut editor = editor("$", &[Token::new("file", "", "Loading")]);
    let id = editor.value().token_at(0).unwrap().id();
    run(&mut editor, [Input::Delete { to: 0 }]);
    assert!(!editor.update(id, |token| *token = file()));
    editor.on(Input::Undo, Ms(0));
    let token = editor.value().token_at(0).unwrap();
    assert_eq!((token, token.id()), (&file(), id));
}

#[test]
fn a_file_that_fails_to_load_is_gone_for_good() {
    let mut editor = TokenEditor::new("see ");
    let token = file();
    run(
        &mut editor,
        [Input::Insert { range: 4..4, token }, Input::Type("now")],
    );
    let id = editor.value().token_at(4).unwrap().id();
    run(&mut editor, [compose("に")]);
    assert!(editor.forget(id));
    assert!(!editor.forget(id));
    assert_eq!(editor.value().text(), "see  nowに");
    run(&mut editor, [Input::Commit]);
    assert_eq!(editor.value().text(), "see  nowに");
    assert_eq!(editor.caret(), Some(11));
    let mut seen = vec![];
    while editor.on(Input::Undo, Ms(0)).is_some() {
        seen.push(editor.value().text().to_owned());
    }
    assert_eq!(seen, ["see  now", "see  ", "see "]);
}

#[test]
fn random_edits_keep_every_token_on_its_object_and_undo_to_the_start() {
    let mut seed = 11_u64;
    let mut next = |below: usize| {
        seed = (seed * 1_103_515_245 + 12_345) % (1 << 31);
        usize::try_from(seed >> 8).unwrap() % below
    };
    for _ in 0..200 {
        let start = value("é $ b$", &[alice(), file()]);
        let mut editor = TokenEditor::new(start.clone());
        for _ in 0..30 {
            let (a, b) = (next(20), next(20));
            let input = match next(12) {
                0 | 1 => select(a, b),
                2 => Input::Type("山 "),
                3 => Input::Delete { to: a },
                4 => Input::Paste(value("x$", &[alice()])),
                5 => Input::Cut,
                6 => Input::Move { to: a },
                7 => Input::Undo,
                8 => Input::Redo,
                9 => Input::Insert {
                    range: a..b,
                    token: file(),
                },
                10 => compose("に"),
                _ => Input::Commit,
            };
            let before = editor.value().text().to_owned();
            let composing = editor.composing().is_some();
            let change = editor.on(input, Ms(0));
            let text = editor.value().text();
            assert_eq!(text.matches(OBJECT).count(), editor.value().tokens.len());
            let range = editor.selection().range();
            assert!(text.get(range).is_some());
            if let (Some(change), false) = (change, composing) {
                let mut replayed = before;
                assert!(change.edit.apply(&mut replayed));
                assert_eq!(replayed, text);
            }
        }
        editor.on(Input::Cancel, Ms(0));
        while editor.on(Input::Undo, Ms(0)).is_some() {}
        assert_eq!(editor.value(), &start);
    }
}
