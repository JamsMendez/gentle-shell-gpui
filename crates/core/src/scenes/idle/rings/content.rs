//! The six rotating rings' content (`rings.js`, `glyphs.js`) as baked at
//! rotation 0 (`buildRingCaches`, every lighting call reading 1): the
//! seeded pools, then one builder per ring.

use super::greek_outlines::{
    GREEK_EM_ASCENT, GREEK_EM_DESCENT, GREEK_OUTLINES, GREEK_UNITS_PER_EM, GreekOutline,
};
use super::*;
use crate::scenes::kit::math::Mulberry32;
use crate::scenes::kit::script_glyphs::{
    RING_SCRIPT_NIB_FRACTION, RING_SCRIPT_NIB_THIN_FRACTION, ScriptGlyph, ScriptStroke,
    make_script_glyph, nib_glyph_polygons, nib_reach,
};
use std::f64::consts::FRAC_PI_2;

pub const GREEK_UPPERCASE: [char; 24] = [
    'Α', 'Β', 'Γ', 'Δ', 'Ε', 'Ζ', 'Η', 'Θ', 'Ι', 'Κ', 'Λ', 'Μ', 'Ν', 'Ξ', 'Ο', 'Π', 'Ρ', 'Σ', 'Τ',
    'Υ', 'Φ', 'Χ', 'Ψ', 'Ω',
];
pub const GREEK_LOWERCASE: [char; 24] = [
    'α', 'β', 'γ', 'δ', 'ε', 'ζ', 'η', 'θ', 'ι', 'κ', 'λ', 'μ', 'ν', 'ξ', 'ο', 'π', 'ρ', 'σ', 'τ',
    'υ', 'φ', 'χ', 'ψ', 'ω',
];

