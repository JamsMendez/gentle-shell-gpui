//! The Idle scene's added light (`animate.js`): the chroma fan
//! (`drawChromaticGlowAnimated`), the seeded glow sparks rising out of it
//! (`GLOW_SPARK_SCHEDULE`, `activeGlowSparks`) and the shared point-light
//! glint `drawSpark` (`rings.js`), which the Earth's flare uses too.
//!
//! Mini variant only, no zoom: `cx = W / 2`, `cy = H / 2` (also the
//! Earth's centre) and `basis = max(10, minD * 0.40 / 0.792)`. The clock is
//! linear seconds.
//!
//! The fan adds 16 radial-gradient ellipses with `lighter`; plain alpha-over
//! would dim it, so the whole fan is one raster added at the CPU
//! ([`add_light`]) with the edge fade folded in, refreshed in
//! [`CHROMA_FAN_STEPS`] phase steps of its flow. `drawSpark` becomes two
//! baked images, its radial core and its cross of four rays, stamped with
//! plain alpha-over (the design's fallback for `lighter`).

use std::f64::consts::TAU;
use std::sync::OnceLock;

use crate::scenes::kit::edge_fade::edge_fade;
use crate::scenes::kit::frame::{FrameBuilder, Rgb};
use crate::scenes::kit::math::{Mulberry32, clamp01, mix, smoothstep};
use crate::scenes::kit::raster::{
    Bitmap, Grid, RADIAL_BAKE_SIDE, add_light, distance_sq_to_segment, radial_bake,
};

// --- config.js -----------------------------------------------------------

/// Where the fan and the sparks start, as a fraction of `H` (the bottom edge).
pub const CHROMATIC_GLOW_Y_FRACTION: f64 = 1.0;
/// Radius of one fan sample, as a fraction of `min(W, H)` at the bottom
/// and of the basis at the tip.
pub const CHROMATIC_GLOW_RADIUS_FRACTION: f64 = 0.075;
/// `CHROMATIC_GLOW_COLORS`, bottom to top: `rgba(r,g,b,a)`.
pub const CHROMATIC_GLOW_COLORS: [(Rgb, f64); 4] = [
    (Rgb::new(255, 150, 120), 0.10),
    (Rgb::new(255, 210, 120), 0.09),
    (Rgb::new(140, 255, 170), 0.08),
    (Rgb::new(120, 200, 255), 0.05),
];
pub const CHROMATIC_GLOW_SAMPLE_COUNT: usize = 16;
pub const CHROMATIC_GLOW_INTENSITY: f64 = 2.2;
/// The ellipse's x-radius multiplier at the bottom sample.
pub const CHROMATIC_GLOW_BASE_WIDTH_SCALE: f64 = 7.0;
pub const MINI_CHROMATIC_GLOW_GAIN: f64 = 4.0;
pub const CHROMATIC_GLOW_FLOW_PERIOD_SECONDS: f64 = 9.0;

/// `GLOW_SPARK_COLOR`: `rgba(255,250,235,0.95)`.
pub const GLOW_SPARK_COLOR: Rgb = Rgb::new(255, 250, 235);
/// The alpha of [`GLOW_SPARK_COLOR`].
pub const GLOW_SPARK_COLOR_ALPHA: f64 = 0.95;
pub const GLOW_SPARK_SEED: u32 = 0x9a5a_1e5f;
pub const GLOW_SPARK_MAX_ALIVE: usize = 8;
/// `(1 - EARTH_CENTER_Y_FRACTION) / 0.16` with `EARTH_CENTER_Y_FRACTION =
/// 0.474`.
pub const GLOW_SPARK_RISE_DISTANCE_GROWTH: f64 = (1.0 - EARTH_CENTER_Y_FRACTION) / 0.16;
pub const GLOW_SPARK_SPAWN_INTERVAL_SECONDS: f64 = 0.5 * GLOW_SPARK_RISE_DISTANCE_GROWTH;
pub const GLOW_SPARK_LIFETIME_SECONDS: f64 = 3.6 * GLOW_SPARK_RISE_DISTANCE_GROWTH;
pub const GLOW_SPARK_SIZE_FRACTION: f64 = 0.012;
pub const GLOW_SPARK_MAX_INTENSITY: f64 = 0.8;
pub const GLOW_SPARK_HORIZONTAL_JITTER_FRACTION: f64 = 0.05;
pub const GLOW_SPARK_SCHEDULE_ENTRIES: usize = 512;

