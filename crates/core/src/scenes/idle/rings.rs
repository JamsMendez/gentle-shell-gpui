//! The Idle scene's rings (`rings.js`, `glyphs.js`): disc border, ring
//! contents, inner ring and ring bases, mini variant (`renderFrame`,
//! `animate.js`).
//!
//! The JS bakes each of the six rotating rings once into an offscreen
//! canvas (`buildRingCaches`, with `bakingRingContent` so every lighting
//! call reads 1) and stamps it rotated by `speed * t` every frame; the mini
//! skips the lighting mask. GPUI cannot rotate images, so here every ring is
//! its geometry at rotation 0, built once per frame size ([`RingLayout`]),
//! one convex polygon batch per colour, turned rigidly about the centre per
//! frame, as the Raphael glyph rings are (the app keeps one turning mask per
//! batch). Every stroke the bake draws (brush edges, ticks, dividers,
//! boundary circles) becomes filled polygons too, so a ring is one batch
//! per colour.
//!
//! Sizes: the mini fits the composition to [`mini_scene_basis`], but the
//! ruler, paragraph and outer glyph rings size their details from
//! [`scene_basis`] of the frame (`rings.js` calls `sceneBasis(W, H)`), a
//! quirk kept as is. The Greek letters are DejaVu Serif Bold outlines
//! (`greek_outlines.rs`, feature log L26).

mod content;
#[path = "greek_outlines.rs"]
mod greek_outlines;

use crate::scenes::kit::frame::{FrameBuilder, LineCap, Rgb, SceneLine, ScenePoint};
use crate::scenes::kit::math::{clamp01, mix};
use crate::scenes::kit::script_glyphs::polygon_area;
use std::f64::consts::{PI, TAU};
use std::sync::{Arc, Mutex, PoisonError};

pub use content::{
    Bristle, CONSTELLATION_DOT_SEGMENTS, ConstellationFigure, ConstellationSegment,
    GREEK_LOWERCASE, GREEK_UPPERCASE, SeededRings, script_glyph_unit_polygons,
};

/// Every glyph stroke stays inside `[-0.45, 0.45]` of its unit box.
pub const GLYPH_LOCAL_HALF_EXTENT: f64 = 0.45;
pub const GLYPH_STROKE_HALF_WIDTH_LOCAL: f64 = 0.045;
pub const GLYPH_MAX_LOCAL_FULL_EXTENT: f64 =
    2.0 * (GLYPH_LOCAL_HALF_EXTENT + GLYPH_STROKE_HALF_WIDTH_LOCAL);
/// The shared script pool (`GLYPH_TEXT_POOL_SIZE`, `SCRIPT_TEXT_POOL`).
pub const GLYPH_TEXT_POOL_SIZE: usize = 96;
/// `SCRIPT_TEXT_POOL`'s seed (`makeScriptGlyph(i, 0x1a2b3c4d)`).
pub const SCRIPT_TEXT_POOL_SEED: u32 = 0x1a2b_3c4d;

pub const CENTER_X_FRACTION: f64 = 0.503;
pub const CENTER_Y_FRACTION: f64 = 0.5;
pub const DISC_EDGE_MARGIN_PX: f64 = 25.0;
pub const SCENE_BASIS_MIN_PX: f64 = 10.0;
pub const MINI_RING_RADIUS_FRACTION: f64 = 0.40;
/// `rgba(1,4,10,0.9)`: the occluding base under every mini ring band.
pub const MINI_RING_BASE_COLOR: (Rgb, f64) = (Rgb::new(1, 4, 10), 0.9);

pub const INNER_RING_RADIUS_FRACTION: f64 = 0.2982;
/// `rgba(210,210,210,0.35)`.
pub const INNER_RING_COLOR: (Rgb, f64) = (Rgb::new(210, 210, 210), 0.35);
pub const INNER_RING_WIDTH: f64 = 1.0;

