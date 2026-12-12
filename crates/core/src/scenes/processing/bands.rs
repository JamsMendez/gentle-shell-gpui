//! T17: the two white folding bands ("atomic orbits"), back and front
//! passes, owned by this file alone. No images.
//!
//! Source (`processing/js/layers.js` of the newer copy, mini path only):
//! `FOLDING_BANDS` `:1514`, `foldingBandParameters` `:1519` (mini widths
//! times `MINI_FOLDING_BAND_WIDTH_FACTOR`), `drawAtomicOrbits` `:1530`
//! (through `drawFoldingBand` `:533`, which is `drawMiniFoldingBand`),
//! `drawAtomicOrbitsFront` `:1538`; `rubberBandDeformation` `:164`,
//! `bandTriangleWave` `:152`, `BAND_ELLIPSE_TILT` `:144`;
//! `miniFoldingBandGeometry` `:274` (segment count `max(48, min(84,
//! round(minD * 0.075)))`); `drawMiniFoldingBand` `:361` (back pass, whole
//! band) and `drawFoldingBandFront` `:437` (front pass, only the segments
//! whose centreline is nearer than the ring's centre, `depth[i] + depth[i +
//! 1] > 0`). Tuning `config.js:63-76`
//! ([`FOLDING_BAND_SPEEDS`](super::FOLDING_BAND_SPEEDS),
//! [`RUBBER_BAND_DEFORM_STRENGTH`](super::RUBBER_BAND_DEFORM_STRENGTH),
//! [`BAND_CIRCUIT_SECONDS`](super::BAND_CIRCUIT_SECONDS),
//! [`BAND_TURNAROUND_FRACTION`](super::BAND_TURNAROUND_FRACTION)) and
//! `:243` ([`MINI_FOLDING_BAND_WIDTH_FACTOR`](super::MINI_FOLDING_BAND_WIDTH_FACTOR)).
//! The 4 s band circuit is derived from `phase` (`seconds = phase / TAU`
//! times `ANIMATION_CYCLE_DURATION`), not a clock of its own.
//!
//! Per band, in its frame rotated by `rot` about the scene centre: the
//! white fill of its quads (they may self-intersect when the ribbon turns
//! edge-on; [`Op::Polygons`](super::Op) is filled nonzero, as the JS
//! `fill()` of one path is), the dark right-edge strokes `rgba(18,36,44,
//! 0.08 + (1 - front) * 0.22)` (one `Segments` op, alpha per segment),
//! then the left and right outlines in white with their `shadowBlur`
//! (`rgba(255,255,255,0.78)`, `structurePx(12, 1)`) as glow fallback
//! strokes ([`kit::glow`](crate::scenes::kit::glow)).
//!
//! Native differences, all small:
//!
//! - the fill is batched by the edge fade it takes: quads whose farthest
//!   vertex has the same fade rounded to [`BAND_FILL_FADE_STEPS`] share one
//!   op (alpha error at most `1 / 64`, only inside the fade ring);
//! - edge stroke alphas are rounded to [`BAND_EDGE_ALPHA_STEP`] (error at
//!   most 0.01; the JS mini rounds them to 0.001) so the painter's
//!   per-alpha draw calls stay few;
//! - the front pass fills its near quads once, then strokes their edges
//!   (the JS fills each near quad again right before its edge stroke, which
//!   hides the inner half of the previous stroke's round cap: the back
//!   pass already accepts that difference, `layers.js:243-251`).
//!
//! Public API (T20 calls exactly these; `progress` is
//! [`Clock::progress`](super::Clock)):
//!
//! - `pub fn draw_back(builder: &mut FrameBuilder, layout: &Layout, progress: f64)`
//! - `pub fn draw_front(builder: &mut FrameBuilder, layout: &Layout, progress: f64)`
//!
//! [`Scene::frame`](super::Scene::frame) computes both bands' geometry
//! once ([`Bands::at`]) and hands it to both passes ([`draw_back_of`],
//! [`draw_front_of`]): the same values the two functions above compute
//! each.

use super::{
    ANIMATION_CYCLE_DURATION, BAND_CIRCUIT_SECONDS, BAND_TURNAROUND_FRACTION, FOLDING_BAND_SPEEDS,
    FrameBuilder, Layout, MINI_FOLDING_BAND_WIDTH_FACTOR, RUBBER_BAND_DEFORM_STRENGTH, TAU,
};
use crate::scenes::kit::edge_fade::edge_fade;
use crate::scenes::kit::frame::{LineCap, Rgb, SceneLine, ScenePoint};
use crate::scenes::kit::glow::{GlowStyle, draw_glow_segments};