// --- animate.js ----------------------------------------------------------

pub const GLOW_SPARK_LIFETIME_JITTER: f64 = 0.4;
pub const GLOW_SPARK_MAX_LIFETIME_SECONDS: f64 =
    GLOW_SPARK_LIFETIME_SECONDS * (0.8 + GLOW_SPARK_LIFETIME_JITTER);

// --- Copied from config.js / render-loop.js for the layout (owned by the
// Earth and ring pieces; private here so this file stands alone). ---------

const EARTH_CENTER_Y_FRACTION: f64 = 0.474;
const EARTH_RADIUS_FRACTION: f64 = 0.2237;
const MINI_RING_RADIUS_FRACTION: f64 = 0.40;
const DISC_BORDER_OUTER_RADIUS_FRACTION: f64 = 0.792;
const SCENE_BASIS_MIN_PX: f64 = 10.0;

// --- Native only ---------------------------------------------------------

/// Native only: fan rasters per flow period. A step lasts 0.1 s (like the
/// Raphael nebula's refresh); the fastest sample's brightness moves by at
/// most `0.25 * TAU / 90` (1.7%) of its peak per step, under 2/255 of
/// alpha, while the app bakes ten rasters a second (or keeps the 90 of one
/// period cached).
pub const CHROMA_FAN_STEPS: u16 = 90;
/// Native only: the largest side of a fan raster; larger frames scale it up
/// (the fan is a soft gradient).
pub const CHROMA_FAN_MAX_SIDE: u32 = 512;
/// Native only: the ratio step `ray width / ray length` of a baked
/// `drawSpark` cross is quantized to (5% of the width at most).
pub const SPARK_RAY_WIDTH_STEP: f64 = 1.1;

/// The images this module stamps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LightImage {
    /// The whole chroma fan at flow step `step` (of [`CHROMA_FAN_STEPS`])
    /// for a `width_px x height_px` frame (logical pixels, rounded): the
    /// samples summed as `lighter` does, edge fade folded in, covering the
    /// centred `min(W, H)` square.
    Fan {
        step: u16,
        width_px: u16,
        height_px: u16,
    },
    /// `drawSpark`'s core: a unit-radius disc of `color`, alpha `1 - d`.
    SparkCore(Rgb),
    /// `drawSpark`'s four rays of unit length, `SPARK_RAY_WIDTH_STEP ^
    /// width_step` wide, fading from opaque `color` at the centre to
    /// transparent at their ends, round caps; the image's half side is
    /// `1 + width / 2`.
    SparkRays { color: Rgb, width_step: i16 },
}

/// The pixels of `image`.
pub fn bake(image: &LightImage) -> Bitmap {
    match *image {
        LightImage::Fan {
            step,
            width_px,
            height_px,
        } => bake_fan(step, width_px, height_px),
        LightImage::SparkCore(color) => radial_bake(color, |d| 1.0 - d),
        LightImage::SparkRays { color, width_step } => bake_rays(color, width_step),
    }
}

/// The fan and the glow sparks at `t_seconds` (`drawChromaticGlowAnimated`
/// in the mini).
pub fn draw<I>(builder: &mut FrameBuilder<I>, t_seconds: f64, image: impl Fn(LightImage) -> I) {
    let (cx, cy) = builder.centre();
    let (width_px, height_px) = (pixels(builder.width()), pixels(builder.height()));
    if width_px > 0 && height_px > 0 {
        let fan = image(LightImage::Fan {
            step: chroma_fan_step(t_seconds),
            width_px,
            height_px,
        });
        builder.stamp_screen(fan, (cx, cy), builder.min_side() / 2.0, 1.0);
    }
    let basis = mini_scene_basis(builder.width(), builder.height());
    let base_y = builder.height() * CHROMATIC_GLOW_Y_FRACTION;
    let spark_size = GLOW_SPARK_SIZE_FRACTION * basis;
    let jitter_range = GLOW_SPARK_HORIZONTAL_JITTER_FRACTION * basis;
    let max_rise = (base_y - cy).max(0.0);
    for (spark, age) in active_glow_sparks(t_seconds) {
        let age_fraction = clamp01(age / spark.lifetime);
        let envelope = glow_spark_envelope(age_fraction);
        if envelope <= 0.001 {
            continue;
        }
        let rise = smoothstep(0.0, 1.0, age_fraction) * max_rise;
        let spark = Spark {
            x: cx + spark.offset_t * jitter_range,
            y: cy.max(base_y - rise),
            size: spark_size * spark.size_jitter,
            intensity: spark.peak_intensity * envelope,
            color: GLOW_SPARK_COLOR,
            alpha: GLOW_SPARK_COLOR_ALPHA,
            ray_length: None,
        };
        draw_spark(builder, &spark, &image);
    }
}