/// `CONSTELLATION_FIGURES`: each figure's stars (x right, y down) and the
/// edges joining them by index.
#[allow(clippy::type_complexity)]
const CONSTELLATION_FIGURES: [(&str, &[(f64, f64)], &[(usize, usize)]); 16] = [
    (
        "Ursa Major",
        &[
            (0.0, 0.0),
            (1.0, 0.3),
            (2.0, 0.4),
            (3.0, 0.6),
            (3.2, 1.4),
            (4.4, 1.5),
            (4.5, 0.6),
        ],
        &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6), (6, 3)],
    ),
    (
        "Cassiopeia",
        &[(0.0, 0.0), (1.0, 1.0), (2.0, 0.4), (3.0, 1.1), (4.0, 0.1)],
        &[(0, 1), (1, 2), (2, 3), (3, 4)],
    ),
    (
        "Orion",
        &[
            (0.0, 0.0),
            (2.0, 0.2),
            (0.8, 1.6),
            (1.05, 1.5),
            (1.3, 1.4),
            (0.3, 3.0),
            (2.2, 2.8),
            (1.0, -0.6),
        ],
        &[
            (0, 2),
            (1, 4),
            (2, 3),
            (3, 4),
            (2, 5),
            (4, 6),
            (0, 7),
            (7, 1),
        ],
    ),
    (
        "Cygnus",
        &[(0.0, 0.0), (0.0, 1.0), (0.0, 2.6), (-1.2, 0.7), (1.2, 1.2)],
        &[(0, 1), (1, 2), (3, 1), (1, 4)],
    ),
    (
        "Leo",
        &[
            (0.0, 2.0),
            (0.0, 1.2),
            (0.3, 0.5),
            (0.0, -0.2),
            (-0.5, -0.4),
            (-0.8, 0.0),
            (3.5, 1.6),
            (2.3, 0.8),
            (2.4, 1.7),
        ],
        &[
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 4),
            (4, 5),
            (2, 7),
            (7, 6),
            (6, 8),
            (8, 0),
        ],
    ),
    (
        "Lyra",
        &[(0.0, 0.0), (0.4, 0.8), (1.2, 0.9), (1.4, 2.0), (0.6, 1.9)],
        &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 1)],
    ),
    (
        "Scorpius",
        &[
            (-1.2, -1.0),
            (-1.4, -0.3),
            (-1.3, 0.3),
            (0.0, 0.0),
            (0.4, 0.5),
            (0.8, 1.3),
            (0.9, 2.1),
            (0.8, 2.8),
            (1.2, 3.4),
            (1.9, 3.6),
            (2.5, 3.0),
            (2.0, 2.6),
        ],
        &[
            (0, 1),
            (1, 2),
            (1, 3),
            (3, 4),
            (4, 5),
            (5, 6),
            (6, 7),
            (7, 8),
            (8, 9),
            (9, 10),
            (10, 11),
        ],
    ),
    (
        "Gemini",
        &[
            (0.0, 0.0),
            (1.0, 0.1),
            (0.2, 1.2),
            (1.3, 1.3),
            (0.5, 2.4),
            (1.5, 2.3),
            (0.7, 3.3),
            (1.9, 3.3),
        ],
        &[
            (0, 1),
            (0, 2),
            (2, 4),
            (4, 6),
            (1, 3),
            (3, 5),
            (5, 7),
            (2, 3),
        ],
    ),
    (
        "Pegasus",
        &[
            (0.0, 1.0),
            (0.0, 0.0),
            (1.4, -0.1),
            (1.4, 1.1),
            (-0.8, 1.5),
            (-1.9, 1.7),
            (-1.0, -0.3),
            (-1.8, 0.0),
        ],
        &[
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 0),
            (0, 4),
            (4, 5),
            (1, 6),
            (6, 7),
        ],
    ),
    (
        "Taurus",
        &[
            (0.0, 0.0),
            (-0.9, -0.4),
            (-2.5, -1.2),
            (-0.6, -0.9),
            (-1.8, -2.2),
            (1.0, 0.6),
            (1.8, 0.3),
        ],
        &[(0, 1), (1, 2), (0, 3), (3, 4), (0, 5), (5, 6)],
    ),
    (
        "Ursa Minor",
        &[
            (0.0, 0.0),
            (0.7, 0.2),
            (1.3, 0.5),
            (1.7, 1.0),
            (2.6, 0.9),
            (2.5, 1.6),
            (1.6, 1.6),
        ],
        &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6), (6, 3)],
    ),
    (
        "Perseus",
        &[
            (0.0, 0.0),
            (0.4, 0.6),
            (0.6, 1.4),
            (0.3, 2.2),
            (-0.3, -0.5),
            (-0.6, -1.1),
            (-0.9, 0.6),
            (-1.1, 1.2),
        ],
        &[(1, 0), (0, 4), (4, 5), (1, 2), (2, 3), (0, 6), (6, 7)],
    ),
    (
        "Sagittarius",
        &[
            (0.0, 1.4),
            (0.1, 0.6),
            (0.8, 0.2),
            (1.3, 0.7),
            (2.0, 0.5),
            (2.0, 1.2),
            (1.2, 1.4),
            (-0.7, 0.9),
        ],
        &[
            (1, 2),
            (2, 3),
            (1, 3),
            (3, 6),
            (6, 0),
            (0, 1),
            (3, 4),
            (4, 5),
            (5, 6),
            (0, 7),
            (7, 1),
        ],
    ),
    (
        "Andromeda",
        &[
            (0.0, 0.0),
            (0.9, 0.3),
            (1.9, 0.5),
            (3.1, 0.5),
            (1.8, -0.3),
            (1.7, -0.9),
        ],
        &[(0, 1), (1, 2), (2, 3), (2, 4), (4, 5)],
    ),
    (
        "Draco",
        &[
            (0.0, 0.0),
            (0.5, -0.3),
            (0.8, 0.2),
            (0.4, 0.5),
            (0.2, 1.4),
            (1.2, 2.0),
            (2.2, 1.6),
            (2.8, 0.8),
            (3.4, 0.2),
            (3.6, 1.3),
            (4.4, 1.8),
            (5.2, 1.4),
        ],
        &[
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 0),
            (3, 4),
            (4, 5),
            (5, 6),
            (6, 7),
            (7, 8),
            (8, 9),
            (9, 10),
            (10, 11),
        ],
    ),
    (
        "Aries",
        &[(-0.6, -0.9), (0.0, 0.0), (0.9, 0.4), (1.05, 0.7)],
        &[(0, 1), (1, 2), (2, 3)],
    ),
];

/// Native only: vertices of a constellation star dot (the JS fills a
/// circle; at the mini's 0.5 px radius 12 sides are round).
pub const CONSTELLATION_DOT_SEGMENTS: usize = 12;

/// One bristle of a brush edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bristle {
    pub sign: f64,
    pub wobble_phase_weight: f64,
    pub width_jitter: f64,
}

