//! The density core of the nebula WebGL fragment shader
//! (`NEBULA_FRAGMENT_SHADER`, `nebula.js`), which Raphael's and
//! Processing's copies share word for word: the noise ([`hash`],
//! [`noise`], [`fbm`]), the uniforms `renderNebula` sets from the clock
//! ([`Flow::at`]) and the spiral stream `density` ([`Flow::sample`]). Each
//! scene keeps its own colour and alpha (Raphael's gold, Processing's
//! green) and its own mini fade.
//!
//! Math is `f32` like GLSL `highp`; transcendental functions are
//! evaluated in `f64` and rounded, so every platform gets the same bits.
//! The shader normalizes by the short side, so a scene rasterizes the
//! centred square of side `min(W, H)` ([`frag_coord`] for a square buffer).
//!
//! Native only, for speed, with the same bits: [`noise`] reads the
//! [`hash`] of the whole cells round the origin from a table built once,
//! and [`Flow::sample`] splits into what depends on the pixel only
//! ([`Flow::place`], which a scene may keep per bitmap side) and what
//! depends on the clock ([`Flow::sampler`], [`Sampler::sample`]).
//!
//! Also the native refresh: the app needs a new nebula frame every
//! [`MINI_NEBULA_REFRESH_MS`] ([`refresh_step`], [`step_ms`]), at the JS
//! buffer's resolution ([`mini_nebula_side_px`]).

use std::f64::consts::PI;
use std::sync::OnceLock;

/// Whole turns of the flow per loop.
pub const NEBULA_SPEED: f64 = 16.0;
pub const NEBULA_THICKNESS: f64 = 1.5;
pub const NEBULA_SCALE: f64 = 10.0;
pub const NEBULA_INTENSITY: f64 = 0.56;
/// Seconds of one loop.
pub const NEBULA_LOOP_DURATION: f64 = 30.0;
/// The nebula canvas's resolution over the CSS size (`resizeNebula`).
pub const NEBULA_DPR_CAP: f64 = 0.45;
pub const NEBULA_WARP_STRENGTH: f64 = 0.75;
/// Seconds of one drift cycle through the noise.
pub const NEBULA_WARP_PERIOD: f64 = 24.0;

/// Native only: the time after which the nebula repeats exactly, in ms:
/// the rotation turns every `NEBULA_LOOP_DURATION * 5 / NEBULA_SPEED`
/// (9.375 s) and the drift every `NEBULA_WARP_PERIOD` (24 s); 600 s holds
/// 64 and 25 of them.
pub const NEBULA_FULL_LOOP_MS: f64 = 600_000.0;
/// Native only: how often the app needs a new nebula frame, in ms. The
/// field turns 38.4 degrees a second, so a step turns it 3.84 degrees
/// (under 4 px where the gold is strongest, at the 240 px mini); a step
/// divides `NEBULA_FULL_LOOP_MS` exactly, so the steps loop with the
/// nebula and bound the app's image cache.
pub const MINI_NEBULA_REFRESH_MS: f64 = 100.0;
/// Native only: the nebula frames in one loop.
pub const MINI_NEBULA_STEPS: u16 = (NEBULA_FULL_LOOP_MS / MINI_NEBULA_REFRESH_MS) as u16;

/// GLSL `sin`.
pub fn sin(x: f32) -> f32 {
    f64::from(x).sin() as f32
}

/// GLSL `cos`.
pub fn cos(x: f32) -> f32 {
    f64::from(x).cos() as f32
}

/// GLSL `fract`.
pub fn fract(x: f32) -> f32 {
    x - x.floor()
}

/// GLSL `mix`.
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a * (1.0 - t) + b * t
}

/// GLSL `smoothstep`.
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// GLSL `hash`.
pub fn hash(x: f32, y: f32) -> f32 {
    const SCALE: f64 = 43758.5453;
    fract(sin(x * 41.71 + y * 289.13) * SCALE as f32)
}

/// The first whole cell, on both axes, of the [`hash`] table [`noise`]
/// reads its corners from.
const CELL_MIN: i32 = -64;
/// The whole cells per axis of the table: 256 KiB. The nebula's noise
/// reads cells from about -45 to 162 (the third octave of the furthest
/// fields); anything outside is computed directly.
const CELL_SPAN: i32 = 256;

