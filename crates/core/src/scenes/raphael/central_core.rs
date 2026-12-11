//! The central core (`drawCentralCore`, `layers.js`, with the data of
//! `central-core.js`): 9 prominent and 9 minor glowing spokes, three bloom
//! layers, 8 slowly rotating glare streaks and the hot disc, all brightened
//! by the hexadecagon pulse (`centralCoreFlareEnvelope`).
//!
//! The outer bloom becomes an [`ImageId::Radial`] stamp (baked by
//! [`raster::bake`](super::raster::bake) from [`RadialImage::alpha_at`]);
//! the layers the JS adds together (`lighter`) inside it, the inner bloom,
//! the hot halo, the hot disc and its shadow, are added on the CPU into one
//! [`ImageId::CoreLight`] stamp ([`core_light_bake`]), since GPUI has no
//! additive blending. Each glare streak's linear gradient becomes
//! [`CENTRAL_CORE_GLARE_PIECES`] butt pieces of stepped alpha; a glowing
//! line's `shadowBlur` becomes [`GLOW_FALLBACK_LAYERS`].

use super::frame::{
    FrameBuilder, ImageId, LineCap, Rgb, SceneLine, ScenePoint, WALLPAPER_DISC_GLOW_RADIUS,
    WALLPAPER_PULSE_GLOW_LEVELS,
};
use super::rays::FOREGROUND_INCLINED_RAY_COUNT;
use super::{MINI_SCENE_ZOOM, TAU};
use crate::scenes::kit::edge_fade::{
    edge_fade_profile, radial_edge_fade_ratio, radial_edge_fade_step,
};
use crate::scenes::kit::math::{clamp01, mix, normal_cdf};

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
/// Native only: the `shadowBlur` fallback of a glowing line, nested wider
/// and fainter strokes under it, widest first. Each entry is the outer edge
/// of one band of the canvas shadow, as its distance past the stroke's half
/// width in sigmas of the shadow's Gaussian (`blur / 2`); each band takes
/// the shadow's mean across it ([`glow_fallback_strokes`]), so together
/// they step down like the JS glow, within about 0.02 alpha.
pub const GLOW_FALLBACK_LAYERS: [f64; 4] = [2.6, 1.6, 0.95, 0.4];
/// Native compensation for `lighter`: the core light is baked per step of
/// this ratio of the hot disc's `shadowBlur` over its radius on screen. The
/// core radius breathes by under two steps, so a pulse's nine levels need
/// at most three bakes per size, and the shadow's width errs by 6% at most.
pub const CORE_LIGHT_SIZE_STEP: f64 = 1.125;
/// Native compensation for `lighter`: how far the core light's alpha goes
/// from what its own layers need towards what adding them to the mean
/// light beneath exactly would need ([`raster::add_light`](super::raster::add_light)'s
/// `trust`). All the way flattens the rays under the light into a disc;
/// none leaves the light round the hot disc dimmer than the JS.
pub const CORE_LIGHT_BENEATH_TRUST: f64 = 0.5;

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

/// How [`raster::bake`](super::raster::bake) bakes [`ImageId::CoreLight`],
/// in bake pixels around the image centre: the layers the JS adds
/// (`lighter`) at the centre after the outer bloom, at pulse flare `flare`.
/// Each pixel adds up ([`raster::add_light`](super::raster::add_light)) the
/// layers of [`layers_at`](Self::layers_at), the hot disc's shadow being
/// the disc's alpha blurred with a Gaussian of sigma `blur / 2`, with
/// [`light_beneath`](Self::light_beneath) as the light it covers and
/// [`CORE_LIGHT_BENEATH_TRUST`]. The image is `2 * half_size` pixels square
/// and the stamp scales it by `hot disc radius on screen / disc_radius`
/// (`pixel` up to the size step's rounding). No edge fade is folded in: the
/// inner bloom ends within a third of the short side, and past the fade
/// only the shadow's faint tail can reach, as small frames let it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoreLightBake {
    pub flare: f64,
    /// Screen pixels per bake pixel.
    pub pixel: f64,
    pub disc_radius: f64,
    pub blur: f64,
    pub halo_radius: f64,
    pub bloom_radius: f64,
    pub half_size: f64,
}

