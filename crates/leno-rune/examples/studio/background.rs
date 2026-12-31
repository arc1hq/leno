use rune::Pixels;

pub const PATTERNS: [&str; 4] = ["Dots", "Grid", "Crosses", "Diagonal stripes"];
pub const COLORS: [(&str, u32); 6] = [
    ("Blue", 0x33_4e_93),
    ("Green", 0x53_75_5a),
    ("Orange", 0xc7_56_36),
    ("Gold", 0xd0_97_36),
    ("Plum", 0x7d_4c_74),
    ("Charcoal", 0x35_36_35),
];

const SIZE: u32 = 720;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Background {
    pub pattern: usize,
    pub color: usize,
    pub density: u32,
    pub inverted: bool,
}

impl Background {
    fn marked(self, x: u32, y: u32, pitch: u32) -> bool {
        let dx = (2 * x + 1).abs_diff(pitch);
        let dy = (2 * y + 1).abs_diff(pitch);
        match self.pattern {
            0 => (dx * dx + dy * dy) * 9 <= pitch * pitch,
            1 => dx.min(dy) <= 2,
            2 => dx.min(dy) <= 2 && dx.max(dy) <= pitch / 2,
            _ => (x + y) % pitch < pitch / 4,
        }
    }

    pub fn render(self) -> Pixels {
        let [_, r, g, b] = COLORS[self.color].1.to_be_bytes();
        let ink = [r, g, b, 255];
        let paper = [244, 246, 249, 255];
        let pitch = SIZE / self.density;
        let mut tile = Vec::new();
        for y in 0..pitch {
            let mut line = Vec::new();
            for x in 0..pitch {
                let marked = self.marked(x, y, pitch) != self.inverted;
                line.extend_from_slice(if marked { &ink } else { &paper });
            }
            tile.extend(line.repeat(self.density as usize));
        }
        Pixels::from_rgba(SIZE, SIZE, tile.repeat(self.density as usize))
    }
}