/// [`hash`] of every whole cell `(CELL_MIN + i, CELL_MIN + j)` at `j *
/// CELL_SPAN + i`, built once.
fn cell_table() -> &'static [f32] {
    static TABLE: OnceLock<Box<[f32]>> = OnceLock::new();
    TABLE.get_or_init(|| {
        (0..CELL_SPAN * CELL_SPAN)
            .map(|i| {
                hash(
                    (i % CELL_SPAN + CELL_MIN) as f32,
                    (i / CELL_SPAN + CELL_MIN) as f32,
                )
            })
            .collect()
    })
}

/// The four corners [`noise`] blends for the whole cell `(cell_x,
/// cell_y)` (a `floor`): [`hash`] at the cell, one right, one up and one
/// up-right. From the table when both corners of each axis are in it
/// (`-0.0` reads the `0` cell, whose hash has the same bits), directly
/// otherwise (and for non-finite cells).
fn cell_corners(cell_x: f32, cell_y: f32) -> [f32; 4] {
    let inside = (CELL_MIN as f32)..((CELL_MIN + CELL_SPAN - 1) as f32);
    if inside.contains(&cell_x) && inside.contains(&cell_y) {
        let span = CELL_SPAN as usize;
        let column = (cell_x as i32 - CELL_MIN) as usize;
        let row = (cell_y as i32 - CELL_MIN) as usize;
        let at = row * span + column;
        let table = cell_table();
        return [
            table[at],
            table[at + 1],
            table[at + span],
            table[at + span + 1],
        ];
    }
    [
        hash(cell_x, cell_y),
        hash(cell_x + 1.0, cell_y),
        hash(cell_x, cell_y + 1.0),
        hash(cell_x + 1.0, cell_y + 1.0),
    ]
}

/// GLSL `noise`: value noise with a smoothstep blend.
pub fn noise(x: f32, y: f32) -> f32 {
    let (cell_x, cell_y) = (x.floor(), y.floor());
    let (local_x, local_y) = (fract(x), fract(y));
    let local_x = local_x * local_x * (3.0 - 2.0 * local_x);
    let local_y = local_y * local_y * (3.0 - 2.0 * local_y);
    let [a, b, c, d] = cell_corners(cell_x, cell_y);
    mix(mix(a, b, local_x), mix(c, d, local_x), local_y)
}

/// GLSL `fbm`: three octaves of [`noise`].
pub fn fbm(x: f32, y: f32) -> f32 {
    let (mut x, mut y) = (x, y);
    let mut value = 0.0;
    let mut amplitude = 0.5;
    for _ in 0..3 {
        value += amplitude * noise(x, y);
        x = x * 2.03 + 19.2;
        y = y * 2.03 + 7.4;
        amplitude *= 0.5;
    }
    value
}

/// The uniforms `renderNebula` sets from the clock and the shared tuning,
/// as the `f32` GLSL reads.
#[derive(Clone, Copy, Debug)]
pub struct Flow {
    pub rotation: f32,
    pub drift: f32,
    pub warp: f32,
    pub thickness: f32,
    pub scale: f32,
    pub intensity: f32,
}

impl Flow {
    /// The uniforms at `ms` of scene time.
    pub fn at(ms: f64) -> Self {
        // The loop closes exactly: folding `ms` into it changes nothing
        // but the rounding.
        let ms = if ms.is_finite() {
            ms.rem_euclid(NEBULA_FULL_LOOP_MS)
        } else {
            0.0
        };
        let turns = (ms / 1000.0 / NEBULA_LOOP_DURATION) * (NEBULA_SPEED / 5.0);
        Self {
            rotation: ((turns % 1.0) * PI * 2.0) as f32,
            drift: (((ms / 1000.0 / NEBULA_WARP_PERIOD) % 1.0) * PI * 2.0) as f32,
            warp: NEBULA_WARP_STRENGTH as f32,
            thickness: NEBULA_THICKNESS as f32,
            scale: NEBULA_SCALE as f32,
            intensity: NEBULA_INTENSITY as f32,
        }
    }

    /// `main()` up to `density`, at `gl_FragCoord` `(frag_x, frag_y)` of a
    /// square buffer `resolution` pixels wide: [`Sampler::sample`] of
    /// [`Flow::place`].
    pub fn sample(&self, frag_x: f32, frag_y: f32, resolution: f32) -> Sample {
        self.sampler()
            .sample(&self.place(frag_x, frag_y, resolution))
    }