impl CoreLightBake {
    /// The added layers `distance` from the centre, as `(colour, alpha)`,
    /// in JS paint order; `disc_shadow` is the hot disc's blurred alpha
    /// there.
    pub fn layers_at(&self, distance: f64, disc_shadow: f64) -> [(Rgb, f64); 4] {
        let radial = |gradient: RadialGradient, radius: f64| {
            (
                gradient.color(),
                gradient_alpha(gradient.stops(), distance / radius),
            )
        };
        [
            radial(RadialGradient::BloomInner, self.bloom_radius),
            radial(RadialGradient::HotHalo, self.halo_radius),
            (
                CENTRAL_CORE_DISC_GLOW_COLOR,
                CENTRAL_CORE_DISC_GLOW_ALPHA * disc_shadow,
            ),
            radial(RadialGradient::HotDisc, self.disc_radius),
        ]
    }

    /// Native compensation for `lighter`: the JS adds the core light to the
    /// light under it, where alpha-over hides as much of it as the image
    /// covers. An image cannot read what it covers, so the bake adds that
    /// share of its mean round the circle back, which this estimates
    /// `distance` bake pixels from the centre, as `0..=1` RGB: what the
    /// frame paints under the stamp there, over black. The rays and the
    /// spokes are taken as lines spread evenly round the centre (their count,
    /// width, alpha and glow strokes), each one laid over the others as the
    /// painter does; then the outer bloom and the glare streaks.
    pub fn light_beneath(&self, distance: f64) -> [f64; 3] {
        let rho = distance * self.pixel;
        let zoom = MINI_SCENE_ZOOM;
        // `r` on screen: the hot disc is `CENTRAL_CORE_HOT_RADIUS_FACTOR * r`.
        let r = self.disc_radius * self.pixel / CENTRAL_CORE_HOT_RADIUS_FACTOR;
        let mut rgb = [0.0; 3];
        // `lines` lines `width` wide spread round the centre cover a point
        // this many times on average; with `alpha` each, the light that
        // gets through them is `exp(-count * alpha)`.
        let through = |lines: f64, width: f64, alpha: f64| {
            if rho > 0.0 {
                (-lines * width / (TAU * rho) * alpha).exp()
            } else {
                0.0
            }
        };
        let inner = r * CENTRAL_CORE_RAY_INNER_RADIUS_FACTOR;
        let (glow_color, glow_alpha) = CENTRAL_RAY_GLOW_COLOR;
        for (lines, width, alpha, blur, reach) in [
            (
                FOREGROUND_INCLINED_RAY_COUNT,
                CENTRAL_RAY_LINE_WIDTH,
                CENTRAL_RAY_OPACITY,
                CENTRAL_RAY_GLOW_BLUR,
                f64::INFINITY,
            ),
            (
                CENTRAL_CORE_PROMINENT_RAY_COUNT,
                CENTRAL_RAY_LINE_WIDTH,
                CENTRAL_RAY_OPACITY,
                CENTRAL_RAY_GLOW_BLUR,
                f64::INFINITY,
            ),
            (
                CENTRAL_CORE_MINOR_RAY_COUNT,
                CENTRAL_CORE_MINOR_RAY_LINE_WIDTH,
                CENTRAL_CORE_MINOR_RAY_OPACITY,
                CENTRAL_CORE_MINOR_RAY_GLOW_BLUR,
                r * CENTRAL_CORE_MINOR_RAY_FACTOR,
            ),
        ] {
            if rho < inner || rho > reach {
                continue;
            }
            let lines = lines as f64;
            for (stroke, layer) in glow_fallback_strokes(width * zoom, blur, alpha * glow_alpha) {
                over(&mut rgb, glow_color, through(lines, stroke, layer));
            }
            over(
                &mut rgb,
                CENTRAL_RAY_STROKE_COLOR,
                through(lines, width * zoom, alpha),
            );
        }
        let outer = r * CENTRAL_CORE_BLOOM_OUTER_RADIUS_FACTOR * self.flare;
        let bloom = gradient_alpha(&CENTRAL_CORE_BLOOM_OUTER_STOPS, rho / outer);
        over(&mut rgb, CENTRAL_CORE_GLOW_COLOR_OUTER, 1.0 - bloom);
        // Each streak crosses the centre: two lines out of it.
        let half_length = r * CENTRAL_CORE_GLARE_STREAK_LENGTH_FACTOR;
        let glare = gradient_alpha(
            &CENTRAL_CORE_GLARE_FADE_STOPS,
            0.5 + rho / (2.0 * half_length),
        ) * CENTRAL_CORE_GLARE_STREAK_ALPHA
            * self.flare;
        let streaks = 2.0 * CENTRAL_CORE_GLARE_STREAK_COUNT as f64;
        over(
            &mut rgb,
            CENTRAL_CORE_GLARE_COLOR,
            through(streaks, CENTRAL_CORE_GLARE_STREAK_WIDTH * zoom, glare),
        );
        rgb
    }
}

