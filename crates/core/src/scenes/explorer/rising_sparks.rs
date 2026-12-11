//! The Explorer's rising star sparks (`rising-sparks.js`, the mini path of
//! `drawRisingSparks`): 360 slots, each respawning a seeded spark that rises
//! from the lower part of the frame on a slight incline, bends to straight
//! up and fades out. Stateless: every spark is derived from (slot, time).
//!
//! The JS draws a young spark as six tapered strokes plus a small head, and
//! a mature one (older than [`RISING_SPARK_TRAIL_SECONDS`]) as two rotated
//! sprites cut from an atlas baked with the same strokes. GPUI cannot rotate
//! images, so a mature spark is drawn here as that sprite's geometry: each
//! trail half's chord split into three strokes, plus the head at its end.
//! Stroke widths are grouped into [`RISING_SPARK_WIDTH_STEP`] batches
//! (nearest step, so at most half a step off), and JS `lighter` becomes
//! plain alpha-over.

use std::sync::OnceLock;

use crate::scenes::kit::edge_fade::MINI_EDGE_FADE_OUTER;
use crate::scenes::kit::frame::{FrameBuilder, LineCap, Rgb, SceneLine, ScenePoint};
use crate::scenes::kit::math::{Mulberry32, clamp01, mix, smoothstep};

pub const RISING_SPARK_COUNT: usize = 360;
pub const RISING_SPARK_SEED: u32 = 0x51a7c0de;
/// Sparks are born between this and the bottom edge.
pub const RISING_SPARK_SPAWN_TOP_FRACTION: f64 = 0.55;
pub const RISING_SPARK_LIFETIME_MIN_SECONDS: f64 = 1.8;
pub const RISING_SPARK_LIFETIME_MAX_SECONDS: f64 = 3.4;
/// Dead time before a slot respawns, fraction of lifetime.
pub const RISING_SPARK_REST_FRACTION: f64 = 0.12;
/// Fractions of H per second.
pub const RISING_SPARK_SPEED_MIN: f64 = 0.18;
pub const RISING_SPARK_SPEED_MAX: f64 = 0.34;
/// dx/dy incline at the centre of the frame.
pub const RISING_SPARK_TILT_BASE: f64 = 0.15;
/// Extra dx/dy incline added at the left/right edges.
pub const RISING_SPARK_TILT_EDGE: f64 = 0.55;
pub const RISING_SPARK_BEND_START: f64 = 0.25;
pub const RISING_SPARK_BEND_END: f64 = 0.70;
/// How far back in time the streak tail reaches.
pub const RISING_SPARK_TRAIL_SECONDS: f64 = 0.22;
/// CSS px.
pub const RISING_SPARK_WIDTH: f64 = 1.1;
/// CSS px; the full variant's head (the mini uses
/// [`RISING_SPARK_MINI_HEAD_RADIUS`]).
pub const RISING_SPARK_HEAD_RADIUS: f64 = 1.3;
/// `RISING_SPARK_COLOR = '220, 245, 255'`: the streak colour.
pub const RISING_SPARK_COLOR: Rgb = Rgb::new(220, 245, 255);
/// The head's `rgba(255, 255, 255, a)`.
pub const RISING_SPARK_HEAD_COLOR: Rgb = Rgb::new(255, 255, 255);
pub const RISING_SPARK_TRAIL_SAMPLES: usize = 6;
/// Past the outer fade radius by this much, a spark is culled.
pub const RISING_SPARK_CULL_MARGIN_PX: f64 = 3.0;
/// CSS px: the mini head radius (atlas bake and young sparks).
pub const RISING_SPARK_MINI_HEAD_RADIUS: f64 = 0.55;
/// Mature mini sparks take their size from buckets `MIN + k * STEP`.
pub const RISING_SPARK_SPRITE_SIZE_MIN: f64 = 0.6;
pub const RISING_SPARK_SPRITE_SIZE_MAX: f64 = 1.4;
pub const RISING_SPARK_SPRITE_SIZE_STEP: f64 = 0.1;
/// Native only: stroke widths are batched to the nearest multiple of this
/// (one width per `Op::Segments`), so a stroke is at most 0.125 px off.
pub const RISING_SPARK_WIDTH_STEP: f64 = 0.25;