pub const CONSTELLATION_RING_INNER_RADIUS_FRACTION: f64 = 0.30;
pub const CONSTELLATION_RING_OUTER_RADIUS_FRACTION: f64 = 0.372;
pub const CONSTELLATION_COUNT: usize = 16;
/// Of the ring's thickness each figure's bounding box may fill.
pub const CONSTELLATION_FIGURE_MARGIN: f64 = 0.55;
pub const CONSTELLATION_DOT_RADIUS: f64 = 2.75;
/// `rgba(235,235,235,0.85)`.
pub const CONSTELLATION_LINE_COLOR: (Rgb, f64) = (Rgb::new(235, 235, 235), 0.85);
/// `rgba(255,255,255,0.98)`.
pub const CONSTELLATION_DOT_COLOR: (Rgb, f64) = (Rgb::new(255, 255, 255), 0.98);
/// `rgba(235,235,235,0.5)`.
pub const CONSTELLATION_BOUNDARY_COLOR: (Rgb, f64) = (Rgb::new(235, 235, 235), 0.5);
pub const CONSTELLATION_LINE_WIDTH: f64 = 2.5;
/// `makeConstellations(CONSTELLATION_COUNT, 0x2c3e50a1)`.
pub const CONSTELLATION_POOL_SEED: u32 = 0x2c3e_50a1;
pub const CONSTELLATION_BRUSH_WOBBLE_AMPLITUDE: f64 = 0.06;
pub const CONSTELLATION_BRUSH_WOBBLE_HARMONIC_WEIGHT: f64 = 0.35;
pub const CONSTELLATION_BRUSH_TAPER_MIN_FRACTION: f64 = 0.18;
pub const CONSTELLATION_BRUSH_WIDTH_JITTER_MIN: f64 = 0.75;
pub const CONSTELLATION_BRUSH_WIDTH_JITTER_MAX: f64 = 1.25;
pub const CONSTELLATION_BRUSH_SEGMENTS: usize = 10;
pub const CONSTELLATION_BRUSH_BRISTLE_COUNT: usize = 2;
pub const CONSTELLATION_BRUSH_BRISTLE_OFFSET_FRACTION: f64 = 0.6;
pub const CONSTELLATION_BRUSH_BRISTLE_WIDTH_SCALE: f64 = 0.4;
pub const CONSTELLATION_BRUSH_BRISTLE_ALPHA: f64 = 0.35;
/// `MINI_CONSTELLATION_REFERENCE_SCREEN`: the screen the px sizes were
/// tuned on, `(width, height)`.
pub const MINI_CONSTELLATION_REFERENCE_SCREEN: (f64, f64) = (3440.0, 1440.0);
pub const MINI_CONSTELLATION_MIN_PX: f64 = 0.5;
/// The constellation ring's and the hieroglyph band's boundary circles.
pub const BOUNDARY_SEGMENTS_96: usize = 96;
/// The paragraph and outer glyph rings' boundary circles and the disc border.
pub const BOUNDARY_SEGMENTS_128: usize = 128;

pub const HIEROGLYPH_BAND_INNER_RADIUS_FRACTION: f64 = 0.372;
pub const HIEROGLYPH_BAND_OUTER_RADIUS_FRACTION: f64 = 0.437;
pub const HIEROGLYPH_BAND_ROW_COUNT: usize = 2;
pub const HIEROGLYPH_GLYPH_COUNT: usize = 170;
/// `rgba(232,232,232,0.92)`.
pub const HIEROGLYPH_GLYPH_COLOR: (Rgb, f64) = (Rgb::new(232, 232, 232), 0.92);
/// `rgba(232,232,232,0.6)`.
pub const HIEROGLYPH_DIVIDER_COLOR: (Rgb, f64) = (Rgb::new(232, 232, 232), 0.6);
pub const HIEROGLYPH_DIVIDER_EVERY: usize = 6;

pub const ALPHABET_RING_INNER_RADIUS_FRACTION: f64 = 0.437;
pub const ALPHABET_RING_OUTER_RADIUS_FRACTION: f64 = 0.554;
pub const ALPHABET_CELL_COUNT: usize = 30;
pub const ALPHABET_CELL_GAP_RADIANS: f64 = 0.006;
/// `rgba(226,226,226,0.95)`.
pub const ALPHABET_WHITE_CELL_COLOR: (Rgb, f64) = (Rgb::new(226, 226, 226), 0.95);
/// `rgba(6,6,6,0.95)`.
pub const ALPHABET_BLACK_CELL_COLOR: (Rgb, f64) = (Rgb::new(6, 6, 6), 0.95);
/// `rgba(10,10,10,0.97)`.
pub const ALPHABET_LETTER_ON_WHITE_COLOR: (Rgb, f64) = (Rgb::new(10, 10, 10), 0.97);
/// `rgba(226,226,226,0.97)`.
pub const ALPHABET_LETTER_ON_BLACK_COLOR: (Rgb, f64) = (Rgb::new(226, 226, 226), 0.97);
/// Font size over the band's radial thickness.
pub const ALPHABET_LETTER_SIZE_FRACTION: f64 = 0.42;
/// `ALPHABET_CELL_IS_WHITE`'s seed (`mulberry32(0x77aa11cc)`).
pub const ALPHABET_CELL_COLOR_SEED: u32 = 0x77aa_11cc;
/// Native only: straight steps each cell's arcs are cut into (under 0.03 px
/// off the arc at a 288 px short side).
pub const ALPHABET_CELL_ARC_STEPS: usize = 4;

