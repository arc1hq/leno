pub use crate::popup::Popup;
use leno::behavior::popup_controller::Preset;

pub fn new(id: impl Into<String>) -> Popup {
    Popup::new(id, Preset::Popover, None)
}

pub fn with_delays(id: impl Into<String>, delays: leno::behavior::hover::Delays) -> Popup {
    Popup::new(id, Preset::Popover, Some(delays))
}