    /// The part of [`Flow::sample`] at `gl_FragCoord` `(frag_x, frag_y)`
    /// of a square buffer `resolution` pixels wide that does not depend
    /// on the clock (only on the pixel and `scale`).
    pub fn place(&self, frag_x: f32, frag_y: f32, resolution: f32) -> Place {
        let (dx, dy) = (2.0 * frag_x - resolution, 2.0 * frag_y - resolution);
        let px = dx / resolution / self.scale;
        let py = dy / resolution / self.scale;
        let radius = f64::from(px).hypot(f64::from(py)) as f32;
        Place {
            radius,
            atan: f64::from(py).atan2(f64::from(px)) as f32,
            radial_log: f64::from(radius + 0.12).ln() as f32,
            screen_radius: radius * self.scale,
        }
    }

    /// The rest of [`Flow::sample`], with what depends on the clock only
    /// computed once.
    pub fn sampler(&self) -> Sampler {
        Sampler {
            flow: *self,
            drift: (cos(self.drift) * 3.0, sin(self.drift) * 3.0),
        }
    }
}

/// What [`Flow::sample`] computes from the pixel alone ([`Flow::place`]),
/// in the flow's `scale`.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    /// `radius`: `length(p)`.
    pub radius: f32,
    /// `atan(p.y, p.x)`, before the rotation.
    pub atan: f32,
    /// `radialLog`.
    pub radial_log: f32,
    /// `screenRadius`.
    pub screen_radius: f32,
}

/// A [`Flow`] with its `drift` offset computed ([`Flow::sampler`]).
#[derive(Clone, Copy, Debug)]
pub struct Sampler {
    flow: Flow,
    drift: (f32, f32),
}

impl Sampler {
    /// The flow's `intensity` (`u_intensity`).
    pub fn intensity(&self) -> f32 {
        self.flow.intensity
    }

    /// [`Flow::sample`] at a [`Place`] of the same flow's `scale`.
    pub fn sample(&self, place: &Place) -> Sample {
        let flow = &self.flow;
        let Place {
            radius,
            atan,
            radial_log,
            screen_radius,
        } = *place;
        let angle = atan - flow.rotation;
        let circular = (cos(angle), sin(angle));
        let drift = self.drift;
        let at = Sample {
            density: 0.0,
            screen_radius: 0.0,
            warp: 0.0,
            circular,
            radial_log,
            drift,
        };

        let warp = at.field(1.6, (1.9, 2.3), 1.0, (0.0, 0.0));
        let warp_detail = at.field(3.4, (3.7, -2.9), -1.4, (0.0, 0.0));
        let bend = ((warp - 0.5) * 5.0 + (warp_detail - 0.5) * 2.4) * flow.warp;
        let width = flow.thickness * 0.45 * (0.45 + 0.9 * warp_detail);
        let width_sq = width * width + 0.001;
        let primary_wave = sin(angle * 5.0 - radial_log * 8.5 + bend).abs();
        let arm_mixing = sin(angle * 3.0 - radial_log * 5.2 + bend * 0.7 + 1.7);
        let secondary_wave = arm_mixing.abs();
        let exp = |x: f32| f64::from(x).exp() as f32;
        let primary_stream = exp(-(primary_wave * primary_wave) / (width_sq * 1.6));
        let secondary_stream = exp(-(secondary_wave * secondary_wave) / (width_sq * 1.2));
        let breaks = smoothstep(0.30, 0.62, warp_detail * 0.75 + warp * 0.25);
        let streams = (primary_stream + secondary_stream * 0.25) * (0.3 + 0.7 * breaks);
        let haze = exp(-(primary_wave * primary_wave) / (width_sq * 6.0)) * (0.4 + 0.6 * breaks);
        let clear_center = smoothstep(0.15, 0.45, screen_radius);
        let edge = 1.0 - smoothstep(0.66, 0.82, radius);
        let boundary = screen_radius
            + (warp_detail - 0.5) * 0.45
            + sin(angle * 2.0 + warp * 6.0) * 0.08
            + arm_mixing * 0.12;
        let gap_width = 0.11 + 0.12 * warp;
        let color_gap = smoothstep(gap_width * 0.4, gap_width, (boundary - 1.0).abs());
        let gap_presence = smoothstep(0.34, 0.56, at.field(2.2, (1.7, -2.1), 0.8, (5.3, 1.9)));
        let gap_mask = mix(1.0, mix(0.04, 1.0, color_gap), gap_presence);
        let green_zone = 1.0 - smoothstep(0.72, 0.88, boundary);
        let inner_void_noise = at.field(3.0, (4.3, -3.1), 1.1, (2.7, 8.1));
        let inner_void = smoothstep(0.46, 0.62, inner_void_noise) * green_zone;
        let density = (streams * 0.65 + haze * 0.5)
            * clear_center
            * edge
            * gap_mask
            * (1.0 - 0.92 * inner_void);
        Sample {
            density,
            screen_radius,
            warp,
            ..at
        }
    }
}

