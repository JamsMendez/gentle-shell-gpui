//! The central core (`drawCentralCore`, `layers.js`, with the data of
//! `central-core.js`): 9 prominent and 9 minor glowing spokes, three bloom
//! layers, 8 slowly rotating glare streaks and the hot disc, all brightened
//! by the hexadecagon pulse (`centralCoreFlareEnvelope`).
//!
//! The radial gradients become [`ImageId::Radial`] stamps (baked by
//! [`raster::bake`](super::raster::bake) from [`RadialImage::alpha_at`]); each glare streak's linear gradient
//! becomes [`CENTRAL_CORE_GLARE_PIECES`] butt pieces of stepped alpha; a
//! glowing line's `shadowBlur` becomes [`GLOW_FALLBACK_LAYERS`].

use super::TAU;
use super::edge_fade::{edge_fade_profile, radial_edge_fade_ratio, radial_edge_fade_step};
use super::frame::{
    FrameBuilder, ImageId, LineCap, Rgb, SceneLine, ScenePoint, WALLPAPER_DISC_GLOW_RADIUS,
    WALLPAPER_DISC_GLOW_STEP,
};
use super::math::{clamp01, mix};

pub const CENTRAL_CORE_PROMINENT_RAY_COUNT: usize = 9;
pub const CENTRAL_CORE_MINOR_RAY_COUNT: usize = 9;
pub const CENTRAL_CORE_PROMINENT_RAY_PULSE_SPEED: f64 = 4.0;
pub const CENTRAL_CORE_PROMINENT_MIN_REACH_FACTOR: f64 = 5.8;
pub const CENTRAL_CORE_PROMINENT_MAX_REACH_FACTOR: f64 = 20.0;
pub const CENTRAL_CORE_PROMINENT_SAFE_REACH: f64 = 0.94;
pub const CENTRAL_CORE_RAY_INNER_RADIUS_FACTOR: f64 = 0.20;
/// `'255,196,86'`.
pub const CENTRAL_RAY_STROKE_COLOR: Rgb = Rgb::new(255, 196, 86);
pub const CENTRAL_RAY_LINE_WIDTH: f64 = 1.45;
pub const CENTRAL_RAY_OPACITY: f64 = 0.52;
/// `rgba(255,208,110,0.92)`.
pub const CENTRAL_RAY_GLOW_COLOR: (Rgb, f64) = (Rgb::new(255, 208, 110), 0.92);
pub const CENTRAL_RAY_GLOW_BLUR: f64 = 6.0;
pub const CENTRAL_CORE_MINOR_RAY_FACTOR: f64 = 2.15;
/// The minor spokes' `drawGlowSegments(minorSegments, 0.70, 0.22, 5)`.
pub const CENTRAL_CORE_MINOR_RAY_LINE_WIDTH: f64 = 0.70;
pub const CENTRAL_CORE_MINOR_RAY_OPACITY: f64 = 0.22;
pub const CENTRAL_CORE_MINOR_RAY_GLOW_BLUR: f64 = 5.0;
pub const CENTRAL_CORE_GLOW_COLOR_INNER: Rgb = Rgb::new(255, 243, 196);
pub const CENTRAL_CORE_GLOW_COLOR_MID: Rgb = Rgb::new(255, 201, 74);
pub const CENTRAL_CORE_GLOW_COLOR_OUTER: Rgb = Rgb::new(255, 150, 20);
pub const CENTRAL_CORE_DISC_COLOR: Rgb = Rgb::new(255, 247, 214);
pub const CENTRAL_CORE_DISC_GLOW_COLOR: Rgb = Rgb::new(255, 201, 74);
/// The hot disc's `shadowColor` alpha (`rgba(…,0.85)`).
pub const CENTRAL_CORE_DISC_GLOW_ALPHA: f64 = 0.85;
/// The hot disc's `shadowBlur` before the flare (`20 * flare`).
pub const CENTRAL_CORE_DISC_GLOW_BLUR: f64 = 20.0;
pub const CENTRAL_CORE_HOT_RADIUS_FACTOR: f64 = 0.44;
/// The halo around the hot disc is `HOT_RADIUS_FACTOR * 1.8`.
pub const CENTRAL_CORE_HOT_HALO_FACTOR: f64 = 1.8;
pub const CENTRAL_CORE_BLOOM_INNER_RADIUS_FACTOR: f64 = 3.4;
pub const CENTRAL_CORE_BLOOM_OUTER_RADIUS_FACTOR: f64 = 10.4;
pub const CENTRAL_CORE_GLARE_STREAK_COUNT: usize = 8;
pub const CENTRAL_CORE_GLARE_STREAK_LENGTH_FACTOR: f64 = 6.8;
pub const CENTRAL_CORE_GLARE_STREAK_WIDTH: f64 = 0.9;
pub const CENTRAL_CORE_GLARE_STREAK_ALPHA: f64 = 0.22;
pub const CENTRAL_CORE_GLARE_ROTATION_SPEED: f64 = 0.06;
pub const CENTRAL_CORE_GLARE_COLOR: Rgb = Rgb::new(255, 214, 140);
pub const CENTRAL_CORE_PULSE_FLARE_FACTOR: f64 = 0.35;