/// One slot's fixed schedule (`RISING_SPARK_SLOT_*`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RisingSparkSlot {
    pub lifetime: f64,
    pub period: f64,
    /// Stagger, so slots never pulse together.
    pub offset: f64,
}

/// One slot's spark at a moment (`risingSparkAt`'s object).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RisingSpark {
    pub index: usize,
    pub cycle: f64,
    pub age: f64,
    pub lifetime: f64,
    pub period: f64,
    pub x0: f64,
    pub y0: f64,
    pub speed: f64,
    pub tilt: f64,
    pub bend_start: f64,
    pub bend_end: f64,
    pub size: f64,
    pub brightness: f64,
}

/// A spark `drawRisingSparks` draws (alive, bright enough, not culled).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VisibleSpark {
    pub index: usize,
    /// `risingSparkEnvelope(age / lifetime) * brightness`.
    pub alpha: f64,
    pub size: f64,
    /// Older than the trail: the JS draws it as two sprites.
    pub mature: bool,
    /// The trail samples, tail first, head last (frame pixels).
    pub trail: [ScenePoint; RISING_SPARK_TRAIL_SAMPLES + 1],
}

/// `risingSparkRandom`: the generator for `(index, cycle)`; cycle `-1` is
/// the slot's schedule.
pub fn rising_spark_random(index: usize, cycle: i64) -> Mulberry32 {
    // `Math.imul` takes ToInt32 of each operand: wrapping u32 arithmetic.
    let index_hash = (index as u32).wrapping_add(1).wrapping_mul(0x9e37_79b1);
    let cycle_hash = (cycle.wrapping_add(1) as u32).wrapping_mul(0x85eb_ca6b);
    Mulberry32::new(RISING_SPARK_SEED ^ index_hash ^ cycle_hash)
}

fn slots() -> &'static [RisingSparkSlot] {
    static SLOTS: OnceLock<Vec<RisingSparkSlot>> = OnceLock::new();
    SLOTS.get_or_init(|| {
        (0..RISING_SPARK_COUNT)
            .map(|i| {
                let mut random = rising_spark_random(i, -1);
                let lifetime = mix(
                    RISING_SPARK_LIFETIME_MIN_SECONDS,
                    RISING_SPARK_LIFETIME_MAX_SECONDS,
                    random.next_f64(),
                );
                let period = lifetime * (1.0 + RISING_SPARK_REST_FRACTION);
                let offset = random.next_f64() * period;
                RisingSparkSlot {
                    lifetime,
                    period,
                    offset,
                }
            })
            .collect()
    })
}

/// Slot `index`'s schedule. Panics past [`RISING_SPARK_COUNT`].
pub fn rising_spark_slot(index: usize) -> RisingSparkSlot {
    slots()[index]
}

/// `risingSparkAt`: slot `index`'s spark at `time_seconds`. Panics past
/// [`RISING_SPARK_COUNT`].
pub fn rising_spark_at(index: usize, time_seconds: f64) -> RisingSpark {
    let slot = slots()[index];
    let local_time = time_seconds + slot.offset;
    let cycle = (local_time / slot.period).floor();
    let age = local_time - cycle * slot.period;
    let mut random = rising_spark_random(index, cycle as i64);
    let x0 = random.next_f64();
    let y0 = mix(RISING_SPARK_SPAWN_TOP_FRACTION, 1.02, random.next_f64());
    // -1 at the right edge, +1 at the left edge; `Math.sign(offCenter || 1)`.
    let off_center = (0.5 - x0) * 2.0;
    let sign = if off_center == 0.0 {
        1.0
    } else {
        off_center.signum()
    };
    let tilt = sign
        * (RISING_SPARK_TILT_BASE + RISING_SPARK_TILT_EDGE * off_center.abs())
        * mix(0.8, 1.0, random.next_f64());
    let bend_jitter = (random.next_f64() - 0.5) * 0.1;
    let speed = mix(
        RISING_SPARK_SPEED_MIN,
        RISING_SPARK_SPEED_MAX,
        random.next_f64(),
    );
    let size = mix(0.6, 1.4, random.next_f64());
    let brightness = mix(0.45, 1.0, random.next_f64());
    RisingSpark {
        index,
        cycle,
        age,
        lifetime: slot.lifetime,
        period: slot.period,
        x0,
        y0,
        speed,
        tilt,
        bend_start: RISING_SPARK_BEND_START + bend_jitter,
        bend_end: RISING_SPARK_BEND_END + bend_jitter,
        size,
        brightness,
    }
}