/// `rgb` (`0..=1`) under `color` that lets `through` of it show.
fn over(rgb: &mut [f64; 3], color: Rgb, through: f64) {
    for (channel, value) in rgb.iter_mut().zip([color.r, color.g, color.b]) {
        *channel = *channel * through + f64::from(value) / 255.0 * (1.0 - through);
    }
}

/// The bake of the core light at pulse `level / WALLPAPER_PULSE_GLOW_LEVELS`
/// for a hot disc whose unflared `shadowBlur` is
/// `CORE_LIGHT_SIZE_STEP^size_step` times its radius on screen.
pub fn core_light_bake(level: u8, size_step: i16) -> CoreLightBake {
    let pulse = f64::from(level) / f64::from(WALLPAPER_PULSE_GLOW_LEVELS);
    let flare = central_core_flare_envelope(pulse);
    let disc_radius = WALLPAPER_DISC_GLOW_RADIUS;
    let ratio = CORE_LIGHT_SIZE_STEP.powi(i32::from(size_step));
    let blur = disc_radius * ratio * flare;
    let bloom_radius = disc_radius * CENTRAL_CORE_BLOOM_INNER_RADIUS_FACTOR
        / CENTRAL_CORE_HOT_RADIUS_FACTOR
        * flare;
    CoreLightBake {
        flare,
        pixel: CENTRAL_CORE_DISC_GLOW_BLUR / ratio / disc_radius,
        disc_radius,
        blur,
        halo_radius: disc_radius * CENTRAL_CORE_HOT_HALO_FACTOR * flare,
        bloom_radius,
        // `bakeShadowLayer`'s pad for the shadow: 2 blurs and 2 px.
        half_size: bloom_radius.max(disc_radius + 2.0 * blur + 2.0),
    }
}

/// The canvas shadow of a straight stroke of `half_width` pixels across it,
/// `x` pixels from its centre line: the stroke blurred with a Gaussian of
/// `sigma`, per unit of shadow alpha.
pub fn line_shadow(x: f64, half_width: f64, sigma: f64) -> f64 {
    if sigma <= 0.0 {
        return if x.abs() <= half_width { 1.0 } else { 0.0 };
    }
    normal_cdf((x + half_width) / sigma) - normal_cdf((x - half_width) / sigma)
}

/// The mean of [`line_shadow`] for `x` from `from` to `to`.
fn line_shadow_mean(from: f64, to: f64, half_width: f64, sigma: f64) -> f64 {
    if sigma <= 0.0 || to <= from {
        return line_shadow((from + to) / 2.0, half_width, sigma);
    }
    // The integral of the normal distribution function: t P(t) + p(t).
    let integral = |t: f64| t * normal_cdf(t) + (-t * t / 2.0).exp() / TAU.sqrt();
    let at =
        |x: f64| sigma * (integral((x + half_width) / sigma) - integral((x - half_width) / sigma));
    (at(to) - at(from)) / (to - from)
}

