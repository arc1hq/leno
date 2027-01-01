use super::super::{Gallery, samples, uploads::Stage};
use super::chats::{choose, wait};
use super::{click, configure};
use gpui::{TestAppContext, VisualTestContext};

#[gpui::test]
fn photos_upload_again_and_are_removed(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("file-input", window, cx));
    cx.simulate_resize(gpui::size(gpui::px(640.), gpui::px(408.)));
    configure(&view, cx, "file-input", false);
    click(cx, "photos-file-file-2-retry");
    wait(cx, 4);
    view.read_with(cx, |s, _| {
        let done = s
            .media
            .files
            .files
            .iter()
            .filter(|f| f.stage == Stage::Done);
        assert_eq!(done.count(), 3);
    });
    click(cx, "photos-file-file-0-remove");
    view.read_with(cx, |s, _| {
        assert_eq!(s.media.files.files[0].name, "lighthouse.png");
    });
}

#[gpui::test]
fn the_crop_moves_with_the_arrows_and_follows_the_shape(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("image-cropper", window, cx));
    cx.simulate_resize(gpui::size(gpui::px(640.), gpui::px(408.)));
    configure(&view, cx, "image-cropper", false);
    let crop = |cx: &VisualTestContext| view.read_with(cx, |s, _| s.media.crop);
    let first = crop(cx);
    assert_eq!((first.width, first.height), (320, 320));
    cx.update(gpui::Window::focus_next);
    cx.run_until_parked();
    cx.simulate_keystrokes("left");
    assert!(crop(cx).x < first.x);
    choose(&view, cx, 1 << 16, 0.);
    let free = crop(cx);
    assert_eq!([free.width, free.height], samples::PHOTO.map(u32::from));
    choose(&view, cx, 2 << 16, 0.);
    assert_eq!((crop(cx).width, crop(cx).height), (480, 270));
}

#[gpui::test]
fn slides_turn_loop_and_play_as_the_options_say(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("carousel", window, cx));
    cx.simulate_resize(gpui::size(gpui::px(640.), gpui::px(288.)));
    configure(&view, cx, "carousel", false);
    let page = |cx: &VisualTestContext| view.read_with(cx, |s, _| s.media.page);
    click(cx, "slides-next");
    assert_eq!(page(cx), 1);
    wait(cx, 5);
    assert_eq!(page(cx), 1, "nothing plays at first");
    choose(&view, cx, 1 << 18, 0.);
    click(cx, "slides-previous");
    assert_eq!(page(cx), 4);
}
