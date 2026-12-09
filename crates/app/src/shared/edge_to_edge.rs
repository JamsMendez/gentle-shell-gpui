//! Edge to edge: the person's choice in Configuration › Appearance to drop
//! the space round the window's contour, so the panels reach its left,
//! right and bottom edges with square corners. Saved as `edgeToEdge`
//! (`true` or `false`) in the app's settings file; missing means off.

use gpui_kit::*;

use crate::shared::themes;

const KEY: &str = "edgeToEdge";

struct EdgeToEdgeChoice(bool);

impl Global for EdgeToEdgeChoice {}

/// Read the saved choice: off unless it is `true`.
pub fn init(cx: &mut App) {
    let on = themes::store_path()
        .and_then(|path| themes::read_key(&path, KEY))
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    cx.set_global(EdgeToEdgeChoice(on));
}

/// Whether the panels reach the window's edges.
pub fn on(cx: &App) -> bool {
    cx.try_global::<EdgeToEdgeChoice>().is_some_and(|c| c.0)
}

/// Choose and save it; every window redraws with it.
pub fn set(on: bool, cx: &mut App) {
    cx.set_global(EdgeToEdgeChoice(on));
    cx.refresh_windows();
    if let Some(path) = themes::store_path() {
        cx.background_executor()
            .spawn(async move {
                if let Err(err) = themes::write_key(&path, KEY, on.into()) {
                    eprintln!("gentle-shell-gpui: could not save edge to edge: {err}");
                }
            })
            .detach();
    }
}