/// One figure edge and its seeded brush parameters.
#[derive(Clone, Debug, PartialEq)]
pub struct ConstellationSegment {
    pub from: usize,
    pub to: usize,
    pub wobble_amp: f64,
    pub wobble_phase_weight: f64,
    pub width_jitter: f64,
    pub bristles: [Bristle; CONSTELLATION_BRUSH_BRISTLE_COUNT],
}

/// One normalized figure of `CONSTELLATION_POOL`.
#[derive(Clone, Debug, PartialEq)]
pub struct ConstellationFigure {
    pub points: Vec<ScenePoint>,
    pub segments: Vec<ConstellationSegment>,
}

/// `makeConstellations`: figure `index` of the pool seeded by `seed_base`.
fn make_constellation(index: usize, seed_base: u32) -> ConstellationFigure {
    // `(seedBase + index * 0x85ebca6b) >>> 0`: exact in doubles, then mod 2^32.
    let seed = (u64::from(seed_base) + index as u64 * 0x85eb_ca6b) as u32;
    let mut random = Mulberry32::new(seed);
    let (_, stars, edges) = CONSTELLATION_FIGURES[index % CONSTELLATION_FIGURES.len()];
    let fold = |f: fn(f64, f64) -> f64, start: f64, axis: fn(&(f64, f64)) -> f64| {
        stars.iter().map(axis).fold(start, f)
    };
    let min_x = fold(f64::min, f64::INFINITY, |p| p.0);
    let max_x = fold(f64::max, f64::NEG_INFINITY, |p| p.0);
    let min_y = fold(f64::min, f64::INFINITY, |p| p.1);
    let max_y = fold(f64::max, f64::NEG_INFINITY, |p| p.1);
    let box_cx = (min_x + max_x) / 2.0;
    let box_cy = (min_y + max_y) / 2.0;
    let box_span = (max_x - min_x).max(max_y - min_y).max(1e-6);
    let scale_x = CONSTELLATION_FIGURE_MARGIN / box_span;
    let scale_y = CONSTELLATION_FIGURE_MARGIN / (max_y - min_y).max(1e-6);
    let points = stars
        .iter()
        .map(|&(x, y)| ((x - box_cx) * scale_x, (y - box_cy) * scale_y))
        .collect();
    let jitter = |random: &mut Mulberry32| {
        CONSTELLATION_BRUSH_WIDTH_JITTER_MIN
            + random.next_f64()
                * (CONSTELLATION_BRUSH_WIDTH_JITTER_MAX - CONSTELLATION_BRUSH_WIDTH_JITTER_MIN)
    };
    let segments = edges
        .iter()
        .map(|&(from, to)| {
            let wobble_amp = (random.next_f64() - 0.5) * 2.0 * CONSTELLATION_BRUSH_WOBBLE_AMPLITUDE;
            let wobble_phase_weight =
                random.next_f64() * CONSTELLATION_BRUSH_WOBBLE_HARMONIC_WEIGHT;
            let width_jitter = jitter(&mut random);
            let bristles = std::array::from_fn(|b| {
                let wobble_phase_weight =
                    random.next_f64() * CONSTELLATION_BRUSH_WOBBLE_HARMONIC_WEIGHT;
                Bristle {
                    sign: if b % 2 == 0 { 1.0 } else { -1.0 },
                    wobble_phase_weight,
                    width_jitter: jitter(&mut random),
                }
            });
            ConstellationSegment {
                from,
                to,
                wobble_amp,
                wobble_phase_weight,
                width_jitter,
                bristles,
            }
        })
        .collect();
    ConstellationFigure { points, segments }
}

/// `scriptGlyphUnitPolygons`: a script glyph's nib polygons at unit height
/// (its ink exactly 1 tall), in the glyph's own frame (X mirrored, `+y`
/// outward).
pub fn script_glyph_unit_polygons(glyph: &ScriptGlyph) -> Vec<Vec<ScenePoint>> {
    let reach = nib_reach(RING_SCRIPT_NIB_FRACTION, RING_SCRIPT_NIB_THIN_FRACTION);
    let scale = 1.0 - 2.0 * reach.1;
    let strokes: Vec<ScriptStroke> = glyph
        .strokes
        .iter()
        .map(|stroke| ScriptStroke {
            points: stroke
                .points
                .iter()
                .map(|&(x, y)| (x * scale, y * scale))
                .collect(),
            weight: stroke.weight,
        })
        .collect();
    nib_glyph_polygons(
        &strokes,
        RING_SCRIPT_NIB_FRACTION,
        RING_SCRIPT_NIB_THIN_FRACTION,
    )
}

