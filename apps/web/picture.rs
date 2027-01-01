//! A picture of a balloon over hills, drawn in code for the previews that show an image.

/// The width and height of a picture in pixels.
pub type Size = [u16; 2];

/// The colors of one picture: the sky from top to bottom, the sun, and the hills from
/// back to front.
#[derive(Clone, Copy)]
pub struct Scene {
    sky: [[f32; 3]; 2],
    sun: [f32; 3],
    hills: [[f32; 3]; 3],
    /// Where the sun and the balloon are, as parts of the width and the height.
    sun_at: [f32; 2],
    balloon_at: [f32; 2],
}

pub const DAY: Scene = Scene {
    sky: [[92., 158., 222.], [214., 234., 244.]],
    sun: [255., 244., 204.],
    hills: [[142., 186., 178.], [92., 152., 128.], [48., 104., 84.]],
    sun_at: [0.2, 0.24],
    balloon_at: [0.64, 0.3],
};

/// The name and the colors of each slide.
pub const SCENES: [(&str, Scene); 5] = [
    (
        "Dawn",
        Scene {
            sky: [[126., 132., 190.], [252., 206., 190.]],
            sun: [255., 236., 214.],
            hills: [[176., 146., 176.], [124., 104., 146.], [72., 64., 104.]],
            sun_at: [0.24, 0.56],
            balloon_at: [0.68, 0.24],
        },
    ),
    ("Noon", DAY),
    (
        "Afternoon",
        Scene {
            sky: [[86., 166., 190.], [246., 234., 200.]],
            sun: [255., 250., 226.],
            hills: [[206., 190., 134.], [160., 154., 92.], [98., 110., 66.]],
            sun_at: [0.78, 0.3],
            balloon_at: [0.34, 0.31],
        },
    ),
    (
        "Dusk",
        Scene {
            sky: [[92., 72., 132.], [246., 158., 118.]],
            sun: [255., 214., 158.],
            hills: [[168., 98., 124.], [112., 66., 104.], [60., 42., 78.]],
            sun_at: [0.72, 0.58],
            balloon_at: [0.36, 0.23],
        },
    ),
    (
        "Night",
        Scene {
            sky: [[16., 24., 54.], [62., 84., 132.]],
            sun: [232., 238., 248.],
            hills: [[48., 66., 108.], [32., 46., 82.], [18., 28., 54.]],
            sun_at: [0.76, 0.22],
            balloon_at: [0.38, 0.28],
        },
    ),
];

const RED: [f32; 3] = [226., 92., 76.];
const CREAM: [f32; 3] = [252., 240., 220.];
const BASKET: [f32; 3] = [122., 82., 58.];

impl Scene {
    /// The picture as rows of red, green, blue and alpha.
    pub fn draw(self, [width, height]: Size) -> Vec<u8> {
        let (w, h) = (f32::from(width), f32::from(height));
        let mut pixels = Vec::with_capacity(usize::from(width) * usize::from(height) * 4);
        for y in 0..height {
            for x in 0..width {
                let at = [f32::from(x), f32::from(y)];
                // The stripes of the balloon have sharp edges, so look more closely there.
                let away = (at[0] - w * self.balloon_at[0]).abs();
                let steps: &[f32] = if away < h * 0.16 {
                    &[0.125, 0.375, 0.625, 0.875]
                } else {
                    &[0.5]
                };
                let mut color = [0.; 3];
                let part = 1. / (f32::from(u8::try_from(steps.len()).unwrap_or(1))).powi(2);
                for (dx, dy) in steps
                    .iter()
                    .flat_map(|dx| steps.iter().map(move |dy| (dx, dy)))
                {
                    let sample = self.color([at[0] + dx, at[1] + dy], [w, h]);
                    for (sum, value) in color.iter_mut().zip(sample) {
                        *sum += value * part;
                    }
                }
                pixels.extend(color.map(byte));
                pixels.push(255);
            }
        }
        pixels
    }

    fn color(self, [x, y]: [f32; 2], [w, h]: [f32; 2]) -> [f32; 3] {
        let mut color = mix(self.sky[0], self.sky[1], y / h);
        let sun = (x - w * self.sun_at[0]).hypot(y - h * self.sun_at[1]);
        let glow = (1. - sun / (h * 0.5)).max(0.);
        color = mix(color, self.sun, glow * glow * 0.6);
        color = mix(color, self.sun, cover(sun - h * 0.075));
        color = balloon(
            color,
            [x - w * self.balloon_at[0], y - h * self.balloon_at[1]],
            h,
        );
        // Each row of hills: its height, how high it waves, how often, and where it starts.
        let rows = [
            (0.62, 0.05, 5.2, 0.6),
            (0.74, 0.06, 3.8, 2.4),
            (0.87, 0.05, 4.6, 4.4),
        ];
        for ((top, wave, often, start), hill) in rows.into_iter().zip(self.hills) {
            let along = x / w * often + start;
            let edge = h * (top + wave * (along.sin() + 0.4 * (along * 2.3).sin()));
            color = mix(color, hill, cover(edge - y));
        }
        color
    }
}

fn balloon(mut color: [f32; 3], [x, y]: [f32; 2], h: f32) -> [f32; 3] {
    let r = h * 0.15;
    // Round above, and narrower towards the basket.
    let wide = if y > 0. {
        r * (1. - (y / (r * 1.35)).powi(2)).max(0.).sqrt()
    } else {
        r * (1. - (y / r).powi(2)).max(0.).sqrt()
    };
    let basket = [(x.abs() - r * 0.17), ((y - r * 1.62).abs() - r * 0.13)];
    color = mix(color, BASKET, cover(basket[0].max(basket[1])));
    let rope = (x.abs() - r * 0.15).abs() - h * 0.002;
    if y > r && y < r * 1.55 {
        color = mix(color, BASKET, cover(rope));
    }
    if wide > 0. {
        let turn = (x / wide).clamp(-1., 1.).asin() / std::f32::consts::PI * 7.;
        let light = (turn.rem_euclid(2.) - 1.).abs() < 0.5;
        let shade = 1. - 0.18 * (x / r + 0.4).max(0.);
        let stripe = (if light { CREAM } else { RED }).map(|part| part * shade);
        color = mix(color, stripe, cover(x.abs() - wide));
    }
    color
}

fn mix(from: [f32; 3], to: [f32; 3], part: f32) -> [f32; 3] {
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * part.clamp(0., 1.))
}

/// How much of a pixel a shape covers, whose edge is this far away.
fn cover(distance: f32) -> f32 {
    (0.5 - distance).clamp(0., 1.)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is kept within a byte"
)]
fn byte(value: f32) -> u8 {
    value.round().clamp(0., 255.) as u8
}

#[test]
fn a_picture_has_four_bytes_for_each_pixel_and_no_holes() {
    let pixels = DAY.draw([24, 16]);
    assert_eq!(pixels.len(), 24 * 16 * 4);
    assert!(pixels.iter().skip(3).step_by(4).all(|alpha| *alpha == 255));
}
