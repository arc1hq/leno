use super::{Line, Place, places};

fn shape(headings: &[Option<&str>], pending: bool) -> Vec<(bool, Line)> {
    let places = places(headings.iter().copied(), pending);
    let pair = |Place { heading, line }| (heading, line);
    places.into_iter().map(pair).collect()
}

#[test]
fn a_line_joins_events_up_to_the_last() {
    use Line::{None as End, Pending, Solid};
    let plain = [None; 3];
    assert_eq!(
        shape(&plain, false),
        [(false, Solid), (false, Solid), (false, End)]
    );
    assert_eq!(
        shape(&plain, true),
        [(false, Solid), (false, Pending), (false, End)]
    );
    assert_eq!(shape(&plain[..1], true), [(false, End)]);
    assert_eq!(shape(&[], true), []);
}

#[test]
fn a_heading_shows_once_and_ends_the_line_before_it() {
    use Line::{None as End, Pending, Solid};
    let days = [Some("Mon"), Some("Mon"), Some("Tue"), None];
    assert_eq!(
        shape(&days, true),
        [(true, Solid), (false, End), (true, Pending), (false, End)]
    );
    let again = [Some("Mon"), Some("Tue"), Some("Mon")];
    assert_eq!(shape(&again, true), [(true, End); 3]);
}
