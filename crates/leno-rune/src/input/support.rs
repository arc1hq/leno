use rune::{Cx, El, Env, Key, KeyEvent, Runtime, TextEdit, TextStyle, text_input};

pub fn runtime<S: 'static>(state: S, view: fn(&S, &mut Cx<S>) -> El) -> Runtime<S> {
    let mut rt = Runtime::new(state, view, (400.0, 240.0), Env::default());
    rt.frame(0.0);
    rt
}

pub fn editor(model: &TextEdit) -> El {
    text_input(model, TextStyle::new(14.0, 400.0))
        .key("edit")
        .size(240.0, 40.0)
}

pub fn key<S: 'static>(rt: &mut Runtime<S>, key: Key) {
    rt.key(KeyEvent::from(key));
    rt.frame(0.0);
}

pub fn click<S: 'static>(rt: &mut Runtime<S>, target: &str) {
    let (x, y) = rt.find(target).unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}