/// `layers.js:144`: the tilt about the screen x axis at full contraction.
pub const BAND_ELLIPSE_TILT: f64 = 0.35;

/// The band fill, `rgb(255,255,255)` (mini).
pub const BAND_FILL_COLOR: Rgb = Rgb::new(255, 255, 255);
/// `MINI_BAND_EDGE_RGBA` (`layers.js:229`): the edge strokes' colour.
pub const BAND_EDGE_COLOR: Rgb = Rgb::new(18, 36, 44);
/// The outline stroke, `rgb(255,255,255)`.
pub const BAND_OUTLINE_COLOR: Rgb = Rgb::new(255, 255, 255);
/// The outline's `shadowColor`, `rgba(255,255,255,0.78)`.
pub const BAND_OUTLINE_GLOW: (Rgb, f64) = (Rgb::new(255, 255, 255), 0.78);
/// The outline's `shadowBlur`, before `structurePx(…, 1)`.
pub const BAND_OUTLINE_GLOW_BLUR: f64 = 12.0;

/// Native only: edge stroke alphas are rounded to this step.
pub const BAND_EDGE_ALPHA_STEP: f64 = 0.02;
/// Native only: fill quads are batched by their edge fade rounded to
/// `1 / BAND_FILL_FADE_STEPS`.
pub const BAND_FILL_FADE_STEPS: f64 = 32.0;

/// One entry of `FOLDING_BANDS` (`layers.js:1514`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoldingBand {
    /// Radius over `min(W, H)`.
    pub radius: f64,
    /// Ribbon half-width over `min(W, H)` (full scene; the mini thins it).
    pub width: f64,
    pub lean: f64,
    pub twist_amp: f64,
    pub tilt: f64,
    pub bend: f64,
    pub rest_flip: f64,
    pub precess: f64,
    pub lead: f64,
    pub offset: f64,
    pub rot: f64,
}

/// `FOLDING_BANDS` (`layers.js:1514`): `[outer, inner]`.
pub const FOLDING_BANDS: [FoldingBand; 2] = [
    FoldingBand {
        radius: 0.32,
        width: 0.018,
        lean: 0.9,
        twist_amp: 0.9,
        tilt: 0.10,
        bend: 0.22,
        rest_flip: 1.05,
        precess: 0.9,
        lead: 0.0,
        offset: 0.0,
        rot: -0.76,
    },
    FoldingBand {
        radius: 0.245,
        width: 0.016,
        lean: 1.1,
        twist_amp: 0.6,
        tilt: -0.08,
        bend: 0.30,
        rest_flip: -1.3,
        precess: -0.9,
        lead: 0.08,
        offset: 2.2,
        rot: 0.36,
    },
];

/// `bandTriangleWave` (`layers.js:152`): 0 at `u = 0`, 1 at `u = 0.5`, 0
/// at `u = 1`, linear but for parabolic turnarounds.
pub fn band_triangle_wave(u: f64) -> f64 {
    let f = u - u.floor();
    let t = 1.0 - (2.0 * f - 1.0).abs();
    let k = BAND_TURNAROUND_FRACTION;
    if k <= 0.0 {
        return t;
    }
    let g = if t < k {
        k / 2.0 + (t * t) / (2.0 * k)
    } else if t > 1.0 - k {
        1.0 - k / 2.0 - ((1.0 - t) * (1.0 - t)) / (2.0 * k)
    } else {
        t
    };
    (g - k / 2.0) / (1.0 - k)
}

/// The deformation of one band this frame (`rubberBandDeformation`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deform {
    pub flip: f64,
    pub tilt: f64,
    pub roll: f64,
    pub bend: f64,
    pub bend_angle: f64,
    pub lean: f64,
    pub twist_amp: f64,
    pub travel: f64,
}