pub const CENTRAL_CORE_HOT_STOPS: [(f64, f64); 4] =
    [(0.00, 1.00), (0.35, 0.92), (0.70, 0.45), (1.00, 0.00)];
pub const CENTRAL_CORE_BLOOM_INNER_STOPS: [(f64, f64); 4] =
    [(0.00, 0.60), (0.22, 0.34), (0.55, 0.10), (1.00, 0.00)];
pub const CENTRAL_CORE_BLOOM_OUTER_STOPS: [(f64, f64); 4] =
    [(0.00, 0.24), (0.30, 0.11), (0.65, 0.03), (1.00, 0.00)];
pub const CENTRAL_CORE_GLARE_FADE_STOPS: [(f64, f64); 5] = [
    (0.00, 0.00),
    (0.12, 0.55),
    (0.50, 1.00),
    (0.88, 0.45),
    (1.00, 0.00),
];

/// Native only: pieces of stepped alpha each glare streak is drawn as.
pub const CENTRAL_CORE_GLARE_PIECES: usize = 10;
/// Native only: the `shadowBlur` fallback of a glowing line, wider and
/// fainter strokes under it, as `(extra width per blur pixel, alpha
/// factor)`. A layer's alpha is the line alpha times the glow colour alpha
/// times the factor. A first guess, to tune against the JS mini.
pub const GLOW_FALLBACK_LAYERS: [(f64, f64); 2] = [(1.0, 0.12), (0.4, 0.22)];

/// The four radial gradients the core paints (stop list plus colour).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RadialGradient {
    /// `CENTRAL_CORE_BLOOM_OUTER_STOPS` in `CENTRAL_CORE_GLOW_COLOR_OUTER`.
    BloomOuter,
    /// `CENTRAL_CORE_BLOOM_INNER_STOPS` in `CENTRAL_CORE_GLOW_COLOR_MID`.
    BloomInner,
    /// `CENTRAL_CORE_HOT_STOPS` in `CENTRAL_CORE_GLOW_COLOR_INNER`.
    HotHalo,
    /// `CENTRAL_CORE_HOT_STOPS` in `CENTRAL_CORE_DISC_COLOR`.
    HotDisc,
}

impl RadialGradient {
    /// `[offset, alpha]` stops, centre outward.
    pub fn stops(self) -> &'static [(f64, f64)] {
        match self {
            Self::BloomOuter => &CENTRAL_CORE_BLOOM_OUTER_STOPS,
            Self::BloomInner => &CENTRAL_CORE_BLOOM_INNER_STOPS,
            Self::HotHalo | Self::HotDisc => &CENTRAL_CORE_HOT_STOPS,
        }
    }

    pub fn color(self) -> Rgb {
        match self {
            Self::BloomOuter => CENTRAL_CORE_GLOW_COLOR_OUTER,
            Self::BloomInner => CENTRAL_CORE_GLOW_COLOR_MID,
            Self::HotHalo => CENTRAL_CORE_GLOW_COLOR_INNER,
            Self::HotDisc => CENTRAL_CORE_DISC_COLOR,
        }
    }
}

