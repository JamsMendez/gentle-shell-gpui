//! Ciel scenes: the CielScenes pages (`assets/ciel`, from CielWin's
//! `Wallpaper/Web`) embedded in the executable and served from memory on an
//! origin of their own (see `browser::Isolation::Ciel`), so they need no
//! network and no CielWin. Which file a request names, the page rewrite and
//! the scene addresses live in [`gentle_core::ciel`]. Where the active
//! agent's scene shows (nowhere, the workspaces sidebar, the right sidebar
//! or the task panel) is a setting (`cielScene`, off by default) kept here;
//! the block itself is the workspace's (`workspace::sidebars::ciel`), which
//! lends a task panel a [`PanelSlot`] to draw it in.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use std::collections::HashMap;

use gentle_core::ciel::{self, Placement, Response, Scene};
use gpui_kit::{
    AnyView, App, AppContext as _, Bounds, Context, Entity, Global, IntoElement,
    ParentElement as _, Pixels, Render, Styled as _, Window, WindowId, canvas, div,
};

use crate::features::browser::WebSurface;
use crate::shared::themes;

/// Bounds measured during a frame's prepaint, read when it paints or when
/// the next frame is laid out.
pub type Measured = Rc<Cell<Option<Bounds<Pixels>>>>;

/// The scene's place at the bottom of a task panel
/// ([`Placement::Panel`]): what the workspace, which owns the scene's page,
/// lends the session view of the active tab's focused agent pane. The
/// session measures the room and the block where they draw; the workspace
/// decides the block's side and what covers it.
#[derive(Clone)]
pub struct PanelSlot {
    /// The panel's cards area as laid out: the room above the block.
    pub room: Measured,
    /// The block as laid out.
    pub block: Measured,
    /// The composer's column as laid out, its menus and prompts included:
    /// the block steps aside where they reach it.
    pub composer: Measured,
    /// The block's side this frame (at 100 %) and the page it shows; `None`
    /// while the room is still measured or too small.
    pub shown: Option<(f32, Entity<WebSurface>)>,
}

impl PartialEq for PanelSlot {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.room, &other.room)
            && Rc::ptr_eq(&self.block, &other.block)
            && Rc::ptr_eq(&self.composer, &other.composer)
            && match (&self.shown, &other.shown) {
                (None, None) => true,
                (Some((a, page)), Some((b, other))) => {
                    a == b && page.entity_id() == other.entity_id()
                }
                _ => false,
            }
    }
}

struct CielSceneChoice(Placement);

impl Global for CielSceneChoice {}

/// Read the saved choice.
pub fn init(cx: &mut App) {
    let placement = themes::store_path().map_or(Placement::Off, |path| read(&path));
    cx.set_global(CielSceneChoice(placement));
}

/// Where the scene shows (Configuration › Appearance › Workspace).
pub fn placement(cx: &App) -> Placement {
    cx.try_global::<CielSceneChoice>()
        .map_or(Placement::Off, |choice| choice.0)
}

/// Move or hide the scene and save the choice; every window redraws.
pub fn set_placement(placement: Placement, cx: &mut App) {
    cx.set_global(CielSceneChoice(placement));
    cx.refresh_windows();
    if let Some(path) = themes::store_path()
        && let Err(err) = write(&path, placement)
    {
        eprintln!("gentle-shell-gpui: could not save the Ciel scene setting: {err}");
    }
}

/// The choice a test runs with, without writing the user's settings.
#[cfg(test)]
pub fn set_for_test(placement: Placement, cx: &mut App) {
    cx.set_global(CielSceneChoice(placement));
}

/// The choice saved in the settings file at `path` (off when missing).
fn read(path: &Path) -> Placement {
    Placement::from_json(themes::read_key(path, ciel::SETTINGS_KEY).as_ref())
}

/// Save the choice in the settings file at `path`, keeping its other keys.
fn write(path: &Path, placement: Placement) -> std::io::Result<()> {
    themes::write_key(path, ciel::SETTINGS_KEY, placement.to_json())
}

/// Where the tooltips drawn this frame are, per window: a tooltip that may
/// reach a Ciel block (the sidebar's tiles, the right sidebar's footer)
/// reports itself here, and the block steps aside from it.
#[derive(Default)]
struct Tooltips(HashMap<WindowId, Bounds<Pixels>>);

impl Global for Tooltips {}

/// Wrap a tooltip so a Ciel block learns where it draws.
pub fn measured_tooltip(tip: AnyView, cx: &mut App) -> AnyView {
    cx.new(|_| MeasuredTooltip { tip }).into()
}

