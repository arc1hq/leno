//! Work that the view finds and only a handler can do, such as moving focus.

use rune::{El, Tx, el};

/// An element that runs `errand` when it appears. A new `serial` makes it appear again.
pub(crate) fn run(key: &str, serial: usize, errand: impl Fn(&mut Tx) + 'static) -> El {
    el().key(format!("{key}-errand-{serial}"))
        .absolute(0.0, 0.0)
        .size(0.0, 0.0)
        .on_mount_any(move |tx| {
            errand(tx);
            tx.live_only();
        })
}