pub const RULER_RING_RADIUS_FRACTION: f64 = 0.572;
pub const RULER_TICK_COUNT: usize = 260;
pub const RULER_TICK_LENGTH_SHORT_FRACTION: f64 = 0.007;
pub const RULER_TICK_LENGTH_LONG_FRACTION: f64 = 0.014;
pub const RULER_LONG_TICK_EVERY: usize = 5;
/// `rgba(217,217,217,0.85)`.
pub const RULER_TICK_COLOR: (Rgb, f64) = (Rgb::new(217, 217, 217), 0.85);
pub const RULER_TICK_WIDTH: f64 = 1.5;
/// `rgba(235,235,235,0.95)`.
pub const RULER_LABEL_COLOR: (Rgb, f64) = (Rgb::new(235, 235, 235), 0.95);
pub const RULER_LABEL_SIZE_FRACTION: f64 = 0.018;
pub const RULER_LABEL_GAP_FRACTION: f64 = 0.0153;
pub const RULER_CACHE_INNER_RADIUS_FRACTION: f64 = RULER_RING_RADIUS_FRACTION;
pub const RULER_CACHE_OUTER_RADIUS_FRACTION: f64 = RULER_RING_RADIUS_FRACTION
    + RULER_TICK_LENGTH_LONG_FRACTION
    + RULER_LABEL_GAP_FRACTION
    + RULER_LABEL_SIZE_FRACTION * 0.5;
/// `RULER_MAJOR_TICK_COUNT`: `ceil(RULER_TICK_COUNT / RULER_LONG_TICK_EVERY)`.
pub const RULER_MAJOR_TICK_COUNT: usize = RULER_TICK_COUNT.div_ceil(RULER_LONG_TICK_EVERY);
/// `RULER_NUMERAL_POOL`'s seed (`makeScriptGlyph(i, 0x00c0ffee)`).
pub const RULER_NUMERAL_SEED: u32 = 0x00c0_ffee;

pub const PARAGRAPH_RING_INNER_RADIUS_FRACTION: f64 = 0.6575;
pub const PARAGRAPH_RING_ROW_COUNT: usize = 4;
pub const PARAGRAPH_ROW_GAP_FRACTION: f64 = 0.021;
pub const PARAGRAPH_GLYPH_COUNT: usize = 300;
/// `rgba(217,217,217,0.55)`.
pub const PARAGRAPH_GLYPH_COLOR: (Rgb, f64) = (Rgb::new(217, 217, 217), 0.55);
pub const PARAGRAPH_GLYPH_SIZE_FRACTION_OF_ROW_GAP: f64 = 0.62;
pub const PARAGRAPH_BAND_MARGIN_FRACTION_OF_ROW_GAP: f64 = 0.62;
pub const PARAGRAPH_CACHE_INNER_RADIUS_FRACTION: f64 = PARAGRAPH_RING_INNER_RADIUS_FRACTION
    - PARAGRAPH_ROW_GAP_FRACTION * PARAGRAPH_BAND_MARGIN_FRACTION_OF_ROW_GAP;
pub const PARAGRAPH_CACHE_OUTER_RADIUS_FRACTION: f64 = PARAGRAPH_RING_INNER_RADIUS_FRACTION
    + PARAGRAPH_ROW_GAP_FRACTION * (PARAGRAPH_RING_ROW_COUNT as f64 - 1.0)
    + PARAGRAPH_ROW_GAP_FRACTION * PARAGRAPH_BAND_MARGIN_FRACTION_OF_ROW_GAP;

