//! T19 (stub): the centre of the scene, owned by this file alone: base
//! disc, orbit blocks, octagon, tetrahedron, perspective rays and cyan
//! core, plus the bakes of [`ImageId::CoreGlow`],
//! [`ImageId::CoreDiscGlow`] and [`ImageId::SceneBase`] (their specs are
//! on the variants).
//!
//! Source (`processing/js/`):
//!
//! - base disc: `main.js` `render` (`drawMiniSceneBase(ctx, cx, cy, minD *
//!   0.32, minD * 0.40)` after the scene, `destination-over`, so painted
//!   first here), `render-loop.js:80-112`, colour
//!   [`MINI_SCENE_BASE_RGB`](crate::scenes::raphael::scene_base::MINI_SCENE_BASE_RGB)
//!   / `MINI_SCENE_BASE_ALPHA`;
//! - orbit blocks: `layers.js:1202-1271` (`orbitBlockTiltShape`,
//!   `orbitBlockRadius`, `drawOrbitBlocks`; fill `rgba(255,252,238,0.70)`,
//!   glow sprite `'orbit-block'` `sprites.js:115`, blur
//!   `structurePx(ORBIT_BLOCK_GLOW_BLUR, 1)`, alpha
//!   `ORBIT_BLOCK_GLOW_ALPHA * ORBIT_BLOCK_OPACITY`); tuning
//!   `config.js:79-94`, `:304-305`. Phases: `createOrbitBlocks`
//!   (`scene-data.js:67-75`) takes ONE draw from the shared `rnd =
//!   mulberry32(0x4a77cafe)` (`math.js:27`) after it has fed, in order,
//!   `BASE_STAR_COUNT` (1280) `seededStar`s (`scene-data.js:12-27`, 8 or 9
//!   draws each: `glint` draws only when `bright`), 72 radial streaks
//!   (`:35-43`, 7 or 8 draws: `width` draws a second time only when its
//!   first draw is `>= 0.16`), 34 aurora blobs (`:47-55`, 7 draws) and
//!   180 grain specks (`:57-63`, 5 or 6 draws: `size` likewise at
//!   `>= 0.14`); replay that stream exactly and pin the offset under
//!   `node`;
//! - octagon: `layers.js:1350-1456` (`octagonMiniStrokeK` uses
//!   [`MINI_POLYGON_STROKE_PX`](crate::scenes::raphael::hexadecagon::MINI_POLYGON_STROKE_PX),
//!   `octagonVisibleOuterRadius`, `drawCentralOctagon`; the mini takes the
//!   `shadowBlur` path, `pulseBlur = (20 + pulse * 18) * miniK`: draw it
//!   as glow fallback strokes under the polyline, not as a baked image,
//!   since the octagon turns);
//! - tetrahedron: `layers.js:1273-1321` (`rotate3`, `perspectiveScale`,
//!   `project3`, `TETRAHEDRON_VERTICES`, `tetrahedronState`) and
//!   `drawTriangularPrism` `:1458` (`stampGlowLine('prism-edge', …)` as
//!   glow fallback strokes); tuning `config.js:98`, `:141-146`;
//! - rays: `drawMiniPerspectiveRays` `layers.js:788`: call
//!   [`raphael::rays::draw_perspective_rays`](crate::scenes::raphael::rays::draw_perspective_rays)
//!   with the rays of
//!   [`create_foreground_inclined_rays`](crate::scenes::raphael::rays::create_foreground_inclined_rays)`(FOREGROUND_INCLINED_RAY_COUNT)`
//!   (same seeds), `layout.centre()`,
//!   [`MINI_SCENE_ZOOM`](super::MINI_SCENE_ZOOM) and
//!   [`Layout::glow_style`](super::Layout::glow_style);
//! - core: `drawMiniCentralCore` `layers.js:1568-1629`: spokes through
//!   [`raphael::central_core::draw_central_core_spokes`](crate::scenes::raphael::central_core::draw_central_core_spokes)
//!   with `layout.centre()` and `layout.glow_style()`, then the
//!   [`ImageId::CoreGlow`] stamp (radius `r * 5.1`), the
//!   [`ImageId::CoreDiscGlow`] stamp and the disc (`r * 0.88`,
//!   `rgba(255,255,245,0.96)`), with `r = minD *
//!   normalized_central_core_radius(phase)`.
//!
//! Public API (T20 calls exactly these, in the paint order of
//! [`super`]; `clock` values from [`Clock`](super::Clock)):
//!
//! - `pub struct Centre`, `Clone + Debug`, holding the orbit-block phases
//!   and the inclined rays (built once per scene).
//! - `pub fn Centre::new() -> Self`
//! - `pub fn Centre::draw_base(&self, builder: &mut FrameBuilder, layout: &Layout)`
//! - `pub fn Centre::draw_orbit_blocks(&self, builder: &mut FrameBuilder, layout: &Layout, phase: f64)`
//! - `pub fn Centre::draw_octagon(&self, builder: &mut FrameBuilder, layout: &Layout, progress: f64, pulse: f64)`
//! - `pub fn Centre::draw_tetrahedron(&self, builder: &mut FrameBuilder, layout: &Layout, progress: f64)`
//! - `pub fn Centre::draw_rays(&self, builder: &mut FrameBuilder, layout: &Layout, phase: f64)`
//! - `pub fn Centre::draw_core(&self, builder: &mut FrameBuilder, layout: &Layout, phase: f64)`
//! - `pub fn bake(image: &ImageId) -> Bitmap` (already declared below):
//!   the three centre images; [`ImageId::Nebula`] is not this file's and
//!   may return an empty bitmap.

use super::ImageId;
use crate::scenes::kit::raster::Bitmap;

/// Stub until T19: an empty bitmap for every image.
pub fn bake(_image: &ImageId) -> Bitmap {
    Bitmap::default()
}
