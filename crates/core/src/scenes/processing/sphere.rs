//! T18: the segmented sphere (mini), owned by this file alone. No images.
//!
//! Source: `processing/js/sphere.js:29-292` (candidates, descriptors,
//! travel, rotation; the mini piece state is `miniSegmentedSphereFrame`
//! `:241` and `miniSegmentedSpherePieceState` `:256`), and in
//! `processing/js/layers.js` `drawMiniSegmentedSphere` `:1143` with the
//! mini piece drawers `:1080-1141` (`drawMiniSolidSquareSpherePiece`,
//! `drawMiniOutlineRectangleSpherePiece`, `drawMiniGriddedRectangleSpherePiece`).
//! Glow sprites: `GLOW_STYLES`, `paintGlowRect`, `glowSprite` and
//! `stampGlow` in `processing/js/sprites.js:109-190`. Tuning
//! `config.js:117-181` and `:301-302` (the `SPHERE_*`,
//! `SEGMENTED_SPHERE_*`, `SOLID_SQUARE_*`, `OUTLINE_RECTANGLE_*` and
//! `GRIDDED_RECTANGLE_*` constants in [`super`]).
//!
//! Seeds: candidate order key `mulberry32((2 + i * 0x9e3779b9) >>> 0)`
//! (`sphereCandidateOrderKey`, `sphere.js:109`) and size variation
//! `mulberry32((0x5f3759df + index * 0x9e3779b9) >>> 0)`
//! (`segmentedSphereVariation`, `:84`); no shared `rnd`.
//!
//! Each piece is drawn as the JS draws it, one after the other in
//! descriptor order: its glow, its fill, its stroke, rotated in geometry
//! about the piece centre. Native fallbacks:
//!
//! - `screen` becomes alpha-over: the pieces are white or near white over
//!   a dark scene, where the two match.
//! - Each rotated blurred glow sprite (`stampGlow`) becomes expanded,
//!   fainter polygons under the piece ([`GLOW_REACH_SIGMAS`]). A filled
//!   piece (solid, gridded) takes two: the rectangle grown by the glow's
//!   reach, holding the glow's mean outside the piece, and the rectangle
//!   itself, topping it up to the glow's mean inside. An outline piece
//!   takes one ring (four quads, no hole) along its stroke. The means come
//!   from the exact Gaussian blur of the sprite's shapes; both sprites of
//!   a piece share a colour and add up as `screen` does.
//! - Fill and stroke alphas vary per piece (`depthAlpha`, `travel`), so a
//!   piece's layers are each their own op: one op per piece layer. The JS
//!   mini already rounds them to 0.001 (`miniRgba`, `layers.js:224`), too
//!   fine for batches of equal alpha to form, and merging pieces of nearby
//!   alphas would reorder overlapping pieces.
//! - Strokes (`strokeRect` with the canvas' miter joins, and the gridded
//!   pieces' internal lines) are butt-capped [`Op::Segments`](super::Op):
//!   the rectangle's horizontal sides run past the corners by half the
//!   width and its vertical sides stop short by as much, so the corners are
//!   square and nothing overlaps.

use super::{
    FrameBuilder, GRIDDED_RECTANGLE_HORIZONTAL_LINE_COUNT, GRIDDED_RECTANGLE_SPHERE_FILL_ALPHA,
    GRIDDED_RECTANGLE_SPHERE_STROKE_ALPHA, GRIDDED_RECTANGLE_VERTICAL_LINE_COUNT, Layout,
    OUTLINE_RECTANGLE_SPHERE_STROKE_ALPHA, SEGMENTED_SPHERE_BASE_WIDTH,
    SEGMENTED_SPHERE_GLOW_ALPHA, SEGMENTED_SPHERE_GLOW_BLUR, SEGMENTED_SPHERE_ROTATION_SPEED,
    SOLID_SQUARE_SIZE_MULTIPLIER, SOLID_SQUARE_SPHERE_ALPHA, SOLID_SQUARE_SPHERE_STROKE_ALPHA,
    SPHERE_ASSEMBLED_RADIUS, SPHERE_ASSEMBLY_EXPLOSION_SPEED, SPHERE_EXPLOSION_DISTANCE,
    SPHERE_RECTANGLE_ASPECT_RATIO, SPHERE_STYLE_COUNTS, SPHERE_TURNAROUND_FRACTION, TAU,
    TOTAL_SPHERE_PIECE_COUNT,
};
use crate::scenes::kit::frame::{LineCap, Rgb, SceneLine, ScenePoint};
use crate::scenes::kit::math::{Mulberry32, clamp01, normal_cdf, pingpong01};

/// `sphere.js:30`: `max(384, ceil(TOTAL_SPHERE_PIECE_COUNT * 384 / 144))`.
pub const SPHERE_CANDIDATE_COUNT: usize = {
    let grown = (TOTAL_SPHERE_PIECE_COUNT * 384).div_ceil(144);
    if grown > 384 { grown } else { 384 }
};
/// `sphere.js:31`.
pub const SPHERE_MIN_PROJECTED_RADIUS: f64 = 0.085;
/// `sphere.js:32`: the `x`, `y`, `z` angles of `rotateSpherePoint`.
pub const SPHERE_ORIENTATION: [f64; 3] = [0.72, -0.52, 0.17];
/// `sphere.js:34`.
pub const SEGMENTED_SPHERE_ROTATION_AXIS: [f64; 3] = [0.38, 0.81, 0.44];
/// `config.js:301`: the smallest glow sprite bucket width.
pub const GLOW_BUCKET_BASE: f64 = 4.0;
/// `config.js:302`: the ratio between two glow sprite bucket widths.
pub const GLOW_BUCKET_RATIO: f64 = 1.25;
/// `layers.js:213`: the mini rounds every piece colour's alpha to
/// `1 / MINI_RGBA_ALPHA_STEPS`.
pub const MINI_RGBA_ALPHA_STEPS: f64 = 1000.0;
/// Native only: how far a glow fallback polygon reaches past the shape it
/// blurs (a stroke's outer edge, a fill's side), in sigmas of the sprite's
/// Gaussian (`blur / 2`). The light beyond it is under 3% of the glow's.
pub const GLOW_REACH_SIGMAS: f64 = 2.0;

/// `MINI_SPHERE_WHITE_RGBA` (`layers.js:231`): solid and gridded pieces.
const SPHERE_WHITE: Rgb = Rgb::new(255, 255, 255);
/// `MINI_SPHERE_OUTLINE_RGBA` (`layers.js:232`): outline pieces.
const SPHERE_OUTLINE: Rgb = Rgb::new(218, 250, 255);

/// `SPHERE_STYLE_PATTERN` (`sphere.js:93`): a piece's look.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SphereStyle {
    /// `'solid-square'`: a filled, stroked square.
    SolidSquare,
    /// `'outline-rectangle'`: a stroked rectangle.
    OutlineRectangle,
    /// `'gridded-rectangle'`: a filled, stroked rectangle with internal
    /// lines.
    GriddedRectangle,
}

