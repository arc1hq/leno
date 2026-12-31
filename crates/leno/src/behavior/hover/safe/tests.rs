use super::{holds, toward, trough};
use crate::Side;

const TRIGGER: [f32; 4] = [100.0, 100.0, 80.0, 24.0];
const POPUP: [f32; 4] = [60.0, 132.0, 240.0, 160.0];
const SUBMENU: [f32; 4] = [184.0, 2.0, 256.0, 300.0];

#[test]
fn the_safe_areas_cover_the_way_to_the_popup_and_nothing_beside_it() {
    let cases: [(&str, bool, bool); 6] = [
        (
            "the gap under the trigger",
            trough(Side::Bottom, TRIGGER, POPUP, [140.0, 128.0]),
            true,
        ),
        (
            "beside the gap",
            trough(Side::Bottom, TRIGGER, POPUP, [190.0, 128.0]),
            false,
        ),
        (
            "inside the triangle",
            toward(Side::Bottom, [140.0, 124.0], [120.0, 130.0], POPUP),
            true,
        ),
        (
            "outside the triangle",
            toward(Side::Bottom, [140.0, 124.0], [40.0, 126.0], POPUP),
            false,
        ),
        (
            "toward the submenu",
            holds([100.0, 16.0], [140.0, 40.0], SUBMENU),
            true,
        ),
        (
            "below the submenu's triangle",
            holds([100.0, 16.0], [100.0, 45.0], SUBMENU),
            false,
        ),
    ];
    for (name, got, expected) in cases {
        assert_eq!(got, expected, "{name}");
    }
}
