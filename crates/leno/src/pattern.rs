//! Headless patterns coordinate interactions for one control. Each pattern can
//! be used directly, including in a renderer with no matching component.
//!
//! | Task | Modules |
//! | --- | --- |
//! | Navigate options or submenus | [menu], [menubar], [select], [combobox], [command], [trigger_menu], [tree] |
//! | Coordinate form state | [checkbox], [field], [number], [otp], [slider] |
//! | Pick or type a date | [calendar], [date_field] |
//! | Coordinate form state | [checkbox], [field], [number], [otp], [rating], [slider] |
//! | Move through pages or steps | [pagination], [stepper] |
//! | Show a panel or notification | [dialog], [card], [tooltip], [toast] |
//! | Resize or order content | [panes], [table], [timeline] |
//! | Resize or order content | [panes], [table] |
//! | Lay out a calendar | [week] |
//! | Resize or order content | [board], [panes], [table] |
//! | Arrange and link items on an infinite surface | [canvas] |
//! | Choose a part of an image | [image_cropper] |
//! | Report load state or progress | [avatar], [progress] |
//!
//! # Remember a partial selection
//!
//! The parent checkbox can select all, clear all and restore the previous
//! subset. Keep the group between events so it remembers that subset.
//!
//! ```
//! use leno::behavior::choice::Checked;
//! use leno::pattern::checkbox::Group;
//!
//! let file_types = ["Documents", "Images", "Videos"];
//! let mut group = Group::new(vec!["Images"]);
//! assert_eq!(group.parent(&file_types), Checked::Mixed);
//!
//! group.press_parent(&file_types, &[]);
//! assert_eq!(group.parent(&file_types), Checked::On);
//! group.press_parent(&file_types, &[]);
//! assert_eq!(group.parent(&file_types), Checked::Off);
//! group.press_parent(&file_types, &[]);
//! assert_eq!(group.checked(), ["Images"]);
//! ```
//!
//! The host supplies the complete set of child keys and the disabled keys on
//! every parent press. Bind the parent’s checked state to [checkbox::Group::parent]
//! and each child’s state to [checkbox::Group::is_checked].

pub mod avatar;
pub mod board;
pub mod calendar;
pub mod canvas;
pub mod card;
pub mod checkbox;
pub mod combobox;
pub mod command;
pub mod date_field;
pub mod dialog;
pub mod field;
pub mod image_cropper;
pub mod menu;
pub mod menubar;
pub mod number;
pub mod otp;
pub mod pagination;
pub mod panes;
pub mod progress;
pub mod rating;
pub mod scroll_area;
pub mod select;
pub mod slider;
pub mod stepper;
pub mod table;
pub mod timeline;
pub mod toast;
pub mod tooltip;
pub mod tree;
pub mod trigger_menu;
pub mod week;