/// The size-independent seeded data of the rings, bit for bit with the JS
/// pools.
#[derive(Clone, Debug, PartialEq)]
pub struct SeededRings {
    /// `CONSTELLATION_POOL`.
    pub constellations: Vec<ConstellationFigure>,
    /// `SCRIPT_TEXT_POOL`, as unit polygons.
    pub script_text_pool: Vec<Vec<Vec<ScenePoint>>>,
    /// `RULER_NUMERAL_POOL`, as unit polygons.
    pub ruler_numerals: Vec<Vec<Vec<ScenePoint>>>,
    /// `ALPHABET_CELL_IS_WHITE`.
    pub cell_is_white: [bool; ALPHABET_CELL_COUNT],
    /// `ALPHABET_LETTER_POOL`.
    pub letters: [char; ALPHABET_CELL_COUNT],
}

impl Default for SeededRings {
    fn default() -> Self {
        Self::new()
    }
}

impl SeededRings {
    pub fn new() -> Self {
        let unit_pool = |count: usize, seed: u32| {
            (0..count as u32)
                .map(|i| script_glyph_unit_polygons(&make_script_glyph(i, seed)))
                .collect()
        };
        // Irregular, with a bias against three of a colour in a row; the
        // first cell draws no flip.
        let mut random = Mulberry32::new(ALPHABET_CELL_COLOR_SEED);
        let mut previous: Option<bool> = None;
        let cell_is_white = std::array::from_fn(|_| {
            let white = match previous {
                Some(previous) if random.next_f64() < 0.15 => !previous,
                _ => random.next_f64() < 0.5,
            };
            previous = Some(white);
            white
        });
        let letters = std::array::from_fn(|i| {
            if i % 3 == 2 {
                GREEK_LOWERCASE[i % GREEK_LOWERCASE.len()]
            } else {
                GREEK_UPPERCASE[i % GREEK_UPPERCASE.len()]
            }
        });
        Self {
            constellations: (0..CONSTELLATION_COUNT)
                .map(|i| make_constellation(i, CONSTELLATION_POOL_SEED))
                .collect(),
            script_text_pool: unit_pool(GLYPH_TEXT_POOL_SIZE, SCRIPT_TEXT_POOL_SEED),
            ruler_numerals: unit_pool(RULER_MAJOR_TICK_COUNT, RULER_NUMERAL_SEED),
            cell_is_white,
            letters,
        }
    }
}

/// The batches of one ring, one per colour in first-paint order.
#[derive(Default)]
struct Batches(Vec<RingBatch>);

impl Batches {
    fn add(
        &mut self,
        (color, alpha): (Rgb, f64),
        polygons: impl IntoIterator<Item = Vec<ScenePoint>>,
    ) {
        // Every colour is lit at 1 while baking (`applyBrightness(c, 1)`).
        let alpha = apply_brightness(alpha, 1.0);
        let polygons = polygons.into_iter().map(oriented);
        match self
            .0
            .iter_mut()
            .find(|batch| batch.color == color && batch.alpha == alpha)
        {
            Some(batch) => batch.polygons.extend(polygons),
            None => self.0.push(RingBatch {
                color,
                alpha,
                polygons: polygons.collect(),
            }),
        }
    }
}

/// The six rings in `RING_ANIMATIONS` order.
pub(super) fn rotating_rings(
    seeded: &SeededRings,
    basis: f64,
    scene_basis: f64,
) -> Vec<RotatingRing> {
    let ring = |name, speed, batches: Batches| RotatingRing {
        name,
        speed,
        batches: batches.0,
    };
    vec![
        ring(
            "constellation",
            CONSTELLATION_ROTATION_SPEED,
            constellation_ring(
                seeded,
                basis * CONSTELLATION_RING_INNER_RADIUS_FRACTION,
                basis * CONSTELLATION_RING_OUTER_RADIUS_FRACTION,
            ),
        ),
        ring(
            "hieroglyph",
            HIEROGLYPH_ROTATION_SPEED,
            hieroglyph_band(
                seeded,
                basis * HIEROGLYPH_BAND_INNER_RADIUS_FRACTION,
                basis * HIEROGLYPH_BAND_OUTER_RADIUS_FRACTION,
            ),
        ),
        ring(
            "alphabet",
            ALPHABET_ROTATION_SPEED,
            alphabet_ring(
                seeded,
                basis * ALPHABET_RING_INNER_RADIUS_FRACTION,
                basis * ALPHABET_RING_OUTER_RADIUS_FRACTION,
            ),
        ),
        ring(
            "ruler",
            RULER_ROTATION_SPEED,
            ruler_ring(seeded, basis * RULER_RING_RADIUS_FRACTION, scene_basis),
        ),
        ring(
            "paragraph",
            PARAGRAPH_ROTATION_SPEED,
            paragraph_ring(
                seeded,
                basis * PARAGRAPH_RING_INNER_RADIUS_FRACTION,
                scene_basis,
            ),
        ),
        ring(
            "outerGlyph",
            OUTER_GLYPH_ROTATION_SPEED,
            outer_glyph_ring(
                seeded,
                basis * OUTER_GLYPH_RING_INNER_RADIUS_FRACTION,
                scene_basis,
            ),
        ),
    ]
}

