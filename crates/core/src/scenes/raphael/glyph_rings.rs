//! The glyph-ring system of the mini (`drawGlyphRings`, `layers.js`): the
//! annuli and the mini metrics (`glyph-rings.js`), the five ring delimiters
//! (`paintMiniGlyphRingDelimiters`, `layers.js`), and the gold and blue
//! script rings (`buildMiniSprites` / `buildScriptRingSprites`,
//! `sprites.js`, with the glyphs of [`script_glyphs`]), both turning
//! rigidly (`drawMiniBakedGlyphRing`, `layers.js`).
//!
//! The JS bakes every glyph into a sprite and stamps each ring rotated;
//! GPUI cannot rotate images, so here every glyph is its nib polygons,
//! placed once per short side in ring-local coordinates ([`GlyphRings`])
//! and only rotated per frame. The outline-font look (opaque nib, a
//! `destination-out` punch of the eroded nib, a translucent refill) has no
//! blend mode here, so it becomes geometry: the border batch is the nib
//! outline minus the punch, cut into convex pieces, and the interior batch
//! is the punch itself. In the mini the rim floor erodes the gold nib to
//! nothing, so the gold glyphs are all border, as they look in the JS.
//!
//! The blue ring is the JS's. The gold one departs from it on purpose: it
//! is written with a finer pen ([`GLYPH_RING_GOLD_PEN`]), since its letters
//! are so small that the JS nib closes them into solid blocks.

use super::frame::{
    FrameBuilder, ImageId, Rgb, ScenePoint, WALLPAPER_DISC_GLOW_RADIUS, WALLPAPER_DISC_GLOW_STEP,
};
use super::hexadecagon::{core_radius, wallpaper_core_radius};
use super::{GLYPH_RING_BLUE_OUTER_FACTOR, MINI_RING_RADIUS_FRACTION, MINI_SCENE_ZOOM, TAU};
use crate::scenes::kit::edge_fade::MINI_EDGE_FADE_OUTER;
use crate::scenes::kit::script_glyphs::{
    self, POLYGON_AREA_EPSILON, RING_SCRIPT_EDGE_MARGIN_FACTOR, RING_SCRIPT_EXTRA_LETTERS,
    RING_SCRIPT_LETTER_GAP_FRACTION, RING_SCRIPT_NIB_ANGLE, RING_SCRIPT_NIB_FRACTION,
    RING_SCRIPT_NIB_THIN_FRACTION, RING_SCRIPT_WORD_SPACE_FRACTION, RING_SCRIPT_WORD_SPACE_MIN_PX,
    ScriptStroke, make_script_glyph, nib_glyph_polygons, nib_reach, polygon_area,
    script_ring_layout, subtract_convex,
};

/// Ring (a), clear: from the hexadecagon out to here.
pub const GLYPH_RING_CLEAR_INNER_FACTOR: f64 = 1.05;
pub const GLYPH_RING_CLEAR_OUTER_FACTOR: f64 = 1.25;
/// Ring (b): the gold glyphs.
pub const GLYPH_RING_GOLD_OUTER_FACTOR: f64 = 1.55;
/// Ring (c): clear again, the nebula shows through.
pub const GLYPH_RING_NEBULA_OUTER_FACTOR: f64 = 1.85;
/// The wallpaper's glyph margin at each ring edge; the mini scales it.
pub const GLYPH_RING_EDGE_MARGIN_PX: f64 = 10.0;
/// The wallpaper's gap between glyphs; the mini scales it.
pub const GLYPH_RING_GAP_PX: f64 = 20.0;
pub const GLYPH_RING_GOLD_BASE_SIZE_FRACTION: f64 = 0.5;
pub const GLYPH_RING_GOLD_SLIM_SIZE_FRACTION: f64 = 0.2;
pub const GLYPH_RING_GOLD_COUNT_FACTOR: usize = 3;
pub const GLYPH_RING_GOLD_MIN_GAP_FRACTION: f64 = 0.3;
/// Border rim as a fraction of the stroke body, each side.
pub const GLYPH_RING_BORDER_FRACTION: f64 = 0.2;
pub const GLYPH_RING_BORDER_WIDTH_FLOOR_PX: f64 = 1.0;
/// `rgba(255,205,90,0.97)`: the gold glyphs' opaque-ish border.
pub const GLYPH_RING_GOLD_BORDER_COLOR: (Rgb, f64) = (Rgb::new(255, 205, 90), 0.97);
/// `rgba(255,205,90,0.24)`: the gold glyphs' translucent interior.
pub const GLYPH_RING_GOLD_INTERIOR_COLOR: (Rgb, f64) = (Rgb::new(255, 205, 90), 0.24);
/// `rgba(150,200,255,0.96)`: the blue glyphs' opaque-ish border.
pub const GLYPH_RING_BLUE_BORDER_COLOR: (Rgb, f64) = (Rgb::new(150, 200, 255), 0.96);
/// `rgba(150,200,255,0.22)`: the blue glyphs' translucent interior.
pub const GLYPH_RING_BLUE_INTERIOR_COLOR: (Rgb, f64) = (Rgb::new(150, 200, 255), 0.22);
/// `rgba(255,205,90,0.55)`.
pub const GLYPH_RING_DELIMITER_COLOR: (Rgb, f64) = (Rgb::new(255, 205, 90), 0.55);
pub const GLYPH_RING_DELIMITER_WIDTH: f64 = 2.0;
/// The delimiters' `shadowBlur`, treated as logical pixels.
pub const GLYPH_RING_DELIMITER_GLOW_BLUR: f64 = 10.0;
/// `rgba(255,205,90,0.85)`: the delimiters' `shadowColor`.
pub const GLYPH_RING_DELIMITER_GLOW_COLOR: (Rgb, f64) = (Rgb::new(255, 205, 90), 0.85);
/// Turns per one-way stretch of the clock; opposite signs turn the two
/// rings in opposite directions.
pub const GLYPH_RING_GOLD_ROTATION_SPEED: f64 = 0.48;
pub const GLYPH_RING_BLUE_ROTATION_SPEED: f64 = -0.32;
/// Native only: vertices of each delimiter circle's polyline (under 0.05 px
/// off the true circle up to a 400 px short side).
pub const GLYPH_RING_DELIMITER_SEGMENTS: usize = 128;
/// Native only: punches narrower than this on screen (logical px) are left
/// as border. The JS punches them too, but at this width they do not show,
/// and each one would cut its nib hull into several more convex pieces.
pub const GLYPH_RING_MIN_PUNCH_WIDTH_PX: f64 = 0.3;

