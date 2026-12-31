pub use leno::pattern::progress::Progress as Range;
use rune::El;

/// Rune leaves meters out of the browser's accessibility tree, but not progress bars.
const ROLE: &str = if cfg!(target_arch = "wasm32") {
    "progressbar"
} else {
    "meter"
};

/// Report a measurement. An unknown value reads as the start of the range.
pub fn meter(element: El, range: Range, words: Option<String>) -> El {
    let (min, max) = (range.min(), range.max());
    let element =
        element
            .role(ROLE)
            .range_value(range.value().unwrap_or(min), min.min(max), max.max(min));
    match words {
        Some(words) => element.a11y_value(words),
        None => element,
    }
}