/// The arguments of `drawSpark(context, x, y, size, intensity, color,
/// rayLength)`, the colour `rgba(r,g,b,alpha)` split in two. Scene
/// coordinates and pixels (no zoom).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spark {
    pub x: f64,
    pub y: f64,
    /// The core's radius.
    pub size: f64,
    /// Scales the colour's alpha (`applyBrightness`).
    pub intensity: f64,
    pub color: Rgb,
    pub alpha: f64,
    /// Each ray's length; `None` (or `Some(0.0)`, like the JS `||`) is
    /// `2 * size`.
    pub ray_length: Option<f64>,
}

/// `drawSpark`: the radial core, then the four axis-aligned rays, each one
/// stamp with plain alpha-over; the stamps take the edge fade at the
/// spark's centre.
pub fn draw_spark<I>(
    builder: &mut FrameBuilder<I>,
    spark: &Spark,
    image: impl Fn(LightImage) -> I,
) {
    if spark.intensity.is_nan() || spark.intensity <= 0.0 {
        return;
    }
    let rays = match spark.ray_length {
        Some(length) if length != 0.0 && !length.is_nan() => length,
        _ => spark.size * 2.0,
    };
    // `applyBrightness`: `(a * brightness).toFixed(3)`; the canvas clamps.
    let alpha = to_fixed3(spark.alpha * spark.intensity).min(1.0);
    let centre = (spark.x, spark.y);
    if spark.size > 0.0 {
        builder.stamp(
            image(LightImage::SparkCore(spark.color)),
            centre,
            spark.size,
            alpha,
        );
    }
    if rays > 0.0 && rays.is_finite() {
        let width = (spark.size * 0.12).max(1.0);
        let width_step = spark_ray_width_step(width / rays);
        let ratio = SPARK_RAY_WIDTH_STEP.powi(i32::from(width_step));
        let rays_image = image(LightImage::SparkRays {
            color: spark.color,
            width_step,
        });
        builder.stamp(rays_image, centre, rays * (1.0 + ratio / 2.0), alpha);
    }
}

/// One of `drawChromaticGlowAnimated`'s ellipses, centred at `(W / 2, y)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FanSample {
    pub y: f64,
    /// The y-radius; the x-radius is `radius * width_scale`.
    pub radius: f64,
    pub width_scale: f64,
    pub color: Rgb,
    /// The gradient's centre alpha (`toFixed(3)`); it falls linearly to 0
    /// at the rim.
    pub alpha: f64,
}

/// The fan's samples for a `width x height` frame at `t_seconds`.
pub fn chroma_fan_samples(width: f64, height: f64, t_seconds: f64) -> Vec<FanSample> {
    let min_d = width.min(height);
    let basis = mini_scene_basis(width, height);
    let base_y = height * CHROMATIC_GLOW_Y_FRACTION;
    let earth_bottom_limb_y = height / 2.0 + basis * EARTH_RADIUS_FRACTION;
    let column_height = (base_y - earth_bottom_limb_y).max(0.0);
    let sample_count = if column_height < 1.0 {
        1
    } else {
        CHROMATIC_GLOW_SAMPLE_COUNT
    };
    (0..sample_count)
        .map(|i| {
            let t = if sample_count > 1 {
                i as f64 / (sample_count - 1) as f64
            } else {
                1.0
            };
            let (color, a) = chromatic_glow_color_at(t);
            let phase = (t_seconds / CHROMATIC_GLOW_FLOW_PERIOD_SECONDS + t * 0.7) * TAU;
            let flow = 0.75 + 0.25 * phase.sin();
            let width_scale = mix(CHROMATIC_GLOW_BASE_WIDTH_SCALE, 1.0, t);
            let alpha_scale = 1.0 / width_scale.sqrt();
            FanSample {
                y: base_y - t * column_height,
                radius: mix(
                    min_d * CHROMATIC_GLOW_RADIUS_FRACTION,
                    basis * CHROMATIC_GLOW_RADIUS_FRACTION,
                    t,
                ),
                width_scale,
                color,
                alpha: to_fixed3((a * flow * alpha_scale * MINI_CHROMATIC_GLOW_GAIN).min(1.0)),
            }
        })
        .collect()
}