/// `miniDetailPx`: `px` scaled by the ring's thickness `box_size` against
/// its thickness on the reference screen, never below
/// [`MINI_CONSTELLATION_MIN_PX`].
fn mini_detail_px(px: f64, box_size: f64, thickness_fraction: f64) -> f64 {
    let (width, height) = MINI_CONSTELLATION_REFERENCE_SCREEN;
    let reference_box = thickness_fraction * scene_basis(width, height);
    MINI_CONSTELLATION_MIN_PX.max(px * (box_size / reference_box))
}

/// `drawBrushStroke` as convex quads: the tapered, wobbling ribbon from
/// `(x0, y0)` to `(x1, y1)`, one trapezoid per subdivision.
#[allow(clippy::too_many_arguments)]
fn brush_stroke(
    (x0, y0): ScenePoint,
    (x1, y1): ScenePoint,
    peak_half_width: f64,
    wobble_amp: f64,
    wobble_phase_weight: f64,
    lateral_offset: f64,
    place: impl Fn(ScenePoint) -> ScenePoint,
) -> Vec<Vec<ScenePoint>> {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let length = match dx.hypot(dy) {
        0.0 => 1e-6,
        length => length,
    };
    let (ux, uy) = (dx / length, dy / length);
    let (nx, ny) = (-uy, ux);
    let segments = CONSTELLATION_BRUSH_SEGMENTS;
    let mut left = Vec::with_capacity(segments + 1);
    let mut right = Vec::with_capacity(segments + 1);
    for s in 0..=segments {
        let u = s as f64 / segments as f64;
        let hump = (u * PI).sin();
        let lateral = (wobble_amp * length + lateral_offset)
            * hump
            * (1.0 + wobble_phase_weight * (u * TAU).sin());
        let px = x0 + ux * length * u + nx * lateral;
        let py = y0 + uy * length * u + ny * lateral;
        let taper = CONSTELLATION_BRUSH_TAPER_MIN_FRACTION
            + (1.0 - CONSTELLATION_BRUSH_TAPER_MIN_FRACTION) * hump;
        let half_width = peak_half_width * taper;
        left.push(place((px + nx * half_width, py + ny * half_width)));
        right.push(place((px - nx * half_width, py - ny * half_width)));
    }
    (0..segments)
        .map(|s| vec![left[s], left[s + 1], right[s + 1], right[s]])
        .collect()
}

