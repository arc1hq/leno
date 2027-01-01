//! Item types (`item`), the versions bundled with this CLI (`bundle`) and the
//! generator (`build`). For the rest of the CLI:
//!
//! - `item::Item::parse` and `item::Index::parse` read downloaded JSON.
//! - `bundle::index(version, "gpui")` and `bundle::item(version, "gpui", "button")` need
//!   no network.
//! - `build::run(args)` is `leno registry ..`, behind the feature `build`. `args`
//!   starts after `registry`. It must compile without the feature `bundle`.

#[cfg(feature = "build")]
pub mod build;
#[cfg(feature = "bundle")]
pub mod bundle;
pub mod item;
pub mod kit;

/// The first lines of a generated `mod.rs`.
pub const MOD_HEADER: &str = "\
#![allow(
    dead_code,
    missing_docs,
    unreachable_pub,
    unused_imports,
    unused_macros,
    clippy::nursery,
    clippy::pedantic,
    reason = \"copied components\"
)]
";
