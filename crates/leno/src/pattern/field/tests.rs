use super::{Check, Field, Form, Input, Mode, Shown, Submit};

type Case = (
    &'static str,
    Mode,
    Vec<Input<&'static str>>,
    Option<&'static str>,
);

fn email(value: &str) -> Check<&'static str> {
    if value.is_empty() {
        Check::Missing
    } else if value.contains('@') {
        Check::Ok
    } else {
        Check::Bad("bad")
    }
}

fn edit(value: &str) -> Input<&'static str> {
    Input::Edit {
        value: value.to_owned(),
        check: email(value),
    }
}

fn shown(field: &Field<&'static str>) -> Option<&'static str> {
    field.shown().map(|shown| match shown {
        Shown::Missing => "missing",
        Shown::Bad(error) => error,
    })
}

#[test]
fn when_each_mode_shows_and_hides_an_error() {
    let cases: [Case; 11] = [
        (
            "an empty required field tabbed through stays quiet",
            Mode::Blur,
            vec![Input::Blur],
            None,
        ),
        (
            "edited back to empty, blur shows missing",
            Mode::Blur,
            vec![edit("a"), edit(""), Input::Blur],
            Some("missing"),
        ),
        (
            "a bad value shows on blur",
            Mode::Blur,
            vec![edit("ann"), Input::Blur],
            Some("bad"),
        ),
        (
            "an edit hides it while not empty, even still bad",
            Mode::Blur,
            vec![edit("ann"), Input::Blur, edit("anna")],
            None,
        ),
        (
            "an edit that empties it shows missing at once",
            Mode::Blur,
            vec![edit("ann"), Input::Blur, edit("")],
            Some("missing"),
        ),
        (
            "submit mode says nothing on blur",
            Mode::Submit,
            vec![edit("ann"), Input::Blur],
            None,
        ),
        (
            "submit shows an untouched required field",
            Mode::Submit,
            vec![Input::Submit],
            Some("missing"),
        ),
        (
            "after a submit every edit checks again",
            Mode::Submit,
            vec![Input::Submit, edit("ann")],
            Some("bad"),
        ),
        (
            "Enter checks in any mode",
            Mode::Submit,
            vec![edit("ann"), Input::Enter],
            Some("bad"),
        ),
        (
            "change mode checks each edit",
            Mode::Change,
            vec![edit("ann")],
            Some("bad"),
        ),
        (
            "an edit clears the server's error",
            Mode::Submit,
            vec![
                edit("ann@example.com"),
                Input::Server(Some("taken")),
                edit("ann@example.org"),
            ],
            None,
        ),
    ];
    for (name, mode, inputs, want) in cases {
        let mut field = Field::new("", email("")).mode(mode);
        for input in inputs {
            field.on(input);
        }
        assert_eq!(shown(&field), want, "{name}");
    }
}

#[test]
fn submit_focuses_the_first_invalid_field_in_order_skipping_disabled_ones() {
    let mut form = Form::new()
        .with("name", Field::new("", email("")))
        .with("email", Field::new("", email("")))
        .with("work", Field::new("", email("")));
    if let Some(name) = form.get_mut(&"name") {
        name.set_disabled(true);
    }
    form.on(&"work", edit("ann"));
    assert_eq!(
        form.submit(),
        Submit {
            go: false,
            focus: Some("email")
        }
    );
    form.on(&"email", edit("ann@example.com"));
    form.on(&"work", edit("ann@example.org"));
    assert_eq!(
        form.submit(),
        Submit {
            go: true,
            focus: None
        }
    );
    assert_eq!(form.server([("work", "taken")]), Some("work"));
    assert!(!form.submit().go, "a server error blocks until edited");
}
