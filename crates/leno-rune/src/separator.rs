use rune::{El, Orientation};

pub fn separator(element: El, orientation: Orientation) -> El {
    element.role("separator").orientation(orientation)
}

pub fn horizontal(element: El) -> El {
    separator(element, Orientation::Horizontal)
}

pub fn vertical(element: El) -> El {
    separator(element, Orientation::Vertical)
}

pub fn decorative(element: El) -> El {
    element.a11y_hidden()
}
