use super::*;

fn mention() -> Rule {
    Rule::new("@")
}

fn seen(text: &str, rules: &[Rule]) -> Option<(usize, String)> {
    find(text, text.len(), rules).map(|found| (found.range.start, found.query))
}

fn hit(start: usize, query: &str) -> (usize, String) {
    (start, query.to_owned())
}

#[test]
fn a_word_trigger_matches_up_to_the_caret() {
    for (text, start, query) in [
        ("@", 0, ""),
        ("@al", 0, "al"),
        ("hi @al", 3, "al"),
        ("hi @José", 3, "José"),
        ("hi @Jose\u{301}", 3, "Jose\u{301}"),
        ("hi @山田", 3, "山田"),
        ("@विष्णु", 0, "विष्णु"),
        ("(@al", 1, "al"),
        ("[@al", 1, "al"),
        ("\"@al", 1, "al"),
        ("“@al", 3, "al"),
        ("\u{fffc}@al", 3, "al"),
        ("line\n@al", 5, "al"),
        ("a.b-c_d @x.y-z_w", 8, "x.y-z_w"),
        ("@ann @bo", 5, "bo"),
    ] {
        assert_eq!(
            seen(text, &[mention()]),
            Some(hit(start, query)),
            "{text:?}"
        );
    }
    for text in [
        "mail@al",
        "@ al",
        "@al ",
        "@al\n",
        "@a!b",
        "@أحمد،",
        "@al\u{fffc}b",
        "hello",
        "",
    ] {
        assert_eq!(seen(text, &[mention()]), None, "{text:?}");
    }
}

#[test]
fn a_full_width_trigger_matches_with_its_own_length() {
    assert_eq!(seen("＠al", &[mention()]), Some(hit(0, "al")));
    let found = find("x ／m", 6, &[Rule::new("/")]).unwrap();
    assert_eq!((found.range, found.query.as_str()), (2..6, "m"));
}

#[test]
fn boundaries_limit_where_a_trigger_stands() {
    let at = |boundary| [Rule::new("/").boundary(boundary)];
    assert_eq!(seen("/mod", &at(Boundary::Start)), Some(hit(0, "mod")));
    assert_eq!(seen(" /mod", &at(Boundary::Start)), None);
    assert_eq!(seen("one\n/x", &at(Boundary::Line)), Some(hit(4, "x")));
    assert_eq!(seen("one /x", &at(Boundary::Line)), None);
    assert_eq!(seen("mail/al", &at(Boundary::Anywhere)), Some(hit(4, "al")));
}

#[test]
fn words_allow_spaces_up_to_a_count() {
    let words = |count| [mention().words(count)];
    assert_eq!(
        seen("@next wed", &words(usize::MAX)),
        Some(hit(0, "next wed"))
    );
    assert_eq!(seen("@next ", &words(usize::MAX)), Some(hit(0, "next ")));
    assert_eq!(seen("@a  b", &words(usize::MAX)), None);
    assert_eq!(seen("@a b ", &words(2)), Some(hit(0, "a b ")));
    assert_eq!(seen("@a b c", &words(2)), None);
}

#[test]
fn triggers_can_have_several_characters_and_their_own_queries() {
    assert_eq!(seen("see [[Page", &[Rule::new("[[")]), Some(hit(4, "Page")));
    let both = [Rule::new("#"), Rule::new("##")];
    assert_eq!(find("##a", 3, &both).map(|found| found.rule), Some(1));
    let letters = Rule::new("-").accepts(|c| c.is_ascii_lowercase());
    assert_eq!(
        seen("x -a", std::slice::from_ref(&letters)),
        Some(hit(2, "a"))
    );
    assert_eq!(seen("x -1", &[letters]), None);
    let short = [mention().max_chars(3)];
    assert_eq!(seen("@abc", &short), Some(hit(0, "abc")));
    assert_eq!(seen("@äöüß", &short), None);
    assert_eq!(seen("@", &[Rule::new("")]), None);
}

#[test]
fn a_caret_off_a_character_boundary_finds_nothing() {
    assert_eq!(find("@é", 2, &[mention()]), None);
    assert_eq!(find("@", 9, &[mention()]), None);
}

