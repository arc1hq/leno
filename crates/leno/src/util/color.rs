// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/color.md")]

mod convert;
mod names;
mod text;

#[cfg(test)]
mod tests;

pub use text::Format;

use convert::{oklch_to_rgb, rgb_to_oklch, to_linear};

const TURN: f32 = 360.0;

/// Channels this close are equal. Converting a gray leaves them slightly apart.
const EVEN: f32 = 1e-5;

/// An sRGB color held as hue, saturation, brightness and opacity. Hue is in
/// degrees, and the others go from 0 to 1.
///
/// A gray keeps the hue it was made with, and black its saturation too, so a
/// picker's thumbs stay where they are. Compare what people see with
/// [`Color::looks_like`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    hue: f32,
    saturation: f32,
    brightness: f32,
    alpha: f32,
}

impl Default for Color {
    fn default() -> Self {
        Self::BLACK
    }
}

fn unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// A full turn stays 360, so a hue slider can rest at its end.
fn turn(hue: f32) -> f32 {
    if !hue.is_finite() {
        0.0
    } else if (0.0..=TURN).contains(&hue) {
        hue
    } else {
        hue.rem_euclid(TURN)
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is between 0 and 255"
)]
fn byte(value: f32) -> u8 {
    (unit(value) * 255.0).round() as u8
}

impl Color {
    pub const BLACK: Self = Self {
        hue: 0.0,
        saturation: 0.0,
        brightness: 0.0,
        alpha: 1.0,
    };

    pub const WHITE: Self = Self {
        brightness: 1.0,
        ..Self::BLACK
    };

    /// Red, green and blue from 0 to 1. A gray gets hue 0.
    pub fn rgb(channels: [f32; 3]) -> Self {
        let [red, green, blue] = channels.map(unit);
        let most = red.max(green).max(blue);
        let range = most - red.min(green).min(blue);
        if range <= EVEN {
            return Self {
                brightness: most,
                ..Self::BLACK
            };
        }
        let sector = if most <= red {
            (green - blue) / range
        } else if most <= green {
            (blue - red) / range + 2.0
        } else {
            (red - green) / range + 4.0
        };
        Self {
            hue: (sector * 60.0).rem_euclid(TURN),
            saturation: range / most,
            brightness: most,
            alpha: 1.0,
        }
    }

    /// The low 24 bits as `0xRRGGBB`.
    pub fn packed(rgb: u32) -> Self {
        let [_, red, green, blue] = rgb.to_be_bytes();
        Self::rgb([red, green, blue].map(|channel| f32::from(channel) / 255.0))
    }

    pub fn hsv(hue: f32, saturation: f32, brightness: f32) -> Self {
        Self {
            hue: turn(hue),
            saturation: unit(saturation),
            brightness: unit(brightness),
            alpha: 1.0,
        }
    }

    pub fn hsl(hue: f32, saturation: f32, lightness: f32) -> Self {
        let lightness = unit(lightness);
        let brightness = lightness + unit(saturation) * lightness.min(1.0 - lightness);
        let part = if brightness > 0.0 {
            2.0 * (1.0 - lightness / brightness)
        } else {
            unit(saturation)
        };
        Self::hsv(hue, part, brightness)
    }

    /// Lightness from 0 to 1, chroma up to about 0.4, and hue in degrees. A
    /// color that sRGB cannot show loses chroma until it can.
    pub fn oklch(lightness: f32, chroma: f32, hue: f32) -> Self {
        Self::rgb(oklch_to_rgb(unit(lightness), chroma, hue))
    }

    pub fn hue(self) -> f32 {
        self.hue
    }

    pub fn saturation(self) -> f32 {
        self.saturation
    }

    pub fn brightness(self) -> f32 {
        self.brightness
    }

    /// Opacity.
    pub fn alpha(self) -> f32 {
        self.alpha
    }

    #[must_use]
    pub fn with_hue(self, hue: f32) -> Self {
        Self {
            hue: turn(hue),
            ..self
        }
    }

    #[must_use]
    pub fn with_saturation(self, saturation: f32) -> Self {
        Self {
            saturation: unit(saturation),
            ..self
        }
    }

    #[must_use]
    pub fn with_brightness(self, brightness: f32) -> Self {
        Self {
            brightness: unit(brightness),
            ..self
        }
    }

    #[must_use]
    pub fn with_alpha(self, alpha: f32) -> Self {
        Self {
            alpha: unit(alpha),
            ..self
        }
    }

    /// Take the hue of `last` where this color shows none, its saturation where
    /// this one is black, and all but its opacity where both look the same. Use
    /// it on a color that was read from text or saved with 8 bits a channel.
    #[must_use]
    pub fn keeping(self, last: Self) -> Self {
        let packed = self.to_packed();
        if packed == last.to_packed() {
            return last.with_alpha(self.alpha);
        }
        let [_, red, green, blue] = packed.to_be_bytes();
        if red != green || green != blue {
            return self;
        }
        Self {
            hue: last.hue,
            saturation: if packed == 0 {
                last.saturation
            } else {
                self.saturation
            },
            ..self
        }
    }

    pub fn to_rgb(self) -> [f32; 3] {
        [5.0_f32, 3.0, 1.0].map(|offset| {
            let at = (offset + self.hue / 60.0) % 6.0;
            let part = at.min(4.0 - at).clamp(0.0, 1.0);
            self.brightness * (1.0 - self.saturation * part)
        })
    }

    /// `0xRRGGBB`, without the opacity.
    pub fn to_packed(self) -> u32 {
        let [red, green, blue] = self.to_rgb().map(byte);
        u32::from_be_bytes([0, red, green, blue])
    }

    /// Hue, saturation and lightness.
    pub fn to_hsl(self) -> [f32; 3] {
        let lightness = self.brightness * (1.0 - self.saturation / 2.0);
        let room = lightness.min(1.0 - lightness);
        let saturation = if room > 0.0 {
            unit((self.brightness - lightness) / room)
        } else {
            0.0
        };
        [self.hue, saturation, lightness]
    }

    /// Lightness, chroma and hue. A gray has hue 0.
    pub fn to_oklch(self) -> [f32; 3] {
        rgb_to_oklch(self.to_rgb())
    }

    /// Whether both have the same red, green, blue and opacity on a screen.
    pub fn looks_like(self, other: Self) -> bool {
        self.to_packed() == other.to_packed() && byte(self.alpha) == byte(other.alpha)
    }

    /// Relative luminance, from 0 to 1.
    pub fn luminance(self) -> f32 {
        let [red, green, blue] = self.to_rgb().map(to_linear);
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    }

    /// The WCAG 2 contrast ratio, from 1 to 21. Text needs 4.5 on its
    /// background, or 3 when it is large. Opacity does not count.
    pub fn contrast(self, other: Self) -> f32 {
        let (one, two) = (self.luminance(), other.luminance());
        (one.max(two) + 0.05) / (one.min(two) + 0.05)
    }
}