/// A radial-gradient image of unit radius. When the gradient reaches past
/// the edge fade, `edge_fade_step` folds the fade into the image (see
/// [`radial_edge_fade_step`]), since one stamp cannot fade partway.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RadialImage {
    pub gradient: RadialGradient,
    pub edge_fade_step: Option<i16>,
}

impl RadialImage {
    /// The image alpha at `t` (distance from the centre over the radius):
    /// the gradient's stops linearly interpolated, times the folded fade.
    pub fn alpha_at(self, t: f64) -> f64 {
        let alpha = gradient_alpha(self.gradient.stops(), t);
        match self.edge_fade_step {
            None => alpha,
            Some(step) => alpha * edge_fade_profile(t / radial_edge_fade_ratio(step)),
        }
    }
}

/// How [`raster::bake`](super::raster::bake) bakes [`ImageId::HotDiscGlow`], in bake pixels: the canvas shadow
/// (Gaussian, sigma = `blur / 2`) of a disc of `disc_radius` filled with
/// `CENTRAL_CORE_HOT_STOPS` alpha, tinted `color`, without the disc itself;
/// `2 * half_size` pixels square. The stamp carries
/// `CENTRAL_CORE_DISC_GLOW_ALPHA` and scales it by `disc radius on screen /
/// disc_radius`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HotDiscGlowBake {
    pub disc_radius: f64,
    pub blur: f64,
    pub half_size: f64,
    pub color: Rgb,
}

pub fn hot_disc_glow_bake(blur_step: i16) -> HotDiscGlowBake {
    let disc_radius = WALLPAPER_DISC_GLOW_RADIUS;
    let blur = disc_radius * WALLPAPER_DISC_GLOW_STEP.powi(i32::from(blur_step));
    HotDiscGlowBake {
        disc_radius,
        blur,
        // `bakeShadowLayer`'s pad: 2 blurs and 2 px around the shape.
        half_size: disc_radius + 2.0 * blur + 2.0,
        color: CENTRAL_CORE_DISC_GLOW_COLOR,
    }
}

/// `opticalCycle`: the phase as a fraction of a turn.
pub fn optical_cycle(phase: f64) -> f64 {
    let cycle = phase / TAU;
    cycle - cycle.floor()
}

/// `normalizedCentralCoreRadius`: the core radius over the short side.
pub fn normalized_central_core_radius(phase: f64) -> f64 {
    let cycle_phase = optical_cycle(phase) * TAU;
    (0.050 + cycle_phase.sin() * 0.003) * (0.92 + 0.08 * cycle_phase.cos())
}

/// `prominentRayGrowthEnvelope`.
pub fn prominent_ray_growth_envelope(phase: f64, ray_index: usize) -> f64 {
    let stagger = ray_index as f64 / CENTRAL_CORE_PROMINENT_RAY_COUNT as f64 * TAU;
    0.5 + 0.5 * (phase * CENTRAL_CORE_PROMINENT_RAY_PULSE_SPEED + stagger).sin()
}

/// `viewportSafeRayLength`: how far a spoke from `(cx, cy)` may reach inside
/// the unzoomed `width x height` frame.
pub fn viewport_safe_ray_length(
    cx: f64,
    cy: f64,
    width: f64,
    height: f64,
    dx: f64,
    dy: f64,
) -> f64 {
    let horizontal = if dx.abs() < 1e-9 {
        f64::INFINITY
    } else {
        (if dx > 0.0 { width - cx } else { cx }) / dx.abs()
    };
    let vertical = if dy.abs() < 1e-9 {
        f64::INFINITY
    } else {
        (if dy > 0.0 { height - cy } else { cy }) / dy.abs()
    };
    horizontal.min(vertical) * CENTRAL_CORE_PROMINENT_SAFE_REACH
}

/// `centralCoreGlareStreakAngle`.
pub fn central_core_glare_streak_angle(
    index: usize,
    count: usize,
    phase: f64,
    rotation_speed: f64,
) -> f64 {
    (index as f64 / count as f64) * TAU + phase * rotation_speed
}

/// `centralCoreFlareEnvelope`: `1..=1 + CENTRAL_CORE_PULSE_FLARE_FACTOR`.
pub fn central_core_flare_envelope(pulse: f64) -> f64 {
    1.0 + clamp01(pulse) * CENTRAL_CORE_PULSE_FLARE_FACTOR
}