/// The fan step showing at `t_seconds` (nearest step, looping every
/// [`CHROMATIC_GLOW_FLOW_PERIOD_SECONDS`]).
pub fn chroma_fan_step(t_seconds: f64) -> u16 {
    if !t_seconds.is_finite() {
        return 0;
    }
    let steps = f64::from(CHROMA_FAN_STEPS);
    let step = (t_seconds / CHROMATIC_GLOW_FLOW_PERIOD_SECONDS * steps).round();
    step.rem_euclid(steps) as u16
}

/// The flow time fan step `step` is baked at.
pub fn chroma_fan_step_seconds(step: u16) -> f64 {
    f64::from(step % CHROMA_FAN_STEPS) * CHROMATIC_GLOW_FLOW_PERIOD_SECONDS
        / f64::from(CHROMA_FAN_STEPS)
}

/// One entry of `GLOW_SPARK_SCHEDULE`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlowSpark {
    pub spawn_time: f64,
    pub lifetime: f64,
    /// `-1..1`, times the jitter range.
    pub offset_t: f64,
    pub peak_intensity: f64,
    pub size_jitter: f64,
}

/// `GLOW_SPARK_SCHEDULE`: one period of seeded sparks, sorted by spawn time.
pub fn glow_spark_schedule() -> &'static [GlowSpark] {
    static SCHEDULE: OnceLock<Vec<GlowSpark>> = OnceLock::new();
    SCHEDULE.get_or_init(|| {
        let mut random = Mulberry32::new(GLOW_SPARK_SEED);
        let mut t = 0.0;
        (0..GLOW_SPARK_SCHEDULE_ENTRIES)
            .map(|_| {
                t += GLOW_SPARK_SPAWN_INTERVAL_SECONDS * (0.5 + random.next_f64());
                let lifetime = GLOW_SPARK_LIFETIME_SECONDS
                    * (0.8 + random.next_f64() * GLOW_SPARK_LIFETIME_JITTER);
                let offset_t = (random.next_f64() - 0.5) * 2.0;
                let peak_intensity = GLOW_SPARK_MAX_INTENSITY * (0.6 + random.next_f64() * 0.4);
                let size_jitter = 0.75 + random.next_f64() * 0.5;
                GlowSpark {
                    spawn_time: t,
                    lifetime,
                    offset_t,
                    peak_intensity,
                    size_jitter,
                }
            })
            .collect()
    })
}

/// `GLOW_SPARK_SCHEDULE_SPAN_SECONDS`: the schedule's period.
pub fn glow_spark_schedule_span_seconds() -> f64 {
    let schedule = glow_spark_schedule();
    schedule[schedule.len() - 1].spawn_time + GLOW_SPARK_SPAWN_INTERVAL_SECONDS
}

/// `activeGlowSparks`: the sparks alive at `t_seconds` with their ages,
/// newest first, [`GLOW_SPARK_MAX_ALIVE`] at most, the previous period's
/// tail included (also in the first period, as the JS does).
pub fn active_glow_sparks(t_seconds: f64) -> Vec<(GlowSpark, f64)> {
    let schedule = glow_spark_schedule();
    let period = glow_spark_schedule_span_seconds();
    let period_index = (t_seconds / period).floor();
    let local_time = t_seconds - period_index * period;
    let mut active = Vec::with_capacity(GLOW_SPARK_MAX_ALIVE);
    let last_spawned = schedule.partition_point(|spark| spark.spawn_time <= local_time);
    for spark in schedule[..last_spawned].iter().rev() {
        if active.len() >= GLOW_SPARK_MAX_ALIVE {
            break;
        }
        let age = local_time - spark.spawn_time;
        if age >= GLOW_SPARK_MAX_LIFETIME_SECONDS {
            break;
        }
        if age < spark.lifetime {
            active.push((*spark, age));
        }
    }
    for spark in schedule.iter().rev() {
        if active.len() >= GLOW_SPARK_MAX_ALIVE {
            break;
        }
        let age = local_time + period - spark.spawn_time;
        if age >= GLOW_SPARK_MAX_LIFETIME_SECONDS {
            break;
        }
        if age < spark.lifetime {
            active.push((*spark, age));
        }
    }
    active
}

