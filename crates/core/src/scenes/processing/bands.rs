//! T17 (stub): the two white folding bands ("atomic orbits"), back and
//! front passes, owned by this file alone. No images.
//!
//! Source (`processing/js/layers.js` of the newer copy):
//! `FOLDING_BANDS` `:1514`, `foldingBandParameters` `:1519` (mini widths
//! times `MINI_FOLDING_BAND_WIDTH_FACTOR`), `drawAtomicOrbits` `:1531`,
//! `drawAtomicOrbitsFront` `:1539`; `rubberBandDeformation` `:164`,
//! `bandTriangleWave` `:152`, `BAND_ELLIPSE_TILT` `:144`,
//! `foldingBandCompression` `:107`; `miniFoldingBandGeometry` `:274`
//! (segment count `max(48, min(84, round(minD * 0.075)))`);
//! `drawMiniFoldingBand` `:361` (back pass, whole band) and
//! `drawFoldingBandFront` `:437` (front pass, only the segments whose
//! centreline is nearer than the ring's centre, `depth[i] + depth[i + 1] >
//! 0`). Tuning `config.js:63-76`
//! ([`FOLDING_BAND_SPEEDS`](super::FOLDING_BAND_SPEEDS),
//! [`RUBBER_BAND_DEFORM_STRENGTH`](super::RUBBER_BAND_DEFORM_STRENGTH),
//! [`BAND_CIRCUIT_SECONDS`](super::BAND_CIRCUIT_SECONDS),
//! [`BAND_TURNAROUND_FRACTION`](super::BAND_TURNAROUND_FRACTION)) and
//! `:243` ([`MINI_FOLDING_BAND_WIDTH_FACTOR`](super::MINI_FOLDING_BAND_WIDTH_FACTOR)).
//! The 4 s band circuit is derived from `phase` (`seconds = phase / TAU`
//! times `ANIMATION_CYCLE_DURATION`), not a clock of its own.
//!
//! Per band, in its frame rotated by `rot` about the scene centre: the
//! white fill as one [`Op::Polygons`](super::Op) batch of its quads (they
//! may self-intersect; the batch is filled nonzero), the dark edge strokes
//! `rgba(18,36,44, 0.08 + (1 - front) * 0.22)` (per-segment alpha, one
//! `Segments` op), then the left and right outlines in white with their
//! `shadowBlur` (`rgba(255,255,255,0.78)`, `structurePx(12, 1)`) as glow
//! fallback strokes ([`kit::glow`](crate::scenes::kit::glow)). Widths go
//! through [`Layout::structure_px`](super::Layout::structure_px).
//!
//! Public API (T20 calls exactly these; `progress` is
//! [`Clock::progress`](super::Clock)):
//!
//! - `pub fn draw_back(builder: &mut FrameBuilder, layout: &Layout, progress: f64)`
//! - `pub fn draw_front(builder: &mut FrameBuilder, layout: &Layout, progress: f64)`