#[test]
fn a_button_types_a_space_only_where_the_trigger_needs_one() {
    let rules = [
        mention(),
        Rule::new("/").boundary(Boundary::Start),
        Rule::new("#").boundary(Boundary::Anywhere),
    ];
    let typed = |text: &str, rule| insertion(text, text.len(), &rules, rule);
    for text in ["", "Ask about pricing ", "line\n", "("] {
        assert_eq!(typed(text, 0).as_deref(), Some("@"), "{text:?}");
    }
    assert_eq!(typed("Ask about pricing", 0).as_deref(), Some(" @"));
    assert_eq!(typed("hi", 1), None);
    assert_eq!(typed("hi", 2).as_deref(), Some("#"));
    assert_eq!(typed("hi", 3), None);
}

#[test]
fn the_smallest_edit_keeps_character_boundaries() {
    for (before, after, range, text) in [
        ("abc", "abXc", 2..2, "X"),
        ("abc", "ac", 1..2, ""),
        ("aa", "aaa", 2..2, "a"),
        ("é", "è", 0..2, "è"),
        ("same", "same", 4..4, ""),
    ] {
        let edit = Edit::between(before, after);
        let mut text_now = before.to_owned();
        assert!(edit.apply(&mut text_now));
        assert_eq!(text_now, after);
        assert_eq!((edit.range, edit.text.as_str()), (range, text));
    }
    let misfit = Edit {
        range: 1..2,
        text: String::new(),
    };
    assert!(!misfit.apply(&mut "é".to_owned()));
}

/// A plain text field with a trigger beside it.
struct Field {
    text: String,
    caret: usize,
    trigger: Trigger,
}

impl Field {
    fn new(text: &str, rules: impl Into<Vec<Rule>>) -> Self {
        Self {
            text: text.to_owned(),
            caret: text.len(),
            trigger: Trigger::new(rules),
        }
    }

    fn edit(&mut self, range: Range<usize>, text: &str, by_user: bool) -> bool {
        let edit = Edit {
            range,
            text: text.to_owned(),
        };
        assert!(edit.apply(&mut self.text));
        self.caret = edit.end();
        self.trigger
            .edited(&edit, &self.text, Some(self.caret), by_user)
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.edit(self.caret..self.caret, c.encode_utf8(&mut [0; 4]), true);
        }
    }

    fn backspace(&mut self) {
        self.edit(self.caret - 1..self.caret, "", true);
    }

    fn go(&mut self, caret: usize) -> bool {
        self.caret = caret;
        self.trigger.moved(&self.text, Some(caret))
    }

    fn query(&self) -> Option<&str> {
        self.trigger.active().map(|found| found.query.as_str())
    }
}

#[test]
fn typing_opens_a_match_and_backspace_returns_to_it() {
    let mut field = Field::new("hi ", [mention()]);
    field.type_text("@al");
    assert_eq!(field.query(), Some("al"));
    field.type_text("!");
    assert_eq!(field.query(), None);
    field.backspace();
    assert_eq!(field.query(), Some("al"));
}

#[test]
fn only_the_user_opens_a_match_and_edits_elsewhere_move_an_open_one() {
    let mut field = Field::new("", [mention()]);
    field.edit(0..0, "@al", false);
    assert_eq!(field.query(), None);
    field.type_text("i");
    assert_eq!(field.query(), Some("ali"));

    let edit = Edit {
        range: 0..0,
        text: "hey ".to_owned(),
    };
    edit.apply(&mut field.text);
    assert!(field.trigger.edited(&edit, &field.text, Some(8), false));
    assert_eq!(field.trigger.active().unwrap().range, 4..8);
}

#[test]
fn a_caret_that_enters_a_match_does_not_open_it_and_one_that_leaves_closes_it() {
    let mut field = Field::new("hi @al", [mention()]);
    assert!(!field.go(5));
    field.go(6);
    field.type_text("i");
    assert!(field.go(5));
    assert_eq!(field.query(), Some("a"));
    assert!(field.go(2));
    assert_eq!(field.query(), None);

    field.go(7);
    field.type_text("x");
    assert!(field.trigger.moved(&field.text, None));
    assert_eq!(field.query(), None);
}

#[test]
fn a_dismissed_match_stays_closed_until_its_trigger_is_typed_again() {
    let mut field = Field::new("hi @al", [mention()]);
    field.type_text("i");
    assert!(field.trigger.dismiss());
    field.type_text("ce");
    assert_eq!(field.query(), None);
    field.edit(0..0, "oh ", true);
    field.go(field.text.len());
    field.type_text("s");
    assert_eq!(field.query(), None);

    let trigger = field.text.find('@').unwrap();
    field.edit(trigger..field.text.len(), "", true);
    field.type_text("@b");
    assert_eq!(field.query(), Some("b"));
}

