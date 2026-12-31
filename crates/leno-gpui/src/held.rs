//! Whether a key press only repeats one that is still held.

use std::time::Duration;

use gpui::{App, Global, InteractiveElement, KeyDownEvent, Keystroke};
use web_time::Instant;

/// One press reaches several elements within this time.
const SAME: Duration = Duration::from_millis(10);
/// The wait before a held key first repeats, and then between repeats. A key-up
/// can be lost, so these are short: a repeat that counts as a press does less
/// harm than a press that does nothing.
const FIRST: Duration = Duration::from_millis(600);
const NEXT: Duration = Duration::from_millis(150);

struct Press {
    key: String,
    at: Instant,
    repeats: bool,
}

#[derive(Default)]
struct Last(Option<Press>);

impl Global for Last {}

/// On a Mac the input method hands keys such as Escape and Backspace back as new
/// presses, so [`KeyDownEvent::is_held`] is not enough there. Bind [`released`]
/// where these keys go.
pub(crate) fn is_held(event: &KeyDownEvent, cx: &mut App) -> bool {
    repeats(&event.keystroke, cx) || event.is_held
}

pub(crate) fn repeats(stroke: &Keystroke, cx: &mut App) -> bool {
    if !cx.platform_info().is_mac() {
        return false;
    }
    let now = cx.background_executor().now();
    let last = &mut cx.default_global::<Last>().0;
    // A Mac sends no key-up while Command is down.
    if stroke.modifiers.platform {
        last.take();
        return false;
    }
    let before = last.take().filter(|press| press.key == stroke.key);
    let repeats = before.is_some_and(|press| {
        let since = now.saturating_duration_since(press.at);
        if since <= SAME {
            return press.repeats;
        }
        since < if press.repeats { NEXT } else { FIRST }
    });
    last.replace(Press {
        key: stroke.key.clone(),
        at: now,
        repeats,
    });
    repeats
}

/// Take the next press as a new one, such as when a layer opens.
pub(crate) fn forget(cx: &mut App) {
    cx.default_global::<Last>().0.take();
}

/// Hear when a key goes up while focus is on or inside the element.
pub(crate) fn released<E: InteractiveElement>(element: E) -> E {
    element.capture_key_up(|_, _, cx| forget(cx))
}