/// The broad nib a script ring is written with, and how tightly its
/// letters are packed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScriptPen {
    /// Nib length over the glyph height: the stem width.
    pub nib_fraction: f64,
    /// The least nib thickness, in scene units: the hairline width.
    pub min_thickness: f64,
    /// Letters added beyond what fits at the letter gap.
    pub extra_letters: usize,
}

/// The pen `buildScriptRingSprites` writes both rings with; here, the blue
/// one.
pub const GLYPH_RING_JS_PEN: ScriptPen = ScriptPen {
    nib_fraction: RING_SCRIPT_NIB_FRACTION,
    min_thickness: GLYPH_RING_BORDER_WIDTH_FLOOR_PX,
    extra_letters: RING_SCRIPT_EXTRA_LETTERS,
};
/// Native only: the gold ring's finer pen. Its letters are under 9 px tall
/// in the Companion, where the JS pen fills their counters and the gaps
/// between them.
pub const GLYPH_RING_GOLD_PEN: ScriptPen = ScriptPen {
    nib_fraction: 0.12,
    min_thickness: 0.4,
    extra_letters: 0,
};

/// A ring between two radii, in scene units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Annulus {
    pub inner_radius: f64,
    pub outer_radius: f64,
}

impl Annulus {
    pub fn thickness(&self) -> f64 {
        self.outer_radius - self.inner_radius
    }

    pub fn mid_radius(&self) -> f64 {
        (self.inner_radius + self.outer_radius) / 2.0
    }
}

/// `glyphRingAnnuli`: the four annuli outward from the hexadecagon of
/// radius `r`: clear-inner, gold, clear-outer (nebula), blue.
pub fn glyph_ring_annuli(r: f64) -> [Annulus; 4] {
    let inner = r * GLYPH_RING_CLEAR_INNER_FACTOR;
    let gold_inner = r * GLYPH_RING_CLEAR_OUTER_FACTOR;
    let gold_outer = r * GLYPH_RING_GOLD_OUTER_FACTOR;
    let nebula_outer = r * GLYPH_RING_NEBULA_OUTER_FACTOR;
    let blue_outer = r * GLYPH_RING_BLUE_OUTER_FACTOR;
    let annulus = |inner_radius, outer_radius| Annulus {
        inner_radius,
        outer_radius,
    };
    [
        annulus(inner, gold_inner),
        annulus(gold_inner, gold_outer),
        annulus(gold_outer, nebula_outer),
        annulus(nebula_outer, blue_outer),
    ]
}

/// `glyphRingMiniScale`: the composition's scale against the 1080 px
/// wallpaper the px constants were tuned for.
pub fn glyph_ring_mini_scale(min_d: f64) -> f64 {
    core_radius(min_d) / wallpaper_core_radius(1080.0)
}

/// `glyphRingPxScale` (mini): the mini scales its px constants fully.
pub fn glyph_ring_px_scale(min_d: f64) -> f64 {
    glyph_ring_mini_scale(min_d)
}

/// `glyphRingEdgeMarginPx`.
pub fn glyph_ring_edge_margin_px(min_d: f64) -> f64 {
    GLYPH_RING_EDGE_MARGIN_PX * glyph_ring_px_scale(min_d)
}

/// `glyphRingGapPx`.
pub fn glyph_ring_gap_px(min_d: f64) -> f64 {
    GLYPH_RING_GAP_PX * glyph_ring_px_scale(min_d)
}

/// `glyphRingLinearGapAtRadius`: the gap left between `count` evenly spaced
/// glyphs `glyph_width` wide at `radius`.
pub fn glyph_ring_linear_gap_at_radius(radius: f64, count: usize, glyph_width: f64) -> f64 {
    (TAU / count as f64) * radius - glyph_width
}

/// `glyphRingCountForRing`: as many glyphs as fit `gap` apart at the
/// annulus's mid radius, fewer if their ink would touch at the inner one.
pub fn glyph_ring_count_for_ring(annulus: Annulus, glyph_width: f64, gap: f64) -> usize {
    let circumference = TAU * annulus.mid_radius();
    let mut count = (circumference / (glyph_width + gap)).floor().max(1.0) as usize;
    while count > 1
        && glyph_ring_linear_gap_at_radius(annulus.inner_radius, count, glyph_width) < 0.0
    {
        count -= 1;
    }
    count
}

/// `goldGlyphRingCount`: `GLYPH_RING_GOLD_COUNT_FACTOR` times the standard
/// count, capped at what fits without overlapping. The mini's script ring
/// lays its own glyphs out ([`script_ring_layout`]); this is the gold ring
/// parameter the JS keeps alongside it.
pub fn gold_glyph_ring_count(annulus: Annulus, target_width: f64, min_d: f64) -> usize {
    let thickness = annulus.thickness();
    let standard = glyph_ring_count_for_ring(
        annulus,
        thickness * GLYPH_RING_GOLD_BASE_SIZE_FRACTION,
        glyph_ring_gap_px(min_d),
    );
    let fits = glyph_ring_count_for_ring(
        annulus,
        target_width,
        GLYPH_RING_GOLD_MIN_GAP_FRACTION * target_width,
    );
    (GLYPH_RING_GOLD_COUNT_FACTOR * standard).min(fits)
}

/// `glyphRingOrientationAngle`: the rotation that sends a glyph's local
/// `+y` outward at `ring_angle`.
pub fn glyph_ring_orientation_angle(ring_angle: f64) -> f64 {
    ring_angle - std::f64::consts::FRAC_PI_2
}

/// The gold ring's rotation at clock `progress` (`goldGlyphRingDrawParams`).
pub fn gold_ring_rotation(progress: f64) -> f64 {
    progress * TAU * GLYPH_RING_GOLD_ROTATION_SPEED
}