/// `drawConstellationRing`.
fn constellation_ring(seeded: &SeededRings, inner: f64, outer: f64) -> Batches {
    let mid_radius = (inner + outer) / 2.0;
    let box_size = outer - inner;
    let fraction =
        CONSTELLATION_RING_OUTER_RADIUS_FRACTION - CONSTELLATION_RING_INNER_RADIUS_FRACTION;
    let dot_radius = mini_detail_px(CONSTELLATION_DOT_RADIUS, box_size, fraction);
    let line_width = mini_detail_px(CONSTELLATION_LINE_WIDTH, box_size, fraction);
    let (line_rgb, line_alpha) = CONSTELLATION_LINE_COLOR;
    let bristle_color = (
        line_rgb,
        apply_brightness(line_alpha, CONSTELLATION_BRUSH_BRISTLE_ALPHA),
    );
    let mut lines = Vec::new();
    let mut bristles = Vec::new();
    let mut dots = Vec::new();
    for (i, figure) in seeded.constellations.iter().enumerate() {
        let angle = i as f64 / CONSTELLATION_COUNT as f64 * TAU;
        let (x, y) = polar(mid_radius, angle);
        let (sin, cos) = (angle + FRAC_PI_2).sin_cos();
        // translate(x, y), rotate(tangential), scale(boxSize).
        let place = |(lx, ly): ScenePoint| {
            let (lx, ly) = (lx * box_size, ly * box_size);
            (x + lx * cos - ly * sin, y + lx * sin + ly * cos)
        };
        let peak_half_width = (line_width / box_size) / 2.0;
        for seg in &figure.segments {
            let (from, to) = (figure.points[seg.from], figure.points[seg.to]);
            lines.extend(brush_stroke(
                from,
                to,
                peak_half_width * seg.width_jitter,
                seg.wobble_amp,
                seg.wobble_phase_weight,
                0.0,
                place,
            ));
            for bristle in &seg.bristles {
                let offset = bristle.sign
                    * CONSTELLATION_BRUSH_BRISTLE_OFFSET_FRACTION
                    * peak_half_width
                    * 2.0;
                bristles.extend(brush_stroke(
                    from,
                    to,
                    peak_half_width
                        * bristle.width_jitter
                        * CONSTELLATION_BRUSH_BRISTLE_WIDTH_SCALE,
                    seg.wobble_amp,
                    bristle.wobble_phase_weight,
                    offset,
                    place,
                ));
            }
        }
        let r = dot_radius / box_size;
        for &(px, py) in &figure.points {
            dots.push(
                (0..CONSTELLATION_DOT_SEGMENTS)
                    .map(|k| {
                        let a = k as f64 / CONSTELLATION_DOT_SEGMENTS as f64 * TAU;
                        place((px + a.cos() * r, py + a.sin() * r))
                    })
                    .collect(),
            );
        }
    }
    let mut batches = Batches::default();
    batches.add(CONSTELLATION_LINE_COLOR, lines);
    batches.add(bristle_color, bristles);
    batches.add(CONSTELLATION_DOT_COLOR, dots);
    for radius in [inner, outer] {
        batches.add(
            CONSTELLATION_BOUNDARY_COLOR,
            stroked_circle(radius, 1.0, BOUNDARY_SEGMENTS_96),
        );
    }
    batches
}

/// `drawScriptGlyph`: `unit` polygons `size` tall (times `stretch_y` along
/// the radius) centred at `(x, y)` on a ring at `ring_angle`, top outward.
fn place_script_glyph(
    unit: &[Vec<ScenePoint>],
    (x, y): ScenePoint,
    size: f64,
    ring_angle: f64,
    stretch_y: f64,
) -> impl Iterator<Item = Vec<ScenePoint>> {
    let (sin, cos) = (ring_angle - FRAC_PI_2).sin_cos();
    unit.iter().map(move |polygon| {
        polygon
            .iter()
            .map(|&(px, py)| {
                let (lx, ly) = (px * size, py * size * stretch_y);
                (x + lx * cos - ly * sin, y + lx * sin + ly * cos)
            })
            .collect()
    })
}

/// `scriptTextRun(count, offset)`'s glyph `i`.
fn script_run(seeded: &SeededRings, i: usize, offset: usize) -> &[Vec<ScenePoint>] {
    &seeded.script_text_pool[(i + offset) % seeded.script_text_pool.len()]
}

/// A radial line from `inner` to `outer` at `angle`, `width` wide, butt.
fn radial_line(inner: f64, outer: f64, angle: f64, width: f64) -> Vec<ScenePoint> {
    let (sin, cos) = angle.sin_cos();
    let (nx, ny) = (-sin * width / 2.0, cos * width / 2.0);
    vec![
        (cos * inner + nx, sin * inner + ny),
        (cos * outer + nx, sin * outer + ny),
        (cos * outer - nx, sin * outer - ny),
        (cos * inner - nx, sin * inner - ny),
    ]
}