impl SphereStyle {
    const PATTERN: [Self; 3] = [
        Self::SolidSquare,
        Self::OutlineRectangle,
        Self::GriddedRectangle,
    ];

    /// The `GLOW_STYLES` colour (`sprites.js:110-114`) of the piece's
    /// glow sprites (fill and stroke share it).
    fn glow_color(self) -> Rgb {
        match self {
            Self::SolidSquare => Rgb::new(164, 232, 255),
            Self::OutlineRectangle => Rgb::new(132, 236, 255),
            Self::GriddedRectangle => Rgb::new(180, 238, 255),
        }
    }

    /// The stroke's `structurePx` size in full-scene pixels (`layers.js`
    /// piece drawers and `GLOW_STYLES` `lineWidth`).
    fn line_width(self) -> f64 {
        match self {
            Self::SolidSquare => 1.0,
            Self::OutlineRectangle => 0.8,
            Self::GriddedRectangle => 0.72,
        }
    }
}

/// `sphereStyleSequence` (`sphere.js:97`): the styles spread along the
/// piece list in proportion to their counts.
pub fn sphere_style_sequence() -> Vec<SphereStyle> {
    let total = TOTAL_SPHERE_PIECE_COUNT as f64;
    let mut entries: Vec<(f64, usize)> = SPHERE_STYLE_COUNTS
        .iter()
        .enumerate()
        .flat_map(|(style_index, &count)| {
            (0..count).map(move |slot| ((slot as f64 + 0.5) * total / count as f64, style_index))
        })
        .collect();
    entries.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    entries
        .into_iter()
        .map(|(_, style_index)| SphereStyle::PATTERN[style_index])
        .collect()
}

/// `sphereCandidateOrderKey` (`sphere.js:109`).
pub fn sphere_candidate_order_key(index: usize) -> f64 {
    Mulberry32::new(2_u32.wrapping_add((index as u32).wrapping_mul(0x9e37_79b9))).next_f64()
}

/// `rotateSpherePoint` (`sphere.js:36`).
fn rotate_sphere_point([x, y, z]: [f64; 3]) -> [f64; 3] {
    let [ax, ay, az] = SPHERE_ORIENTATION;
    let y1 = y * ax.cos() - z * ax.sin();
    let z1 = y * ax.sin() + z * ax.cos();
    let x2 = x * ay.cos() + z1 * ay.sin();
    let z2 = -x * ay.sin() + z1 * ay.cos();
    [
        x2 * az.cos() - y1 * az.sin(),
        x2 * az.sin() + y1 * az.cos(),
        z2,
    ]
}

/// V8's `Math.hypot` (`math.tq` `MathHypot`): the values scaled by the
/// largest, squared and summed with Kahan compensation. Rust's `hypot`
/// rounds differently, and the descriptors must match the JS bit for bit.
fn js_hypot(values: &[f64]) -> f64 {
    let max = values.iter().fold(0.0_f64, |max, v| max.max(v.abs()));
    if max == 0.0 {
        return 0.0;
    }
    let (mut sum, mut compensation) = (0.0, 0.0);
    for value in values {
        let n = value.abs() / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}

/// `fibonacciSphereCandidate` (`sphere.js:61`), reduced to what the
/// descriptors keep: `None` when the wedge, the cap or the centre omits
/// it.
fn fibonacci_sphere_candidate(index: usize, count: usize) -> Option<[f64; 3]> {
    let i = index as f64;
    let y = 1.0 - 2.0 * (i + 0.5) / count as f64;
    let radius = (1.0 - y * y).sqrt();
    let angle = i * std::f64::consts::PI * (3.0 - 5.0_f64.sqrt());
    let unit_surface_point = [angle.cos() * radius, y, angle.sin() * radius];
    let projected = rotate_sphere_point(unit_surface_point);
    let projected_radius = js_hypot(&projected[..2]);
    let projected_angle = projected[1].atan2(projected[0]);
    let omitted_by_wedge = projected_angle > 0.30 && projected_angle < 0.98;
    let omitted_by_cap = unit_surface_point[1] > 0.88;
    let omitted_by_center =
        projected_radius * SPHERE_ASSEMBLED_RADIUS < SPHERE_MIN_PROJECTED_RADIUS;
    (!(omitted_by_wedge || omitted_by_cap || omitted_by_center)).then_some(unit_surface_point)
}

/// One kept piece (`SEGMENTED_SPHERE_DESCRIPTORS`, `sphere.js:117`), with
/// what the mini draw reads.
#[derive(Clone, Debug, PartialEq)]
struct SphereDescriptor {
    candidate_index: usize,
    unit_surface_point: [f64; 3],
    /// The assembled outward direction, the fallback when a piece turns to
    /// the sphere's centre.
    outward_direction: [f64; 2],
    style: SphereStyle,
    /// `index % 2`: even pieces explode while odd ones assemble.
    parity: usize,
    variation_seed: u32,
    size_variation: f64,
    rotation_variation: f64,
}

fn sphere_descriptors() -> Vec<SphereDescriptor> {
    let sequence = sphere_style_sequence();
    let mut candidates: Vec<(usize, [f64; 3], f64)> = (0..SPHERE_CANDIDATE_COUNT)
        .filter_map(|index| {
            fibonacci_sphere_candidate(index, SPHERE_CANDIDATE_COUNT)
                .map(|point| (index, point, sphere_candidate_order_key(index)))
        })
        .collect();
    // `Array.prototype.sort` is stable, as `sort_by` is.
    candidates.sort_by(|a, b| a.2.total_cmp(&b.2));
    candidates
        .into_iter()
        .take(TOTAL_SPHERE_PIECE_COUNT)
        .enumerate()
        .map(|(index, (candidate_index, unit_surface_point, _))| {
            let projected = rotate_sphere_point(unit_surface_point);
            let target = [
                projected[0] * SPHERE_ASSEMBLED_RADIUS,
                projected[1] * SPHERE_ASSEMBLED_RADIUS,
            ];
            let target_radius = js_hypot(&target);
            // `segmentedSphereVariation`: (0x5f3759df + index * 0x9e3779b9)
            // >>> 0 is exact in JS for these indices, so u32 wrapping matches.
            let variation_seed =
                0x5f37_59df_u32.wrapping_add((candidate_index as u32).wrapping_mul(0x9e37_79b9));
            let mut random = Mulberry32::new(variation_seed);
            let size_variation = 0.84 + random.next_f64() * 0.30;
            let rotation_variation = (random.next_f64() - 0.5) * 0.24;
            SphereDescriptor {
                candidate_index,
                unit_surface_point,
                outward_direction: [target[0] / target_radius, target[1] / target_radius],
                style: sequence[index],
                parity: index % 2,
                variation_seed,
                size_variation,
                rotation_variation,
            }
        })
        .collect()
}

/// `roundedSphereTurnaround` (`sphere.js:156`).
fn rounded_sphere_turnaround(linear_travel: f64, fraction: f64) -> f64 {
    let travel = clamp01(linear_travel);
    let gain = 1.0 / (1.0 - fraction);
    if travel < fraction {
        let u = travel / fraction;
        return gain * fraction * (u * u * u - 0.5 * u * u * u * u);
    }
    if travel > 1.0 - fraction {
        return 1.0 - rounded_sphere_turnaround(1.0 - travel, fraction);
    }
    gain * (travel - fraction * 0.5)
}

/// `segmentedSphereTravel` (`sphere.js:177`): 0 assembled, 1 exploded.
fn segmented_sphere_travel(progress: f64, parity: usize) -> f64 {
    let linear_travel = pingpong01(progress.abs() * SPHERE_ASSEMBLY_EXPLOSION_SPEED.abs() * 2.0);
    let shared = rounded_sphere_turnaround(linear_travel, SPHERE_TURNAROUND_FRACTION);
    if parity == 0 { shared } else { 1.0 - shared }
}

/// `miniSegmentedSphereFrame` (`sphere.js:241`): what every piece of one
/// frame shares.
#[derive(Clone, Copy, Debug, PartialEq)]
struct SphereFrame {
    travel: [f64; 2],
    cosine: f64,
    sine: f64,
    axis: [f64; 3],
}

impl SphereFrame {
    fn at(progress: f64) -> Self {
        let [ax, ay, az] = SEGMENTED_SPHERE_ROTATION_AXIS;
        let axis_length = js_hypot(&SEGMENTED_SPHERE_ROTATION_AXIS);
        // `segmentedSphereRotationAngle`.
        let angle = progress * TAU * SEGMENTED_SPHERE_ROTATION_SPEED;
        Self {
            travel: [
                segmented_sphere_travel(progress, 0),
                segmented_sphere_travel(progress, 1),
            ],
            cosine: angle.cos(),
            sine: angle.sin(),
            axis: [ax / axis_length, ay / axis_length, az / axis_length],
        }
    }
}

/// `miniSegmentedSpherePieceState` (`sphere.js:256`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct PieceState {
    travel: f64,
    projected_depth: f64,
    /// `normalizedPosition`: the piece centre about the scene centre, in
    /// units of `minD`.
    position: [f64; 2],
    rotation: f64,
    depth_alpha: f64,
}