/// The blue ring's rotation at clock `progress` (`drawGlyphRings`).
pub fn blue_ring_rotation(progress: f64) -> f64 {
    progress * TAU * GLYPH_RING_BLUE_ROTATION_SPEED
}

/// The sizes `buildScriptRingSprites` derives from one annulus, in scene
/// units: the glyph height, the broad nib and its rim, the skeleton scale,
/// the layout radius (the ring's inner ink edge) and gaps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScriptRingMetrics {
    pub margin: f64,
    pub target_height: f64,
    pub nib_length: f64,
    pub nib_thickness: f64,
    pub rim: f64,
    /// `nibReach`, `(x, y)`.
    pub reach: (f64, f64),
    pub scale: f64,
    pub radius: f64,
    pub letter_gap: f64,
    pub word_space: f64,
    /// Glyphs generated before the layout picks how many are drawn.
    pub max_glyphs: usize,
}

/// The metrics of the script ring in `annulus` for a short side `min_d`,
/// written with `pen`.
pub fn script_ring_metrics(annulus: Annulus, min_d: f64, pen: ScriptPen) -> ScriptRingMetrics {
    let margin = glyph_ring_edge_margin_px(min_d) * RING_SCRIPT_EDGE_MARGIN_FACTOR;
    let target_height = annulus.outer_radius - annulus.inner_radius - 2.0 * margin;
    let nib_length = target_height * pen.nib_fraction;
    let nib_thickness = (target_height * RING_SCRIPT_NIB_THIN_FRACTION).max(pen.min_thickness);
    let rim = (nib_length * RING_SCRIPT_NIB_ANGLE.cos() * GLYPH_RING_BORDER_FRACTION)
        .max(GLYPH_RING_BORDER_WIDTH_FLOOR_PX);
    let reach = nib_reach(nib_length, nib_thickness);
    let radius = annulus.inner_radius + margin;
    let letter_gap = target_height * RING_SCRIPT_LETTER_GAP_FRACTION;
    let max_glyphs = ((TAU * radius) / (2.0 * reach.0 + letter_gap)).ceil();
    ScriptRingMetrics {
        margin,
        target_height,
        nib_length,
        nib_thickness,
        rim,
        reach,
        scale: target_height - 2.0 * reach.1,
        radius,
        letter_gap,
        word_space: (target_height * RING_SCRIPT_WORD_SPACE_FRACTION)
            .max(RING_SCRIPT_WORD_SPACE_MIN_PX),
        // A NaN or negative count (an empty frame) generates nothing.
        max_glyphs: if max_glyphs > 0.0 {
            max_glyphs as usize
        } else {
            0
        },
    }
}

/// One glyph of a script ring, in its own frame (`+y` outward, centred on
/// the ring position), scene units.
#[derive(Clone, Debug, PartialEq)]
pub struct RingGlyph {
    /// Its centre angle around the ring before rotation (`ringAngle`).
    pub ring_angle: f64,
    /// Its ink width, nib included.
    pub width: f64,
    /// The opaque pass: one nib hull per skeleton segment.
    pub outline: Vec<Vec<ScenePoint>>,
    /// The eroded nib the JS punches out and refills; may be zero-area.
    pub punch: Vec<Vec<ScenePoint>>,
    /// What is drawn in the border colour: `outline` minus `punch`, convex.
    pub border: Vec<Vec<ScenePoint>>,
    /// What is drawn in the interior colour: the punch hulls at least
    /// [`GLYPH_RING_MIN_PUNCH_WIDTH_PX`] wide on screen.
    pub interior: Vec<Vec<ScenePoint>>,
}

/// `buildScriptRingSprites` without the bitmaps: the glyphs of the script
/// ring in `annulus` seeded by `seed` and written with `pen`, as many as
/// the word layout draws.
pub fn script_ring_glyphs(
    annulus: Annulus,
    min_d: f64,
    seed: u32,
    pen: ScriptPen,
) -> Vec<RingGlyph> {
    let metrics = script_ring_metrics(annulus, min_d, pen);
    let glyphs: Vec<_> = (0..metrics.max_glyphs)
        .map(|i| make_script_glyph(i as u32, seed))
        .collect();
    let widths: Vec<f64> = glyphs
        .iter()
        .map(|glyph| glyph.width * metrics.scale + 2.0 * metrics.reach.0)
        .collect();
    let angles = script_ring_layout(
        &widths,
        metrics.radius,
        metrics.letter_gap,
        metrics.word_space,
        seed,
        pen.extra_letters,
    );
    let eroded_length = metrics.nib_length - 2.0 * metrics.rim;
    let eroded_thickness = (metrics.nib_thickness - 2.0 * metrics.rim).max(0.0);
    angles
        .into_iter()
        .enumerate()
        .map(|(i, ring_angle)| {
            // `transformStrokesForRing` with a uniform scale.
            let strokes: Vec<ScriptStroke> = glyphs[i]
                .strokes
                .iter()
                .map(|stroke| ScriptStroke {
                    points: stroke
                        .points
                        .iter()
                        .map(|&(x, y)| (x * metrics.scale, y * metrics.scale))
                        .collect(),
                    weight: stroke.weight,
                })
                .collect();
            let outline = nib_glyph_polygons(&strokes, metrics.nib_length, metrics.nib_thickness);
            let punch = nib_glyph_polygons(&strokes, eroded_length, eroded_thickness);
            let interior: Vec<_> = punch
                .iter()
                .filter(|polygon| {
                    polygon_area(polygon).abs() > POLYGON_AREA_EPSILON
                        && width_across(polygon) * MINI_SCENE_ZOOM >= GLYPH_RING_MIN_PUNCH_WIDTH_PX
                })
                .cloned()
                .collect();
            RingGlyph {
                ring_angle,
                width: widths[i],
                border: outline_minus(&outline, &interior),
                outline,
                punch,
                interior,
            }
        })
        .collect()
}

