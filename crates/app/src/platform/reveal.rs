//! Showing a file or folder in the system's file manager (Finder, File
//! Explorer, the Linux file manager). On Windows the Shell turns down the
//! `\\?\` spelling canonical paths take (a WSL workspace's
//! `\\?\UNC\wsl.localhost\…`), so the path is handed over without it
//! ([`gentle_core::paths::explorer_path`]); the stored path keeps it.

use std::path::Path;

use gpui_kit::App;

/// `path` shown in the system's file manager, as GPUI's `reveal_path` does.
pub fn reveal(cx: &App, path: &Path) {
    #[cfg(windows)]
    if let Some(text) = path.to_str() {
        let spelled = gentle_core::paths::explorer_path(text);
        cx.reveal_path(Path::new(spelled.as_ref()));
        return;
    }
    cx.reveal_path(path);
}