/// `risingSparkDrift`: normalized horizontal travel at life fraction `u`.
fn rising_spark_drift(u: f64, a: f64, b: f64) -> f64 {
    let span = b - a;
    let t = clamp01((u - a) / span);
    let eased_away = span * (t * t * t - (t * t * t * t) / 2.0) + (u - b).max(0.0);
    u - eased_away
}

/// `risingSparkPosition`: where `spark` is at `age` in a `width x height`
/// frame.
pub fn rising_spark_position(spark: &RisingSpark, age: f64, width: f64, height: f64) -> ScenePoint {
    let rise = spark.speed * height * age;
    let u = age / spark.lifetime;
    let drift = spark.tilt
        * spark.speed
        * height
        * spark.lifetime
        * rising_spark_drift(u, spark.bend_start, spark.bend_end);
    (spark.x0 * width + drift, spark.y0 * height - rise)
}

/// `risingSparkEnvelope`: fade in over the first tenth, out from 55%.
pub fn rising_spark_envelope(age_fraction: f64) -> f64 {
    smoothstep(0.0, 0.1, age_fraction) * (1.0 - smoothstep(0.55, 1.0, age_fraction))
}

/// `RISING_SPARK_SEGMENT_T[s]`: `s / RISING_SPARK_TRAIL_SAMPLES`.
fn segment_t(s: usize) -> f64 {
    s as f64 / RISING_SPARK_TRAIL_SAMPLES as f64
}

/// `RISING_SPARK_SEGMENT_WIDTH[s]`: `mix(0.4, 1, t)`.
fn segment_width(s: usize) -> f64 {
    mix(0.4, 1.0, segment_t(s))
}

/// `RISING_SPARK_SEGMENT_LAG[s]`: trail seconds `* (1 - t)`.
fn segment_lag(s: usize) -> f64 {
    RISING_SPARK_TRAIL_SECONDS * (1.0 - segment_t(s))
}

/// `risingSparkSegmentOutside`: segment `a-b` stays farther than
/// `sqrt(radius_squared)` from the centre.
fn segment_outside(a: ScenePoint, b: ScenePoint, centre: ScenePoint, radius_squared: f64) -> bool {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared > 0.0 {
        ((centre.0 - a.0) * dx + (centre.1 - a.1) * dy) / length_squared
    } else {
        0.0
    };
    let t = t.clamp(0.0, 1.0);
    let (ex, ey) = (a.0 + t * dx - centre.0, a.1 + t * dy - centre.1);
    ex * ex + ey * ey > radius_squared
}