/// A convex polygon's width across its longest edge (its area over that
/// edge's length): the stroke width of a nib hull.
fn width_across(polygon: &[ScenePoint]) -> f64 {
    let n = polygon.len();
    let longest = (0..n)
        .map(|i| {
            let (a, b) = (polygon[i], polygon[(i + 1) % n]);
            (b.0 - a.0).hypot(b.1 - a.1)
        })
        .fold(0.0, f64::max);
    if longest > 0.0 {
        polygon_area(polygon).abs() / longest
    } else {
        0.0
    }
}

/// `outline` minus every `cutter`, as convex pieces.
fn outline_minus(outline: &[Vec<ScenePoint>], cutters: &[Vec<ScenePoint>]) -> Vec<Vec<ScenePoint>> {
    let mut pieces = outline.to_vec();
    for cutter in cutters {
        let reach = bounds(cutter);
        pieces = pieces
            .into_iter()
            .flat_map(|piece| {
                if overlaps(bounds(&piece), reach) {
                    subtract_convex(&piece, cutter)
                } else {
                    vec![piece]
                }
            })
            .collect();
    }
    pieces
}

/// `(min_x, min_y, max_x, max_y)`.
fn bounds(polygon: &[ScenePoint]) -> (f64, f64, f64, f64) {
    polygon.iter().fold(
        (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ),
        |(x0, y0, x1, y1), p| (x0.min(p.0), y0.min(p.1), x1.max(p.0), y1.max(p.1)),
    )
}

fn overlaps(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) -> bool {
    a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
}

/// One script ring placed around the frame centre at rotation 0
/// (`drawMiniBakedGlyphRing`'s bake): its glyphs, and their border and
/// interior polygons relative to the centre, in scene units.
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphRing {
    /// The radius the glyph centres sit on (the annulus's mid radius).
    pub radius: f64,
    pub glyphs: Vec<RingGlyph>,
    /// Every glyph's border pieces, glyph by glyph.
    pub border: Vec<Vec<ScenePoint>>,
    /// Every glyph's interior polygons, glyph by glyph.
    pub interior: Vec<Vec<ScenePoint>>,
    pub border_color: (Rgb, f64),
    pub interior_color: (Rgb, f64),
}

impl GlyphRing {
    /// Places `glyphs` on `radius`, each at its `ring_angle`, turned by
    /// [`glyph_ring_orientation_angle`].
    pub fn new(
        glyphs: Vec<RingGlyph>,
        radius: f64,
        border_color: (Rgb, f64),
        interior_color: (Rgb, f64),
    ) -> Self {
        let mut border = Vec::new();
        let mut interior = Vec::new();
        for glyph in &glyphs {
            let (sin, cos) = glyph_ring_orientation_angle(glyph.ring_angle).sin_cos();
            let (x0, y0) = (
                glyph.ring_angle.cos() * radius,
                glyph.ring_angle.sin() * radius,
            );
            let place = |polygon: &Vec<ScenePoint>| -> Vec<ScenePoint> {
                polygon
                    .iter()
                    .map(|&(x, y)| (x0 + x * cos - y * sin, y0 + x * sin + y * cos))
                    .collect()
            };
            border.extend(glyph.border.iter().map(place));
            interior.extend(glyph.interior.iter().map(place));
        }
        Self {
            radius,
            glyphs,
            border,
            interior,
            border_color,
            interior_color,
        }
    }
}

/// Everything the glyph-ring layer needs for one short side, built once
/// per size (`buildMiniSprites`): the annuli and both script rings.
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphRings {
    pub min_d: f64,
    pub core_radius: f64,
    pub annuli: [Annulus; 4],
    pub gold: GlyphRing,
    pub blue: GlyphRing,
}

impl GlyphRings {
    pub fn new(min_d: f64) -> Self {
        let core_radius = core_radius(min_d);
        let annuli = glyph_ring_annuli(core_radius);
        let ring = |annulus: Annulus, seed, pen, border, interior| {
            GlyphRing::new(
                script_ring_glyphs(annulus, min_d, seed, pen),
                annulus.mid_radius(),
                border,
                interior,
            )
        };
        Self {
            min_d,
            core_radius,
            annuli,
            gold: ring(
                annuli[1],
                script_glyphs::RING_SCRIPT_GOLD_SEED,
                GLYPH_RING_GOLD_PEN,
                GLYPH_RING_GOLD_BORDER_COLOR,
                GLYPH_RING_GOLD_INTERIOR_COLOR,
            ),
            blue: ring(
                annuli[3],
                script_glyphs::RING_SCRIPT_BLUE_SEED,
                GLYPH_RING_JS_PEN,
                GLYPH_RING_BLUE_BORDER_COLOR,
                GLYPH_RING_BLUE_INTERIOR_COLOR,
            ),
        }
    }
}

/// The five delimiter radii (`paintMiniGlyphRingDelimiters`): both edges
/// of the inner clear ring, then the outer edge of every other annulus.
pub fn glyph_ring_delimiter_radii(annuli: &[Annulus; 4]) -> [f64; 5] {
    [
        annuli[0].inner_radius,
        annuli[0].outer_radius,
        annuli[1].outer_radius,
        annuli[2].outer_radius,
        annuli[3].outer_radius,
    ]
}

/// How [`raster::bake`](super::raster::bake) bakes [`ImageId::GlyphRingDelimiterGlow`], in bake pixels around
/// the image centre. The image holds only the canvas shadow (Gaussian,
/// sigma = `blur / 2`) of the five concentric circles of `radii`, each
/// stroked opaque with `line_width`, tinted `color` at full alpha, then
/// multiplied by the mini edge fade
/// [`edge_fade_profile`](crate::scenes::kit::edge_fade::edge_fade_profile)`(distance /
/// fade_outer)`; it is `2 * half_size` pixels square. The stamp carries the
/// shadow alpha and scales the image by `core radius on screen /
/// core_radius`. Every mini size puts the edge fade at the same multiple of
/// the core radius, so the fade needs no step of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphRingDelimiterGlowBake {
    pub core_radius: f64,
    pub radii: [f64; 5],
    pub line_width: f64,
    pub blur: f64,
    pub fade_outer: f64,
    pub half_size: f64,
    pub color: Rgb,
}