fn piece_state(frame: &SphereFrame, descriptor: &SphereDescriptor) -> PieceState {
    let travel = frame.travel[descriptor.parity];
    // `rotateAroundAxis`, in the JS operand order.
    let [ux, uy, uz] = frame.axis;
    let (cosine, sine) = (frame.cosine, frame.sine);
    let [x, y, z] = descriptor.unit_surface_point;
    let dot = x * ux + y * uy + z * uz;
    let rx = x * cosine + (uy * z - uz * y) * sine + ux * dot * (1.0 - cosine);
    let ry = y * cosine + (uz * x - ux * z) * sine + uy * dot * (1.0 - cosine);
    let rz = z * cosine + (ux * y - uy * x) * sine + uz * dot * (1.0 - cosine);
    let [surface_x, surface_y, depth] = rotate_sphere_point([rx, ry, rz]);
    let target = [
        surface_x * SPHERE_ASSEMBLED_RADIUS,
        surface_y * SPHERE_ASSEMBLED_RADIUS,
    ];
    let target_radius = js_hypot(&target);
    let outward = if target_radius > f64::EPSILON {
        [target[0] / target_radius, target[1] / target_radius]
    } else {
        descriptor.outward_direction
    };
    let tangent_rotation = outward[1].atan2(outward[0]) + std::f64::consts::PI / 2.0;
    let displacement = SPHERE_EXPLOSION_DISTANCE * travel;
    PieceState {
        travel,
        projected_depth: depth,
        position: [
            target[0] + outward[0] * displacement,
            target[1] + outward[1] * displacement,
        ],
        rotation: tangent_rotation + descriptor.rotation_variation * travel,
        depth_alpha: 0.72 + (depth + 1.0) * 0.14,
    }
}

/// `miniRgba` (`layers.js:223`): an alpha rounded to the mini's colour
/// table step, clamped to `0..=1`.
fn mini_rgba_alpha(alpha: f64) -> f64 {
    let step = if alpha >= 1.0 {
        MINI_RGBA_ALPHA_STEPS
    } else if alpha > 0.0 {
        // JS `Math.round` (half up); `alpha` is positive here.
        (alpha * MINI_RGBA_ALPHA_STEPS + 0.5).floor()
    } else {
        0.0
    };
    step / MINI_RGBA_ALPHA_STEPS
}

/// The integral over `x` in `from..to` of a stroke of `half_width` across
/// it blurred with a Gaussian of `sigma` (a box of `-half_width..half_width`
/// convolved), per unit of alpha: `∫ Φ((x + h) / σ) - Φ((x - h) / σ)`.
fn blurred_box_integral(from: f64, to: f64, half_width: f64, sigma: f64) -> f64 {
    if half_width <= 0.0 || to <= from {
        return 0.0;
    }
    if sigma <= 0.0 {
        return (to.min(half_width) - from.max(-half_width)).max(0.0);
    }
    // The integral of the normal distribution function: t P(t) + p(t).
    let integral = |t: f64| t * normal_cdf(t) + (-t * t / 2.0).exp() / TAU.sqrt();
    let at =
        |x: f64| sigma * (integral((x + half_width) / sigma) - integral((x - half_width) / sigma));
    at(to) - at(from)
}

/// The integral over the centred `half.0 x half.1` rectangle of a filled
/// centred rectangle of half sizes `shape` blurred with `sigma` (the 2D
/// Gaussian is separable, so the blurred rectangle is the product of two
/// blurred boxes).
fn blurred_rect_integral(half: (f64, f64), shape: (f64, f64), sigma: f64) -> f64 {
    blurred_box_integral(-half.0, half.0, shape.0, sigma)
        * blurred_box_integral(-half.1, half.1, shape.1, sigma)
}

/// The glow sprites of one piece, as `paintGlowRect` paints them and
/// `stampGlow` scales them: its `width x height` rectangle (sides through
/// the piece centre), the sprites' common sigma and stroke width in final
/// pixels, and their alphas.
struct PieceGlow {
    half: (f64, f64),
    sigma: f64,
    line_width: f64,
    /// `SEGMENTED_SPHERE_GLOW_ALPHA * fillAlpha`, 0 for an outline piece.
    fill_alpha: f64,
    /// `SEGMENTED_SPHERE_GLOW_ALPHA * strokeAlpha`.
    stroke_alpha: f64,
    /// The gridded stroke sprite's internal lines, as the share of the
    /// rectangle they cover (their blur keeps that mean inside it).
    grid_cover: f64,
}

