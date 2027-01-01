#![no_std]
#![doc = include_str!("../README.md")]

mod metrics;
mod palette;
mod scale;
mod theme;

pub use metrics::{
    Avatar, Avatars, Badge, Bar, Board, Buttons, Canvas, Carousel, Chip, ColorPicker, Command,
    Composer, Disclosure, Divider, Drawer, FileInput, HoverCard, Kbd, List, METRICS, Meter,
    Metrics, ScrollArea, Size, Sizes, Skeleton, Slot, Stars, Stepper, Table, Timeline, Tree, Week,
};
pub use palette::{Color, Palette};
pub use scale::*;
pub use theme::Theme;
