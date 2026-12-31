#![doc = include_str!("../README.md")]
#![doc = include_str!("../docs/getting-started.md")]
#![doc = include_str!("../docs/host.md")]

pub mod behavior;
pub mod pattern;
pub mod util;

pub use behavior::handle::Handle;
pub use behavior::popup::{Change, Modal, Popup, Reason};
pub use util::time::Ms;

pub type Point = [f32; 2];

pub type Rect = [f32; 4];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    Top,
    #[default]
    Bottom,
    Left,
    Right,
}

impl Side {
    pub fn toward(self) -> Point {
        match self {
            Side::Top => [0.0, -1.0],
            Side::Bottom => [0.0, 1.0],
            Side::Left => [-1.0, 0.0],
            Side::Right => [1.0, 0.0],
        }
    }
}

/// Interaction state shared by button and choice bindings. Only `Enabled`
/// accepts activation. Only `Disabled` leaves keyboard traversal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Enabled,
    Disabled,
    Unavailable,
    Busy,
    ReadOnly,
}