/// The alpha a `[offset, alpha]` stop list gives at `t` (linear between
/// stops, clamped at the ends), as a canvas gradient does.
pub fn gradient_alpha(stops: &[(f64, f64)], t: f64) -> f64 {
    let (Some(first), Some(last)) = (stops.first(), stops.last()) else {
        return 0.0;
    };
    if t <= first.0 {
        return first.1;
    }
    if t >= last.0 {
        return last.1;
    }
    stops
        .windows(2)
        .find(|pair| t <= pair[1].0)
        .map_or(last.1, |pair| {
            let ((a, alpha_a), (b, alpha_b)) = (pair[0], pair[1]);
            alpha_a + (alpha_b - alpha_a) * (t - a) / (b - a)
        })
}

/// `drawGlowSegments` (mini): the glow fallback layers, then the line, in
/// `CENTRAL_RAY_STROKE_COLOR` with round caps.
pub fn draw_glow_segments(
    builder: &mut FrameBuilder,
    lines: &[(ScenePoint, ScenePoint)],
    width: f64,
    alpha: f64,
    blur: f64,
) {
    let (glow_color, glow_alpha) = CENTRAL_RAY_GLOW_COLOR;
    let zoom = builder.zoom();
    let with_alpha = |alpha: f64| -> Vec<SceneLine> {
        lines
            .iter()
            .map(|&(from, to)| SceneLine { from, to, alpha })
            .collect()
    };
    for (extra_width, factor) in GLOW_FALLBACK_LAYERS {
        // `shadowBlur` is not zoomed: its width is added in final pixels.
        builder.segments(
            glow_color,
            width + extra_width * blur / zoom,
            LineCap::Round,
            &with_alpha(alpha * glow_alpha * factor),
        );
    }
    builder.segments(
        CENTRAL_RAY_STROKE_COLOR,
        width,
        LineCap::Round,
        &with_alpha(alpha),
    );
}

/// `paintRadialGlowLayer`: a radial-gradient disc of scene `radius` at the
/// centre, with the edge fade folded in when it reaches the fade.
fn paint_radial_glow_layer(builder: &mut FrameBuilder, gradient: RadialGradient, radius: f64) {
    let radius_px = radius * builder.zoom();
    let image = RadialImage {
        gradient,
        edge_fade_step: radial_edge_fade_step(radius_px, builder.min_side()),
    };
    builder.stamp(ImageId::Radial(image), builder.centre(), radius_px, 1.0);
}

/// `drawCoreGlareStreaks`: each streak's linear gradient as
/// [`CENTRAL_CORE_GLARE_PIECES`] butt pieces, each at the gradient's alpha
/// at its middle.
fn draw_core_glare_streaks(builder: &mut FrameBuilder, r: f64, phase: f64, flare: f64) {
    let (cx, cy) = builder.centre();
    let length = r * CENTRAL_CORE_GLARE_STREAK_LENGTH_FACTOR;
    let pieces = CENTRAL_CORE_GLARE_PIECES as f64;
    let mut lines = Vec::new();
    for i in 0..CENTRAL_CORE_GLARE_STREAK_COUNT {
        let angle = central_core_glare_streak_angle(
            i,
            CENTRAL_CORE_GLARE_STREAK_COUNT,
            phase,
            CENTRAL_CORE_GLARE_ROTATION_SPEED,
        );
        let (sin, cos) = angle.sin_cos();
        let at = |t: f64| {
            let along = -length + 2.0 * length * t;
            (cx + cos * along, cy + sin * along)
        };
        for k in 0..CENTRAL_CORE_GLARE_PIECES {
            let (t0, t1) = (k as f64 / pieces, (k + 1) as f64 / pieces);
            let alpha = gradient_alpha(&CENTRAL_CORE_GLARE_FADE_STOPS, (t0 + t1) / 2.0)
                * CENTRAL_CORE_GLARE_STREAK_ALPHA
                * flare;
            lines.push(SceneLine {
                from: at(t0),
                to: at(t1),
                alpha,
            });
        }
    }
    builder.segments(
        CENTRAL_CORE_GLARE_COLOR,
        CENTRAL_CORE_GLARE_STREAK_WIDTH,
        LineCap::Butt,
        &lines,
    );
}