impl PieceGlow {
    /// The glow's light inside the centred rectangle of half sizes `half`,
    /// fill and stroke sprites apart.
    fn integrals(&self, half: (f64, f64)) -> (f64, f64) {
        let (w, h) = self.half;
        let stroke = self.line_width / 2.0;
        let fill = blurred_rect_integral(half, (w, h), self.sigma);
        let outer = blurred_rect_integral(half, (w + stroke, h + stroke), self.sigma);
        let inner = blurred_rect_integral(
            half,
            ((w - stroke).max(0.0), (h - stroke).max(0.0)),
            self.sigma,
        );
        let grid_area = 4.0 * half.0.min(w) * half.1.min(h);
        (fill, outer - inner + self.grid_cover * grid_area)
    }

    /// The glow's mean alpha between the centred rectangles of half sizes
    /// `inner` and `outer`, its two sprites added as `screen` adds them.
    fn mean_between(&self, inner: (f64, f64), outer: (f64, f64)) -> f64 {
        let area = 4.0 * (outer.0 * outer.1 - inner.0 * inner.1);
        if area <= 0.0 {
            return 0.0;
        }
        let (fill_out, stroke_out) = self.integrals(outer);
        let (fill_in, stroke_in) = self.integrals(inner);
        let fill = (self.fill_alpha * (fill_out - fill_in) / area).clamp(0.0, 1.0);
        let stroke = (self.stroke_alpha * (stroke_out - stroke_in) / area).clamp(0.0, 1.0);
        (1.0 - (1.0 - fill) * (1.0 - stroke)).clamp(0.0, 0.999)
    }

    /// How far the glow reaches past the piece's rectangle.
    fn reach(&self) -> f64 {
        self.line_width / 2.0 + GLOW_REACH_SIGMAS * self.sigma
    }
}

/// One piece placed on screen: its centre and rotation (`ctx.translate`,
/// `ctx.rotate`), mapping piece-local points to scene points.
struct Placement {
    centre: ScenePoint,
    cos: f64,
    sin: f64,
}

impl Placement {
    fn point(&self, (u, v): ScenePoint) -> ScenePoint {
        (
            self.centre.0 + u * self.cos - v * self.sin,
            self.centre.1 + u * self.sin + v * self.cos,
        )
    }

    /// The centred rectangle of half sizes `half`, corners clockwise on
    /// screen from the top left.
    fn rect(&self, (w, h): (f64, f64)) -> Vec<ScenePoint> {
        [(-w, -h), (w, -h), (w, h), (-w, h)]
            .into_iter()
            .map(|p| self.point(p))
            .collect()
    }

    /// The band between the centred rectangles of half sizes `inner` and
    /// `outer`, as four quads with no hole (top, bottom, left, right).
    fn ring(&self, inner: (f64, f64), outer: (f64, f64)) -> Vec<Vec<ScenePoint>> {
        let ((iw, ih), (ow, oh)) = (inner, outer);
        if iw <= 0.0 || ih <= 0.0 {
            return vec![self.rect(outer)];
        }
        [
            [(-ow, -oh), (ow, -oh), (ow, -ih), (-ow, -ih)],
            [(-ow, ih), (ow, ih), (ow, oh), (-ow, oh)],
            [(-ow, -ih), (-iw, -ih), (-iw, ih), (-ow, ih)],
            [(iw, -ih), (ow, -ih), (ow, ih), (iw, ih)],
        ]
        .into_iter()
        .map(|quad| quad.into_iter().map(|p| self.point(p)).collect())
        .collect()
    }

    /// `strokeRect` of the centred rectangle of half sizes `half` with a
    /// `width` line, as butt-capped sides meeting in square corners.
    fn stroke_rect(&self, (w, h): (f64, f64), width: f64, alpha: f64) -> [SceneLine; 4] {
        let reach = width / 2.0;
        let short = reach.min(h);
        let line = |from, to| SceneLine {
            from: self.point(from),
            to: self.point(to),
            alpha,
        };
        [
            line((-w - reach, -h), (w + reach, -h)),
            line((-w - reach, h), (w + reach, h)),
            line((-w, -h + short), (-w, h - short)),
            line((w, -h + short), (w, h - short)),
        ]
    }
}

/// The segmented sphere: its 40 seeded pieces, built once per scene.
#[derive(Clone, Debug)]
pub struct SegmentedSphere {
    descriptors: Vec<SphereDescriptor>,
}

impl Default for SegmentedSphere {
    fn default() -> Self {
        Self::new()
    }
}

impl SegmentedSphere {
    /// `SEGMENTED_SPHERE_DESCRIPTORS` (`sphere.js:117`): the 384 Fibonacci
    /// candidates less the wedge, cap and centre, ordered by their seeded
    /// key, the first 40, styled by `sphereStyleSequence`.
    pub fn new() -> Self {
        Self {
            descriptors: sphere_descriptors(),
        }
    }

    /// `drawMiniSegmentedSphere(cx, cy, progress)` (`layers.js:1143`):
    /// every piece about the layout's scene centre, at the clock's
    /// `progress`.
    pub fn draw(&self, builder: &mut FrameBuilder, layout: &Layout, progress: f64) {
        // `structurePx(SEGMENTED_SPHERE_GLOW_BLUR, 1)`: the sprite blur.
        let blur = layout.glow_style().blur(SEGMENTED_SPHERE_GLOW_BLUR);
        let frame = SphereFrame::at(progress);
        for descriptor in &self.descriptors {
            draw_descriptor(builder, layout, &frame, blur, descriptor);
        }
    }
}

/// One iteration of `drawMiniSegmentedSphere`'s loop: the piece's state,
/// size and placement, then the piece.
fn draw_descriptor(
    builder: &mut FrameBuilder,
    layout: &Layout,
    frame: &SphereFrame,
    blur: f64,
    descriptor: &SphereDescriptor,
) {
    let min_d = layout.min_d;
    let state = piece_state(frame, descriptor);
    // `segmentedSpherePieceDimensions`.
    let depth_scale = 0.86 + (state.projected_depth + 1.0) * 0.10;
    let solid = descriptor.style == SphereStyle::SolidSquare;
    let style_scale = if solid {
        SOLID_SQUARE_SIZE_MULTIPLIER
    } else {
        1.0
    };
    let width =
        min_d * SEGMENTED_SPHERE_BASE_WIDTH * descriptor.size_variation * depth_scale * style_scale;
    let height = if solid {
        width
    } else {
        width / SPHERE_RECTANGLE_ASPECT_RATIO
    };
    let placement = Placement {
        centre: (
            layout.cx + state.position[0] * min_d,
            layout.cy + state.position[1] * min_d,
        ),
        cos: state.rotation.cos(),
        sin: state.rotation.sin(),
    };
    draw_piece(
        builder,
        layout,
        &placement,
        descriptor.style,
        (width, height),
        blur,
        &state,
    );
}