/// `drawHieroglyphBand`: two rows of script glyphs, radial dividers and the
/// enclosing circles.
fn hieroglyph_band(seeded: &SeededRings, inner: f64, outer: f64) -> Batches {
    let thickness = outer - inner;
    let row_gap = thickness / (HIEROGLYPH_BAND_ROW_COUNT as f64 + 1.0);
    let glyph_size = row_gap * 0.72;
    let count = HIEROGLYPH_GLYPH_COUNT;
    let mut batches = Batches::default();
    for row in 0..HIEROGLYPH_BAND_ROW_COUNT {
        let radius = inner + row_gap * (row as f64 + 1.0);
        for i in 0..count {
            let angle = i as f64 / count as f64 * TAU;
            batches.add(
                HIEROGLYPH_GLYPH_COLOR,
                place_script_glyph(
                    script_run(seeded, i, row * 37),
                    polar(radius, angle),
                    glyph_size * 2.0 * GLYPH_LOCAL_HALF_EXTENT,
                    angle,
                    1.0,
                ),
            );
        }
    }
    let dividers = (0..count).step_by(HIEROGLYPH_DIVIDER_EVERY).map(|i| {
        let angle = i as f64 / count as f64 * TAU - PI / count as f64;
        radial_line(inner, outer, angle, 1.0)
    });
    batches.add(HIEROGLYPH_DIVIDER_COLOR, dividers);
    for radius in [inner, outer] {
        batches.add(
            HIEROGLYPH_DIVIDER_COLOR,
            stroked_circle(radius, 1.0, BOUNDARY_SEGMENTS_96),
        );
    }
    batches
}

/// The outline of `letter`.
fn greek_outline(letter: char) -> Option<&'static GreekOutline> {
    GREEK_OUTLINES
        .iter()
        .find(|outline| outline.letter == letter)
}

/// `drawLetterGlyph`: `letter` in a `size` px font, `textAlign = 'center'`,
/// `textBaseline = 'middle'` (the middle of the em box, which the font's
/// typo metrics split), rotated by `angle` about `(x, y)`.
fn letter_polygons(
    letter: char,
    (x, y): ScenePoint,
    size: f64,
    angle: f64,
) -> impl Iterator<Item = Vec<ScenePoint>> {
    let outline = greek_outline(letter);
    let scale = size / GREEK_UNITS_PER_EM;
    let (sin, cos) = angle.sin_cos();
    let left = outline.map_or(0.0, |o| f64::from(o.advance) / 2.0);
    let baseline = (GREEK_EM_ASCENT - GREEK_EM_DESCENT) / 2.0;
    outline
        .into_iter()
        .flat_map(|outline| outline.pieces.iter().map(move |piece| (outline, piece)))
        .map(move |(outline, piece)| {
            piece
                .iter()
                .map(|&k| {
                    let (gx, gy) = outline.points[usize::from(k)];
                    let lx = (f64::from(gx) - left) * scale;
                    let ly = (baseline - f64::from(gy)) * scale;
                    (x + lx * cos - ly * sin, y + lx * sin + ly * cos)
                })
                .collect()
        })
}

/// `drawAlphabetRing`: 30 cells, irregularly white or black, each with its
/// Greek letter.
fn alphabet_ring(seeded: &SeededRings, inner: f64, outer: f64) -> Batches {
    let mid_radius = (inner + outer) / 2.0;
    let thickness = outer - inner;
    let cell_angle = TAU / ALPHABET_CELL_COUNT as f64;
    let mut cells = Batches::default();
    let mut letters = Batches::default();
    for i in 0..ALPHABET_CELL_COUNT {
        let start = i as f64 * cell_angle + ALPHABET_CELL_GAP_RADIANS / 2.0;
        let end = (i + 1) as f64 * cell_angle - ALPHABET_CELL_GAP_RADIANS / 2.0;
        let mid = (start + end) / 2.0;
        let white = seeded.cell_is_white[i];
        let steps = ALPHABET_CELL_ARC_STEPS;
        cells.add(
            if white {
                ALPHABET_WHITE_CELL_COLOR
            } else {
                ALPHABET_BLACK_CELL_COLOR
            },
            (0..steps).map(|k| {
                let a0 = start + (end - start) * k as f64 / steps as f64;
                let a1 = start + (end - start) * (k + 1) as f64 / steps as f64;
                vec![
                    polar(outer, a0),
                    polar(outer, a1),
                    polar(inner, a1),
                    polar(inner, a0),
                ]
            }),
        );
        letters.add(
            if white {
                ALPHABET_LETTER_ON_WHITE_COLOR
            } else {
                ALPHABET_LETTER_ON_BLACK_COLOR
            },
            letter_polygons(
                seeded.letters[i],
                polar(mid_radius, mid),
                thickness * ALPHABET_LETTER_SIZE_FRACTION,
                mid + FRAC_PI_2,
            ),
        );
    }
    // Letters sit inside their own cells, so all cells, then all letters,
    // paint what the cell-by-cell JS does.
    cells.0.extend(letters.0);
    cells
}