/// `drawCentralCore`.
pub fn draw_central_core(builder: &mut FrameBuilder, phase: f64, pulse: f64) {
    let min_d = builder.min_side();
    if min_d <= 0.0 {
        return;
    }
    let (cx, cy) = builder.centre();
    let (width, height) = (builder.width(), builder.height());
    let r = min_d * normalized_central_core_radius(phase);
    let spoke = |a: f64, inner: f64, length: f64| {
        let (sin, cos) = a.sin_cos();
        (
            (cx + cos * inner, cy + sin * inner),
            (cx + cos * length, cy + sin * length),
        )
    };

    let prominent: Vec<_> = (0..CENTRAL_CORE_PROMINENT_RAY_COUNT)
        .map(|i| {
            let a = i as f64 * TAU / CENTRAL_CORE_PROMINENT_RAY_COUNT as f64 + phase.sin() * 0.04;
            let desired = r * mix(
                CENTRAL_CORE_PROMINENT_MIN_REACH_FACTOR,
                CENTRAL_CORE_PROMINENT_MAX_REACH_FACTOR,
                prominent_ray_growth_envelope(phase, i),
            );
            let safe = viewport_safe_ray_length(cx, cy, width, height, a.cos(), a.sin());
            spoke(
                a,
                r * CENTRAL_CORE_RAY_INNER_RADIUS_FACTOR,
                desired.min(safe),
            )
        })
        .collect();
    draw_glow_segments(
        builder,
        &prominent,
        CENTRAL_RAY_LINE_WIDTH,
        CENTRAL_RAY_OPACITY,
        CENTRAL_RAY_GLOW_BLUR,
    );

    let minor: Vec<_> = (0..CENTRAL_CORE_MINOR_RAY_COUNT)
        .map(|i| {
            let a =
                (i as f64 + 0.5) * TAU / CENTRAL_CORE_MINOR_RAY_COUNT as f64 - phase.sin() * 0.025;
            spoke(a, r * 0.20, r * CENTRAL_CORE_MINOR_RAY_FACTOR)
        })
        .collect();
    draw_glow_segments(
        builder,
        &minor,
        CENTRAL_CORE_MINOR_RAY_LINE_WIDTH,
        CENTRAL_CORE_MINOR_RAY_OPACITY,
        CENTRAL_CORE_MINOR_RAY_GLOW_BLUR,
    );

    let flare = central_core_flare_envelope(pulse);
    let bloom_outer = r * CENTRAL_CORE_BLOOM_OUTER_RADIUS_FACTOR * flare;
    paint_radial_glow_layer(builder, RadialGradient::BloomOuter, bloom_outer);
    let bloom_inner = r * CENTRAL_CORE_BLOOM_INNER_RADIUS_FACTOR * flare;
    paint_radial_glow_layer(builder, RadialGradient::BloomInner, bloom_inner);
    let hot = r * CENTRAL_CORE_HOT_RADIUS_FACTOR;
    let halo = hot * CENTRAL_CORE_HOT_HALO_FACTOR * flare;
    paint_radial_glow_layer(builder, RadialGradient::HotHalo, halo);
    draw_core_glare_streaks(builder, r, phase, flare);

    // The hot disc's `shadowBlur` (drawn under the disc), baked per 3% step of
    // blur / radius like `stampWallpaperDiscGlow`.
    let disc_px = hot * builder.zoom();
    let blur = CENTRAL_CORE_DISC_GLOW_BLUR * flare;
    let blur_step = (blur / disc_px).ln() / WALLPAPER_DISC_GLOW_STEP.ln();
    let blur_step = blur_step
        .round()
        .clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16;
    let bake = hot_disc_glow_bake(blur_step);
    builder.stamp(
        ImageId::HotDiscGlow { blur_step },
        (cx, cy),
        bake.half_size * disc_px / bake.disc_radius,
        CENTRAL_CORE_DISC_GLOW_ALPHA,
    );
    paint_radial_glow_layer(builder, RadialGradient::HotDisc, hot);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raphael::MINI_SCENE_ZOOM;
    use crate::raphael::frame::{Op, Point, Segment};

    const PHASE: f64 = 2.5856727538923416;
    const PULSE: f64 = 0.9573316036278081;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    fn near(a: Point, x: f64, y: f64) -> bool {
        (f64::from(a.x) - x).abs() < 1e-3 && (f64::from(a.y) - y).abs() < 1e-3
    }

    #[test]
    fn core_values_match_central_core_js() {
        close(normalized_central_core_radius(0.0), 0.05);
        close(normalized_central_core_radius(PHASE), 0.043951277510918686);
        close(normalized_central_core_radius(100.0), 0.04794691064402212);
        close(central_core_flare_envelope(0.5), 1.175);
        close(central_core_flare_envelope(2.0), 1.35);
        close(central_core_flare_envelope(-1.0), 1.0);
        close(prominent_ray_growth_envelope(PHASE, 0), 0.1028322125355588);
        close(prominent_ray_growth_envelope(PHASE, 4), 0.7693305753207149);
        close(
            viewport_safe_ray_length(160.0, 100.0, 320.0, 200.0, 0.6, 0.8),
            117.5,
        );
        close(
            viewport_safe_ray_length(160.0, 100.0, 320.0, 200.0, -1.0, 0.0),
            150.39999999999998,
        );
        assert!(viewport_safe_ray_length(160.0, 100.0, 320.0, 200.0, 0.0, 0.0).is_infinite());
        close(
            central_core_glare_streak_angle(1, 8, PHASE, 0.06),
            0.9405385286309887,
        );
        close(gradient_alpha(&CENTRAL_CORE_GLARE_FADE_STOPS, 0.5), 1.0);
        close(gradient_alpha(&CENTRAL_CORE_GLARE_FADE_STOPS, 0.06), 0.275);
        close(gradient_alpha(&CENTRAL_CORE_BLOOM_OUTER_STOPS, 2.0), 0.0);
    }

    fn core_ops(width: f32, height: f32, phase: f64, pulse: f64) -> Vec<Op> {
        let mut builder = FrameBuilder::new(width, height);
        draw_central_core(&mut builder, phase, pulse);
        builder.finish().ops
    }

    fn lines_of(op: &Op) -> (Rgb, f32, &[Segment]) {
        match op {
            Op::Segments {
                color,
                width,
                segments,
            } => (*color, *width, segments),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn spokes_match_draw_central_core() {
        let ops = core_ops(240.0, 240.0, PHASE, PULSE);
        let layers = GLOW_FALLBACK_LAYERS.len();
        let (color, width, prominent) = lines_of(&ops[layers]);
        assert_eq!(color, CENTRAL_RAY_STROKE_COLOR);
        assert!((f64::from(width) - 1.45 * MINI_SCENE_ZOOM).abs() < 1e-5);
        assert!(near(
            prominent[0].from,
            122.84888471090767,
            120.0601460297503
        ));
        assert!(prominent[0].round_from);
        assert!(
            prominent
                .iter()
                .any(|s| near(s.to, 223.4176120000992, 122.1833662640848) && s.round_to)
        );
        let (_, width, minor) = lines_of(&ops[2 * layers + 1]);
        assert!((f64::from(width) - 0.70 * MINI_SCENE_ZOOM).abs() < 1e-5);
        assert!(near(minor[0].from, 122.69029701033422, 120.93918243016198));
        assert!(near(minor[0].to, 148.9206928610929, 130.09621112424122));
        assert!((f64::from(minor[0].alpha) - 0.22).abs() < 1e-6);
        assert_eq!(minor.len(), 9);
    }

    #[test]
    fn spokes_follow_a_wide_frame() {
        let ops = core_ops(320.0, 200.0, PHASE, PULSE);
        let (_, _, prominent) = lines_of(&ops[GLOW_FALLBACK_LAYERS.len()]);
        let zoomed = |x: f64, y: f64| {
            (
                160.0 + (x - 160.0) * MINI_SCENE_ZOOM,
                100.0 + (y - 100.0) * MINI_SCENE_ZOOM,
            )
        };
        let (x, y) = zoomed(161.75765943023845, 100.03710793770533);
        assert!(near(prominent[0].from, x, y));
        let (x, y) = zoomed(223.80494805168874, 101.3470584783722);
        assert!(prominent.iter().any(|s| near(s.to, x, y)));
        let (x, y) = zoomed(158.33564874137767, 100.5662848750136);
        assert!(prominent.iter().any(|s| near(s.from, x, y)));
    }

    #[test]
    fn blooms_glare_and_hot_disc_follow_the_flare() {
        let ops = core_ops(240.0, 240.0, PHASE, PULSE);
        let stamps: Vec<_> = ops
            .iter()
            .filter_map(|op| match op {
                Op::Stamp {
                    image,
                    half_size,
                    alpha,
                    centre,
                } => Some((*image, *half_size, *alpha, *centre)),
                _ => None,
            })
            .collect();
        let radial = |gradient| {
            stamps
                .iter()
                .find(|s| matches!(s.0, ImageId::Radial(image) if image.gradient == gradient))
                .copied()
                .unwrap()
        };
        for (gradient, half_size) in [
            (RadialGradient::BloomOuter, 197.82343548749063),
            (RadialGradient::BloomInner, 64.67304621706424),
            (RadialGradient::HotHalo, 15.06501547173967),
            (RadialGradient::HotDisc, 6.268943000390176),
        ] {
            let (image, size, alpha, centre) = radial(gradient);
            assert!(
                (f64::from(size) - half_size).abs() < 1e-3,
                "{gradient:?} {size}"
            );
            assert_eq!(alpha, 1.0);
            assert_eq!((centre.x, centre.y), (120.0, 120.0));
            let ImageId::Radial(image) = image else {
                unreachable!()
            };
            assert_eq!(
                image.edge_fade_step.is_some(),
                gradient == RadialGradient::BloomOuter
            );
        }
        // The outer bloom fades out before the edge, as the JS mask does.
        let (ImageId::Radial(outer), size, ..) = radial(RadialGradient::BloomOuter) else {
            unreachable!()
        };
        close(outer.alpha_at(0.3), 0.11);
        assert_eq!(outer.alpha_at(115.2 / f64::from(size) + 0.02), 0.0);
        assert!(outer.alpha_at(0.55) < gradient_alpha(&CENTRAL_CORE_BLOOM_OUTER_STOPS, 0.55));

        // The hot disc's glow is stamped just before the disc.
        let glow = stamps
            .iter()
            .position(|s| matches!(s.0, ImageId::HotDiscGlow { .. }))
            .unwrap();
        assert!(matches!(
            stamps[glow + 1].0,
            ImageId::Radial(RadialImage {
                gradient: RadialGradient::HotDisc,
                ..
            })
        ));
        assert!((f64::from(stamps[glow].2) - 0.85).abs() < 1e-6);

        let (color, width, glare) = ops
            .iter()
            .filter_map(|op| match op {
                Op::Segments { color, .. } if *color == CENTRAL_CORE_GLARE_COLOR => {
                    Some(lines_of(op))
                }
                _ => None,
            })
            .next()
            .unwrap();
        assert_eq!(color, CENTRAL_CORE_GLARE_COLOR);
        assert!((f64::from(width) - 0.9 * MINI_SCENE_ZOOM).abs() < 1e-5);
        assert_eq!(glare.len(), 8 * CENTRAL_CORE_GLARE_PIECES);
        assert!(near(glare[0].from, 24.279922652571727, 105.02965432840887));
        assert!(near(
            glare[CENTRAL_CORE_GLARE_PIECES - 1].to,
            215.7200773474283,
            134.97034567159116
        ));
        let peak = glare.iter().map(|s| f64::from(s.alpha)).fold(0.0, f64::max);
        assert!(peak > 0.27 && peak <= 0.2937145334793412 + 1e-6, "{peak}");
        assert!(glare.iter().all(|s| !s.round_from && !s.round_to));
    }

    #[test]
    fn the_hot_disc_glow_bake_scales_with_its_step() {
        let bake = hot_disc_glow_bake(0);
        close(bake.disc_radius, 64.0);
        close(bake.blur, 64.0);
        close(bake.half_size, 64.0 + 2.0 * 64.0 + 2.0);
        assert_eq!(bake.color, CENTRAL_CORE_DISC_GLOW_COLOR);
        close(hot_disc_glow_bake(10).blur, 64.0 * 1.03_f64.powi(10));
    }
}