pub const OUTER_GLYPH_RING_INNER_RADIUS_FRACTION: f64 = 0.74;
pub const OUTER_GLYPH_RING_THICKNESS_FRACTION: f64 = 0.036;
pub const OUTER_GLYPH_COUNT: usize = 220;
pub const OUTER_GLYPH_RADIAL_STRETCH: f64 = 1.6;
/// `rgba(200,200,200,0.5)`.
pub const OUTER_GLYPH_COLOR: (Rgb, f64) = (Rgb::new(200, 200, 200), 0.5);
/// `rgba(200,200,200,0.4)`.
pub const OUTER_GLYPH_BOUNDARY_COLOR: (Rgb, f64) = (Rgb::new(200, 200, 200), 0.4);
pub const OUTER_GLYPH_BAND_FILL_FRACTION: f64 = 0.64;
pub const OUTER_GLYPH_SIZE_FRACTION_OF_THICKNESS: f64 =
    OUTER_GLYPH_BAND_FILL_FRACTION / (GLYPH_MAX_LOCAL_FULL_EXTENT * OUTER_GLYPH_RADIAL_STRETCH);
pub const OUTER_GLYPH_CACHE_INNER_RADIUS_FRACTION: f64 = OUTER_GLYPH_RING_INNER_RADIUS_FRACTION;
pub const OUTER_GLYPH_CACHE_OUTER_RADIUS_FRACTION: f64 =
    OUTER_GLYPH_RING_INNER_RADIUS_FRACTION + OUTER_GLYPH_RING_THICKNESS_FRACTION;

pub const DISC_BORDER_INNER_RADIUS_FRACTION: f64 = 0.776;
pub const DISC_BORDER_OUTER_RADIUS_FRACTION: f64 = 0.792;
/// `rgba(220,220,220,0.9)`: the solid edge line.
pub const DISC_BORDER_EDGE_COLOR: (Rgb, f64) = (Rgb::new(220, 220, 220), 0.9);
/// `rgba(120,120,120,0.5)`: the rim band fill.
pub const DISC_BORDER_RIM_COLOR: (Rgb, f64) = (Rgb::new(120, 120, 120), 0.5);
/// The edge line's width (`paintDiscBorder`).
pub const DISC_BORDER_EDGE_WIDTH: f64 = 1.5;

pub const LIGHT_TOP_BRIGHTNESS: f64 = 1.0;
pub const LIGHT_BOTTOM_BRIGHTNESS: f64 = 0.0;
pub const LIGHT_COSINE_WEIGHT: f64 = 0.88;
pub const LIGHT_AMBIENT_FLOOR: f64 = 0.24;
pub const LIGHT_AMBIENT_FADE_ANGLE: f64 = (170.0 * PI) / 180.0;
pub const LIGHT_BOTTOM_FLOOR: f64 = 0.45;

/// Rotation speeds, rad/s (`RING_ANIMATIONS`).
pub const CONSTELLATION_ROTATION_SPEED: f64 = 0.080;
pub const HIEROGLYPH_ROTATION_SPEED: f64 = -0.056;
pub const ALPHABET_ROTATION_SPEED: f64 = 0.040;
pub const RULER_ROTATION_SPEED: f64 = -0.112;
pub const PARAGRAPH_ROTATION_SPEED: f64 = 0.064;
pub const OUTER_GLYPH_ROTATION_SPEED: f64 = -0.032;

/// Native only: vertices of the inner ring's circle (under 0.03 px off the
/// circle at a 288 px short side).
pub const INNER_RING_SEGMENTS: usize = 128;
/// Native only: steps of the ring bases' circles.
pub const RING_BASE_SEGMENTS: usize = 128;

/// `sceneBasis`: the full scene's fit of the disc to a `width x height`
/// screen. The mini sizes the ruler, paragraph and outer glyph rings'
/// details from it.
pub fn scene_basis(width: f64, height: f64) -> f64 {
    let cx = width * CENTER_X_FRACTION;
    let cy = height * CENTER_Y_FRACTION;
    let room = cy.min(height - cy).min(cx).min(width - cx) - DISC_EDGE_MARGIN_PX;
    let fitted = room / DISC_BORDER_OUTER_RADIUS_FRACTION;
    SCENE_BASIS_MIN_PX.max(width.min(height).min(fitted))
}

/// `miniSceneBasis` (`miniRingBasis`, `render-loop.js`): the mini's basis,
/// the disc border's outer edge at [`MINI_RING_RADIUS_FRACTION`] of the
/// short side.
pub fn mini_scene_basis(width: f64, height: f64) -> f64 {
    let room = width.min(height) * MINI_RING_RADIUS_FRACTION;
    SCENE_BASIS_MIN_PX.max(room / DISC_BORDER_OUTER_RADIUS_FRACTION)
}

