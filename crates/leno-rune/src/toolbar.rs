use rune::{El, FocusGroupAxis, Orientation};

/// Share one Tab stop between every control in a bar. The arrow keys along the bar, Home and
/// End move focus past disabled controls without pressing.
pub fn toolbar(element: El, orientation: Orientation) -> El {
    element
        .role("toolbar")
        .orientation(orientation)
        .focus_group()
        .focus_group_axis(match orientation {
            Orientation::Horizontal => FocusGroupAxis::Horizontal,
            Orientation::Vertical => FocusGroupAxis::Vertical,
        })
        .no_focus_follows()
}

/// Name some of a toolbar's controls together. They keep the bar's Tab stop.
pub fn group(element: El) -> El {
    element.role("group")
}