/// The sparks the mini `drawRisingSparks` draws at `time_seconds` in a
/// `width x height` frame, in slot order: alive, with alpha above 0.01, and
/// not wholly beyond the fade radius plus [`RISING_SPARK_CULL_MARGIN_PX`].
pub fn visible_sparks(width: f64, height: f64, time_seconds: f64) -> Vec<VisibleSpark> {
    let centre = (width / 2.0, height / 2.0);
    let cull_radius = width.min(height) * MINI_EDGE_FADE_OUTER + RISING_SPARK_CULL_MARGIN_PX;
    let radius_squared = cull_radius * cull_radius;
    let mut visible = Vec::new();
    for index in 0..RISING_SPARK_COUNT {
        let spark = rising_spark_at(index, time_seconds);
        if spark.age > spark.lifetime {
            continue;
        }
        let alpha = rising_spark_envelope(spark.age / spark.lifetime) * spark.brightness;
        if alpha <= 0.01 {
            continue;
        }
        let mut trail = [(0.0, 0.0); RISING_SPARK_TRAIL_SAMPLES + 1];
        trail[0] = rising_spark_position(
            &spark,
            (spark.age - RISING_SPARK_TRAIL_SECONDS).max(0.0),
            width,
            height,
        );
        for (s, sample) in trail.iter_mut().enumerate().skip(1) {
            let sample_age = (spark.age - segment_lag(s)).max(0.0);
            *sample = rising_spark_position(&spark, sample_age, width, height);
        }
        if trail
            .windows(2)
            .all(|pair| segment_outside(pair[0], pair[1], centre, radius_squared))
        {
            continue;
        }
        visible.push(VisibleSpark {
            index,
            alpha,
            size: spark.size,
            mature: spark.age >= RISING_SPARK_TRAIL_SECONDS,
            trail,
        });
    }
    visible
}

/// The atlas size bucket a mature spark of `size` is stamped from.
fn sprite_size(size: f64) -> f64 {
    let count = ((RISING_SPARK_SPRITE_SIZE_MAX - RISING_SPARK_SPRITE_SIZE_MIN)
        / RISING_SPARK_SPRITE_SIZE_STEP)
        .round()
        + 1.0;
    // JS `Math.round` (half up) then clamp to the atlas rows.
    let index = ((size - RISING_SPARK_SPRITE_SIZE_MIN) / RISING_SPARK_SPRITE_SIZE_STEP + 0.5)
        .floor()
        .clamp(0.0, count - 1.0);
    RISING_SPARK_SPRITE_SIZE_MIN + index * RISING_SPARK_SPRITE_SIZE_STEP
}

/// Strokes grouped by quantized width, plus the heads.
#[derive(Default)]
struct Batches {
    /// `by_width[k]` holds the strokes `k * RISING_SPARK_WIDTH_STEP` wide.
    by_width: Vec<Vec<SceneLine>>,
    heads: Vec<(ScenePoint, f64, f64)>,
}

impl Batches {
    fn stroke(&mut self, from: ScenePoint, to: ScenePoint, width: f64, alpha: f64) {
        // Canvas prunes zero-length segments (no cap dot).
        if from == to {
            return;
        }
        let step = ((width / RISING_SPARK_WIDTH_STEP).round() as usize).max(1);
        if self.by_width.len() <= step {
            self.by_width.resize_with(step + 1, Vec::new);
        }
        self.by_width[step].push(SceneLine { from, to, alpha });
    }
}