/// The bake for `blur = core_radius * WALLPAPER_DISC_GLOW_STEP^blur_step`
/// and `line_width = core_radius * WALLPAPER_DISC_GLOW_STEP^width_step`.
pub fn glyph_ring_delimiter_glow_bake(
    blur_step: i16,
    width_step: i16,
) -> GlyphRingDelimiterGlowBake {
    let core_radius = WALLPAPER_DISC_GLOW_RADIUS;
    let radii = glyph_ring_delimiter_radii(&glyph_ring_annuli(core_radius));
    let line_width = core_radius * WALLPAPER_DISC_GLOW_STEP.powi(i32::from(width_step));
    let blur = core_radius * WALLPAPER_DISC_GLOW_STEP.powi(i32::from(blur_step));
    GlyphRingDelimiterGlowBake {
        core_radius,
        radii,
        line_width,
        blur,
        // The fade's outer radius, `MINI_EDGE_FADE_OUTER` of the short side,
        // where the blue outer delimiter is `MINI_RING_RADIUS_FRACTION`.
        fade_outer: core_radius * MINI_EDGE_FADE_OUTER * GLYPH_RING_BLUE_OUTER_FACTOR
            / MINI_RING_RADIUS_FRACTION,
        // `drawMiniGlyphRingDelimiters`'s layer: the outer circle and half
        // its stroke, plus 2 blurs and 2 px.
        half_size: radii[4] + line_width / 2.0 + 2.0 * blur + 2.0,
        color: GLYPH_RING_DELIMITER_GLOW_COLOR.0,
    }
}

/// The 3% step (`WALLPAPER_DISC_GLOW_STEP`) nearest to `ratio`.
fn glow_step(ratio: f64) -> i16 {
    (ratio.ln() / WALLPAPER_DISC_GLOW_STEP.ln())
        .round()
        .clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16
}

/// `drawGlyphRings` (mini): the delimiters with their glow, then the gold
/// and the blue ring at clock `progress`. `rings` must be built for the
/// builder's short side.
pub fn draw_glyph_rings(builder: &mut FrameBuilder, rings: &GlyphRings, progress: f64) {
    let r = rings.core_radius;
    if r <= 0.0 {
        return;
    }
    let (cx, cy) = builder.centre();

    // The glow (`shadowBlur`, under the strokes; `screen` becomes alpha-over).
    let radius_px = r * builder.zoom();
    let blur_step = glow_step(GLYPH_RING_DELIMITER_GLOW_BLUR / radius_px);
    let width_step = glow_step(GLYPH_RING_DELIMITER_WIDTH / r);
    let bake = glyph_ring_delimiter_glow_bake(blur_step, width_step);
    builder.stamp(
        ImageId::GlyphRingDelimiterGlow {
            blur_step,
            width_step,
        },
        (cx, cy),
        bake.half_size * radius_px / bake.core_radius,
        GLYPH_RING_DELIMITER_COLOR.1 * GLYPH_RING_DELIMITER_GLOW_COLOR.1,
    );
    let (color, alpha) = GLYPH_RING_DELIMITER_COLOR;
    for radius in glyph_ring_delimiter_radii(&rings.annuli) {
        let points: Vec<ScenePoint> = (0..GLYPH_RING_DELIMITER_SEGMENTS)
            .map(|i| {
                let t = i as f64 * TAU / GLYPH_RING_DELIMITER_SEGMENTS as f64;
                (cx + t.cos() * radius, cy + t.sin() * radius)
            })
            .collect();
        builder.polyline(color, alpha, GLYPH_RING_DELIMITER_WIDTH, true, &points);
    }

    draw_ring(builder, &rings.gold, gold_ring_rotation(progress));
    draw_ring(builder, &rings.blue, blue_ring_rotation(progress));
}

