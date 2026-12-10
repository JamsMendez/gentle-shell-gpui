//! Ciel scenes: the CielScenes pages (`assets/ciel`, from CielWin's
//! `Wallpaper/Web`) embedded in the executable and served from memory on an
//! origin of their own (see `browser::Isolation::Ciel`), so they need no
//! network and no CielWin. Which file a request names, the page rewrite and
//! the scene addresses live in [`gentle_core::ciel`].

use gentle_core::ciel::{self, Response, Scene};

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
/// variant at 30 fps).
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the sidebar scene block (odd/tasks/ciel-agent-scene.md T3) loads it"
    )
)]
pub fn scene_url(scene: Scene) -> String {
    origin_url(&ciel::scene_path(scene))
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

    #[test]
    fn scene_urls_are_on_the_scene_origin() {
        let url = scene_url(Scene::Processing);
        assert!(url.ends_with("/processing/index.html?variant=mini&fps=30"));
        assert!(url.starts_with(&origin_url("")));
    }
}