/// `glowSparkEnvelope`: a quick rise, then a slow fade.
pub fn glow_spark_envelope(age_fraction: f64) -> f64 {
    const RISE_END: f64 = 0.15;
    if age_fraction < RISE_END {
        smoothstep(0.0, RISE_END, age_fraction)
    } else {
        1.0 - smoothstep(RISE_END, 1.0, age_fraction)
    }
}

/// `chromaticGlowColorAt`: the colour (rounded) and alpha
/// (`CHROMATIC_GLOW_INTENSITY` applied) at `t` up the column.
pub fn chromatic_glow_color_at(t: f64) -> (Rgb, f64) {
    let stops =
        CHROMATIC_GLOW_COLORS.map(|(color, a)| (color, (a * CHROMATIC_GLOW_INTENSITY).min(1.0)));
    let scaled = clamp01(t) * (stops.len() - 1) as f64;
    let index = (scaled.floor() as usize).min(stops.len() - 2);
    let local = scaled - index as f64;
    let ((from, from_a), (to, to_a)) = (stops[index], stops[index + 1]);
    let channel = |a: u8, b: u8| {
        let (a, b) = (f64::from(a), f64::from(b));
        // JS `Math.round` (half up); the values are never negative.
        (a + (b - a) * local).round() as u8
    };
    (
        Rgb::new(
            channel(from.r, to.r),
            channel(from.g, to.g),
            channel(from.b, to.b),
        ),
        from_a + (to_a - from_a) * local,
    )
}

/// `miniSceneBasis`.
fn mini_scene_basis(width: f64, height: f64) -> f64 {
    let room = width.min(height) * MINI_RING_RADIUS_FRACTION;
    SCENE_BASIS_MIN_PX.max(room / DISC_BORDER_OUTER_RADIUS_FRACTION)
}

/// `x.toFixed(3)` read back as a number.
fn to_fixed3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

fn pixels(length: f64) -> u16 {
    length.round().clamp(0.0, f64::from(u16::MAX)) as u16
}

fn spark_ray_width_step(ratio: f64) -> i16 {
    (ratio.ln() / SPARK_RAY_WIDTH_STEP.ln())
        .round()
        .clamp(-200.0, 200.0) as i16
}

fn bake_fan(step: u16, width_px: u16, height_px: u16) -> Bitmap {
    let (width, height) = (f64::from(width_px), f64::from(height_px));
    let min_d = width.min(height);
    if min_d < 1.0 {
        return Bitmap::default();
    }
    let side = (min_d.round() as u32).clamp(1, CHROMA_FAN_MAX_SIDE);
    let scale = min_d / f64::from(side);
    let (cx, cy) = (width / 2.0, height / 2.0);
    let (left, top) = (cx - min_d / 2.0, cy - min_d / 2.0);
    let samples = chroma_fan_samples(width, height, chroma_fan_step_seconds(step));
    let mut rgba = Vec::with_capacity(4 * side as usize * side as usize);
    let mut layers = Vec::with_capacity(samples.len());
    for py in 0..side {
        let y = top + (f64::from(py) + 0.5) * scale;
        let rows: Vec<&FanSample> = samples
            .iter()
            .filter(|sample| (y - sample.y).abs() < sample.radius)
            .collect();
        let fallback = samples
            .iter()
            .min_by(|a, b| (y - a.y).abs().total_cmp(&(y - b.y).abs()))
            .map_or(Rgb::new(0, 0, 0), |sample| sample.color);
        for px in 0..side {
            let x = left + (f64::from(px) + 0.5) * scale;
            let fade = edge_fade((x - cx).hypot(y - cy), min_d);
            layers.clear();
            if fade > 0.0 {
                for sample in &rows {
                    let dx = (x - cx) / sample.width_scale;
                    let dy = y - sample.y;
                    let d = (dx * dx + dy * dy).sqrt() / sample.radius;
                    if d < 1.0 {
                        layers.push((sample.color, sample.alpha * (1.0 - d)));
                    }
                }
            }
            let mut pixel = add_light(&layers, [0.0; 3], 0.0, fallback);
            // `applyMiniEdgeFade`: `destination-in` scales the alpha.
            pixel[3] = (f64::from(pixel[3]) * fade).round() as u8;
            rgba.extend_from_slice(&pixel);
        }
    }
    Bitmap {
        width: side,
        height: side,
        rgba,
    }
}