/// [`measured_tooltip`] while the scene goes to `at`; the tooltip as it is
/// otherwise.
pub fn measured_tooltip_at(at: Placement, tip: AnyView, cx: &mut App) -> AnyView {
    if placement(cx) == at {
        measured_tooltip(tip, cx)
    } else {
        tip
    }
}

/// The measured tooltip of `window` this frame, if one draws.
pub fn tooltip_bounds(window: &Window, cx: &App) -> Option<Bounds<Pixels>> {
    cx.try_global::<Tooltips>()
        .and_then(|tips| tips.0.get(&window.window_handle().window_id()))
        .copied()
}

/// Forget `window`'s tooltip before this frame's are laid out (they are
/// laid out after the window's root).
pub fn clear_tooltip(window: &Window, cx: &mut App) {
    if let Some(tips) = cx.try_global::<Tooltips>()
        && tips.0.contains_key(&window.window_handle().window_id())
    {
        cx.global_mut::<Tooltips>()
            .0
            .remove(&window.window_handle().window_id());
    }
}

/// GPUI's tooltip, as placed, measured where it draws.
struct MeasuredTooltip {
    tip: AnyView,
}

impl Render for MeasuredTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().relative().child(self.tip.clone()).child(
            canvas(
                |bounds, window, cx| {
                    cx.default_global::<Tooltips>()
                        .0
                        .insert(window.window_handle().window_id(), bounds);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
    }
}

/// The scheme the scenes are served on, apart from the generative UI
/// sandbox's (`gentleui`).
pub const SCHEME: &str = "ciel";

/// Every embedded scene file, by its path under `assets/ciel`. The shared
/// font's licence (`shared/fonts/OFL.txt`) and `LICENSE` stay in the repo
/// only: nothing the pages load.
const FILES: &[(&str, &[u8])] = {
    macro_rules! files {
        ($($path:literal),* $(,)?) => {
            &[$(($path, include_bytes!(concat!("../../../assets/ciel/", $path)))),*]
        };
    }
    files![
        "processing/index.html",
        "processing/styles.css",
        "processing/js/config.js",
        "processing/js/layers.js",
        "processing/js/main.js",
        "processing/js/math.js",
        "processing/js/nebula.js",
        "processing/js/render-loop.js",
        "processing/js/scene-data.js",
        "processing/js/see-through-hook.js",
        "processing/js/sphere.js",
        "processing/js/sprites.js",
        "explorer/index.html",
        "explorer/styles.css",
        "explorer/js/animate.js",
        "explorer/js/config.js",
        "explorer/js/earth.js",
        "explorer/js/glyphs.js",
        "explorer/js/main.js",
        "explorer/js/math.js",
        "explorer/js/render-loop.js",
        "explorer/js/rings.js",
        "explorer/js/rising-sparks.js",
        "explorer/js/see-through-hook.js",
        "idle/index.html",
        "idle/styles.css",
        "idle/js/animate.js",
        "idle/js/config.js",
        "idle/js/earth.js",
        "idle/js/glyphs.js",
        "idle/js/main.js",
        "idle/js/math.js",
        "idle/js/render-loop.js",
        "idle/js/rings.js",
        "idle/js/see-through-hook.js",
        "shared/fonts/ArchivoBlack-Regular.ttf",
        "shared/js/alert-overlay.js",
    ]
};

fn file(path: &str) -> Option<&'static [u8]> {
    FILES
        .iter()
        .find(|(name, _)| *name == path)
        .map(|(_, bytes)| *bytes)
}

/// The scene origin's answer to a request for `path` (its URL path without
/// the leading `/`): a 404 for anything that isn't a scene file.
pub fn serve(path: &str) -> Response<'static> {
    ciel::respond(path, file)
}

/// `path` on the scene origin. WebView2 maps custom schemes to
/// `http://<scheme>.localhost`.
pub fn origin_url(path: &str) -> String {
    if cfg!(windows) {
        format!("http://{SCHEME}.localhost/{path}")
    } else {
        format!("{SCHEME}://localhost/{path}")
    }
}

