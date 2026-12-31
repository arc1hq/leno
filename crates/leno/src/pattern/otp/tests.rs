use super::{Act, Code, Kind, Move};

fn code(value: &str, kind: Kind) -> Code {
    let mut code = Code::new(6, kind);
    code.set(value);
    code
}

#[test]
fn each_act_edits_the_code_and_moves_focus() {
    let n = Kind::Numeric;
    let cases: [(&str, Kind, usize, Act, &str, usize); 33] = [
        ("", n, 0, Act::Type("4"), "4", 1),
        ("12", n, 2, Act::Type("3"), "123", 3),
        ("123", n, 1, Act::Type("9"), "193", 2),
        ("123", n, 1, Act::Type("2"), "123", 2),
        ("12345", n, 5, Act::Type("6"), "123456", 5),
        ("123456", n, 5, Act::Type("0"), "123450", 5),
        ("12", n, 2, Act::Type("a"), "12", 2),
        ("12", n, 2, Act::Type(" "), "12", 2),
        ("12", n, 5, Act::Type("3"), "123", 3),
        ("", Kind::Alpha, 0, Act::Type("7"), "", 0),
        ("ab", Kind::Alphanumeric, 2, Act::Type("7"), "ab7", 3),
        ("", n, 0, Act::Paste("123456"), "123456", 5),
        ("", n, 0, Act::Paste(" 123 456 "), "123456", 5),
        ("", n, 0, Act::Paste("123-456"), "123456", 5),
        ("", n, 0, Act::Paste("1234567890"), "123456", 5),
        ("98", n, 1, Act::Paste("765"), "9765", 4),
        ("9812", n, 1, Act::Paste("7"), "9712", 2),
        ("98", n, 1, Act::Paste("code"), "98", 1),
        ("123456", n, 3, Act::Paste("999"), "123999", 5),
        ("123", n, 1, Act::Edited(""), "13", 1),
        ("123456", n, 2, Act::Edited("99"), "129956", 4),
        ("123", n, 1, Act::Edited("x"), "123", 1),
        ("123", n, 3, Act::Erase, "12", 2),
        ("123456", n, 2, Act::Erase, "12456", 1),
        ("123", n, 0, Act::Erase, "23", 0),
        ("", n, 0, Act::Erase, "", 0),
        ("123456", n, 3, Act::EraseAll, "", 0),
        ("123", n, 1, Act::Delete, "13", 1),
        ("123", n, 3, Act::Delete, "123", 3),
        ("123", n, 2, Act::Move(Move::Back), "123", 1),
        ("12", n, 2, Act::Move(Move::Forward), "12", 2),
        ("12", n, 0, Act::Move(Move::End), "12", 2),
        ("123456", n, 4, Act::Move(Move::First), "123456", 0),
    ];
    for (value, kind, index, step, want, focus) in cases {
        let mut c = code(value, kind);
        let outcome = c.apply(index, step);
        assert_eq!(
            (c.value().as_str(), outcome.focus),
            (want, focus),
            "{value:?} at {index} {step:?}"
        );
    }
}

#[test]
fn complete_and_refused_follow_how_the_value_changed() {
    let cases: [(&str, usize, Act, bool, bool); 8] = [
        ("12345", 5, Act::Type("6"), true, false),
        ("123456", 5, Act::Type("0"), false, false),
        ("123456", 2, Act::Type("3"), false, false),
        ("", 0, Act::Paste("123456"), true, false),
        ("123456", 0, Act::Paste("123456"), true, false),
        ("123456", 0, Act::Paste("abc"), false, true),
        ("", 0, Act::Paste(" 12 "), false, false),
        ("1234", 4, Act::Paste("567"), true, true),
    ];
    for (value, index, step, complete, refused) in cases {
        let mut c = code(value, Kind::Numeric);
        let outcome = c.apply(index, step);
        assert_eq!(
            (outcome.complete, outcome.refused),
            (complete, refused),
            "{value:?} at {index} {step:?}"
        );
    }
}

#[test]
fn full_paste_replaces_the_code_from_any_slot() {
    let mut code = code("98", Kind::Numeric);
    let outcome = code.apply(1, Act::Paste("123456"));
    assert_eq!(code.value(), "123456");
    assert!(outcome.complete);
    assert!(!outcome.refused);
}