#[test]
fn a_shortcut_opens_a_dismissed_match() {
    let mut field = Field::new("", [mention()]);
    field.type_text("@a");
    field.trigger.dismiss();
    assert!(field.trigger.open("@a", 2));
    field.type_text("b");
    assert_eq!(field.query(), Some("ab"));
    assert!(!field.trigger.open("plain", 5));
}

#[test]
fn a_choice_replaces_the_match_and_ends_with_one_space() {
    for (after, expected) in [
        ("", "hi @Ada "),
        (" bye", "hi @Ada bye"),
        (".", "hi @Ada ."),
    ] {
        let mut field = Field::new("hi ", [mention()]);
        field.type_text("@a");
        field.text.push_str(after);
        let edit = field.trigger.choose(&field.text, "@Ada").unwrap();
        field.edit(edit.range, &edit.text, false);
        assert_eq!(field.text, expected);
        assert_eq!(field.caret, "hi @Ada ".len());
        assert_eq!(field.query(), None);
    }
}

#[test]
fn typing_on_after_a_choice_with_spaces_does_not_open_it_again() {
    let mut field = Field::new("", [mention().words(4)]);
    field.type_text("@a");
    let edit = field.trigger.choose(&field.text, "@Ada Byron").unwrap();
    field.edit(edit.range, &edit.text, false);
    field.type_text("is");
    assert_eq!(
        (field.text.as_str(), field.query()),
        ("@Ada Byron is", None)
    );

    field.edit(0..field.text.len(), "", true);
    field.type_text("@b");
    assert_eq!(field.query(), Some("b"));
}

#[test]
fn random_edits_keep_every_dismissed_trigger_on_its_text() {
    let mut seed = 7_u64;
    let mut next = |below: usize| {
        seed = (seed * 1_103_515_245 + 12_345) % (1 << 31);
        usize::try_from(seed).unwrap() % below
    };
    for _ in 0..500 {
        let mut field = Field::new("abcde ", [mention()]);
        field.type_text("@xyz");
        field.trigger.dismiss();
        for _ in 0..10 {
            let start = next(field.text.len() + 1);
            let end = (start + next(4)).min(field.text.len());
            field.edit(start..end, &"q ".repeat(next(3)), true);
            for place in &field.trigger.dismissed {
                assert_eq!(&field.text[place.trigger.clone()], "@");
            }
        }
    }
}

#[test]
fn the_caret_places_an_edit_among_repeated_characters() {
    let edit = |range, text: &str| Edit {
        range,
        text: text.to_owned(),
    };
    assert_eq!(Edit::ending_at("@bbb", "@bbbb", 2), edit(1..1, "b"));
    assert_eq!(Edit::between("@bbb", "@bbbb"), edit(4..4, "b"));
    assert_eq!(Edit::ending_at("aaa", "aa", 1), edit(1..2, ""));
    assert_eq!(Edit::ending_at("one two", "one 2", 5), edit(4..7, "2"));
    // A caret that the edit did not leave behind.
    assert_eq!(Edit::ending_at("ab", "xab", 3), edit(0..0, "x"));
    assert_eq!(Edit::ending_at("ab", "ab", 9), edit(2..2, ""));
}

#[test]
fn typing_before_the_same_character_opens_a_match() {
    let (before, text) = ("say @ bbb", "say @b bbb");
    let mut trigger = Trigger::new([mention()]);
    trigger.edited(&Edit::ending_at(before, text, 6), text, Some(6), true);
    assert_eq!(
        trigger.active().map(|found| found.range.clone()),
        Some(4..6)
    );
}

#[test]
fn a_picked_name_that_the_app_writes_does_not_open_again() {
    let mut trigger = Trigger::new([mention().words(3)]);
    let mut text = "@ad".to_owned();
    trigger.edited(&Edit::between("", &text), &text, Some(3), true);
    let found = trigger.pick().unwrap();
    let edit = found.insert(&text, "@Ada");
    edit.apply(&mut text);
    trigger.edited(&edit, &text, Some(edit.end()), false);
    let before = text.clone();
    text.push('x');
    let typed = Edit::between(&before, &text);
    assert!(!trigger.edited(&typed, &text, Some(text.len()), true));
}