/// The strokes, widest first, that draw the `shadowBlur` of a line
/// `width_px` wide (final pixels) whose shadow alpha is `alpha` (line alpha
/// times shadow colour alpha), as `(width_px, alpha)`: one per
/// [`GLOW_FALLBACK_LAYERS`] band, each alpha chosen so the bands stacked
/// with alpha-over reach the shadow's mean across the band, which keeps the
/// glow's light.
pub fn glow_fallback_strokes(
    width_px: f64,
    blur_px: f64,
    alpha: f64,
) -> [(f64, f64); GLOW_FALLBACK_LAYERS.len()] {
    let half_width = width_px / 2.0;
    let sigma = blur_px / 2.0;
    let mut below = 0.0;
    std::array::from_fn(|i| {
        let outer = GLOW_FALLBACK_LAYERS[i];
        let inner = GLOW_FALLBACK_LAYERS.get(i + 1).copied().unwrap_or(0.0);
        let (from, to) = (half_width + inner * sigma, half_width + outer * sigma);
        let target = (alpha * line_shadow_mean(from, to, half_width, sigma)).clamp(0.0, 0.999);
        // Over what the wider strokes already lay: 1 - (1 - below)(1 - a).
        let layer = (1.0 - (1.0 - target) / (1.0 - below)).max(0.0);
        below = target.max(below);
        (2.0 * (half_width + outer * sigma), layer)
    })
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
    // `shadowBlur` is not zoomed: the bands are laid out in final pixels.
    for (width_px, layer_alpha) in glow_fallback_strokes(width * zoom, blur, alpha * glow_alpha) {
        builder.segments(
            glow_color,
            width_px / zoom,
            LineCap::Round,
            &with_alpha(layer_alpha),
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
    // The JS screens the glare over the halo and adds the hot disc on top;
    // over the white-hot light a streak would only dim it, so it goes under.
    draw_core_glare_streaks(builder, r, phase, flare);

    // The inner bloom, the hot halo, the hot disc and its `shadowBlur`, added
    // together: per pulse level and per step of blur / disc radius.
    let levels = f64::from(WALLPAPER_PULSE_GLOW_LEVELS);
    let level = (clamp01(pulse) * levels).round() as u8;
    let disc_px = r * CENTRAL_CORE_HOT_RADIUS_FACTOR * builder.zoom();
    let size_step = (CENTRAL_CORE_DISC_GLOW_BLUR / disc_px).ln() / CORE_LIGHT_SIZE_STEP.ln();
    let size_step = size_step
        .round()
        .clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16;
    let bake = core_light_bake(level, size_step);
    builder.stamp(
        ImageId::CoreLight { level, size_step },
        (cx, cy),
        bake.half_size * disc_px / bake.disc_radius,
        1.0,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::raphael::MINI_SCENE_ZOOM;
    use crate::scenes::raphael::frame::{Op, Point, Segment};
    use crate::scenes::raphael::test_compositor::Compositor;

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
        let mut builder = FrameBuilder::new(width, height, crate::scenes::raphael::MINI_SCENE_ZOOM);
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
    fn blooms_glare_and_core_light_follow_the_flare() {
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
        assert_eq!(stamps.len(), 2, "{stamps:?}");
        // The outer bloom, alone, as a radial image.
        let (ImageId::Radial(outer), size, alpha, centre) = stamps[0] else {
            panic!("{stamps:?}");
        };
        assert_eq!(outer.gradient, RadialGradient::BloomOuter);
        assert!(
            (f64::from(size) - 197.82343548749063).abs() < 1e-3,
            "{size}"
        );
        assert_eq!(alpha, 1.0);
        assert_eq!((centre.x, centre.y), (120.0, 120.0));
        // The outer bloom fades out before the edge, as the JS mask does.
        assert!(outer.edge_fade_step.is_some());
        close(outer.alpha_at(0.3), 0.11);
        assert_eq!(outer.alpha_at(115.2 / f64::from(size) + 0.02), 0.0);
        assert!(outer.alpha_at(0.55) < gradient_alpha(&CENTRAL_CORE_BLOOM_OUTER_STOPS, 0.55));

        // Then the added light, last: pulse 0.957 is level 8 of 8, and the
        // hot disc (6.2689 px) has a 20 px blur, 1.125^10 times its radius.
        let (image, size, alpha, centre) = stamps[1];
        assert_eq!(
            image,
            ImageId::CoreLight {
                level: 8,
                size_step: 10
            }
        );
        assert!(matches!(ops.last(), Some(Op::Stamp { .. })));
        assert_eq!(alpha, 1.0);
        assert_eq!((centre.x, centre.y), (120.0, 120.0));
        let bake = core_light_bake(8, 10);
        // The inner bloom's JS radius, 64.673 px, is the image's, flared by
        // level 8 (1.35) instead of the pulse's 1.335.
        close(bake.half_size, bake.bloom_radius);
        let level_error = 1.35 / central_core_flare_envelope(PULSE);
        assert!(
            (f64::from(size) / 64.67304621706424 - level_error).abs() < 1e-5,
            "{size}"
        );
        // The halo (15.065 px) likewise, and the hot disc (6.2689 px), which
        // the pulse does not grow, exactly.
        let px = f64::from(size) / bake.half_size;
        assert!((bake.halo_radius * px / 15.06501547173967 - level_error).abs() < 1e-5);
        assert!((bake.disc_radius * px - 6.268943000390176).abs() < 1e-3);
        // The disc's 27 px shadow, within the size step's 6%.
        let blur = bake.blur * px;
        assert!((blur / (20.0 * 1.35) - 1.0).abs() < 0.0625, "{blur}");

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

    /// The JS shadow of a straight line across it, as alpha `x` pixels from
    /// its centre: the line's coverage (`half_width` either side) blurred
    /// with a Gaussian of `sigma`, integrated numerically.
    fn canvas_line_shadow(x: f64, half_width: f64, sigma: f64) -> f64 {
        let steps = 2000;
        let dx = 2.0 * half_width / f64::from(steps);
        (0..steps)
            .map(|i| {
                let t = x - (-half_width + (f64::from(i) + 0.5) * dx);
                (-t * t / (2.0 * sigma * sigma)).exp() * dx
            })
            .sum::<f64>()
            / (sigma * TAU.sqrt())
    }

    #[test]
    fn a_glowing_line_steps_down_like_the_canvas_shadow() {
        for (width, alpha, blur) in [
            (
                CENTRAL_RAY_LINE_WIDTH,
                CENTRAL_RAY_OPACITY,
                CENTRAL_RAY_GLOW_BLUR,
            ),
            (
                CENTRAL_CORE_MINOR_RAY_LINE_WIDTH,
                CENTRAL_CORE_MINOR_RAY_OPACITY,
                CENTRAL_CORE_MINOR_RAY_GLOW_BLUR,
            ),
        ] {
            let mut builder =
                FrameBuilder::new(400.0, 400.0, crate::scenes::raphael::MINI_SCENE_ZOOM);
            let line = ((170.0, 200.0), (230.0, 200.0));
            draw_glow_segments(&mut builder, &[line], width, alpha, blur);
            let ops = builder.finish().ops;
            let (glow, stroke) = ops.split_at(ops.len() - 1);
            assert!(
                matches!(stroke[0], Op::Segments { color, .. } if color == CENTRAL_RAY_STROKE_COLOR)
            );
            let half_width = width * MINI_SCENE_ZOOM / 2.0;
            let sigma = blur / 2.0;
            let mut compositor = Compositor::default();
            let (mut native, mut canvas) = (0.0, 0.0);
            let mut x = half_width + 0.25;
            while x < half_width + 4.0 * sigma {
                // Red is 255 in the glow colour: red over black is the alpha.
                let got = compositor.at(glow, 200.0, 200.0 + x as f32)[0];
                let want =
                    alpha * CENTRAL_RAY_GLOW_COLOR.1 * canvas_line_shadow(x, half_width, sigma);
                // The bands' steps plus the painter's 8-bit alpha.
                assert!(
                    (got - want).abs() <= 0.025,
                    "{width} at {x}: {got} != {want}"
                );
                native += got;
                canvas += want;
                x += 0.25;
            }
            // The glow carries the shadow's light, give or take an eighth (the
            // faint minor spokes' bands are a few 8-bit alpha steps).
            assert!(
                (native / canvas - 1.0).abs() <= 0.125,
                "{native} / {canvas}"
            );
            // Nothing past the shadow's visible reach.
            let far = compositor.at(glow, 200.0, (200.0 + half_width + 4.0 * sigma) as f32)[0];
            assert_eq!(far, 0.0);
        }
    }

    #[test]
    fn the_core_light_bake_scales_with_its_steps() {
        let bake = core_light_bake(0, 0);
        close(bake.flare, 1.0);
        close(bake.disc_radius, 64.0);
        close(bake.blur, 64.0);
        close(bake.halo_radius, 64.0 * 1.8);
        close(bake.bloom_radius, 64.0 * 3.4 / 0.44);
        close(bake.half_size, bake.bloom_radius);
        close(
            core_light_bake(0, 12).half_size,
            64.0 + 2.0 * 64.0 * 1.125_f64.powi(12) + 2.0,
        );
        close(core_light_bake(0, 10).blur, 64.0 * 1.125_f64.powi(10));
        close(core_light_bake(4, 0).flare, 1.175);
    }
}