/// `drawRulerRing`: 260 ticks, a numeral past every fifth.
fn ruler_ring(seeded: &SeededRings, radius: f64, scene_basis: f64) -> Batches {
    let short = RULER_TICK_LENGTH_SHORT_FRACTION * scene_basis;
    let long = RULER_TICK_LENGTH_LONG_FRACTION * scene_basis;
    let label_size = RULER_LABEL_SIZE_FRACTION * scene_basis;
    let label_gap = RULER_LABEL_GAP_FRACTION * scene_basis;
    let mut ticks = Vec::new();
    let mut labels = Vec::new();
    for i in 0..RULER_TICK_COUNT {
        let angle = i as f64 / RULER_TICK_COUNT as f64 * TAU;
        let major = i % RULER_LONG_TICK_EVERY == 0;
        let length = if major { long } else { short };
        ticks.push(radial_line(
            radius,
            radius + length,
            angle,
            RULER_TICK_WIDTH,
        ));
        if major {
            let numeral =
                &seeded.ruler_numerals[(i / RULER_LONG_TICK_EVERY) % seeded.ruler_numerals.len()];
            labels.extend(place_script_glyph(
                numeral,
                polar(radius + length + label_gap, angle),
                label_size * 2.0 * GLYPH_LOCAL_HALF_EXTENT,
                angle,
                1.0,
            ));
        }
    }
    let mut batches = Batches::default();
    batches.add(RULER_TICK_COLOR, ticks);
    batches.add(RULER_LABEL_COLOR, labels);
    batches
}

/// `drawParagraphRing`: four rows of 300 glyphs and the band's lines.
fn paragraph_ring(seeded: &SeededRings, inner: f64, scene_basis: f64) -> Batches {
    let row_gap = PARAGRAPH_ROW_GAP_FRACTION * scene_basis;
    let glyph_size = row_gap * PARAGRAPH_GLYPH_SIZE_FRACTION_OF_ROW_GAP;
    let count = PARAGRAPH_GLYPH_COUNT;
    let mut batches = Batches::default();
    for row in 0..PARAGRAPH_RING_ROW_COUNT {
        let radius = inner + row as f64 * row_gap;
        for i in 0..count {
            let angle = i as f64 / count as f64 * TAU;
            batches.add(
                PARAGRAPH_GLYPH_COLOR,
                place_script_glyph(
                    script_run(seeded, i, row * 71 + 5),
                    polar(radius, angle),
                    glyph_size * 2.0 * GLYPH_LOCAL_HALF_EXTENT,
                    angle,
                    1.0,
                ),
            );
        }
    }
    let band_inner = inner - row_gap * PARAGRAPH_BAND_MARGIN_FRACTION_OF_ROW_GAP;
    let band_outer = inner
        + row_gap * (PARAGRAPH_RING_ROW_COUNT as f64 - 1.0)
        + row_gap * PARAGRAPH_BAND_MARGIN_FRACTION_OF_ROW_GAP;
    for radius in [band_inner, band_outer] {
        batches.add(
            PARAGRAPH_GLYPH_COLOR,
            stroked_circle(radius, 1.0, BOUNDARY_SEGMENTS_128),
        );
    }
    batches
}

/// `drawOuterGlyphRing`: 220 radially stretched glyphs and the band's
/// lines.
fn outer_glyph_ring(seeded: &SeededRings, inner: f64, scene_basis: f64) -> Batches {
    let thickness = OUTER_GLYPH_RING_THICKNESS_FRACTION * scene_basis;
    let outer = inner + thickness;
    let radius = inner + thickness / 2.0;
    let glyph_size = thickness * OUTER_GLYPH_SIZE_FRACTION_OF_THICKNESS;
    let count = OUTER_GLYPH_COUNT;
    let mut batches = Batches::default();
    for i in 0..count {
        let angle = i as f64 / count as f64 * TAU;
        batches.add(
            OUTER_GLYPH_COLOR,
            place_script_glyph(
                script_run(seeded, i, 17),
                polar(radius, angle),
                glyph_size * 2.0 * GLYPH_LOCAL_HALF_EXTENT,
                angle,
                OUTER_GLYPH_RADIAL_STRETCH,
            ),
        );
    }
    for radius in [inner, outer] {
        batches.add(
            OUTER_GLYPH_BOUNDARY_COLOR,
            stroked_circle(radius, 1.0, BOUNDARY_SEGMENTS_128),
        );
    }
    batches
}
