// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use super::{Color, byte, names::NAMES};

/// How [`Color::format`] writes a color.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    /// `#3b82f6`, or `#3b82f680` with an opacity.
    #[default]
    Hex,
    /// `rgb(59 130 246 / 0.5)`.
    Rgb,
    /// `hsl(217.2 91.2% 59.8%)`.
    Hsl,
    /// `oklch(0.6231 0.188 259.81)`.
    Oklch,
}

/// At most `places` decimals, without trailing zeros.
fn short(value: f32, places: usize) -> String {
    let text = format!("{value:.places$}");
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        &text
    };
    if text == "-0" { "0" } else { text }.to_owned()
}

fn number(text: &str) -> Option<f32> {
    // Rust also reads words such as `inf`.
    let plain = |c: char| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e');
    let value: f32 = text.chars().all(plain).then(|| text.parse().ok())??;
    value.is_finite().then_some(value)
}

/// `whole` is what 100% stands for.
fn channel(text: &str, whole: f32) -> Option<f32> {
    if text == "none" {
        return Some(0.0);
    }
    match text.strip_suffix('%') {
        Some(percent) => Some(number(percent)? / 100.0 * whole),
        None => number(text),
    }
}

fn angle(text: &str) -> Option<f32> {
    if text == "none" {
        return Some(0.0);
    }
    let units = [
        ("deg", 1.0),
        ("grad", 0.9),
        ("rad", 1.0_f32.to_degrees()),
        ("turn", 360.0),
    ];
    let (digits, scale) = units
        .into_iter()
        .find_map(|(unit, scale)| Some((text.strip_suffix(unit)?, scale)))
        .unwrap_or((text, 1.0));
    Some(number(digits)? * scale)
}

fn hex(digits: &str) -> Option<Color> {
    if !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    let doubled = |value: u32, places: u32| {
        (0..places).fold(0, |all, at| {
            let digit = value >> (4 * at) & 0xf;
            all | ((digit * 0x11) << (8 * at))
        })
    };
    let full = match digits.len() {
        3 => doubled(value, 3) << 8 | 0xff,
        4 => doubled(value, 4),
        6 => value << 8 | 0xff,
        8 => value,
        _ => return None,
    };
    let [.., alpha] = full.to_be_bytes();
    Some(Color::packed(full >> 8).with_alpha(f32::from(alpha) / 255.0))
}

fn call(name: &str, body: &str) -> Option<Color> {
    let (parts, alpha): (Vec<&str>, _) = if body.contains(',') {
        let mut parts: Vec<&str> = body.split(',').map(str::trim).collect();
        if name.starts_with("oklch") || parts.contains(&"none") {
            return None;
        }
        let alpha = if parts.len() == 4 { parts.pop() } else { None };
        (parts, alpha)
    } else {
        let (channels, alpha) = match body.split_once('/') {
            Some((channels, alpha)) => (channels, Some(alpha.trim())),
            None => (body, None),
        };
        (channels.split_whitespace().collect(), alpha)
    };
    let &[a, b, c] = parts.as_slice() else {
        return None;
    };
    let color = match name {
        "rgb" | "rgba" => {
            let read = |text| Some(channel(text, 255.0)? / 255.0);
            Color::rgb([read(a)?, read(b)?, read(c)?])
        }
        "hsl" | "hsla" => {
            let read = |text| Some(channel(text, 100.0)? / 100.0);
            Color::hsl(angle(a)?, read(b)?, read(c)?)
        }
        "oklch" => Color::oklch(channel(a, 1.0)?, channel(b, 0.4)?, angle(c)?),
        _ => return None,
    };
    let alpha = alpha.map_or(Some(1.0), |text| channel(text, 1.0))?;
    Some(color.with_alpha(alpha))
}

fn named(name: &str) -> Option<Color> {
    if name == "transparent" {
        return Some(Color::BLACK.with_alpha(0.0));
    }
    if name.is_empty() || !name.bytes().all(|c| c.is_ascii_lowercase()) {
        return None;
    }
    let (_, rest) = NAMES.split_once(&format!(" {name}:"))?;
    hex(rest.get(..6)?)
}

impl Color {
    /// Read hex with or without its `#`, a CSS color name, or `rgb()`, `hsl()`
    /// and `oklch()` in CSS syntax.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().trim_end_matches(';').to_ascii_lowercase();
        if let Some(digits) = text.strip_prefix('#') {
            return hex(digits);
        }
        if let Some((name, body)) = text.split_once('(') {
            return call(name, body.strip_suffix(')')?.trim());
        }
        hex(&text).or_else(|| named(&text))
    }

    /// Write the color as CSS. An opacity below 1 follows the channels.
    pub fn format(self, format: Format) -> String {
        let alpha = byte(self.alpha());
        let see_through = alpha < u8::MAX;
        let (name, channels) = match format {
            Format::Hex if see_through => {
                return format!("#{:06x}{alpha:02x}", self.to_packed());
            }
            Format::Hex => return format!("#{:06x}", self.to_packed()),
            Format::Rgb => {
                let [_, red, green, blue] = self.to_packed().to_be_bytes();
                ("rgb", format!("{red} {green} {blue}"))
            }
            Format::Hsl => {
                let [hue, saturation, lightness] = self.to_hsl();
                let hue = short(hue, 1);
                let percent = |part: f32| short(part * 100.0, 1);
                let (saturation, lightness) = (percent(saturation), percent(lightness));
                ("hsl", format!("{hue} {saturation}% {lightness}%"))
            }
            Format::Oklch => {
                let [lightness, chroma, hue] = self.to_oklch();
                let (lightness, chroma) = (short(lightness, 5), short(chroma, 5));
                ("oklch", format!("{lightness} {chroma} {}", short(hue, 2)))
            }
        };
        if see_through {
            format!("{name}({channels} / {})", short(self.alpha(), 3))
        } else {
            format!("{name}({channels})")
        }
    }
}
