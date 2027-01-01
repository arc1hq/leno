#![doc = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"))]

/// How core behaviors, Rune bindings and styling fit together.
#[doc = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/architecture.md"))]
pub mod architecture {}

#[doc = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/styling.md"))]
pub mod styling {}

/// Small, complete examples for each styled component.
#[path = "../../../leno-rune-ui/src/examples.rs"]
pub mod examples;

pub mod accordion;
pub mod alert_dialog;
pub mod autocomplete;
pub mod avatar;
pub mod badge;
mod bar;
pub mod board;
pub mod button;
pub mod button_group;
pub mod checkbox;
mod choice;
pub mod collapsible;
pub mod combobox;
pub mod command;
pub mod context_menu;
pub mod controls;
pub mod dialog;
pub mod drawer;
pub mod dropdown;
pub mod field;
mod field_box;
mod gauge;
pub mod hover_card;
pub mod icons;
pub mod input;
pub mod kbd;
mod list_row;
pub mod listbox;
mod menu_row;
pub mod menubar;
pub mod meter;
pub mod number_input;
mod options;
pub mod otp_input;
pub mod pagination;
pub mod panel;
pub mod password_input;
pub mod popover;
pub mod popup;
pub mod progress;
pub mod radio;
pub mod rating;
pub mod resizable;
pub mod scroll_area;
pub mod segmented_control;
pub mod select;
pub mod separator;
pub mod skeleton;
pub mod slider;
pub mod sortable;
pub mod spinner;
pub mod stepper;
mod style;
pub mod swipe_actions;
pub mod switch;
pub mod table;
pub mod tabs;
pub mod textarea;
pub mod theme;
pub mod timeline;
pub mod toast;
pub mod toggle;
pub mod token_input;
pub mod toolbar;
pub mod tooltip;
pub mod tree;
pub mod trigger_menu;
pub mod week_view;

pub use accordion::Accordion;
pub use alert_dialog::alert_dialog;
pub use autocomplete::Autocomplete;
pub use avatar::{Avatar, AvatarGroup, AvatarSize};
pub use badge::{Badge, BadgeKind};
pub use board::Board;
pub use button::ButtonKind;
pub use checkbox::{Checked, checkbox_group};
pub use collapsible::Collapsible;
pub use combobox::Combobox;
pub use command::{Command, CommandDialog};
pub use context_menu::ContextMenu;
pub use controls::{ButtonSize, Controls, Status};
pub use dialog::dialog;
pub use drawer::Drawer;
pub use dropdown::{Menu, dropdown};
pub use field::Field;
pub use hover_card::HoverCard;
pub use input::{Input, InputEvent};
pub use kbd::Kbd;
pub use listbox::Listbox;
pub use menubar::Menubar;
pub use meter::Meter;
pub use number_input::NumberInput;
pub use otp_input::OtpInput;
pub use pagination::Pagination;
pub use panel::Panel;
pub use password_input::PasswordInput;
pub use popover::popover;
pub use progress::Progress;
pub use radio::radio_group;
pub use rating::Rating;
pub use resizable::Resizable;
pub use scroll_area::ScrollArea;
pub use segmented_control::SegmentedControl;
pub use select::Select;
pub use separator::Separator;
pub use skeleton::Skeleton;
pub use slider::Slider;
pub use sortable::Sortable;
pub use spinner::Spinner;
pub use stepper::Stepper;
pub use style::{Part, Theme, feedback, label, palette};
pub use swipe_actions::SwipeActions;
pub use table::Table;
pub use tabs::{Orientation, TabVariant, Tabs};
pub use textarea::Textarea;
pub use theme::{Density, theme};
pub use timeline::Timeline;
pub use toast::{Toast, Toaster, Toasts};
pub use toggle::ToggleGroup;
pub use token_input::TokenInput;
pub use toolbar::Toolbar;
pub use tooltip::Tooltip;
pub use tree::Tree;
pub use trigger_menu::TriggerMenu;
pub use week_view::WeekView;