/// One ring turned rigidly by `rotation` about the centre: its border
/// batch, then its interior batch.
fn draw_ring(builder: &mut FrameBuilder, ring: &GlyphRing, rotation: f64) {
    let (cx, cy) = builder.centre();
    let (sin, cos) = rotation.sin_cos();
    for (polygons, (color, alpha)) in [
        (&ring.border, ring.border_color),
        (&ring.interior, ring.interior_color),
    ] {
        if polygons.is_empty() {
            continue;
        }
        builder.polygons_placed(color, alpha, polygons, |(x, y)| {
            (cx + x * cos - y * sin, cy + x * sin + y * cos)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::MINI_SCENE_ZOOM;
    use super::super::frame::{ImageId, Op, Point};
    use super::super::hexadecagon::{core_radius, wallpaper_core_radius};
    use super::*;
    use crate::scenes::kit::script_glyphs::{POLYGON_AREA_EPSILON, polygon_area};

    /// `animationProgress(12345.678)`.
    const PROGRESS: f64 = 0.41152259999999996;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    fn close32(a: f32, b: f64) {
        assert!((f64::from(a) - b).abs() < 1e-3, "{a} != {b}");
    }

    fn close_points(actual: &[ScenePoint], expected: &[ScenePoint]) {
        assert_eq!(actual.len(), expected.len(), "{actual:?}");
        for (a, e) in actual.iter().zip(expected) {
            close(a.0, e.0);
            close(a.1, e.1);
        }
    }

    fn close_screen(actual: &[Point], expected: &[(f64, f64)]) {
        assert_eq!(actual.len(), expected.len(), "{actual:?}");
        for (a, e) in actual.iter().zip(expected) {
            close32(a.x, e.0);
            close32(a.y, e.1);
        }
    }

    /// The gold ring as the JS writes it, to check the port against its
    /// values.
    fn js_gold_ring(min_d: f64) -> GlyphRing {
        let annulus = glyph_ring_annuli(core_radius(min_d))[1];
        GlyphRing::new(
            script_ring_glyphs(
                annulus,
                min_d,
                script_glyphs::RING_SCRIPT_GOLD_SEED,
                GLYPH_RING_JS_PEN,
            ),
            annulus.mid_radius(),
            GLYPH_RING_GOLD_BORDER_COLOR,
            GLYPH_RING_GOLD_INTERIOR_COLOR,
        )
    }

    #[test]
    fn annuli_and_mini_metrics_match_glyph_rings_js() {
        let expect = |r: f64, radii: [(f64, f64); 4]| {
            let annuli = glyph_ring_annuli(r);
            for (annulus, (inner, outer)) in annuli.iter().zip(radii) {
                close(annulus.inner_radius, inner);
                close(annulus.outer_radius, outer);
            }
        };
        expect(
            core_radius(240.0),
            [
                (31.756583268880277, 37.80545627247652),
                (37.80545627247652, 46.87876577787089),
                (46.87876577787089, 55.95207528326525),
                (55.95207528326525, 71.07425779225586),
            ],
        );
        expect(
            core_radius(288.0),
            [
                (38.107899922656344, 45.36654752697183),
                (45.36654752697183, 56.25451893344508),
                (56.25451893344508, 67.14249033991831),
                (67.14249033991831, 85.28910935070705),
            ],
        );
        close(wallpaper_core_radius(1080.0), 208.51063829787233);
        close(glyph_ring_mini_scale(240.0), 0.14504950569848135);
        close(glyph_ring_px_scale(240.0), 0.14504950569848135);
        close(glyph_ring_edge_margin_px(240.0), 1.4504950569848134);
        close(glyph_ring_gap_px(240.0), 2.900990113969627);
        close(glyph_ring_mini_scale(420.0 - 100.0), 0.19339934093130848);
        for min_d in [240.0, 288.0] {
            let gold = glyph_ring_annuli(core_radius(min_d))[1];
            let width = gold.thickness() * GLYPH_RING_GOLD_SLIM_SIZE_FRACTION;
            assert_eq!(gold_glyph_ring_count(gold, width, min_d), 105);
        }
        close(
            glyph_ring_orientation_angle(1.0),
            1.0 - std::f64::consts::FRAC_PI_2,
        );
    }

    #[test]
    fn ring_rotations_match_draw_glyph_rings() {
        close(gold_ring_rotation(PROGRESS), 1.241122921868324);
        close(blue_ring_rotation(PROGRESS), -0.8274152812455493);
    }

    #[test]
    fn script_ring_metrics_match_build_script_ring_sprites() {
        let annuli = glyph_ring_annuli(core_radius(240.0));
        let gold = script_ring_metrics(annuli[1], 240.0, GLYPH_RING_JS_PEN);
        close(gold.margin, 0.7252475284924067);
        close(gold.target_height, 7.622814448409557);
        close(gold.nib_length, 1.5245628896819114);
        close(gold.nib_thickness, 1.0);
        close(gold.rim, 1.0);
        close(gold.reach.0, 0.9112126220405582);
        close(gold.reach.1, 0.8468026967728978);
        close(gold.scale, 5.929209054863761);
        close(gold.radius, 38.53070380096892);
        close(gold.letter_gap, 0.6098251558727645);
        close(gold.word_space, 4.0);
        assert_eq!(gold.max_glyphs, 100);
        let blue = script_ring_metrics(annuli[3], 240.0, GLYPH_RING_JS_PEN);
        close(blue.target_height, 13.671687452005798);
        close(blue.nib_length, 2.7343374904011597);
        close(blue.reach.0, 1.4067072906945937);
        close(blue.reach.1, 1.1937517989071758);
        close(blue.scale, 11.284183854191447);
        close(blue.radius, 56.67732281175766);
        close(blue.letter_gap, 1.0937349961604639);
        assert_eq!(blue.max_glyphs, 92);
    }

    #[test]
    fn rings_lay_out_the_js_glyphs() {
        let rings = GlyphRings::new(240.0);
        let gold = &js_gold_ring(240.0);
        assert_eq!(gold.glyphs.len(), 50);
        close(gold.radius, 42.34211102517371);
        let angles: Vec<f64> = [0, 1, 5, 7, 49]
            .iter()
            .map(|&i| gold.glyphs[i].ring_angle)
            .collect();
        for (a, e) in angles.iter().zip([
            0.09350389098200551,
            0.28247786482428916,
            0.7408712402149497,
            0.9636426778754494,
            6.13853251650926,
        ]) {
            close(*a, e);
        }
        close(gold.glyphs[0].width, 7.205541455331487);
        close(gold.glyphs[7].width, 5.4465521060226);
        assert_eq!(gold.glyphs[0].outline.len(), 16);
        close_points(
            &gold.glyphs[0].outline[0],
            &[
                (2.204150640299291, 2.9369538749479744),
                (1.9660908182944534, 2.5969692146663825),
                (1.3925143819434074, 1.7778171703773906),
                (0.14366557421333714, 2.6522705196341945),
                (0.3817253962181747, 2.9922551799157864),
                (0.9553018325692207, 3.8114072242047783),
            ],
        );
        close_points(
            gold.glyphs[7].outline.last().unwrap(),
            &[
                (-0.20478295276463254, 2.980676542410815),
                (-0.7783593891156786, 2.161524498121823),
                (-1.536869685667733, 1.4203733662638527),
                (-2.6608336126247965, 2.207381380594976),
                (-2.0872571762737504, 3.0265334248839677),
                (-1.328746879721696, 3.767684556741938),
            ],
        );
        // At 240 px the rim floor eats the whole eroded gold nib: the
        // punch collapses to the skeleton, so the glyphs are all border.
        close_points(
            &gold.glyphs[0].punch[0],
            &[
                (1.292938018258733, 2.9646045274318804),
                (1.0548781962538953, 2.6246198671502885),
            ],
        );
        close_points(
            &gold.glyphs[7].punch[1],
            &[
                (1.5740036089659037, -2.6246198671502885),
                (1.5740036089659037, 0.8458571506911606),
            ],
        );
        assert!(gold.interior.is_empty());
        for glyph in &gold.glyphs {
            assert_eq!(glyph.border, glyph.outline);
        }

        let blue = &rings.blue;
        assert_eq!(blue.glyphs.len(), 42);
        close(blue.radius, 63.513166537760554);
        for (i, e) in [
            (0, 0.0951455392463905),
            (1, 0.3116741654023567),
            (5, 1.0199267717360194),
            (7, 1.30543181911818),
            (41, 6.17088079567731),
        ] {
            close(blue.glyphs[i].ring_angle, e);
        }
        close(blue.glyphs[1].width, 13.759336801323316);
        assert_eq!(blue.glyphs[0].outline.len(), 11);
        close_points(
            &blue.glyphs[0].outline[0],
            &[
                (5.392594441966431, 5.26749217247754),
                (4.939530504611231, 4.620449813416976),
                (4.365954068260185, 3.8012977691279843),
                (2.126115923222044, 5.369649322653344),
                (2.579179860577244, 6.016691681713907),
                (3.15275629692829, 6.835843726002899),
            ],
        );
        close_points(
            &blue.glyphs[0].punch[0],
            &[
                (4.286654179501917, 5.431492586684089),
                (3.833590242146717, 4.784450227623526),
                (3.2320561856865586, 5.205648908446794),
                (3.6851201230417585, 5.852691267507358),
            ],
        );
        close_points(
            &blue.glyphs[7].punch[1],
            &[
                (4.954336125509324, -5.205648908446794),
                (4.352802069049166, -4.784450227623526),
                (4.352802069049166, 5.205648908446794),
                (4.954336125509324, 4.784450227623526),
            ],
        );
    }

    #[test]
    fn the_border_is_the_outline_minus_the_visible_punch() {
        let rings = GlyphRings::new(240.0);
        for glyph in &rings.blue.glyphs {
            assert!(glyph.interior.iter().all(|p| glyph.punch.contains(p)));
            assert!(glyph.border.len() > glyph.outline.len());
            for punch in &glyph.interior {
                let n = punch.len() as f64;
                let centre = (
                    punch.iter().map(|p| p.0).sum::<f64>() / n,
                    punch.iter().map(|p| p.1).sum::<f64>() / n,
                );
                for piece in &glyph.border {
                    assert!(
                        !strictly_inside(piece, centre),
                        "{piece:?} covers {centre:?}"
                    );
                }
            }
        }
        // Most blue punches are about 0.8 px wide on screen; the hairline
        // slivers under GLYPH_RING_MIN_PUNCH_WIDTH_PX are left as border.
        let interior = rings.blue.interior.len();
        let punches: usize = rings.blue.glyphs.iter().map(|g| g.punch.len()).sum();
        assert!(
            interior > punches * 8 / 10 && interior < punches,
            "{interior} of {punches}"
        );
        // At 320 px the gold punch is a 0.04 px sliver: the glyphs stay all
        // border, as they look in the JS.
        let gold = js_gold_ring(320.0);
        assert!(gold.interior.is_empty());
        for glyph in &gold.glyphs {
            assert!(
                glyph
                    .punch
                    .iter()
                    .any(|p| polygon_area(p).abs() > POLYGON_AREA_EPSILON)
            );
            assert_eq!(glyph.border, glyph.outline);
        }
    }

    /// The Companion shows the scene at 200 px in a sidebar of the default
    /// width, and up to that size in narrower ones.
    #[test]
    fn the_gold_letters_stay_open_at_the_companion_size() {
        let min_d = 200.0;
        let annulus = glyph_ring_annuli(core_radius(min_d))[1];
        // The clear space between two neighbouring stems, on screen.
        let counter = |pen| {
            let metrics = script_ring_metrics(annulus, min_d, pen);
            let pitch = script_glyphs::RING_SCRIPT_STEM_PITCH * metrics.scale;
            (pitch - 2.0 * metrics.reach.0) * MINI_SCENE_ZOOM
        };
        assert!(counter(GLYPH_RING_JS_PEN) < 0.0);
        assert!(counter(GLYPH_RING_GOLD_PEN) > 1.0);

        let gold = GlyphRings::new(min_d).gold;
        let metrics = script_ring_metrics(annulus, min_d, GLYPH_RING_GOLD_PEN);
        for pair in gold.glyphs.windows(2) {
            let arc = (pair[1].ring_angle - pair[0].ring_angle) * metrics.radius;
            let gap = arc - (pair[0].width + pair[1].width) / 2.0;
            assert!(gap > metrics.letter_gap - 1e-9, "{gap}");
        }
        // Still solid gold, with no translucent interior.
        assert!(gold.interior.is_empty());
        assert!(gold.glyphs.iter().all(|g| g.border == g.outline));
    }

    fn strictly_inside(polygon: &[ScenePoint], p: ScenePoint) -> bool {
        let n = polygon.len();
        let sides: Vec<f64> = (0..n)
            .map(|i| {
                let (a, b) = (polygon[i], polygon[(i + 1) % n]);
                (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
            })
            .collect();
        sides.iter().all(|s| *s > 1e-9) || sides.iter().all(|s| *s < -1e-9)
    }

    #[test]
    fn glyph_counts_follow_the_short_side() {
        let (gold, rings) = (js_gold_ring(288.0), GlyphRings::new(288.0));
        assert_eq!((gold.glyphs.len(), rings.blue.glyphs.len()), (51, 42));
        close(gold.glyphs[0].ring_angle, 0.09387184418713658);
        close(rings.blue.glyphs[2].ring_angle, 0.5193509651169953);
        let (gold, rings) = (js_gold_ring(320.0), GlyphRings::new(320.0));
        assert_eq!((gold.glyphs.len(), rings.blue.glyphs.len()), (51, 42));
        close(gold.glyphs[5].ring_angle, 0.7370066256981095);
        close(rings.blue.glyphs[5].ring_angle, 1.0195668479730329);
    }

    fn polygon_ops(ops: &[Op]) -> Vec<(Rgb, f32, &Vec<Vec<Point>>)> {
        ops.iter()
            .filter_map(|op| match op {
                Op::Polygons {
                    color,
                    alpha,
                    polygons,
                } => Some((*color, *alpha, polygons)),
                _ => None,
            })
            .collect()
    }

    /// Whether some polygon of `batch` has a vertex at `expected`: an
    /// outline corner stays a corner of a border piece after the punch.
    fn has_vertex(batch: &[Vec<Point>], expected: (f64, f64)) -> bool {
        batch.iter().flatten().any(|p| {
            (f64::from(p.x) - expected.0).abs() < 1e-3 && (f64::from(p.y) - expected.1).abs() < 1e-3
        })
    }

    #[test]
    fn rotating_rings_land_where_the_js_stamps_them() {
        for (width, height, gold_vertices, blue_interior) in [
            (
                240.0,
                240.0,
                [
                    (137.2043668239311, 178.76416496722496),
                    (88.93478678935593, 163.22191473786927),
                ],
                [
                    (185.38120669639017, 53.435613959367345),
                    (185.14040567041937, 54.47499270884086),
                    (186.10668199934014, 54.6988575237539),
                    (186.347483025311, 53.65947877428037),
                ],
            ),
            (
                320.0,
                420.0,
                [
                    (182.8485547687879, 288.3762370804192),
                    (119.14906504242998, 268.03738207134427),
                ],
                [
                    (246.78737029465253, 120.92668254481211),
                    (246.46045951529157, 122.33766770604034),
                    (248.62605411869365, 122.8394137477646),
                    (248.9529648980546, 121.42842858653644),
                ],
            ),
        ] {
            let min_d = f64::min(width, height);
            let mut rings = GlyphRings::new(min_d);
            rings.gold = js_gold_ring(min_d);
            let mut builder = FrameBuilder::new(
                width as f32,
                height as f32,
                crate::scenes::raphael::MINI_SCENE_ZOOM,
            );
            draw_glyph_rings(&mut builder, &rings, PROGRESS);
            let ops = builder.finish().ops;
            let batches = polygon_ops(&ops);
            assert_eq!(batches.len(), 3, "gold border, blue border, blue interior");
            let (color, alpha, gold) = batches[0];
            assert_eq!(color, GLYPH_RING_GOLD_BORDER_COLOR.0);
            close32(alpha, 0.97);
            for vertex in gold_vertices {
                assert!(has_vertex(gold, vertex), "{vertex:?}");
            }
            assert_eq!(batches[1].0, GLYPH_RING_BLUE_BORDER_COLOR.0);
            close32(batches[1].1, 0.96);
            let (color, alpha, interior) = batches[2];
            assert_eq!(color, GLYPH_RING_BLUE_INTERIOR_COLOR.0);
            close32(alpha, 0.22);
            close_screen(&interior[0], &blue_interior);
        }
    }

    #[test]
    fn delimiters_are_five_glowing_gold_circles() {
        let rings = GlyphRings::new(240.0);
        let mut builder = FrameBuilder::new(240.0, 240.0, crate::scenes::raphael::MINI_SCENE_ZOOM);
        draw_glyph_rings(&mut builder, &rings, PROGRESS);
        let ops = builder.finish().ops;
        let Op::Stamp {
            image,
            centre,
            half_size,
            alpha,
        } = ops[0]
        else {
            panic!("{:?}", ops[0]);
        };
        assert_eq!((centre.x, centre.y), (120.0, 120.0));
        close32(alpha, 0.55 * 0.85);
        let ImageId::GlyphRingDelimiterGlow {
            blur_step,
            width_step,
        } = image
        else {
            panic!("{image:?}");
        };
        let bake = glyph_ring_delimiter_glow_bake(blur_step, width_step);
        let radius_px = core_radius(240.0) * MINI_SCENE_ZOOM;
        let unit = radius_px / bake.core_radius;
        close32(half_size, bake.half_size * unit);
        let blur = bake.blur * unit;
        assert!((blur - 10.0).abs() < 0.015 * 10.0, "{blur}");
        let width = bake.line_width * unit;
        assert!(
            (width - 2.0 * MINI_SCENE_ZOOM).abs() < 0.015 * 2.0 * MINI_SCENE_ZOOM,
            "{width}"
        );
        close(bake.core_radius, 64.0);
        let factors = [1.05, 1.25, 1.55, 1.85, 2.35];
        for (radius, factor) in bake.radii.iter().zip(factors) {
            close(*radius, 64.0 * factor);
        }
        // The edge fade, 0.48 of the short side, in core radii.
        close(bake.fade_outer, 64.0 * 0.48 * 2.35 / 0.40);
        close(
            bake.half_size,
            64.0 * 2.35 + bake.line_width / 2.0 + 2.0 * bake.blur + 2.0,
        );
        assert_eq!(bake.color, Rgb::new(255, 205, 90));

        let circles: Vec<_> = ops[1..6]
            .iter()
            .map(|op| match op {
                Op::Polyline {
                    color,
                    alpha,
                    width,
                    closed,
                    points,
                } => (*color, *alpha, *width, *closed, points),
                other => panic!("{other:?}"),
            })
            .collect();
        let annuli = glyph_ring_annuli(core_radius(240.0));
        let radii = glyph_ring_delimiter_radii(&annuli);
        close(radii[0], annuli[0].inner_radius);
        close(radii[4], annuli[3].outer_radius);
        for ((color, alpha, width, closed, points), radius) in circles.into_iter().zip(radii) {
            assert_eq!(color, Rgb::new(255, 205, 90));
            close32(alpha, 0.55);
            close32(width, 2.0 * MINI_SCENE_ZOOM);
            assert!(closed);
            assert!(points.len() >= 96);
            let on_screen = radius * MINI_SCENE_ZOOM;
            for p in points {
                let d = f64::from(p.x - 120.0).hypot(f64::from(p.y - 120.0));
                assert!((d - on_screen).abs() < 1e-3, "{d} != {on_screen}");
            }
        }
        // The blue ring's outer delimiter is 0.40 of the short side.
        close(radii[4] * MINI_SCENE_ZOOM, 96.0);
    }

    #[test]
    fn an_empty_frame_has_no_rings() {
        let rings = GlyphRings::new(0.0);
        assert!(rings.gold.glyphs.is_empty() && rings.blue.glyphs.is_empty());
        let mut builder = FrameBuilder::new(0.0, 0.0, crate::scenes::raphael::MINI_SCENE_ZOOM);
        draw_glyph_rings(&mut builder, &rings, PROGRESS);
        assert!(builder.finish().ops.is_empty());
    }
}