/// The address a `WebSurface::ciel` loads to show `scene` (its mini
/// variant at 30 fps), with `alert` on for its remaining milliseconds.
pub fn scene_url(scene: Scene, alert: Option<(ciel::Alert, u64)>) -> String {
    origin_url(&ciel::scene_path_with_alert(scene, alert))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scene_page_is_served_rewritten() {
        let page = serve("processing/index.html");
        assert_eq!(page.status, 200);
        assert_eq!(page.content_type, Some("text/html; charset=utf-8"));
        let html = std::str::from_utf8(&page.body).unwrap();
        assert!(!html.contains("qrc:"));
        assert!(html.contains("script-src 'self'; style-src 'self'; font-src 'self'"));
        assert_eq!(html.matches(ciel::HOST_STYLE_LINK).count(), 1);
    }

    #[test]
    fn every_scene_and_its_files_are_served() {
        for scene in Scene::ALL {
            let page = serve(&format!("{}/index.html", scene.name()));
            assert_eq!(page.status, 200, "{scene:?}");
            let html = String::from_utf8(page.body.into_owned()).unwrap();
            for src in html
                .split("src=\"")
                .skip(1)
                .chain(html.split("href=\"").skip(1))
                .filter_map(|rest| rest.split('"').next())
            {
                let path = match src.strip_prefix("../") {
                    Some(shared) => shared.to_string(),
                    None => format!("{}/{src}", scene.name()),
                };
                assert_eq!(serve(&path).status, 200, "{scene:?} loads {path}");
            }
        }
        let font = serve("shared/fonts/ArchivoBlack-Regular.ttf");
        assert_eq!(font.content_type, Some("font/ttf"));
        assert_eq!(serve(ciel::HOST_STYLE_PATH).status, 200);
    }

    #[test]
    fn anything_else_is_404() {
        for path in [
            "bogus.html",
            "processing/bogus.js",
            "../Cargo.toml",
            "processing/../../Cargo.toml",
            "raphael/index.html",
            "shared/fonts/OFL.txt",
        ] {
            let response = serve(path);
            assert_eq!(response.status, 404, "{path}");
            assert!(response.body.is_empty());
        }
    }

    /// The table names every servable file in `assets/ciel`, and only those.
    #[test]
    fn the_table_matches_the_assets_folder() {
        fn walk(dir: &std::path::Path, root: &std::path::Path, out: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, root, out);
                } else {
                    let relative = path.strip_prefix(root).unwrap();
                    let name = relative
                        .components()
                        .map(|c| c.as_os_str().to_string_lossy().into_owned())
                        .collect::<Vec<_>>()
                        .join("/");
                    if ciel::resolve(&name).is_some() {
                        out.push(name);
                    }
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ciel");
        let mut on_disk = Vec::new();
        walk(&root, &root, &mut on_disk);
        on_disk.sort();
        let mut table: Vec<String> = FILES.iter().map(|(name, _)| name.to_string()).collect();
        table.sort();
        assert_eq!(table, on_disk);
    }

    /// A fresh folder under the system temp dir, removed by the test.
    fn scratch(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gentle-ciel-{tag}-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_scene_setting_is_saved_and_read_back() {
        let dir = scratch("setting");
        let path = dir.join("settings.json");
        assert_eq!(read(&path), Placement::Off, "off without a settings file");
        std::fs::write(&path, r#"{"theme":"Nord"}"#).unwrap();
        assert_eq!(read(&path), Placement::Off, "off without the key");

        write(&path, Placement::Right).unwrap();
        assert_eq!(read(&path), Placement::Right);
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["cielScene"], serde_json::json!("right"));
        assert_eq!(saved["theme"], serde_json::json!("Nord"), "other keys stay");

        write(&path, Placement::Panel).unwrap();
        assert_eq!(read(&path), Placement::Panel);
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["cielScene"], serde_json::json!("panel"));

        write(&path, Placement::Left).unwrap();
        assert_eq!(read(&path), Placement::Left);
        write(&path, Placement::Off).unwrap();
        assert_eq!(read(&path), Placement::Off);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A file saved by the switch this choice replaced keeps its meaning.
    #[test]
    fn the_old_switch_reads_as_the_workspaces_sidebar() {
        let dir = scratch("old-switch");
        let path = dir.join("settings.json");
        std::fs::write(&path, r#"{"cielScene":true}"#).unwrap();
        assert_eq!(read(&path), Placement::Left);
        std::fs::write(&path, r#"{"cielScene":false}"#).unwrap();
        assert_eq!(read(&path), Placement::Off);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn scene_urls_are_on_the_scene_origin() {
        let url = scene_url(Scene::Processing, None);
        assert!(url.ends_with("/processing/index.html?variant=mini&fps=30"));
        assert!(url.starts_with(&origin_url("")));
    }
}