/// The `stampGlow` scale of a `width` sprite: `glowSprite` bakes the
/// nearest bucket width and `stampSprite` scales it to `width`, so the
/// baked blur and line width scale with it.
fn glow_bucket_scale(width: f64) -> f64 {
    if width <= 0.0 {
        return 1.0;
    }
    // JS `Math.round` (half up).
    let step = ((width / GLOW_BUCKET_BASE).ln() / GLOW_BUCKET_RATIO.ln() + 0.5).floor();
    width / (GLOW_BUCKET_BASE * GLOW_BUCKET_RATIO.powf(step))
}

/// The piece's `fillAlpha` and `strokeAlpha` (`layers.js:1081-1116`),
/// before `miniRgba` rounds them; an outline piece has no fill.
fn piece_alphas(style: SphereStyle, state: &PieceState) -> (f64, f64) {
    match style {
        SphereStyle::SolidSquare => (
            (SOLID_SQUARE_SPHERE_ALPHA - state.travel * 0.10) * state.depth_alpha,
            SOLID_SQUARE_SPHERE_STROKE_ALPHA * state.depth_alpha,
        ),
        SphereStyle::OutlineRectangle => (
            0.0,
            (OUTLINE_RECTANGLE_SPHERE_STROKE_ALPHA - state.travel * 0.16) * state.depth_alpha,
        ),
        SphereStyle::GriddedRectangle => (
            (GRIDDED_RECTANGLE_SPHERE_FILL_ALPHA - state.travel * 0.08) * state.depth_alpha,
            (GRIDDED_RECTANGLE_SPHERE_STROKE_ALPHA - state.travel * 0.12) * state.depth_alpha,
        ),
    }
}

/// The glow sprites a `width x height` piece stamps (`stampGlow` with
/// `SEGMENTED_SPHERE_GLOW_ALPHA` times its alphas), their blur and stroke
/// width scaled from the baked bucket to the piece.
fn piece_glow(
    style: SphereStyle,
    (width, height): (f64, f64),
    line_width: f64,
    blur: f64,
    (fill_alpha, stroke_alpha): (f64, f64),
) -> PieceGlow {
    let scale = glow_bucket_scale(width);
    let glow_line = line_width * scale;
    PieceGlow {
        half: (width / 2.0, height / 2.0),
        sigma: blur / 2.0 * scale,
        line_width: glow_line,
        fill_alpha: SEGMENTED_SPHERE_GLOW_ALPHA * fill_alpha,
        stroke_alpha: SEGMENTED_SPHERE_GLOW_ALPHA * stroke_alpha,
        grid_cover: if style == SphereStyle::GriddedRectangle {
            grid_cover(width, height, glow_line)
        } else {
            0.0
        },
    }
}

/// One piece (`drawMini*SpherePiece`, `layers.js:1080-1141`): glow, fill,
/// stroke.
fn draw_piece(
    builder: &mut FrameBuilder,
    layout: &Layout,
    placement: &Placement,
    style: SphereStyle,
    (width, height): (f64, f64),
    blur: f64,
    state: &PieceState,
) {
    let (fill_alpha, stroke_alpha) = piece_alphas(style, state);
    let line_width = layout.structure_px(style.line_width(), 0.5);
    let half = (width / 2.0, height / 2.0);
    let glow = piece_glow(
        style,
        (width, height),
        line_width,
        blur,
        (fill_alpha, stroke_alpha),
    );
    let reach = glow.reach();
    let outer = (half.0 + reach, half.1 + reach);
    let glow_color = style.glow_color();
    if style == SphereStyle::OutlineRectangle {
        let inner = (half.0 - reach, half.1 - reach);
        let ring_alpha = glow.mean_between((inner.0.max(0.0), inner.1.max(0.0)), outer);
        builder.polygons(glow_color, ring_alpha, &placement.ring(inner, outer));
    } else {
        let outside = glow.mean_between(half, outer);
        let inside = glow.mean_between((0.0, 0.0), half);
        // Over the outer layer: 1 - (1 - outside)(1 - top) = inside.
        let top = (1.0 - (1.0 - inside) / (1.0 - outside)).max(0.0);
        builder.polygons(glow_color, outside, &[placement.rect(outer)]);
        builder.polygons(glow_color, top, &[placement.rect(half)]);
        builder.polygons(
            SPHERE_WHITE,
            mini_rgba_alpha(fill_alpha),
            &[placement.rect(half)],
        );
    }
    let (color, stroke) = match style {
        SphereStyle::OutlineRectangle => (SPHERE_OUTLINE, mini_rgba_alpha(stroke_alpha)),
        _ => (SPHERE_WHITE, mini_rgba_alpha(stroke_alpha)),
    };
    let mut lines = placement.stroke_rect(half, line_width, stroke).to_vec();
    if style == SphereStyle::GriddedRectangle {
        lines.extend(grid_lines(placement, half, stroke));
    }
    builder.segments(color, line_width, LineCap::Butt, &lines);
}

/// The gridded piece's internal lines (`MINI_GRID_*_FRACTIONS`,
/// `layers.js:1074-1078`): vertical ones first, each spanning the piece.
fn grid_lines(placement: &Placement, (w, h): (f64, f64), alpha: f64) -> Vec<SceneLine> {
    let (width, height) = (2.0 * w, 2.0 * h);
    let line = |from, to| SceneLine {
        from: placement.point(from),
        to: placement.point(to),
        alpha,
    };
    let vertical = (0..GRIDDED_RECTANGLE_VERTICAL_LINE_COUNT).map(|index| {
        let fraction = (index + 1) as f64 / (GRIDDED_RECTANGLE_VERTICAL_LINE_COUNT + 1) as f64;
        let x = -w + fraction * width;
        line((x, -h), (x, h))
    });
    let horizontal = (0..GRIDDED_RECTANGLE_HORIZONTAL_LINE_COUNT).map(|index| {
        let fraction = (index + 1) as f64 / (GRIDDED_RECTANGLE_HORIZONTAL_LINE_COUNT + 1) as f64;
        let y = -h + fraction * height;
        line((-w, y), (w, y))
    });
    vertical.chain(horizontal).collect()
}

