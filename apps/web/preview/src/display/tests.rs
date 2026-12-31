use crate::{runtime, samples};
use rune::Key;

#[test]
fn the_city_list_scrolls_to_its_last_row() {
    let mut rt = runtime("scroll-area");
    rt.frame(0.1);
    rt.frame(0.1);
    rt.key(Key::Tab.into());
    rt.frame(0.);
    assert_eq!(rt.presented_focus_key(), Some("cities"));
    rt.key(Key::End.into());
    for _ in 0..60 {
        rt.frame(1. / 60.);
    }
    let [_, y, _, h] = rt.presented("cities").unwrap().0;
    let last = samples::CITIES[samples::CITIES.len() - 1];
    let elements = rt.elements();
    let row = elements.iter().find(|e| e.text.as_deref() == Some(last));
    let [_, top, _, height] = row.unwrap().rect;
    assert!(y <= top && top + height <= y + h, "{top} in {y} + {h}");
}
