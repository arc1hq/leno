use crate::{DEMOS, State, runtime, samples};
use leno_rune_ui::color_picker::Color;
use rune::{Key, KeyEvent, Mods, Runtime};

fn keys<const N: usize>(rt: &mut Runtime<State>, keys: [Key; N]) {
    for key in keys {
        rt.key(key.into());
        rt.frame(0.1);
    }
}

fn shows(rt: &Runtime<State>, text: &str) -> bool {
    let elements = rt.elements();
    elements.iter().any(|e| e.text.as_deref() == Some(text))
}

#[test]
fn the_words_follow_the_score_until_it_is_removed() {
    let mut rt = runtime("rating");
    assert!(shows(&rt, "Great"));
    keys(&mut rt, [Key::Tab, Key::Right, Key::Right]);
    assert_eq!(rt.state.values.score, Some(4.5));
    assert!(shows(&rt, "Excellent"));
    keys(&mut rt, [Key::Delete]);
    assert_eq!(rt.state.values.score, None);
    assert!(shows(&rt, "Not rated yet"));
    assert!(shows(&rt, samples::AVERAGE.1));

    let demo = DEMOS.iter().copied().find(|(id, _)| *id == "rating");
    rt.update(move |s, tx| s.configure(demo.unwrap(), false, false, true, 0, tx));
    rt.frame(0.1);
    rt.click("score");
    rt.frame(0.1);
    assert_eq!(rt.state.values.score, None);
}

fn select_all() -> KeyEvent {
    KeyEvent {
        mods: Mods {
            cmd: true,
            ..Mods::default()
        },
        key: Key::Text("a".into()),
    }
}

#[test]
fn presets_and_typed_colors_change_the_accent() {
    let mut rt = runtime("color-picker");
    let accent = |rt: &Runtime<State>| rt.state.values.accent.color();
    rt.click("accent-swatch-2");
    rt.frame(0.1);
    assert!(accent(&rt).looks_like(Color::packed(samples::ACCENTS[2].1)));
    for (text, packed) in [
        ("#0ea5e9", 0x0e_a5_e9),
        ("rgb(20 184 166)", 0x14_b8_a6),
        ("oklch(0.6231 0.188 259.81)", 0x3b_82_f6),
    ] {
        rt.click("accent-text");
        rt.frame(0.1);
        rt.key(select_all());
        rt.key(Key::Text(text.into()).into());
        rt.frame(0.1);
        keys(&mut rt, [Key::Enter]);
        assert_eq!(accent(&rt).to_packed(), packed, "{text}");
    }
}

#[test]
fn an_empty_title_is_refused_and_an_empty_summary_is_not() {
    let mut rt = runtime("editable");
    keys(&mut rt, [Key::Tab, Key::Enter, Key::Backspace, Key::Enter]);
    assert!(shows(&rt, "Enter a title"));
    assert_eq!(rt.state.values.title, samples::PLAN.0);
    keys(&mut rt, [Key::Text("Roof plan".into()), Key::Enter]);
    assert_eq!(rt.state.values.title, "Roof plan");
    assert_eq!(rt.presented_focus_key(), Some("title"));
    keys(&mut rt, [Key::Tab, Key::Enter, Key::Backspace, Key::Enter]);
    assert_eq!(rt.state.values.summary, "");
    assert!(shows(&rt, "Add a summary"));
}