/// What one pixel of [`Flow::sample`] yields for the colour and alpha the
/// scenes compute from it.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    /// The shader's `density`.
    pub density: f32,
    /// `screenRadius`: 1 is half the short side.
    pub screen_radius: f32,
    /// `warp` (the shader's full palette uses it for its blue).
    pub warp: f32,
    /// `circularAngle`.
    pub circular: (f32, f32),
    /// `radialLog`.
    pub radial_log: f32,
    /// `drift` (`vec2(cos(u_drift), sin(u_drift)) * 3.0`).
    pub drift: (f32, f32),
}

impl Sample {
    /// `fbm(circularAngle * scale + vec2(radialLog * log.0, radialLog *
    /// log.1) + drift * k + offset)`, the shape of every noise field the
    /// shader reads.
    pub fn field(&self, scale: f32, log: (f32, f32), k: f32, offset: (f32, f32)) -> f32 {
        fbm(
            self.circular.0 * scale + self.radial_log * log.0 + self.drift.0 * k + offset.0,
            self.circular.1 * scale + self.radial_log * log.1 + self.drift.1 * k + offset.1,
        )
    }
}

/// `length(2.0 * gl_FragCoord.xy - u_resolution) / min(u_resolution)`
/// for a square buffer: the mini fade's radius, 1 at half the side.
pub fn square_radius(frag_x: f32, frag_y: f32, resolution: f32) -> f32 {
    let (dx, dy) = (2.0 * frag_x - resolution, 2.0 * frag_y - resolution);
    (f64::from(dx).hypot(f64::from(dy)) as f32) / resolution
}

/// `gl_FragCoord` of bitmap pixel `(x, y)` (top-left origin) in a buffer
/// `side` pixels square (bottom-left origin).
pub fn frag_coord(side: u32, x: u32, y: u32) -> (f32, f32) {
    (x as f32 + 0.5, (side - y) as f32 - 0.5)
}

/// The nebula frame shown at `ms`: `ms` in [`MINI_NEBULA_REFRESH_MS`]
/// steps, wrapped at [`NEBULA_FULL_LOOP_MS`].
pub fn refresh_step(ms: f64) -> u16 {
    if !ms.is_finite() {
        return 0;
    }
    (ms / MINI_NEBULA_REFRESH_MS)
        .floor()
        .rem_euclid(f64::from(MINI_NEBULA_STEPS)) as u16
}

/// The scene time nebula frame `step` is rendered at.
pub fn step_ms(step: u16) -> f64 {
    f64::from(step % MINI_NEBULA_STEPS) * MINI_NEBULA_REFRESH_MS
}

/// The nebula's bitmap side for a frame whose short side is `min_d`: the
/// JS buffer's (`resizeNebula`, `NEBULA_DPR_CAP` of the CSS size).
pub fn mini_nebula_side_px(min_d: f64) -> u16 {
    (min_d * NEBULA_DPR_CAP)
        .round()
        .max(1.0)
        .min(f64::from(u16::MAX)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cell_table_reads_exactly_the_hash() {
        let first = CELL_MIN as f32;
        let last = (CELL_MIN + CELL_SPAN - 1) as f32;
        let cells = [
            0.0,
            -0.0,
            1.0,
            -1.0,
            37.0,
            -45.0,
            162.0,
            // The table's border: the last cell inside has its right
            // corner on the table's last column.
            first,
            first + 1.0,
            last - 1.0,
            // Outside.
            last,
            first - 1.0,
            last + 1.0,
            1.0e6,
            -3.0e9,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NAN,
        ];
        for x in cells {
            for y in cells {
                let expected = [
                    hash(x, y),
                    hash(x + 1.0, y),
                    hash(x, y + 1.0),
                    hash(x + 1.0, y + 1.0),
                ];
                assert_eq!(
                    cell_corners(x, y).map(f32::to_bits),
                    expected.map(f32::to_bits),
                    "{x} {y}"
                );
            }
        }
    }
}
