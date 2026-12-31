pub use crate::popup::Popup;
use leno::behavior::popup_controller::Preset;

pub fn new(id: impl Into<String>) -> Popup {
    Popup::new(id, Preset::AlertDialog, None)
}
