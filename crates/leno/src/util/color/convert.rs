// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
type Matrix = [[f32; 3]; 3];

const RGB_TO_LMS: Matrix = [
    [0.412_221_46, 0.536_332_55, 0.051_445_995],
    [0.211_903_5, 0.680_699_5, 0.107_396_96],
    [0.088_302_46, 0.281_718_85, 0.629_978_7],
];

const LMS_TO_LAB: Matrix = [
    [0.210_454_26, 0.793_617_8, -0.004_072_047],
    [1.977_998_5, -2.428_592_2, 0.450_593_7],
    [0.025_904_037, 0.782_771_77, -0.808_675_77],
];

const LAB_TO_LMS: Matrix = [
    [1.0, 0.396_337_78, 0.215_803_76],
    [1.0, -0.105_561_346, -0.063_854_17],
    [1.0, -0.089_484_18, -1.291_485_5],
];

const LMS_TO_RGB: Matrix = [
    [4.076_741_7, -3.307_711_6, 0.230_969_94],
    [-1.268_438, 2.609_757_4, -0.341_319_38],
    [-0.004_196_086_3, -0.703_418_6, 1.707_614_7],
];

/// Below this chroma a hue no longer shows.
const GRAY: f32 = 0.000_5;

/// How far past its ends a channel still rounds to a color that fits.
const SLACK: f32 = 0.000_5;

fn multiply(matrix: Matrix, [a, b, c]: [f32; 3]) -> [f32; 3] {
    matrix.map(|[x, y, z]| x * a + y * b + z * c)
}

pub(super) fn to_linear(value: f32) -> f32 {
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

pub(super) fn from_linear(value: f32) -> f32 {
    if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

pub(super) fn rgb_to_oklch(rgb: [f32; 3]) -> [f32; 3] {
    let lms = multiply(RGB_TO_LMS, rgb.map(to_linear)).map(f32::cbrt);
    let [lightness, a, b] = multiply(LMS_TO_LAB, lms);
    let chroma = a.hypot(b);
    if chroma < GRAY {
        return [lightness, 0.0, 0.0];
    }
    [lightness, chroma, b.atan2(a).to_degrees().rem_euclid(360.0)]
}

pub(super) fn oklch_to_rgb(lightness: f32, chroma: f32, hue: f32) -> [f32; 3] {
    let hue = if hue.is_finite() { hue } else { 0.0 };
    let (sin, cos) = hue.to_radians().sin_cos();
    let at = |chroma: f32| {
        let lms = multiply(LAB_TO_LMS, [lightness, chroma * cos, chroma * sin]);
        multiply(LMS_TO_RGB, lms.map(|value| value.powi(3))).map(from_linear)
    };
    let fits = |rgb: [f32; 3]| {
        rgb.iter()
            .all(|value| (-SLACK..=1.0 + SLACK).contains(value))
    };
    // No sRGB color has more chroma than this.
    let mut high = if chroma.is_finite() {
        chroma.clamp(0.0, 0.4)
    } else {
        0.0
    };
    if fits(at(high)) {
        return at(high);
    }
    let mut low = 0.0;
    for _ in 0..16 {
        let middle = f32::midpoint(low, high);
        if fits(at(middle)) {
            low = middle;
        } else {
            high = middle;
        }
    }
    at(low)
}
