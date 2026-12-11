//! T18 (stub): the segmented sphere, owned by this file alone. No images.
//!
//! Source: `processing/js/sphere.js:30-292` (candidates, descriptors,
//! travel, rotation; the mini piece state is `miniSegmentedSphereFrame`
//! `:241` and `miniSegmentedSpherePieceState` `:256`), and in
//! `processing/js/layers.js` `drawMiniSegmentedSphere` `:1143` with the
//! mini piece drawers `:1074-1141` (`drawMiniSolidSquareSpherePiece`,
//! `drawMiniOutlineRectangleSpherePiece`, `drawMiniGriddedRectangleSpherePiece`).
//! Glow sprites: `GLOW_STYLES` in `processing/js/sprites.js:109-116`
//! (`paintGlowRect` `:119`). Tuning `config.js:117-139` and `:167-181`
//! (the `SPHERE_*`, `SEGMENTED_SPHERE_*`, `SOLID_SQUARE_*`,
//! `OUTLINE_RECTANGLE_*` and `GRIDDED_RECTANGLE_*` constants in
//! [`super`]).
//!
//! Seeds: candidate order key `mulberry32((2 + i * 0x9e3779b9) >>> 0)`
//! (`sphereCandidateOrderKey`, `sphere.js:109`) and size variation
//! `mulberry32((0x5f3759df + index * 0x9e3779b9) >>> 0)`
//! (`segmentedSphereVariation`, `:84`); no shared `rnd`. Pin values from
//! the JS under `node`.
//!
//! Native fallbacks: `screen` becomes alpha-over; each rotated blurred
//! glow sprite becomes 1-2 expanded, fainter polygons under the piece;
//! per-piece fill alpha means one op per piece (or batches quantized by
//! alpha); stroke widths go through
//! [`Layout::structure_px`](super::Layout::structure_px).
//!
//! Public API (T20 calls exactly these; `progress` is
//! [`Clock::progress`](super::Clock)):
//!
//! - `pub struct SegmentedSphere`, `Clone + Debug`, holding the seeded
//!   descriptors (built once per scene).
//! - `pub fn SegmentedSphere::new() -> Self`
//! - `pub fn SegmentedSphere::draw(&self, builder: &mut FrameBuilder, layout: &Layout, progress: f64)`