/// `verticalLightBrightness` (not baking): the top light at canvas `angle`.
pub fn vertical_light_brightness(angle: f64) -> f64 {
    let cos_distance = (-angle.sin()).clamp(-1.0, 1.0);
    let distance_from_top = cos_distance.acos();
    let cosine_part = distance_from_top.cos().max(0.0) * LIGHT_COSINE_WEIGHT;
    let ambient_part =
        LIGHT_AMBIENT_FLOOR * (1.0 - distance_from_top / LIGHT_AMBIENT_FADE_ANGLE).max(0.0);
    let curve = clamp01(mix(
        LIGHT_BOTTOM_BRIGHTNESS,
        LIGHT_TOP_BRIGHTNESS,
        cosine_part + ambient_part,
    ));
    let floor_ramp = LIGHT_BOTTOM_FLOOR * (distance_from_top / PI);
    curve.max(floor_ramp)
}

/// `applyBrightness`'s alpha: `alpha * brightness` written with three
/// decimals, as the JS colour string carries it.
pub fn apply_brightness(alpha: f64, brightness: f64) -> f64 {
    format!("{:.3}", alpha * brightness)
        .parse()
        .unwrap_or(alpha * brightness)
}

/// One colour of a ring: convex polygons, relative to the ring centre, at
/// rotation 0. Every polygon winds the same way (positive
/// [`polygon_area`]), so a nonzero fill of the batch fills overlaps once.
#[derive(Clone, Debug, PartialEq)]
pub struct RingBatch {
    pub color: Rgb,
    pub alpha: f64,
    pub polygons: Vec<Vec<ScenePoint>>,
}

/// One of the six rotating ring caches (`RING_ANIMATIONS`).
#[derive(Clone, Debug, PartialEq)]
pub struct RotatingRing {
    pub name: &'static str,
    /// Rad/s; the ring is at `speed * t` after `t` seconds.
    pub speed: f64,
    /// In the order the bake first paints each colour.
    pub batches: Vec<RingBatch>,
}

impl RotatingRing {
    /// The ring's turn after `t_seconds`.
    pub fn angle(&self, t_seconds: f64) -> f64 {
        self.speed * t_seconds
    }
}

/// The screen-fixed disc border (`paintDiscBorder`), relative to the
/// centre: the rim band's segments grouped by their lit alpha, and the
/// edge line's segments, each with its own lit alpha.
#[derive(Clone, Debug, PartialEq)]
pub struct DiscBorder {
    pub rim: Vec<RingBatch>,
    pub edge: Vec<SceneLine>,
}

/// Everything the rings draw for one frame size, relative to the centre.
#[derive(Clone, Debug, PartialEq)]
pub struct RingLayout {
    pub width: f64,
    pub height: f64,
    /// [`mini_scene_basis`].
    pub basis: f64,
    /// [`scene_basis`].
    pub scene_basis: f64,
    pub disc_border: DiscBorder,
    /// Constellation, hieroglyph band, Greek alphabet, ruler, paragraph,
    /// outer glyph ring.
    pub rings: Vec<RotatingRing>,
    /// The inner ring's closed polyline.
    pub inner_ring: Vec<ScenePoint>,
    /// `drawMiniRingBases`: the union of the ring bands as convex pieces.
    pub bases: Vec<Vec<ScenePoint>>,
}

impl RingLayout {
    /// The layout of a `width x height` mini frame.
    pub fn new(seeded: &SeededRings, width: f64, height: f64) -> Self {
        let basis = mini_scene_basis(width, height);
        let scene_basis = scene_basis(width, height);
        Self {
            width,
            height,
            basis,
            scene_basis,
            disc_border: disc_border(basis),
            rings: content::rotating_rings(seeded, basis, scene_basis),
            inner_ring: circle(basis * INNER_RING_RADIUS_FRACTION, INNER_RING_SEGMENTS),
            bases: ring_bases(basis),
        }
    }
}

/// The Idle rings: their seeded data, and their layout cached for the
/// last frame size.
#[derive(Debug)]
pub struct Rings {
    seeded: SeededRings,
    layout: Mutex<Option<Arc<RingLayout>>>,
}

impl Clone for Rings {
    fn clone(&self) -> Self {
        Self {
            seeded: self.seeded.clone(),
            layout: Mutex::new(self.cached_layout()),
        }
    }
}

