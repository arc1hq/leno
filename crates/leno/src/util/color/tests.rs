use super::*;

fn read(text: &str) -> Color {
    let color = Color::parse(text);
    assert!(color.is_some(), "{text} is a color");
    color.unwrap_or_default()
}

fn near(one: [f32; 3], two: [f32; 3], by: f32) {
    let close = one.iter().zip(two).all(|(a, b)| (a - b).abs() <= by);
    assert!(close, "{one:?} {two:?}");
}

fn hex(text: &str) -> String {
    read(text).format(Format::Hex)
}

#[test]
fn hex_reads_in_every_length_and_without_its_hash() {
    for (text, to) in [
        ("#f00", "#ff0000"),
        ("#F0F8", "#ff00ff88"),
        ("3b82f6", "#3b82f6"),
        ("#3b82f680", "#3b82f680"),
        ("  #3B82F6; ", "#3b82f6"),
        ("fff", "#ffffff"),
    ] {
        assert_eq!(hex(text), to, "{text}");
    }
}

#[test]
fn names_read_in_any_case() {
    assert_eq!(hex("RebeccaPurple"), "#663399");
    assert_eq!(hex("aliceblue"), "#f0f8ff");
    assert_eq!(hex("yellowgreen"), "#9acd32");
    assert_eq!(hex("transparent"), "#00000000");
}

#[test]
fn css_functions_read_in_modern_and_legacy_syntax() {
    for (text, to) in [
        ("rgb(255 0 0 / 50%)", "#ff000080"),
        ("rgba(255, 0, 0, 0.5)", "#ff000080"),
        ("rgb(100% 50% 0%)", "#ff8000"),
        ("rgb(300 -20 0 / 2)", "#ff0000"),
        ("hsl(120deg 50% 25%)", "#206020"),
        ("hsla(0.5turn, 50%, 25%, 1)", "#206060"),
        ("hsl(-240 100% 50%)", "#00ff00"),
        ("oklch(0.62796 0.25768 29.23)", "#ff0000"),
        ("oklch(70% 0 none)", "#9e9e9e"),
    ] {
        assert_eq!(hex(text), to, "{text}");
    }
}

#[test]
fn text_that_is_no_color_is_refused() {
    for text in [
        "",
        "#",
        "#12",
        "#12345",
        "#+12",
        "red blue",
        "currentcolor",
        "rgb(1 2)",
        "rgb(1 2 3",
        "rgb(none, 0, 0)",
        "rgb(inf 0 0)",
        "rgb(1deg 0 0)",
        "hsl(10% 50% 50%)",
        "oklch(0.5, 0.1, 1)",
        "oklch(0.5 0.1 1 / 1 / 1)",
        "écru",
    ] {
        assert_eq!(Color::parse(text), None, "{text}");
    }
}

#[test]
fn colors_convert_to_the_values_css_gives() {
    let color = read("#7654cd");
    near(color.to_hsl(), [256.8595, 0.547_511, 0.566_667], 0.001);
    let hsv = [color.hue(), color.saturation(), color.brightness()];
    near(hsv, [256.8595, 0.590_244, 0.803_922], 0.001);
    near(read("red").to_oklch(), [0.627_96, 0.257_68, 29.2339], 0.01);
    near(Color::WHITE.to_oklch(), [1.0, 0.0, 0.0], 0.001);
}

#[test]
fn every_channel_survives_each_space() {
    for step in 0..=0xffff_u32 {
        let packed = (step * 0x01_03) & 0xff_ff_ff;
        let color = Color::packed(packed);
        assert_eq!(color.to_packed(), packed);
        let [hue, saturation, lightness] = color.to_hsl();
        assert_eq!(Color::hsl(hue, saturation, lightness).to_packed(), packed);
        if step % 16 == 0 {
            for format in [Format::Hex, Format::Rgb, Format::Oklch] {
                let text = color.format(format);
                assert_eq!(read(&text).to_packed(), packed, "{text}");
            }
        }
    }
}

#[test]
fn a_color_past_srgb_loses_chroma_and_keeps_its_hue() {
    let [lightness, chroma, hue] = Color::oklch(0.7, 0.4, 150.0).to_oklch();
    near([lightness, 0.0, hue], [0.7, 0.0, 150.0], 0.5);
    assert!(chroma > 0.15 && chroma < 0.25, "{chroma}");
    assert_eq!(Color::oklch(1.2, 0.2, 30.0).to_packed(), 0xff_ff_ff);
}

#[test]
fn each_format_writes_css() {
    let red = read("red");
    assert_eq!(red.format(Format::Rgb), "rgb(255 0 0)");
    assert_eq!(red.format(Format::Hsl), "hsl(0 100% 50%)");
    assert_eq!(red.format(Format::Oklch), "oklch(0.62796 0.25768 29.23)");
    let clear = red.with_alpha(0.5);
    assert_eq!(clear.format(Format::Rgb), "rgb(255 0 0 / 0.5)");
    assert_eq!(clear.format(Format::Hex), "#ff000080");
    assert_eq!(read("white").format(Format::Oklch), "oklch(1 0 0)");
}

#[test]
fn hue_survives_gray_and_black() {
    let blue = read("#3b82f6");
    let gray = blue.with_saturation(0.0);
    assert_eq!(gray.to_packed(), 0xf6_f6_f6);
    assert_eq!(gray.with_saturation(blue.saturation()), blue);
    let black = blue.with_brightness(0.0);
    assert_eq!(black.to_packed(), 0);
    assert_eq!(black.with_brightness(blue.brightness()), blue);

    let typed = read("#808080").keeping(blue);
    assert_eq!((typed.hue(), typed.saturation()), (blue.hue(), 0.0));
    let typed = read("#000").keeping(blue);
    assert_eq!(typed.saturation(), blue.saturation());
    assert_eq!(read("red").keeping(blue), read("red"));
}

#[test]
fn a_full_turn_stays_at_the_end_and_looks_like_red() {
    let end = Color::hsv(360.0, 1.0, 1.0);
    assert_eq!(end.hue().to_bits(), 360.0_f32.to_bits());
    assert!(end.looks_like(read("red")));
    assert!(!end.looks_like(end.with_alpha(0.5)));
    assert_eq!(Color::hsv(f32::NAN, f32::NAN, f32::INFINITY), Color::BLACK);
}

#[test]
fn contrast_follows_wcag() {
    let ratio = |one: &str, two: &str| read(one).contrast(read(two));
    assert!((ratio("black", "white") - 21.0).abs() < 0.001);
    assert!((ratio("#fff", "#777") - 4.48).abs() < 0.01);
    assert_eq!(ratio("red", "red").to_bits(), 1.0_f32.to_bits());
}