/// `rubberBandDeformation(phase, spin, band)` (`layers.js:164`).
pub fn rubber_band_deformation(phase: f64, spin: f64, band: &FoldingBand) -> Deform {
    let seconds = (phase / TAU) * ANIMATION_CYCLE_DURATION;
    let cycles = seconds / BAND_CIRCUIT_SECONDS;
    let strength = RUBBER_BAND_DEFORM_STRENGTH;
    let direction = if spin < 0.0 { -1.0 } else { 1.0 };
    let contraction = band_triangle_wave(cycles + band.lead);
    let torsion = band_triangle_wave(cycles + band.lead + 0.25);
    let rest_height = band.tilt.cos();
    let height = rest_height + (BAND_ELLIPSE_TILT.cos() - rest_height) * contraction;
    let tilt_sign = if band.tilt < 0.0 { -1.0 } else { 1.0 };
    let travel = direction * TAU * cycles * 1.5 + band.offset;
    Deform {
        flip: band.rest_flip * contraction,
        tilt: tilt_sign * height.acos(),
        roll: band.precess * cycles,
        bend: band.bend * strength * (0.45 + 0.55 * torsion),
        bend_angle: travel * 0.5,
        lean: band.lean,
        twist_amp: band.twist_amp * (0.6 + 0.9 * strength * torsion),
        travel,
    }
}

/// One band's drawing parameters (an entry of `foldingBandParameters`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandParameters {
    pub rx: f64,
    pub ry: f64,
    pub rot: f64,
    /// Ribbon half-width, pixels (mini: thinned).
    pub width: f64,
    pub fold_phase: f64,
    pub deform: Deform,
}

/// `foldingBandParameters(progress)` (`layers.js:1519`, mini).
pub fn folding_band_parameters(min_d: f64, progress: f64) -> [BandParameters; 2] {
    let phase = progress * TAU;
    std::array::from_fn(|i| {
        let band = &FOLDING_BANDS[i];
        let speed = FOLDING_BAND_SPEEDS[i];
        let r = min_d * band.radius;
        BandParameters {
            rx: r,
            ry: r,
            rot: band.rot + phase * speed,
            width: min_d * band.width * MINI_FOLDING_BAND_WIDTH_FACTOR,
            fold_phase: phase * speed * 0.5 + band.offset,
            deform: rubber_band_deformation(phase, speed, band),
        }
    })
}

/// `miniFoldingBandGeometry`'s segment count for a short side `min_d`.
pub fn segment_count(min_d: f64) -> usize {
    (min_d * 0.075).round().clamp(48.0, 84.0) as usize
}

/// `miniFoldingBandPoints` after `miniFoldingBandGeometry`: the band's
/// `segment_count + 1` points in its own frame (before `translate(cx, cy)`
/// and `rotate(rot)`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BandPoints {
    pub left: Vec<ScenePoint>,
    pub right: Vec<ScenePoint>,
    /// `|facing|`.
    pub front: Vec<f64>,
    /// View z of the ribbon normal: > 0 the outer face looks at the viewer.
    pub facing: Vec<f64>,
    /// View depth of the centreline (> 0 nearer than the ring's centre).
    pub depth: Vec<f64>,
}

impl BandPoints {
    /// `depth[i] + depth[i + 1] > 0`: segment `i` belongs to the front pass.
    pub fn near(&self, i: usize) -> bool {
        self.depth[i] + self.depth[i + 1] > 0.0
    }

    /// Number of segments (points minus one).
    pub fn segments(&self) -> usize {
        self.left.len().saturating_sub(1)
    }
}