fn bake_rays(color: Rgb, width_step: i16) -> Bitmap {
    let width = SPARK_RAY_WIDTH_STEP.powi(i32::from(width_step));
    let grid = Grid::new(RADIAL_BAKE_SIDE, 1.0 + width / 2.0);
    let ends = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)];
    Bitmap::square(RADIAL_BAKE_SIDE, color, |px, py| {
        let (x, y) = grid.centre_of(px, py);
        // The rays share one colour, so alpha-over is the union of alphas.
        let clear = ends.iter().fold(1.0, |clear, &end| {
            let distance = distance_sq_to_segment((x, y), (0.0, 0.0), end).sqrt();
            let along = clamp01(x * end.0 + y * end.1);
            clear * (1.0 - grid.stroke_coverage(distance, width) * (1.0 - along))
        });
        1.0 - clear
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::kit::frame::{Op, Point};

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    fn frame(width: f32, height: f32, t: f64) -> Vec<Op<LightImage>> {
        let mut builder = FrameBuilder::new(width, height, 1.0);
        draw(&mut builder, t, |image| image);
        builder.finish().ops
    }

    fn alpha(bitmap: &Bitmap, x: u32, y: u32) -> u8 {
        bitmap.pixel(x, y)[3]
    }

    #[test]
    fn the_spark_schedule_matches_the_js_table() {
        close(GLOW_SPARK_SPAWN_INTERVAL_SECONDS, 1.64375);
        close(GLOW_SPARK_LIFETIME_SECONDS, 11.835);
        close(GLOW_SPARK_MAX_LIFETIME_SECONDS, 14.202000000000004);
        let schedule = glow_spark_schedule();
        assert_eq!(schedule.len(), 512);
        assert_eq!(
            schedule[0],
            GlowSpark {
                spawn_time: 1.4280892905357179,
                lifetime: 10.635451246352403,
                offset_t: -0.3587089846841991,
                peak_intensity: 0.7070314528793097,
                size_jitter: 0.9658639521803707,
            }
        );
        assert_eq!(
            schedule[1],
            GlowSpark {
                spawn_time: 2.8080891436708044,
                lifetime: 13.77433250062354,
                offset_t: -0.49789186054840684,
                peak_intensity: 0.6612124708294869,
                size_jitter: 1.1060375812230632,
            }
        );
        assert_eq!(
            schedule[511],
            GlowSpark {
                spawn_time: 853.1449937079287,
                lifetime: 10.165501408075915,
                offset_t: -0.08705343399196863,
                peak_intensity: 0.6912539827078581,
                size_jitter: 1.1023040801519528,
            }
        );
        assert_eq!(glow_spark_schedule_span_seconds(), 854.7887437079287);
    }

    #[test]
    fn active_sparks_match_the_js_including_the_previous_period_tail() {
        let ids = |t: f64| -> Vec<(usize, f64)> {
            let schedule = glow_spark_schedule();
            active_glow_sparks(t)
                .into_iter()
                .map(|(spark, age)| {
                    let index = schedule.iter().position(|s| *s == spark).unwrap();
                    (index, age)
                })
                .collect()
        };
        assert_eq!(
            ids(10.0),
            [
                (6, 1.0294716141041125),
                (5, 2.8076158506111817),
                (4, 3.8880715832754493),
                (3, 4.911958358333504),
                (2, 6.0127824846946165),
                (1, 7.191910856329196),
                (0, 8.571910709464282),
                (510, 13.000523564174273),
            ]
        );
        assert_eq!(
            ids(1000.25),
            [
                (89, 0.922703482912425),
                (88, 2.375475937355475),
                (87, 4.564617687077089),
                (86, 6.052211950344315),
                (85, 7.35406192070991),
                (84, 9.173383258261708),
                (83, 11.485743073129953),
            ]
        );
        let wrapped = ids(glow_spark_schedule_span_seconds() + 0.5);
        assert_eq!(wrapped[0], (511, 2.1437499999999545));
        assert_eq!(wrapped.len(), 6);
        close(glow_spark_envelope(0.1), 0.7407407407407408);
        close(glow_spark_envelope(0.5), 0.6309790352127009);
    }

    #[test]
    fn fan_samples_match_the_js_gradients() {
        let samples = chroma_fan_samples(288.0, 288.0, 10.0);
        assert_eq!(samples.len(), 16);
        let expect = |i: usize, y: f64, radius: f64, scale: f64, color: Rgb, alpha: f64| {
            let s = samples[i];
            close(s.y, y);
            close(s.radius, radius);
            close(s.width_scale, scale);
            assert_eq!(s.color, color);
            close(s.alpha, alpha);
        };
        expect(0, 288.0, 21.6, 7.0, Rgb::new(255, 150, 120), 0.303);
        expect(
            7,
            235.98448484848484,
            16.61090909090909,
            4.2,
            Rgb::new(209, 228, 140),
            0.312,
        );
        expect(
            15,
            176.5381818181818,
            10.909090909090908,
            1.0,
            Rgb::new(120, 200, 255),
            0.228,
        );
        let (color, a) = chromatic_glow_color_at(0.5);
        assert_eq!(color, Rgb::new(198, 233, 145));
        close(a, 0.187);
        // A column shorter than a pixel keeps one sample, at the tip.
        let flat = chroma_fan_samples(4.0, 4.0, 0.0);
        assert_eq!(flat.len(), 1);
        close(flat[0].width_scale, 1.0);
    }

    #[test]
    fn fan_steps_loop_with_the_flow() {
        assert_eq!(chroma_fan_step(0.0), 0);
        assert_eq!(chroma_fan_step(10.0), 10);
        assert_eq!(chroma_fan_step(8.98), 0);
        assert_eq!(chroma_fan_step(-0.1), 89);
        close(chroma_fan_step_seconds(10), 1.0);
        close(chroma_fan_step_seconds(100), 1.0);
    }

    #[test]
    fn the_frame_stamps_the_fan_then_the_sparks_seen_inside_the_fade() {
        let ops = frame(288.0, 288.0, 10.0);
        assert_eq!(
            ops[0],
            Op::Stamp {
                image: LightImage::Fan {
                    step: 10,
                    width_px: 288,
                    height_px: 288
                },
                centre: Point { x: 144.0, y: 144.0 },
                half_size: 144.0,
                alpha: 1.0,
            }
        );
        // JS: 8 sparks; the newest (y 285.3) lies past the edge fade.
        let stamps: Vec<_> = ops[1..]
            .iter()
            .map(|op| match op {
                Op::Stamp {
                    image,
                    centre,
                    half_size,
                    alpha,
                } => (*image, *centre, *half_size, *alpha),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(stamps.len(), 14);
        let (image, centre, half_size, alpha) = stamps[0];
        assert_eq!(image, LightImage::SparkCore(GLOW_SPARK_COLOR));
        assert!((centre.x - 149.586_55).abs() < 1e-3, "{centre:?}");
        assert!((centre.y - 260.408_04).abs() < 1e-3, "{centre:?}");
        assert!((half_size - 1.957_963_5).abs() < 1e-5);
        // `(0.95 * 0.46879371033122735).toFixed(3)`, no fade at 116.5 px.
        assert!((alpha - 0.445).abs() < 1e-6, "{alpha}");
        let (image, _, half_size, _) = stamps[1];
        // Ray width 1 px over 3.916 px rays: ratio 0.2554, step 1.1^-14.
        assert_eq!(
            image,
            LightImage::SparkRays {
                color: GLOW_SPARK_COLOR,
                width_step: -14,
            }
        );
        let ratio = 1.1_f64.powi(-14);
        assert!((f64::from(half_size) - 3.915_927 * (1.0 + ratio / 2.0)).abs() < 1e-4);
    }

    #[test]
    fn draw_spark_follows_the_js_arguments() {
        let mut builder = FrameBuilder::new(288.0, 288.0, 1.0);
        let flare = Spark {
            x: 144.0,
            y: 112.0,
            size: 2.6,
            intensity: 0.5,
            color: Rgb::new(255, 255, 255),
            alpha: 0.95,
            ray_length: Some(10.9),
        };
        draw_spark(&mut builder, &flare, |image| image);
        draw_spark(
            &mut builder,
            &Spark {
                intensity: 0.0,
                ..flare
            },
            |image| image,
        );
        let ops = builder.finish().ops;
        assert_eq!(ops.len(), 2, "a spark of no intensity draws nothing");
        let Op::Stamp {
            image,
            half_size,
            alpha,
            ..
        } = ops[0]
        else {
            panic!("{:?}", ops[0]);
        };
        assert_eq!(image, LightImage::SparkCore(Rgb::new(255, 255, 255)));
        assert_eq!(half_size, 2.6);
        assert!((alpha - 0.475).abs() < 1e-6);
        let Op::Stamp {
            image, half_size, ..
        } = ops[1]
        else {
            panic!("{:?}", ops[1]);
        };
        // Width max(1, 0.312) over 10.9: ratio 0.0917, step 1.1^-25.
        let LightImage::SparkRays { width_step, .. } = image else {
            panic!("{image:?}");
        };
        assert_eq!(width_step, -25);
        let ratio = 1.1_f64.powi(-25);
        assert!((f64::from(half_size) - 10.9 * (1.0 + ratio / 2.0)).abs() < 1e-4);
    }

    #[test]
    fn the_spark_images_fade_out_from_the_centre() {
        let core = bake(&LightImage::SparkCore(GLOW_SPARK_COLOR));
        let mid = RADIAL_BAKE_SIDE / 2;
        assert!(alpha(&core, mid, mid) >= 253);
        assert!(alpha(&core, 0, mid) <= 1);
        assert_eq!(alpha(&core, 0, 0), 0);
        assert_eq!(core.pixel(mid, mid)[..3], [255, 250, 235]);

        let rays = bake(&LightImage::SparkRays {
            color: GLOW_SPARK_COLOR,
            width_step: -14,
        });
        assert_eq!((rays.width, rays.height), (256, 256));
        let along = |x: u32| alpha(&rays, x, mid);
        assert!(along(mid) >= 250);
        assert!(along(mid + 30) > along(mid + 80));
        assert!(along(mid + 80) > 0);
        assert_eq!(alpha(&rays, mid + 40, mid + 40), 0, "nothing between rays");
        assert_eq!(alpha(&rays, mid, 0), 0, "the ray ends at the rim");
        assert_eq!(along(mid - 40), along(mid + 39), "the rays are symmetric");
    }

    #[test]
    fn the_fan_adds_its_samples_and_folds_in_the_edge_fade() {
        let bake_at = |step| {
            bake(&LightImage::Fan {
                step,
                width_px: 288,
                height_px: 288,
            })
        };
        let fan = bake_at(10);
        assert_eq!((fan.width, fan.height), (288, 288));
        // Corners lie past the fade; above the Earth there is no fan.
        assert_eq!(alpha(&fan, 0, 287), 0);
        assert_eq!(alpha(&fan, 144, 60), 0);
        // Where the column overlaps itself, the light adds up past any
        // single sample's peak (at most 0.312).
        let column = alpha(&fan, 144, 220);
        assert!(f64::from(column) > 0.5 * 255.0, "{column}");
        let [r, g, b, _] = fan.pixel(144, 180);
        assert!(b > r, "the tip is blue: {r} {g} {b}");
        // The flow moves, and loops with its period.
        assert_ne!(fan, bake_at(55));
        assert_eq!(fan, bake_at(10 + CHROMA_FAN_STEPS));
        // A frame of no area has no fan.
        let empty = bake(&LightImage::Fan {
            step: 0,
            width_px: 0,
            height_px: 288,
        });
        assert_eq!((empty.width, empty.height), (0, 0));
        assert!(frame(0.0, 288.0, 1.0).is_empty());
    }
}
