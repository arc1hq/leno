//! Helpers for unit tests.

use std::fs;
use std::path::PathBuf;

/// An empty folder below the system's temporary one.
pub fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir()
        .join(format!("leno-cli-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path.canonicalize().unwrap()
}