impl Default for Rings {
    fn default() -> Self {
        Self::new()
    }
}

impl Rings {
    pub fn new() -> Self {
        Self {
            seeded: SeededRings::new(),
            layout: Mutex::new(None),
        }
    }

    pub fn seeded(&self) -> &SeededRings {
        &self.seeded
    }

    fn cached_layout(&self) -> Option<Arc<RingLayout>> {
        self.layout
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The layout for a `width x height` frame, built once per size.
    pub fn layout(&self, width: f64, height: f64) -> Arc<RingLayout> {
        let mut cache = self.layout.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(layout) = cache.as_ref()
            && layout.width == width
            && layout.height == height
        {
            return Arc::clone(layout);
        }
        let layout = Arc::new(RingLayout::new(&self.seeded, width, height));
        *cache = Some(Arc::clone(&layout));
        layout
    }

    /// `drawMiniRingBases`: the occluding base under the ring bands. The JS
    /// draws it last with `destination-over`; the caller paints this layer
    /// first, under the whole scene.
    pub fn draw_bases<I>(&self, builder: &mut FrameBuilder<I>) {
        if builder.min_side() <= 0.0 {
            return;
        }
        let layout = self.layout(builder.width(), builder.height());
        let (cx, cy) = builder.centre();
        let (color, alpha) = MINI_RING_BASE_COLOR;
        builder.polygons_placed(color, alpha, &layout.bases, |(x, y)| (cx + x, cy + y));
    }

    /// The rings in paint order at `t_seconds` of the linear scene clock:
    /// disc border, the six rotating rings, inner ring (the Earth comes
    /// next).
    pub fn draw<I>(&self, builder: &mut FrameBuilder<I>, t_seconds: f64) {
        if builder.min_side() <= 0.0 {
            return;
        }
        let layout = self.layout(builder.width(), builder.height());
        let (cx, cy) = builder.centre();
        let at = move |(x, y): ScenePoint| (cx + x, cy + y);

        for batch in &layout.disc_border.rim {
            builder.polygons_placed(batch.color, batch.alpha, &batch.polygons, at);
        }
        let edge: Vec<SceneLine> = layout
            .disc_border
            .edge
            .iter()
            .map(|line| SceneLine {
                from: at(line.from),
                to: at(line.to),
                alpha: line.alpha,
            })
            .collect();
        builder.segments(
            DISC_BORDER_EDGE_COLOR.0,
            DISC_BORDER_EDGE_WIDTH,
            LineCap::Butt,
            &edge,
        );

        for ring in &layout.rings {
            let (sin, cos) = ring.angle(t_seconds).sin_cos();
            for batch in &ring.batches {
                builder.polygons_placed(batch.color, batch.alpha, &batch.polygons, |(x, y)| {
                    (cx + x * cos - y * sin, cy + x * sin + y * cos)
                });
            }
        }

        let inner: Vec<ScenePoint> = layout.inner_ring.iter().map(|&p| at(p)).collect();
        let (color, alpha) = INNER_RING_COLOR;
        builder.polyline(color, alpha, INNER_RING_WIDTH, true, &inner);
    }
}

/// `polygon` turned to a positive [`polygon_area`].
pub(crate) fn oriented(mut polygon: Vec<ScenePoint>) -> Vec<ScenePoint> {
    if polygon_area(&polygon) < 0.0 {
        polygon.reverse();
    }
    polygon
}

/// The point at `radius` and canvas `angle` from the centre.
fn polar(radius: f64, angle: f64) -> ScenePoint {
    (angle.cos() * radius, angle.sin() * radius)
}

/// A closed circle of `segments` vertices.
fn circle(radius: f64, segments: usize) -> Vec<ScenePoint> {
    (0..segments)
        .map(|i| polar(radius, i as f64 / segments as f64 * TAU))
        .collect()
}

/// The band between `inner` and `outer` from angle `a0` to `a1`, straight
/// (one convex quad).
fn band_quad(inner: f64, outer: f64, a0: f64, a1: f64) -> Vec<ScenePoint> {
    oriented(vec![
        polar(outer, a0),
        polar(outer, a1),
        polar(inner, a1),
        polar(inner, a0),
    ])
}

/// A circle of `radius` stroked `width` wide as `segments` arcs (the JS
/// boundary lines), one quad per arc.
pub(crate) fn stroked_circle(radius: f64, width: f64, segments: usize) -> Vec<Vec<ScenePoint>> {
    (0..segments)
        .map(|s| {
            let a0 = s as f64 / segments as f64 * TAU;
            let a1 = (s + 1) as f64 / segments as f64 * TAU;
            band_quad(radius - width / 2.0, radius + width / 2.0, a0, a1)
        })
        .collect()
}

/// `paintDiscBorder`: 128 lit segments of rim band and edge line.
fn disc_border(basis: f64) -> DiscBorder {
    let inner = basis * DISC_BORDER_INNER_RADIUS_FRACTION;
    let outer = basis * DISC_BORDER_OUTER_RADIUS_FRACTION;
    let segments = BOUNDARY_SEGMENTS_128;
    let mut rim: Vec<RingBatch> = Vec::new();
    let mut edge = Vec::new();
    for s in 0..segments {
        let a0 = s as f64 / segments as f64 * TAU;
        let a1 = (s + 1) as f64 / segments as f64 * TAU;
        let brightness = vertical_light_brightness((a0 + a1) / 2.0);
        if brightness <= 0.001 {
            continue;
        }
        let alpha = apply_brightness(DISC_BORDER_RIM_COLOR.1, brightness);
        let quad = band_quad(inner, outer, a0, a1);
        match rim.iter_mut().find(|batch| batch.alpha == alpha) {
            Some(batch) => batch.polygons.push(quad),
            None => rim.push(RingBatch {
                color: DISC_BORDER_RIM_COLOR.0,
                alpha,
                polygons: vec![quad],
            }),
        }
        edge.push(SceneLine {
            from: polar(outer, a0),
            to: polar(outer, a1),
            alpha: apply_brightness(DISC_BORDER_EDGE_COLOR.1, brightness),
        });
    }
    DiscBorder { rim, edge }
}

/// `drawMiniRingBases`: every ring's cache annulus and the disc border,
/// plus the hollow from the centre to the first ring, filled nonzero as one
/// path. Touching annuli merge, so the union is a disc and a few annuli.
fn ring_bases(basis: f64) -> Vec<Vec<ScenePoint>> {
    let mut annuli: Vec<(f64, f64)> = [
        (
            CONSTELLATION_RING_INNER_RADIUS_FRACTION,
            CONSTELLATION_RING_OUTER_RADIUS_FRACTION,
        ),
        (
            HIEROGLYPH_BAND_INNER_RADIUS_FRACTION,
            HIEROGLYPH_BAND_OUTER_RADIUS_FRACTION,
        ),
        (
            ALPHABET_RING_INNER_RADIUS_FRACTION,
            ALPHABET_RING_OUTER_RADIUS_FRACTION,
        ),
        (
            RULER_CACHE_INNER_RADIUS_FRACTION,
            RULER_CACHE_OUTER_RADIUS_FRACTION,
        ),
        (
            PARAGRAPH_CACHE_INNER_RADIUS_FRACTION,
            PARAGRAPH_CACHE_OUTER_RADIUS_FRACTION,
        ),
        (
            OUTER_GLYPH_CACHE_INNER_RADIUS_FRACTION,
            OUTER_GLYPH_CACHE_OUTER_RADIUS_FRACTION.min(DISC_BORDER_INNER_RADIUS_FRACTION),
        ),
        (
            DISC_BORDER_INNER_RADIUS_FRACTION,
            DISC_BORDER_OUTER_RADIUS_FRACTION,
        ),
    ]
    .iter()
    .map(|&(inner, outer)| (basis * inner, basis * outer))
    .collect();
    let first = annuli.iter().map(|a| a.0).fold(f64::INFINITY, f64::min);
    annuli.push((0.0, first));
    annuli.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f64, f64)> = Vec::new();
    for (inner, outer) in annuli {
        match merged.last_mut() {
            Some(last) if inner <= last.1 => last.1 = last.1.max(outer),
            _ => merged.push((inner, outer)),
        }
    }
    let segments = RING_BASE_SEGMENTS;
    let mut pieces = Vec::new();
    for (inner, outer) in merged {
        if inner <= 0.0 {
            pieces.push(oriented(circle(outer, segments)));
            continue;
        }
        for s in 0..segments {
            let a0 = s as f64 / segments as f64 * TAU;
            let a1 = (s + 1) as f64 / segments as f64 * TAU;
            pieces.push(band_quad(inner, outer, a0, a1));
        }
    }
    pieces
}

#[cfg(test)]
mod tests;
