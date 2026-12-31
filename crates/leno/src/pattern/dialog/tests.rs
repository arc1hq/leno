use super::{Kind, Part, Press, Rules};
use crate::{Modal, Reason};

const ON_BACKDROP: Press = Press {
    primary: true,
    began: Part::Backdrop,
    ended: Part::Backdrop,
};

fn press(began: Part, ended: Part) -> Press {
    Press {
        began,
        ended,
        ..ON_BACKDROP
    }
}

#[test]
fn only_a_whole_primary_press_on_the_top_dialogs_backdrop_closes_it() {
    let dialog = Rules::dialog();
    let closes = Some(Reason::OutsidePress);
    assert_eq!(dialog.backdrop_press(ON_BACKDROP, true), closes);
    let secondary = Press {
        primary: false,
        ..ON_BACKDROP
    };
    assert_eq!(dialog.backdrop_press(secondary, true), None);
    let dragged_out = press(Part::Popup, Part::Backdrop);
    assert_eq!(dialog.backdrop_press(dragged_out, true), None);
    let dragged_in = press(Part::Backdrop, Part::Popup);
    assert_eq!(dialog.backdrop_press(dragged_in, true), None);
    let left = press(Part::Backdrop, Part::Elsewhere);
    assert_eq!(dialog.backdrop_press(left, true), None);
    assert_eq!(dialog.backdrop_press(ON_BACKDROP, false), None, "nested");
    assert_eq!(Rules::alert().backdrop_press(ON_BACKDROP, true), None);
    let held = Rules {
        pointer_dismissal: false,
        ..dialog
    };
    assert_eq!(held.backdrop_press(ON_BACKDROP, true), None);
    let alert = Rules {
        kind: Kind::Alert,
        modal: Modal::Off,
        pointer_dismissal: true,
    };
    assert_eq!(alert.backdrop_press(ON_BACKDROP, true), None);
}