/// The share of a `width x height` rectangle its internal lines of
/// `line_width` cover (crossings counted once).
fn grid_cover(width: f64, height: f64, line_width: f64) -> f64 {
    if width <= 0.0 || height <= 0.0 {
        return 0.0;
    }
    let vertical = (GRIDDED_RECTANGLE_VERTICAL_LINE_COUNT as f64 * line_width / width).min(1.0);
    let horizontal =
        (GRIDDED_RECTANGLE_HORIZONTAL_LINE_COUNT as f64 * line_width / height).min(1.0);
    vertical + horizontal - vertical * horizontal
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::kit::edge_fade::edge_fade;
    use crate::scenes::kit::frame::Point;
    use crate::scenes::kit::glow::line_shadow;
    use crate::scenes::processing::{MINI_SCENE_ZOOM, Op};

    // Every literal below was printed by the newer CielScenes
    // `processing/js` under node. Seeds, keys and size variations are
    // exact; values through `sin`, `cos` and `atan2` may differ from V8's
    // fdlibm in the last bit, so they are compared within 1e-12.

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-12, "{a} != {b}");
    }

    fn close_px(a: Point, b: (f64, f64)) {
        let near = (f64::from(a.x) - b.0).abs() < 1e-3 && (f64::from(a.y) - b.1).abs() < 1e-3;
        assert!(near, "{a:?} != {b:?}");
    }

    fn close_f32(a: f32, b: f64) {
        assert!((f64::from(a) - b).abs() < 1e-6, "{a} != {b}");
    }

    /// The ops of descriptor `index` alone, drawn as `draw` draws it.
    fn piece_ops(width: f32, height: f32, progress: f64, index: usize) -> Vec<Op> {
        let sphere = SegmentedSphere::new();
        let layout = Layout::new(width, height);
        let mut builder = FrameBuilder::new(width, height, MINI_SCENE_ZOOM);
        let blur = layout.glow_style().blur(SEGMENTED_SPHERE_GLOW_BLUR);
        let frame = SphereFrame::at(progress);
        draw_descriptor(
            &mut builder,
            &layout,
            &frame,
            blur,
            &sphere.descriptors[index],
        );
        builder.finish().ops
    }

    #[test]
    fn the_styles_spread_20_solid_10_outline_10_gridded() {
        use SphereStyle::{GriddedRectangle as G, OutlineRectangle as O, SolidSquare as S};
        let sequence = sphere_style_sequence();
        assert_eq!(sequence.len(), 40);
        for (index, style) in sequence.iter().enumerate() {
            assert_eq!(*style, [S, O, G, S][index % 4], "{index}");
        }
        assert_eq!(SPHERE_CANDIDATE_COUNT, 384);
    }

    #[test]
    fn the_order_key_is_the_js_seeded_value() {
        assert_eq!(sphere_candidate_order_key(0), 0.7342509443406016);
        assert_eq!(sphere_candidate_order_key(5), 0.42317928839474916);
        assert_eq!(sphere_candidate_order_key(383), 0.8233402206096798);
    }

    #[test]
    fn the_kept_pieces_are_the_js_descriptors() {
        let kept = (0..SPHERE_CANDIDATE_COUNT)
            .filter(|&index| fibonacci_sphere_candidate(index, SPHERE_CANDIDATE_COUNT).is_some())
            .count();
        assert_eq!(kept, 311, "384 candidates less wedge, cap and centre");
        let sphere = SegmentedSphere::new();
        let indices: Vec<usize> = sphere
            .descriptors
            .iter()
            .map(|d| d.candidate_index)
            .collect();
        assert_eq!(
            indices,
            [
                100, 325, 67, 245, 301, 227, 359, 48, 356, 96, 324, 69, 224, 172, 156, 312, 244,
                330, 378, 344, 335, 124, 343, 288, 285, 260, 326, 195, 133, 194, 192, 45, 212, 28,
                322, 354, 357, 242, 233, 265
            ]
        );
        let styles = sphere_style_sequence();
        for (index, descriptor) in sphere.descriptors.iter().enumerate() {
            assert_eq!(descriptor.style, styles[index]);
            assert_eq!(descriptor.parity, index % 2);
        }
        for (index, seed, size, rotation, point, outward) in [
            (
                0,
                753067555,
                0.9999691838258877,
                0.05175810299813747,
                [0.2894618958346439, 0.4765625, 0.8301204698437231],
                [-0.6284210973465015, -0.7778733344252255],
            ),
            (
                2,
                3351000394,
                0.9738633252773433,
                -0.08275657676160335,
                [-0.6383068254994553, 0.6484375, -0.4148411805915101],
                [-0.7491717776622756, 0.6623757600896532],
            ),
            (
                39,
                648305248,
                0.957020994471386,
                0.08289225636050104,
                [0.16744267278056973, -0.3828125, 0.9085249260069032],
                [0.09261016277634726, -0.995702444383129],
            ),
        ] {
            let d = &sphere.descriptors[index];
            assert_eq!(d.variation_seed, seed);
            assert_eq!(d.size_variation, size);
            assert_eq!(d.rotation_variation, rotation);
            for (got, want) in d.unit_surface_point.iter().zip(point) {
                close(*got, want);
            }
            close(d.outward_direction[0], outward[0]);
            close(d.outward_direction[1], outward[1]);
        }
    }

    #[test]
    fn the_piece_states_follow_the_js_clock() {
        let sphere = SegmentedSphere::new();
        // (progress, piece, travel, depth, x, y, rotation, depthAlpha)
        for (progress, index, travel, depth, x, y, rotation, depth_alpha) in [
            (
                0.0,
                1,
                1.0,
                0.1908856770484546,
                0.31405613546959266,
                -0.4443319556971212,
                0.5779285114848698,
                0.8867239947867837,
            ),
            (
                0.0123,
                0,
                0.2297872340425532,
                0.9626586844505467,
                -0.07887021998013247,
                -0.11504082839954931,
                -0.5890921864854314,
                0.9947722158230765,
            ),
            (
                0.0123,
                2,
                0.2297872340425532,
                -0.20986295840315106,
                -0.2868063745522684,
                0.2269291146257033,
                4.024003604264634,
                0.8306191858235589,
            ),
            (
                0.41152259999999996,
                39,
                0.7867531914893621,
                0.17867152765166677,
                0.4507470906212831,
                0.20651564018578153,
                2.0656335824408796,
                0.8850140138712334,
            ),
            (
                0.9,
                1,
                1.0,
                -0.32833540226526026,
                -0.530995466149446,
                0.03666169994510855,
                4.606104925724808,
                0.8140330436828636,
            ),
        ] {
            let state = piece_state(&SphereFrame::at(progress), &sphere.descriptors[index]);
            close(state.travel, travel);
            close(state.projected_depth, depth);
            close(state.position[0], x);
            close(state.position[1], y);
            close(state.rotation, rotation);
            close(state.depth_alpha, depth_alpha);
        }
    }

    #[test]
    fn a_solid_piece_draws_its_glow_fill_and_stroke() {
        // 288 x 288, progress 0.0123, piece 0: translate(122.725…,
        // 115.188…), rotate(-0.589…), a 10.038… square; stampGlow alphas
        // 0.33299… and 0.39273…, bucket width 9.765625; fill
        // rgba(255,255,255,0.793), stroke 0.935 at lineWidth 0.5.
        let sphere = SegmentedSphere::new();
        let state = piece_state(&SphereFrame::at(0.0123), &sphere.descriptors[0]);
        let size = 10.038441457808856;
        let alphas = piece_alphas(SphereStyle::SolidSquare, &state);
        assert_eq!(mini_rgba_alpha(alphas.0), 0.793);
        assert_eq!(mini_rgba_alpha(alphas.1), 0.935);
        let glow = piece_glow(SphereStyle::SolidSquare, (size, size), 0.5, 1.2, alphas);
        close(glow.fill_alpha, 0.3329989409784601);
        close(glow.stroke_alpha, 0.39273607080695055);
        close(glow.sigma, 0.6 * size / 9.765625);

        let ops = piece_ops(288.0, 288.0, 0.0123, 0);
        assert_eq!(ops.len(), 4, "outer glow, inner glow, fill, stroke");
        let corners: [(f64, f64); 4] = [
            (115.76345718153536, 113.80374482465045),
            (124.10987324200119, 108.22632195674329),
            (129.68729610990835, 116.57273801720912),
            (121.34088004944252, 122.15016088511628),
        ];
        let Op::Polygons {
            color,
            alpha,
            polygons,
        } = &ops[0]
        else {
            panic!("{:?}", ops[0]);
        };
        assert_eq!(*color, Rgb::new(164, 232, 255));
        let outside = glow.mean_between((size / 2.0, size / 2.0), {
            let reach = glow.reach();
            (size / 2.0 + reach, size / 2.0 + reach)
        });
        close_f32(*alpha, outside);
        let (cx, cy) = (122.72537664572185, 115.18824142092978);
        let reach = glow.reach();
        let grown = |p: (f64, f64)| {
            let scale = (size / 2.0 + reach) / (size / 2.0);
            (cx + (p.0 - cx) * scale, cy + (p.1 - cy) * scale)
        };
        for (vertex, corner) in polygons[0].iter().zip(corners) {
            close_px(*vertex, grown(corner));
        }
        let Op::Polygons { color, alpha, .. } = &ops[1] else {
            panic!("{:?}", ops[1]);
        };
        assert_eq!(*color, Rgb::new(164, 232, 255));
        assert!(*alpha > 0.0);
        let Op::Polygons {
            color,
            alpha,
            polygons,
        } = &ops[2]
        else {
            panic!("{:?}", ops[2]);
        };
        assert_eq!((*color, *alpha), (Rgb::new(255, 255, 255), 0.793));
        assert_eq!(polygons.len(), 1);
        for (vertex, corner) in polygons[0].iter().zip(corners) {
            close_px(*vertex, corner);
        }
        let Op::Segments {
            color,
            width,
            segments,
        } = &ops[3]
        else {
            panic!("{:?}", ops[3]);
        };
        assert_eq!((*color, *width), (Rgb::new(255, 255, 255), 0.5));
        assert_eq!(segments.len(), 4);
        assert!(segments.iter().all(|s| s.alpha == 0.935));
        assert!(segments.iter().all(|s| !s.round_from && !s.round_to));
        // The top side runs from corner 0 to corner 1, past each by 0.25.
        let along = |from: (f64, f64), to: (f64, f64), t: f64| {
            let length = (to.0 - from.0).hypot(to.1 - from.1);
            let t = t / length;
            (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t)
        };
        close_px(segments[0].from, along(corners[0], corners[1], -0.25));
        close_px(segments[0].to, along(corners[0], corners[1], size + 0.25));
        // The left side stops 0.25 short of each corner.
        close_px(segments[2].from, along(corners[0], corners[3], 0.25));
        close_px(segments[2].to, along(corners[0], corners[3], size - 0.25));
    }

    #[test]
    fn an_outline_piece_draws_a_glow_ring_and_its_stroke() {
        // 288 x 288, progress 0.0123, piece 5: an 18.733… x 8.515…
        // rectangle, stampGlow alpha 0.21640…, stroke
        // rgba(218,250,255,0.515).
        let ops = piece_ops(288.0, 288.0, 0.0123, 5);
        assert_eq!(ops.len(), 2, "glow ring, stroke");
        let Op::Polygons {
            color, polygons, ..
        } = &ops[0]
        else {
            panic!("{:?}", ops[0]);
        };
        assert_eq!(*color, Rgb::new(132, 236, 255));
        assert_eq!(polygons.len(), 4, "a ring of four quads, no hole");
        let sphere = SegmentedSphere::new();
        let state = piece_state(&SphereFrame::at(0.0123), &sphere.descriptors[5]);
        let alphas = piece_alphas(SphereStyle::OutlineRectangle, &state);
        assert_eq!(alphas.0, 0.0);
        close(SEGMENTED_SPHERE_GLOW_ALPHA * alphas.1, 0.2164028986478844);
        let Op::Segments {
            color,
            width,
            segments,
        } = &ops[1]
        else {
            panic!("{:?}", ops[1]);
        };
        assert_eq!((*color, *width), (Rgb::new(218, 250, 255), 0.5));
        assert_eq!(segments.len(), 4);
        assert!(segments.iter().all(|s| s.alpha == 0.515));
        // strokeRect's corners: the top side's ends sit 0.25 past them.
        let (c0, c1): ((f64, f64), (f64, f64)) = (
            (166.68676582334848, 247.86960314072124),
            (148.33928036790235, 251.65177022418985),
        );
        let length = (c1.0 - c0.0).hypot(c1.1 - c0.1);
        close(length, 18.73325947039333);
        let past = |t: f64| {
            (
                c0.0 + (c1.0 - c0.0) * t / length,
                c0.1 + (c1.1 - c0.1) * t / length,
            )
        };
        close_px(segments[0].from, past(-0.25));
        close_px(segments[0].to, past(length + 0.25));
    }

    #[test]
    fn a_gridded_piece_draws_its_internal_lines() {
        // 288 x 288, progress 0.0123, piece 2: translate(62.839…,
        // 213.675…), rotate(4.024…), a 17.382… x 7.901… rectangle;
        // stampGlow alphas 0.15406… and 0.26946…; fill 0.367, stroke 0.642
        // with 12 + 16 internal lines.
        let ops = piece_ops(288.0, 288.0, 0.0123, 2);
        assert_eq!(ops.len(), 4, "outer glow, inner glow, fill, stroke");
        let sphere = SegmentedSphere::new();
        let state = piece_state(&SphereFrame::at(0.0123), &sphere.descriptors[2]);
        let alphas = piece_alphas(SphereStyle::GriddedRectangle, &state);
        close(SEGMENTED_SPHERE_GLOW_ALPHA * alphas.0, 0.1540625396766083);
        close(SEGMENTED_SPHERE_GLOW_ALPHA * alphas.1, 0.2694684158999609);
        for op in &ops[..2] {
            let Op::Polygons { color, .. } = op else {
                panic!("{op:?}");
            };
            assert_eq!(*color, Rgb::new(180, 238, 255));
        }
        let Op::Polygons {
            alpha, polygons, ..
        } = &ops[2]
        else {
            panic!("{:?}", ops[2]);
        };
        assert_eq!(*alpha, 0.367);
        for (vertex, corner) in polygons[0].iter().zip([
            (65.3102880624644, 222.8972368078543),
            (54.267490189635794, 209.4733867951092),
            (60.36924019542903, 204.45393321655075),
            (71.41203806825763, 217.87778322929586),
        ]) {
            close_px(*vertex, corner);
        }
        let Op::Segments { segments, .. } = &ops[3] else {
            panic!("{:?}", ops[3]);
        };
        assert_eq!(segments.len(), 4 + 12 + 16);
        assert!(segments.iter().all(|s| s.alpha == 0.642));
        let (cx, cy, rotation) = (62.83976412894671, 213.67558501220253, 4.024003604264634);
        let place = |(u, v): (f64, f64)| {
            let (sin, cos) = f64::sin_cos(rotation);
            (cx + u * cos - v * sin, cy + u * sin + v * cos)
        };
        // The first vertical line and the last horizontal one, as the JS
        // moveTo / lineTo them.
        close_px(
            segments[4].from,
            place((-7.3540351618175075, -3.9505147563482477)),
        );
        close_px(
            segments[4].to,
            place((-7.3540351618175075, 3.9505147563482477)),
        );
        close_px(
            segments[31].from,
            place((-8.691132463966145, 3.485748314424924)),
        );
        close_px(
            segments[31].to,
            place((8.691132463966145, 3.485748314424924)),
        );
    }

    #[test]
    fn pieces_sit_about_the_off_centre_scene_and_fade_at_the_edge() {
        // 320 x 200, progress 0.4115…, piece 3: a 6.568… square at
        // (159.189…, 12.817…), fill rgba(255,255,255,0.582), inside the
        // fade ring (the frame centre is (160, 100), minD 200).
        let ops = piece_ops(320.0, 200.0, 0.41152259999999996, 3);
        let corners: [(f64, f64); 4] = [
            (155.58981582431184, 9.881870231424045),
            (162.12501618835492, 9.21859432930248),
            (162.78829209047646, 15.753794693345583),
            (156.25309172643338, 16.41707059546715),
        ];
        let farthest = corners
            .iter()
            .map(|c| (c.0 - 160.0).hypot(c.1 - 100.0))
            .fold(0.0, f64::max);
        let fade = edge_fade(farthest, 200.0);
        assert!(fade > 0.0 && fade < 1.0, "{fade}");
        let Op::Polygons {
            alpha, polygons, ..
        } = &ops[2]
        else {
            panic!("{:?}", ops[2]);
        };
        assert!((f64::from(*alpha) - 0.582 * fade).abs() < 1e-6);
        for (vertex, corner) in polygons[0].iter().zip(corners) {
            close_px(*vertex, corner);
        }
        // 288 x 288, progress 0: piece 1 has flown out to
        // (0.314…, -0.444…) minD from the scene centre, past the fade with
        // its glow; it draws nothing.
        assert!(piece_ops(288.0, 288.0, 0.0, 1).is_empty());
    }

    #[test]
    fn the_glow_means_are_the_blurred_sprites_light() {
        // A 10 x 4 rectangle with a 0.5 stroke under a Gaussian of 0.6,
        // integrated on a fine grid against the closed form.
        let (w, h, line, sigma) = (5.0, 2.0, 0.5, 0.6);
        let fill_only = PieceGlow {
            half: (w, h),
            sigma,
            line_width: line,
            fill_alpha: 0.4,
            stroke_alpha: 0.0,
            grid_cover: 0.0,
        };
        let stroke_only = PieceGlow {
            fill_alpha: 0.0,
            stroke_alpha: 0.4,
            ..fill_only
        };
        let fill = |x: f64, y: f64| line_shadow(x, w, sigma) * line_shadow(y, h, sigma);
        let stroke = |x: f64, y: f64| {
            let s = line / 2.0;
            line_shadow(x, w + s, sigma) * line_shadow(y, h + s, sigma)
                - line_shadow(x, w - s, sigma) * line_shadow(y, h - s, sigma)
        };
        let reach = fill_only.reach();
        let outer = (w + reach, h + reach);
        let numeric = |shape: &dyn Fn(f64, f64) -> f64, inner: (f64, f64)| {
            let n = 800;
            let (mut sum, mut count) = (0.0, 0);
            for i in 0..n {
                for j in 0..n {
                    let x = -outer.0 + (i as f64 + 0.5) * 2.0 * outer.0 / n as f64;
                    let y = -outer.1 + (j as f64 + 0.5) * 2.0 * outer.1 / n as f64;
                    if x.abs() < inner.0 && y.abs() < inner.1 {
                        continue;
                    }
                    sum += shape(x, y);
                    count += 1;
                }
            }
            0.4 * sum / f64::from(count)
        };
        for (glow, shape) in [
            (&fill_only, &fill as &dyn Fn(f64, f64) -> f64),
            (&stroke_only, &stroke),
        ] {
            let band = glow.mean_between((w, h), outer);
            assert!((band - numeric(shape, (w, h))).abs() < 2e-3, "{band}");
            let whole = glow.mean_between((0.0, 0.0), outer);
            assert!((whole - numeric(shape, (0.0, 0.0))).abs() < 2e-3, "{whole}");
        }
        // Both sprites add up as `screen` does.
        let both = PieceGlow {
            stroke_alpha: 0.4,
            ..fill_only
        };
        let (a, b) = (
            fill_only.mean_between((w, h), outer),
            stroke_only.mean_between((w, h), outer),
        );
        close(
            both.mean_between((w, h), outer),
            1.0 - (1.0 - a) * (1.0 - b),
        );
    }

    #[test]
    fn alphas_round_as_mini_rgba_and_glows_scale_from_their_bucket() {
        assert_eq!(mini_rgba_alpha(0.7925), 0.793);
        assert_eq!(mini_rgba_alpha(0.93449), 0.934);
        assert_eq!(mini_rgba_alpha(1.2), 1.0);
        assert_eq!(mini_rgba_alpha(-0.1), 0.0);
        // `glowSprite`'s buckets for the widths above: 9.765625 and
        // 15.2587890625 (`4 * 1.25^step`).
        close(
            glow_bucket_scale(10.038441457808856),
            10.038441457808856 / 9.765625,
        );
        close(
            glow_bucket_scale(16.72227798665966),
            16.72227798665966 / 15.2587890625,
        );
    }
}