fn lerp(a: ScenePoint, b: ScenePoint, t: f64) -> ScenePoint {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

/// The mini `drawRisingSparks` at `t_seconds` (linear scene seconds): one
/// `Op::Segments` per quantized stroke width, thinnest first, then one
/// `Op::Circles` of heads. The builder applies the edge fade; the frame
/// takes no zoom (the Explorer mini draws unzoomed).
pub fn draw<I>(builder: &mut FrameBuilder<I>, t_seconds: f64) {
    let mut batches = Batches::default();
    for spark in visible_sparks(builder.width(), builder.height(), t_seconds) {
        let trail = &spark.trail;
        let head = trail[RISING_SPARK_TRAIL_SAMPLES];
        if spark.mature {
            // The two atlas sprites: each half's chord (samples 0-3, 3-6)
            // split in thirds, segment `s` at `T[s]` alpha and `WIDTH[s]`
            // width of the size bucket; the head at the second chord's end.
            let size = sprite_size(spark.size);
            let spark_width = RISING_SPARK_WIDTH * size;
            for half in 0..2 {
                let (a, b) = (trail[half * 3], trail[half * 3 + 3]);
                for k in 1..=3 {
                    let s = half * 3 + k;
                    batches.stroke(
                        lerp(a, b, (k - 1) as f64 / 3.0),
                        lerp(a, b, k as f64 / 3.0),
                        spark_width * segment_width(s),
                        spark.alpha * segment_t(s),
                    );
                }
            }
            batches.heads.push((
                trail[RISING_SPARK_TRAIL_SAMPLES],
                RISING_SPARK_MINI_HEAD_RADIUS * size,
                spark.alpha,
            ));
            continue;
        }
        let spark_width = RISING_SPARK_WIDTH * spark.size;
        for s in 1..=RISING_SPARK_TRAIL_SAMPLES {
            batches.stroke(
                trail[s - 1],
                trail[s],
                spark_width * segment_width(s),
                spark.alpha * segment_t(s),
            );
        }
        batches.heads.push((
            head,
            RISING_SPARK_MINI_HEAD_RADIUS * spark.size,
            spark.alpha,
        ));
    }
    for (step, lines) in batches.by_width.iter().enumerate() {
        if !lines.is_empty() {
            let width = step as f64 * RISING_SPARK_WIDTH_STEP;
            builder.segments(RISING_SPARK_COLOR, width, LineCap::Round, lines);
        }
    }
    builder.circles(RISING_SPARK_HEAD_COLOR, &batches.heads);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::kit::frame::Op;

    type Builder = FrameBuilder<()>;

    // Every literal below was printed by the JS (`rising-sparks.js` with
    // `config.js` and `math.js` under node, mini, W = H = 288, DPR 1).

    #[test]
    fn slot_schedules_match_the_js() {
        let cases = [
            (0, 3.185619285702705, 3.56789359998703, 0.8236825184374701),
            (1, 2.5635157987475394, 2.871137694597244, 1.4557687536549164),
            (359, 2.91803375557065, 3.268197806239128, 0.9352949949672222),
        ];
        for (index, lifetime, period, offset) in cases {
            assert_eq!(
                rising_spark_slot(index),
                RisingSparkSlot {
                    lifetime,
                    period,
                    offset
                }
            );
        }
    }

    #[test]
    fn sparks_match_the_js_bit_for_bit() {
        #[rustfmt::skip]
        let cases = [
            (0, 0.0, 0.0, 0.8236825184374701, 0.41399001562967896, 0.9905079254461453, 0.21030657950788736,
             0.21670031093078562, 0.22858183765783907, 0.678581837657839, 0.6123343802988529, 0.9191941148834304,
             (130.0347172930141, 235.37723684921815), 1.0),
            (17, 12.345, 4.0, 1.3188300914759203, 0.2203445651102811, 0.7231570582278073, 0.306056458465755,
             0.37399428018381536, 0.2940697617130354, 0.7440697617130354, 1.1927063520997763, 0.7958618501201272,
             (103.22058079481474, 92.02193024043437), 1.0),
            (359, 100.0, 30.0, 2.8893608077933806, 0.894218661589548, 0.8904716852633283, 0.24927768733352423,
             -0.5563196291268411, 0.212758948514238, 0.662758948514238, 1.3518752180039881, 0.8477159814210609,
             (206.51671692052514, 49.022929504647664), 0.001409586417578601),
            (200, 1000.5, 289.0, 2.186807925259359, 0.3441355323884636, 0.6923897176561877, 0.2016930963099003,
             0.2887465497391574, 0.2783489326480776, 0.7283489326480775, 0.7832791596651076, 0.8380243427702226,
             (125.23105191494098, 72.3817889785724), 0.7205278978679321),
        ];
        for (
            index,
            t,
            cycle,
            age,
            x0,
            y0,
            speed,
            tilt,
            bend_start,
            bend_end,
            size,
            brightness,
            position,
            envelope,
        ) in cases
        {
            let spark = rising_spark_at(index, t);
            let slot = rising_spark_slot(index);
            assert_eq!(
                spark,
                RisingSpark {
                    index,
                    cycle,
                    age,
                    lifetime: slot.lifetime,
                    period: slot.period,
                    x0,
                    y0,
                    speed,
                    tilt,
                    bend_start,
                    bend_end,
                    size,
                    brightness,
                }
            );
            assert_eq!(
                rising_spark_position(&spark, spark.age, 288.0, 288.0),
                position
            );
            assert_eq!(rising_spark_envelope(spark.age / spark.lifetime), envelope);
        }
    }

    #[test]
    fn the_drawn_sparks_match_the_js_draw_calls() {
        // t = 5: 550 sprite stamps (275 mature) and 14 young heads; t =
        // 12.345: 516 stamps and 22 heads.
        for (t, mature, young) in [(5.0, 275, 14), (12.345, 258, 22)] {
            let visible = visible_sparks(288.0, 288.0, t);
            assert_eq!(visible.iter().filter(|s| s.mature).count(), mature);
            assert_eq!(visible.iter().filter(|s| !s.mature).count(), young);
        }
        let visible = visible_sparks(288.0, 288.0, 5.0);
        // The first young head's `arc` and the first sprite's translation
        // (the midpoint of its first trail half).
        let young = visible.iter().find(|s| !s.mature).unwrap();
        assert_eq!(young.trail[6], (219.33558942886813, 154.47631560271034));
        assert_eq!(
            RISING_SPARK_MINI_HEAD_RADIUS * young.size,
            0.5920425940677524
        );
        let mature = visible.iter().find(|s| s.mature).unwrap();
        let (a, b) = (mature.trail[0], mature.trail[3]);
        let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        assert_eq!(mid, (138.3379788018011, -0.11203689174953979));
    }

    #[test]
    fn a_frame_batches_strokes_by_width_then_draws_the_heads() {
        let mut builder = Builder::new(288.0, 288.0, 1.0);
        draw(&mut builder, 5.0);
        let frame = builder.finish();
        let visible = visible_sparks(288.0, 288.0, 5.0);
        let (last, strokes) = frame.ops.split_last().unwrap();
        let Op::Circles { color, circles } = last else {
            panic!("{last:?}");
        };
        assert_eq!(*color, RISING_SPARK_HEAD_COLOR);
        assert!(!circles.is_empty() && circles.len() <= visible.len());
        let max_radius = (RISING_SPARK_MINI_HEAD_RADIUS * 1.4) as f32;
        assert!(circles.iter().all(|c| c.radius <= max_radius + 1e-6));
        let mut previous = 0.0;
        let outer = (288.0 * MINI_EDGE_FADE_OUTER) as f32;
        for op in strokes {
            let Op::Segments {
                color,
                width,
                segments,
            } = op
            else {
                panic!("{op:?}");
            };
            assert_eq!(*color, RISING_SPARK_COLOR);
            let steps = f64::from(*width) / RISING_SPARK_WIDTH_STEP;
            assert!((steps - steps.round()).abs() < 1e-6, "{width}");
            assert!(*width > previous, "thinnest first");
            previous = *width;
            for segment in segments {
                assert!(segment.alpha > 0.0 && segment.alpha <= 1.0);
                for p in [segment.from, segment.to] {
                    let distance = (p.x - 144.0).hypot(p.y - 144.0);
                    assert!(distance <= outer + 1e-3, "faded out: {p:?}");
                }
            }
        }
        // Widest stroke: 1.1 x 1.4 = 1.54 -> 1.5; thinnest 1.1 x 0.6 x 0.5.
        assert!(previous <= 1.5);
        assert!(strokes.len() >= 4);
    }

    #[test]
    fn an_empty_frame_draws_nothing() {
        let mut builder = Builder::new(0.0, 0.0, 1.0);
        draw(&mut builder, 5.0);
        assert!(builder.finish().ops.is_empty());
    }
}