/// `miniFoldingBandGeometry(rx, ry, width, foldPhase, deform)`
/// (`layers.js:274`) for a frame of short side `min_d`.
pub fn band_points(min_d: f64, band: &BandParameters) -> BandPoints {
    let count = segment_count(min_d);
    let (rx, ry, width, d) = (band.rx, band.ry, band.width, &band.deform);
    let radius = rx.max(ry);
    let bend = radius * d.bend;
    let (sin_flip, cos_flip) = d.flip.sin_cos();
    let (sin_tilt, cos_tilt) = d.tilt.sin_cos();
    let (sin_roll, cos_roll) = d.roll.sin_cos();
    let focal = radius * 2.8;
    let turn = |x: f64, y: f64, z: f64| -> [f64; 3] {
        let fx = x * cos_flip + z * sin_flip;
        let fz = -x * sin_flip + z * cos_flip;
        [
            fx,
            y * cos_tilt - fz * sin_tilt,
            y * sin_tilt + fz * cos_tilt,
        ]
    };
    let project = |v: [f64; 3]| -> ScenePoint {
        let scale = focal / (focal - v[2]);
        (
            (v[0] * cos_roll - v[1] * sin_roll) * scale,
            (v[0] * sin_roll + v[1] * cos_roll) * scale,
        )
    };
    let nonzero = |v: f64| if v == 0.0 { 1.0 } else { v };
    let mut points = BandPoints::default();
    for i in 0..=count {
        let a = (i as f64 / count as f64) * TAU;
        let (sa, ca) = (a.sin(), a.cos());
        let saddle = 2.0 * (a - d.bend_angle);
        let (x, y, z) = (ca * rx, sa * ry, bend * saddle.cos());
        let n_len = nonzero((ca * ry).hypot(sa * rx));
        let (nx, ny) = ((ca * ry) / n_len, (sa * rx) / n_len);
        let twist = d.lean + d.twist_amp * (2.0 * a + band.fold_phase - d.travel).sin();
        let (bx, by, bz) = (nx * twist.cos(), ny * twist.cos(), twist.sin());
        points.left.push(project(turn(
            x + bx * width,
            y + by * width,
            z + bz * width,
        )));
        points.right.push(project(turn(
            x - bx * width,
            y - by * width,
            z - bz * width,
        )));
        let (tx, ty, tz) = (-sa * rx, ca * ry, -2.0 * bend * saddle.sin());
        let n = turn(ty * bz - tz * by, tz * bx - tx * bz, tx * by - ty * bx);
        let facing = n[2] / nonzero((n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt());
        points.facing.push(facing);
        points.front.push(facing.abs());
        points.depth.push(turn(x, y, z)[2]);
    }
    points
}

/// `0.08 + (1 - front) * 0.22`, the edge stroke alpha of segment `i`
/// (`front` the mean of its two points), before the native rounding.
pub fn edge_alpha(points: &BandPoints, i: usize) -> f64 {
    0.08 + (1.0 - (points.front[i] + points.front[i + 1]) * 0.5) * 0.22
}

/// Both bands' parameters and points at one `progress`, for a frame of
/// short side `min_d`: what the back and front passes share.
#[derive(Clone, Debug)]
pub(super) struct Bands([(BandParameters, BandPoints); 2]);

impl Bands {
    pub(super) fn at(min_d: f64, progress: f64) -> Self {
        Self(folding_band_parameters(min_d, progress).map(|band| {
            let points = band_points(min_d, &band);
            (band, points)
        }))
    }
}

/// `drawAtomicOrbits` (mini, `layers.js:1530`): both bands whole.
pub fn draw_back(builder: &mut FrameBuilder, layout: &Layout, progress: f64) {
    draw_back_of(builder, layout, &Bands::at(layout.min_d, progress));
}

/// [`draw_back`] of bands already computed for `layout`.
pub(super) fn draw_back_of(builder: &mut FrameBuilder, layout: &Layout, bands: &Bands) {
    for (band, points) in &bands.0 {
        let all: Vec<usize> = (0..points.segments()).collect();
        draw_band(builder, layout, band, points, &all);
    }
}

/// `drawAtomicOrbitsFront` (mini, `layers.js:1538`): the near half of
/// each band (`drawFoldingBandFront`), over the octagon and the prism.
pub fn draw_front(builder: &mut FrameBuilder, layout: &Layout, progress: f64) {
    draw_front_of(builder, layout, &Bands::at(layout.min_d, progress));
}

/// [`draw_front`] of bands already computed for `layout`.
pub(super) fn draw_front_of(builder: &mut FrameBuilder, layout: &Layout, bands: &Bands) {
    for (band, points) in &bands.0 {
        let near: Vec<usize> = (0..points.segments()).filter(|&i| points.near(i)).collect();
        if !near.is_empty() {
            draw_band(builder, layout, band, points, &near);
        }
    }
}

/// The fill batches of one band: one slot per rounded fade step, `0..=`
/// [`BAND_FILL_FADE_STEPS`].
///
/// A quad's fade never leaves `0..=1`, so its step never leaves the slots:
/// it is the `f64::min` of `1.0` and [`edge_fade`] at each vertex, which
/// ignores a NaN and is at most 1. [`edge_fade`] is 0 for an empty or
/// NaN frame (`outer <= 0`, or `u` NaN) and for a NaN, infinite or far
/// distance (`u` NaN or `>= 1`), 1 inside the inner stop, and otherwise
/// `alpha_a + (alpha_b - alpha_a) * (u - a) / (b - a)` with `a < u <= b`
/// and falling stops: `(u - a) / (b - a)` rounds to at most 1, so the sum
/// stays at most `alpha_a <= 1` (a rounding below 0 rounds to step 0).
/// `fade * 32` is exact, so the step is at most 32 at any frame size.
const FILL_BATCHES: usize = BAND_FILL_FADE_STEPS as usize + 1;

/// The fill, edge strokes and glowing outline of the `segments` of one
/// band (`drawMiniFoldingBand` / `drawFoldingBandFront`).
fn draw_band(
    builder: &mut FrameBuilder,
    layout: &Layout,
    band: &BandParameters,
    points: &BandPoints,
    segments: &[usize],
) {
    let (sin_rot, cos_rot) = band.rot.sin_cos();
    let (cx, cy) = layout.centre();
    let place = |(x, y): ScenePoint| {
        (
            cx + x * cos_rot - y * sin_rot,
            cy + x * sin_rot + y * cos_rot,
        )
    };

    // The white fill, batched by quantized edge fade.
    let (fx, fy) = builder.centre();
    let min_side = builder.min_side();
    let mut batches: [(f64, Vec<Vec<ScenePoint>>); FILL_BATCHES] =
        std::array::from_fn(|_| (1.0, Vec::new()));
    for &i in segments {
        let quad = vec![
            place(points.left[i]),
            place(points.left[i + 1]),
            place(points.right[i + 1]),
            place(points.right[i]),
        ];
        let fade = quad
            .iter()
            .map(|&p| {
                let (sx, sy) = builder.to_screen(p);
                edge_fade((sx - fx).hypot(sy - fy), min_side)
            })
            .fold(1.0, f64::min);
        let step = (fade * BAND_FILL_FADE_STEPS).round() as u32;
        if step == 0 {
            continue;
        }
        debug_assert!((step as usize) < FILL_BATCHES, "fade {fade}");
        // Total even past the bound above, so a frame never panics: a
        // step past the last (none can be) would share the last slot.
        let batch = &mut batches[(step as usize).min(FILL_BATCHES - 1)];
        batch.0 = batch.0.min(fade);
        batch.1.push(quad);
    }
    // Highest step first, as the steps' order has it.
    for (step, (min_fade, quads)) in batches.into_iter().enumerate().rev() {
        if quads.is_empty() {
            continue;
        }
        let step = step as u32;
        // The builder multiplies in the fade of the batch's farthest
        // vertex (`min_fade`); this leaves the rounded fade.
        let alpha = f64::from(step) / BAND_FILL_FADE_STEPS / min_fade;
        builder.polygons(BAND_FILL_COLOR, alpha, &quads);
    }

    // The dark right-edge strokes.
    let segment_width = layout.structure_px(0.75, 0.4).max(band.width * 0.045);
    let edges: Vec<SceneLine> = segments
        .iter()
        .map(|&i| SceneLine {
            from: place(points.right[i]),
            to: place(points.right[i + 1]),
            alpha: (edge_alpha(points, i) / BAND_EDGE_ALPHA_STEP).round() * BAND_EDGE_ALPHA_STEP,
        })
        .collect();
    builder.segments(BAND_EDGE_COLOR, segment_width, LineCap::Round, &edges);

    // The left and right outlines with their glow.
    let outline_width = layout.structure_px(1.15, 0.5).max(band.width * 0.11);
    let style = GlowStyle {
        stroke: BAND_OUTLINE_COLOR,
        glow: BAND_OUTLINE_GLOW,
        structure_scale: None,
    };
    let outlines: Vec<(ScenePoint, ScenePoint)> = segments
        .iter()
        .flat_map(|&i| {
            [
                (place(points.left[i]), place(points.left[i + 1])),
                (place(points.right[i]), place(points.right[i + 1])),
            ]
        })
        .collect();
    draw_glow_segments(
        builder,
        &style,
        &outlines,
        outline_width,
        1.0,
        layout.structure_px(BAND_OUTLINE_GLOW_BLUR, 1.0),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::kit::glow::GLOW_FALLBACK_LAYERS;
    use crate::scenes::processing::Op;
    use crate::scenes::processing::{Clock, MINI_SCENE_ZOOM};

    // Pinned from the JS (`foldingBandParameters`, `miniFoldingBandGeometry`
    // of `CielScenes/processing/js/layers.js` under node, mini).
    const P: f64 = 0.41152259999999996;

    fn close(a: f64, b: f64, tolerance: f64) {
        assert!((a - b).abs() <= tolerance, "{a} != {b}");
    }

    fn close_point(a: ScenePoint, b: ScenePoint) {
        close(a.0, b.0, 1e-9);
        close(a.1, b.1, 1e-9);
    }

    #[test]
    fn the_triangle_wave_slows_into_its_turnarounds() {
        for (u, wave) in [
            (0.0, 0.0),
            (0.03, 0.01411764705882356),
            (0.1, 0.14705882352941171),
            (0.25, 0.5),
            (0.5, 1.0000000000000002),
            (0.95, 0.03921568627450988),
            (1.7, 0.6176470588235295),
            (-0.2, 0.3823529411764705),
        ] {
            close(band_triangle_wave(u), wave, 1e-15);
        }
    }

    #[test]
    fn the_segment_count_follows_the_short_side_within_48_and_84() {
        for (min_d, count) in [
            (100.0, 48),
            (288.0, 48),
            (700.0, 53),
            (1000.0, 75),
            (2000.0, 84),
        ] {
            assert_eq!(segment_count(min_d), count, "{min_d}");
        }
    }

    #[test]
    fn band_parameters_match_the_js_with_thin_mini_widths() {
        let [outer, inner] = folding_band_parameters(288.0, P);
        close(outer.rx, 92.16, 1e-12);
        close(outer.ry, 92.16, 1e-12);
        close(outer.rot, 6.997018261677026, 1e-12);
        // `minD * band.width * MINI_FOLDING_BAND_WIDTH_FACTOR`.
        close(outer.width, 1.8143999999999996, 1e-12);
        close(outer.fold_phase, 3.8785091308385127, 1e-12);
        let d = outer.deform;
        close(d.flip, 0.1208599411764703, 1e-12);
        close(d.tilt, 0.15113570074205537, 1e-12);
        close(d.roll, 2.77777755, 1e-12);
        close(d.bend, 0.18410413999999997, 1e-12);
        close(d.bend_angle, 14.544409240644423, 1e-12);
        close(d.lean, 0.9, 0.0);
        close(d.twist_amp, 1.1097053999999997, 1e-12);
        close(d.travel, 29.088818481288847, 1e-12);
        close(inner.rx, 70.56, 1e-12);
        close(inner.rot, -7.397018261677025, 1e-12);
        close(inner.width, 1.6128, 1e-12);
        close(inner.fold_phase, -1.6785091308385125, 1e-12);
        close(inner.deform.flip, -0.3943419999999998, 1e-12);
        close(inner.deform.tilt, -0.20342100488206408, 1e-12);
        close(inner.deform.roll, -2.77777755, 1e-12);
        close(inner.deform.bend, 0.2821099235294118, 1e-12);
        close(inner.deform.twist_amp, 0.8414506588235294, 1e-12);
        close(inner.deform.travel, -26.888818481288848, 1e-12);

        let [outer, inner] = folding_band_parameters(200.0, 0.9);
        close(outer.width, 1.2599999999999998, 1e-12);
        close(outer.deform.flip, 0.525, 1e-12);
        close(outer.deform.tilt, 0.25687577065219674, 1e-12);
        close(inner.deform.tilt, -0.20580217498147696, 1e-12);
        close(inner.deform.twist_amp, 0.4140000000000001, 1e-12);
    }

    /// `[leftX, leftY, rightX, rightY, front, facing, depth]` at index `i`.
    fn assert_point(points: &BandPoints, i: usize, js: [f64; 7]) {
        close_point(points.left[i], (js[0], js[1]));
        close_point(points.right[i], (js[2], js[3]));
        close(points.front[i], js[4], 1e-12);
        close(points.facing[i], js[5], 1e-12);
        close(points.depth[i], js[6], 1e-9);
    }

    #[test]
    fn band_points_match_the_js_geometry() {
        let [outer, inner] = folding_band_parameters(288.0, P);
        let points = band_points(288.0, &outer);
        assert_eq!(points.left.len(), 49);
        assert_eq!((0..48).filter(|&i| points.near(i)).count(), 16);
        assert_point(
            &points,
            0,
            [
                -80.04773657655247,
                27.277713138597534,
                -77.11951872439298,
                25.84651014538943,
                0.7751586200908789,
                -0.7751586200908789,
                -22.41151568090444,
            ],
        );
        assert_point(
            &points,
            7,
            [
                -76.23758268453928,
                -49.07906981428586,
                -76.35248928356665,
                -49.84286681958293,
                0.41591217592359914,
                0.41591217592359914,
                -4.4202163325225925,
            ],
        );
        assert_point(
            &points,
            24,
            [
                88.21492498436804,
                -33.42538030803108,
                85.08059788793106,
                -32.700686262416504,
                0.5502424019400538,
                -0.5502424019400538,
                -0.44212814065214673,
            ],
        );
        let points = band_points(288.0, &inner);
        assert_eq!((0..48).filter(|&i| points.near(i)).count(), 18);
        assert_point(
            &points,
            0,
            [
                -69.06742980362333,
                -32.56208264126278,
                -68.04949934272874,
                -31.27894937658651,
                0.032419364894165165,
                0.032419364894165165,
                23.234427869474725,
            ],
        );
        assert_point(
            &points,
            24,
            [
                51.09435025223701,
                24.997148973310804,
                48.59325177699925,
                24.41144045934471,
                0.7294657889088566,
                -0.7294657889088566,
                -29.86606646442824,
            ],
        );
        // JS `rgba(18,36,44,0.155)` (rounded to 0.001) for segment 0 of
        // the outer band.
        let outer_points = band_points(288.0, &outer);
        close(edge_alpha(&outer_points, 0), 0.155, 0.0005);

        let [outer, inner] = folding_band_parameters(700.0, 0.0123);
        let points = band_points(700.0, &outer);
        assert_eq!(points.left.len(), 54);
        assert_eq!((0..53).filter(|&i| points.near(i)).count(), 35);
        assert_point(
            &points,
            7,
            [
                149.0064550733709,
                184.0387862519779,
                146.75505976311695,
                184.28852848762884,
                0.24060161612157965,
                0.24060161612157965,
                34.21669974187886,
            ],
        );
        let points = band_points(700.0, &inner);
        assert_eq!((0..53).filter(|&i| points.near(i)).count(), 33);
        assert_point(
            &points,
            24,
            [
                -120.98294796112623,
                38.34480362494547,
                -115.58561897427703,
                35.99961819335606,
                0.680747665087041,
                -0.680747665087041,
                -89.70800608057588,
            ],
        );
    }

    fn frame(draw: fn(&mut FrameBuilder, &Layout, f64), size: f32, progress: f64) -> Vec<Op> {
        let mut builder = FrameBuilder::new(size, size, MINI_SCENE_ZOOM);
        draw(&mut builder, &Layout::new(size, size), progress);
        builder.finish().ops
    }

    /// Ops of one band: fill batches, one edge op, glow layers, outline.
    fn split_band(ops: &[Op]) -> (Vec<&Op>, &Op, &[Op], &Op) {
        let fills: Vec<&Op> = ops
            .iter()
            .take_while(|op| matches!(op, Op::Polygons { .. }))
            .collect();
        let rest = &ops[fills.len()..];
        let glow_end = 1 + GLOW_FALLBACK_LAYERS.len();
        (fills, &rest[0], &rest[1..glow_end], &rest[glow_end])
    }

    #[test]
    fn the_back_pass_fills_strokes_and_outlines_each_whole_band() {
        let ops = frame(draw_back, 288.0, P);
        // The second band starts at the first fill after a stroke.
        let per_band = (1..ops.len())
            .find(|&i| {
                matches!(ops[i], Op::Polygons { .. }) && matches!(ops[i - 1], Op::Segments { .. })
            })
            .expect("two bands");
        for band_ops in [&ops[..per_band], &ops[per_band..]] {
            let (fills, edges, glow, outline) = split_band(band_ops);
            let quads: usize = fills
                .iter()
                .map(|op| match op {
                    Op::Polygons {
                        color,
                        polygons,
                        alpha,
                    } => {
                        assert_eq!(*color, BAND_FILL_COLOR);
                        assert!(*alpha > 0.0 && *alpha <= 1.0);
                        assert!(polygons.iter().all(|quad| quad.len() == 4));
                        polygons.len()
                    }
                    _ => unreachable!(),
                })
                .sum();
            assert_eq!(quads, 48);
            let Op::Segments {
                color,
                width,
                segments,
            } = edges
            else {
                panic!("{edges:?}");
            };
            assert_eq!(*color, BAND_EDGE_COLOR);
            // `max(structurePx(0.75, 0.4), width * 0.045)` = 0.4 at 288.
            close(f64::from(*width), 0.4, 1e-6);
            assert!(segments.len() >= 40);
            assert!(segments.iter().all(|s| s.alpha <= 0.3 + 1e-6));
            for op in glow {
                assert!(
                    matches!(op, Op::Segments { color, .. } if *color == Rgb::new(255, 255, 255))
                );
            }
            let Op::Segments {
                color,
                width,
                segments,
            } = outline
            else {
                panic!("{outline:?}");
            };
            assert_eq!(*color, BAND_OUTLINE_COLOR);
            // `max(structurePx(1.15, 0.5), width * 0.11)` = 0.5 at 288.
            close(f64::from(*width), 0.5, 1e-6);
            assert!(segments.len() >= 80);
        }
        // The outer band's first quad, placed about the scene centre
        // (145.44, 148.32) and rotated by `rot`: JS left[0] in the band
        // frame is (-80.0477, 27.2777).
        let Op::Polygons { polygons, .. } = &ops[0] else {
            panic!("{:?}", ops[0]);
        };
        let rot = 6.997018261677026_f64;
        let (x, y) = (-80.04773657655247, 27.277713138597534);
        let expected = (
            145.44 + x * rot.cos() - y * rot.sin(),
            148.32 + x * rot.sin() + y * rot.cos(),
        );
        assert!(polygons.iter().any(|quad| {
            (f64::from(quad[0].x) - expected.0).abs() < 1e-3
                && (f64::from(quad[0].y) - expected.1).abs() < 1e-3
        }));
    }

    #[test]
    fn the_front_pass_draws_only_the_near_segments() {
        let ops = frame(draw_front, 288.0, P);
        let edge_counts: Vec<usize> = ops
            .iter()
            .filter_map(|op| match op {
                Op::Segments {
                    color, segments, ..
                } if *color == BAND_EDGE_COLOR => Some(segments.len()),
                _ => None,
            })
            .collect();
        // 16 and 18 near segments (JS), all inside the fade at 288.
        assert_eq!(edge_counts, vec![16, 18]);
        let quads: usize = ops
            .iter()
            .map(|op| match op {
                Op::Polygons { polygons, .. } => polygons.len(),
                _ => 0,
            })
            .sum();
        assert_eq!(quads, 34);
    }

    #[test]
    fn edge_alphas_are_rounded_and_quads_faded_by_batch() {
        let ops = frame(draw_back, 288.0, P);
        for op in &ops {
            match op {
                Op::Segments {
                    color, segments, ..
                } if *color == BAND_EDGE_COLOR => {
                    for s in segments {
                        // Unfaded alphas sit on the 0.02 grid.
                        let a = f64::from(s.alpha);
                        let on_grid =
                            ((a / BAND_EDGE_ALPHA_STEP).round() * BAND_EDGE_ALPHA_STEP - a).abs()
                                < 1e-6;
                        assert!(on_grid, "{a}");
                    }
                }
                Op::Polygons { alpha, .. } => {
                    let a = f64::from(*alpha);
                    close(
                        (a * BAND_FILL_FADE_STEPS).round(),
                        a * BAND_FILL_FADE_STEPS,
                        1e-4,
                    );
                }
                _ => {}
            }
        }
    }

    #[test]
    fn quads_in_the_fade_ring_are_batched_by_their_rounded_fade() {
        // A 1.6 zoom pushes the bands into the edge fade.
        let mut builder = FrameBuilder::new(288.0, 288.0, 1.6);
        draw_back(&mut builder, &Layout::new(288.0, 288.0), P);
        let fills: Vec<(f32, usize)> = builder
            .finish()
            .ops
            .iter()
            .filter_map(|op| match op {
                Op::Polygons {
                    alpha, polygons, ..
                } => Some((*alpha, polygons.len())),
                _ => None,
            })
            .collect();
        assert!(fills.iter().any(|&(alpha, _)| alpha < 1.0), "{fills:?}");
        for (alpha, _) in &fills {
            let steps = f64::from(*alpha) * BAND_FILL_FADE_STEPS;
            close(steps.round(), steps, 1e-4);
        }
        // Quads whose fade rounds to 0 are dropped.
        assert!(fills.iter().map(|f| f.1).sum::<usize>() < 96);
    }

    #[test]
    fn an_empty_frame_draws_nothing() {
        assert!(frame(draw_back, 0.0, P).is_empty());
        assert!(frame(draw_front, 0.0, P).is_empty());
    }

    #[test]
    fn the_bands_run_at_every_clock_time() {
        for ms in [0.0, 1000.0, 12345.678, 299_999.0, 400_000.0] {
            let progress = Clock::at(ms).progress;
            assert!(!frame(draw_back, 288.0, progress).is_empty());
            let _ = frame(draw_front, 288.0, progress);
        }
    }
}
