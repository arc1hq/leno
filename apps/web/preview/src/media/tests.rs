use crate::{
    State,
    chats::tests::{configure, keys, wait},
    runtime, runtime_at_width, samples,
    uploads::Stage,
};
use rune::{FileHandle, Key, Runtime};

#[test]
fn files_are_dropped_refused_uploaded_and_removed() {
    let mut rt = runtime("file-input");
    let file = |name: &str| FileHandle::from_bytes(name, [0; 8]);
    rt.drop_file_handles(vec![file("a.png"), file("b.gif")], Some((320., 90.)));
    rt.frame(0.1);
    assert_eq!(rt.state.media.files.files[3].name, "a.png");
    assert!(rt.state.media.refused.starts_with("b.gif"));
    wait(&mut rt, 4);
    let stages: Vec<_> = rt.state.media.files.files.iter().map(|f| f.stage).collect();
    assert_eq!(
        stages,
        [Stage::Done, Stage::Done, Stage::Failed, Stage::Done]
    );
    rt.click("photos-remove-file-0");
    rt.frame(0.1);
    assert_eq!(rt.state.media.files.files[0].name, "lighthouse.png");
    configure(&mut rt, true, 0);
    rt.drop_file_handles(vec![file("c.png")], Some((320., 90.)));
    rt.frame(0.1);
    assert_eq!(rt.state.media.files.files.len(), 3);
}

#[test]
fn the_crop_moves_with_the_arrows_and_follows_the_shape() {
    let crop = |rt: &Runtime<State>| rt.state.media.crop;
    let mut rt = runtime_at_width("image-cropper", 300.);
    let first = crop(&rt);
    assert_eq!((first.width, first.height), (320, 320));
    keys(&mut rt, [Key::Tab, Key::Left]);
    assert!(crop(&rt).x < first.x);
    configure(&mut rt, false, 1 << 16);
    assert_eq!(
        [crop(&rt).width, crop(&rt).height],
        samples::PHOTO.map(u32::from)
    );
    configure(&mut rt, false, 2 << 16);
    assert_eq!((crop(&rt).width, crop(&rt).height), (480, 270));
    // The cropper knows its size again, or it would draw nothing.
    let [_, _, width, _] = rt
        .presented(&format!("photo-{}-image", rt.state.media.round()))
        .unwrap()
        .0;
    assert!(width > 50., "{width}");
}

#[test]
fn slides_turn_loop_and_play_as_the_options_say() {
    let page = |rt: &Runtime<State>| rt.state.media.page;
    let mut rt = runtime("carousel");
    rt.click("slides-next");
    wait(&mut rt, 1);
    assert_eq!(page(&rt), 1);
    wait(&mut rt, 5);
    assert_eq!(page(&rt), 1, "nothing plays at first");
    configure(&mut rt, false, 1 << 18);
    rt.click("slides-previous");
    wait(&mut rt, 1);
    assert_eq!(page(&rt), 4);
    // The pointer and the focus hold the slides.
    let mut rt = runtime("carousel");
    rt.window_focus(true);
    configure(&mut rt, false, 1 << 16 | 1 << 20);
    wait(&mut rt, 4);
    assert_eq!(page(&rt), 1);
    configure(&mut rt, true, 1 << 20);
    wait(&mut rt, 4);
    assert_eq!(page(&rt), 0);
}
