//! The gold mini nebula: a CPU port of the WebGL fragment shader in
//! `nebula.js` (`NEBULA_FRAGMENT_SHADER`), restricted to what its `u_mini`
//! branch outputs, with the uniforms `renderNebula` sets for the mini.
//!
//! The mini output is the shader's `gold` with alpha
//! `clamp((density * u_intensity + goldZone) * u_miniGain, 0, 1) * fade`.
//! Everything that only feeds the discarded green/blue colour (the colour
//! mixes, the gold band and the gold wisps) is left out. Math is `f32` like
//! GLSL `highp`; transcendental functions are evaluated in `f64` and
//! rounded, so every platform gets the same bits.
//!
//! Every visible pixel lies within `MINI_NEBULA_FADE_END` half short sides
//! of the centre, and the shader normalizes by the short side, so the image
//! covers the centred square of side `min(W, H)` and does not depend on
//! the frame size: only on time and on the bitmap side.

use std::f64::consts::PI;

use super::frame::{FrameBuilder, ImageId, Rgb};
use super::hexadecagon::core_radius;
use crate::scenes::kit::raster::Bitmap;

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
pub const NEBULA_GOLD_ZONE_EXTENT_FACTOR: f64 = 1.6;
pub const NEBULA_GOLD_ZONE_INTENSITY: f64 = 0.55;
pub const NEBULA_GOLD_ZONE_NOISE_SCALE: f64 = 2.2;
/// The alpha fade, in half short sides from the centre.
pub const MINI_NEBULA_FADE_START: f64 = 0.68;
pub const MINI_NEBULA_FADE_END: f64 = 0.89;
pub const MINI_NEBULA_GAIN: f64 = 1.4;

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
/// The shader's `gold` (`vec3(1.0, 0.82, 0.38)`) in 8 bits: the straight
/// colour of every pixel (the shader writes it premultiplied).
pub const MINI_NEBULA_COLOR: Rgb = Rgb::new(255, 209, 97);

fn sin(x: f32) -> f32 {
    f64::from(x).sin() as f32
}

fn cos(x: f32) -> f32 {
    f64::from(x).cos() as f32
}

/// GLSL `fract`.
fn fract(x: f32) -> f32 {
    x - x.floor()
}

/// GLSL `mix`.
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a * (1.0 - t) + b * t
}

/// GLSL `smoothstep`.
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// GLSL `hash`.
pub fn hash(x: f32, y: f32) -> f32 {
    const SCALE: f64 = 43758.5453;
    fract(sin(x * 41.71 + y * 289.13) * SCALE as f32)
}

/// GLSL `noise`: value noise with a smoothstep blend.
pub fn noise(x: f32, y: f32) -> f32 {
    let (cell_x, cell_y) = (x.floor(), y.floor());
    let (local_x, local_y) = (fract(x), fract(y));
    let local_x = local_x * local_x * (3.0 - 2.0 * local_x);
    let local_y = local_y * local_y * (3.0 - 2.0 * local_y);
    let a = hash(cell_x, cell_y);
    let b = hash(cell_x + 1.0, cell_y);
    let c = hash(cell_x, cell_y + 1.0);
    let d = hash(cell_x + 1.0, cell_y + 1.0);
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

/// The uniforms `renderNebula` sets for the mini, as the `f32` GLSL reads.
#[derive(Clone, Copy, Debug)]
struct Uniforms {
    rotation: f32,
    drift: f32,
    warp: f32,
    thickness: f32,
    scale: f32,
    intensity: f32,
    /// `u_coreRadiusPx / (min(u_resolution) * 0.5)`: the same at every size.
    core_radius_norm: f32,
    gold_zone_extent: f32,
    gold_zone_intensity: f32,
    gold_zone_noise_scale: f32,
    fade_start: f32,
    fade_end: f32,
    gain: f32,
}

impl Uniforms {
    fn at(ms: f64) -> Self {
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
            core_radius_norm: (2.0 * core_radius(1.0)) as f32,
            gold_zone_extent: NEBULA_GOLD_ZONE_EXTENT_FACTOR as f32,
            gold_zone_intensity: NEBULA_GOLD_ZONE_INTENSITY as f32,
            gold_zone_noise_scale: NEBULA_GOLD_ZONE_NOISE_SCALE as f32,
            fade_start: MINI_NEBULA_FADE_START as f32,
            fade_end: MINI_NEBULA_FADE_END as f32,
            gain: MINI_NEBULA_GAIN as f32,
        }
    }

    /// `main()`'s mini alpha at `gl_FragCoord` `(frag_x, frag_y)` of a
    /// square buffer `resolution` pixels wide.
    fn alpha(&self, frag_x: f32, frag_y: f32, resolution: f32) -> f32 {
        let (dx, dy) = (2.0 * frag_x - resolution, 2.0 * frag_y - resolution);
        // The mini fade: 0 from `u_miniFadeEnd` out, whatever the rest is.
        let square_radius = (f64::from(dx).hypot(f64::from(dy)) as f32) / resolution;
        let fade = 1.0 - smoothstep(self.fade_start, self.fade_end, square_radius);
        if fade <= 0.0 {
            return 0.0;
        }
        let px = dx / resolution / self.scale;
        let py = dy / resolution / self.scale;
        let radius = f64::from(px).hypot(f64::from(py)) as f32;
        let angle = (f64::from(py).atan2(f64::from(px)) as f32) - self.rotation;
        let (circ_x, circ_y) = (cos(angle), sin(angle));
        let radial_log = f64::from(radius + 0.12).ln() as f32;
        let (drift_x, drift_y) = (cos(self.drift) * 3.0, sin(self.drift) * 3.0);
        // `fbm(circularAngle * scale + vec2(log_x, log_y) + drift * k + offset)`.
        let field = |scale: f32, log: (f32, f32), k: f32, offset: (f32, f32)| {
            fbm(
                circ_x * scale + radial_log * log.0 + drift_x * k + offset.0,
                circ_y * scale + radial_log * log.1 + drift_y * k + offset.1,
            )
        };

        let warp = field(1.6, (1.9, 2.3), 1.0, (0.0, 0.0));
        let warp_detail = field(3.4, (3.7, -2.9), -1.4, (0.0, 0.0));
        let bend = ((warp - 0.5) * 5.0 + (warp_detail - 0.5) * 2.4) * self.warp;
        let width = self.thickness * 0.45 * (0.45 + 0.9 * warp_detail);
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
        let screen_radius = radius * self.scale;
        let clear_center = smoothstep(0.15, 0.45, screen_radius);
        let edge = 1.0 - smoothstep(0.66, 0.82, radius);
        let boundary = screen_radius
            + (warp_detail - 0.5) * 0.45
            + sin(angle * 2.0 + warp * 6.0) * 0.08
            + arm_mixing * 0.12;
        let gap_width = 0.11 + 0.12 * warp;
        let color_gap = smoothstep(gap_width * 0.4, gap_width, (boundary - 1.0).abs());
        let gap_presence = smoothstep(0.34, 0.56, field(2.2, (1.7, -2.1), 0.8, (5.3, 1.9)));
        let gap_mask = mix(1.0, mix(0.04, 1.0, color_gap), gap_presence);
        let green_zone = 1.0 - smoothstep(0.72, 0.88, boundary);
        let inner_void_noise = field(3.0, (4.3, -3.1), 1.1, (2.7, 8.1));
        let inner_void = smoothstep(0.46, 0.62, inner_void_noise) * green_zone;
        let density = (streams * 0.65 + haze * 0.5)
            * clear_center
            * edge
            * gap_mask
            * (1.0 - 0.92 * inner_void);

        let gold_zone_outer = self.core_radius_norm * self.gold_zone_extent;
        let gold_zone_noise = field(self.gold_zone_noise_scale, (2.4, -1.8), 0.5, (0.0, 0.0));
        let gold_zone_radial =
            1.0 - smoothstep(self.core_radius_norm * 0.5, gold_zone_outer, screen_radius);
        let gold_zone = gold_zone_radial * (0.5 + 0.5 * gold_zone_noise) * self.gold_zone_intensity;

        ((density * self.intensity + gold_zone) * self.gain).clamp(0.0, 1.0) * fade
    }
}

/// `gl_FragCoord` of bitmap pixel `(x, y)` (top-left origin) in a buffer
/// `side` pixels square (bottom-left origin).
fn frag_coord(side: u32, x: u32, y: u32) -> (f32, f32) {
    (x as f32 + 0.5, (side - y) as f32 - 0.5)
}

/// The mini nebula's alpha at pixel `(x, y)` (top-left origin) of a
/// `side_px` square at `ms`.
pub fn mini_nebula_alpha(ms: f64, side_px: u32, x: u32, y: u32) -> f32 {
    let (frag_x, frag_y) = frag_coord(side_px, x, y);
    Uniforms::at(ms).alpha(frag_x, frag_y, side_px as f32)
}

/// One frame of the gold mini nebula at `ms` (scene time), `side_px`
/// pixels square, covering the frame's centred `min(W, H)` square. Every
/// pixel is [`MINI_NEBULA_COLOR`]; transparent from
/// `MINI_NEBULA_FADE_END` half sides out, so every corner is clear. Pure
/// and thread-safe: the app may call it off the UI thread.
pub fn render(ms: f64, side_px: u32) -> Bitmap {
    let uniforms = Uniforms::at(ms);
    let resolution = side_px as f32;
    let mut rgba = Vec::with_capacity(4 * side_px as usize * side_px as usize);
    let Rgb { r, g, b } = MINI_NEBULA_COLOR;
    for y in 0..side_px {
        for x in 0..side_px {
            let (frag_x, frag_y) = frag_coord(side_px, x, y);
            let alpha = uniforms.alpha(frag_x, frag_y, resolution);
            rgba.extend_from_slice(&[r, g, b, (alpha * 255.0).round() as u8]);
        }
    }
    Bitmap {
        width: side_px,
        height: side_px,
        rgba,
    }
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

/// `renderNebula` (mini): the nebula frame for `ms` over the frame's
/// centred square, in final pixels. The JS nebula is its own canvas under
/// the scene canvas, so `applyMiniEdgeFade` does not touch it: the stamp
/// is not faded (its own fade ends at 0.445 of the short side, inside the
/// edge fade's 0.48).
pub fn draw_mini_nebula(builder: &mut FrameBuilder, ms: f64) {
    let min_d = builder.min_side();
    if min_d <= 0.0 {
        return;
    }
    let image = ImageId::MiniNebula {
        step: refresh_step(ms),
        side_px: mini_nebula_side_px(min_d),
    };
    builder.stamp_screen(image, builder.centre(), min_d / 2.0, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::raphael::frame::{ImageId, Op, Point};

    fn close(a: f32, b: f64) {
        assert!((f64::from(a) - b).abs() < 1e-6, "{a} != {b}");
    }

    #[test]
    fn noise_primitives_match_the_shader() {
        // Transcribed GLSL run under node with `Math.fround`.
        close(hash(0.0, 0.0), 0.0);
        close(hash(1.0, 0.0), 0.98828125);
        close(hash(0.5, -2.25), 0.66796875);
        close(hash(17.3, 4.1), 0.449951171875);
        close(noise(0.25, 0.75), 0.20379304885864258);
        close(noise(3.6, -1.2), 0.44097498059272766);
        close(noise(-7.9, 12.45), 0.4505326747894287);
        close(fbm(0.25, 0.75), 0.3233504593372345);
        close(fbm(3.6, -1.2), 0.4227074086666107);
        close(fbm(-7.9, 12.45), 0.4836304187774658);
    }

    #[test]
    fn pixels_match_the_mini_shader() {
        for (ms, side, x, y, alpha) in [
            (12345.0, 96, 48, 30, 0.5023828744888306),
            (12345.0, 96, 20, 60, 0.664977490901947),
            (0.0, 128, 64, 64, 0.5037457346916199),
            (4000.0, 128, 90, 40, 0.33185645937919617),
            (250000.0, 96, 60, 70, 0.5927693843841553),
        ] {
            let actual = mini_nebula_alpha(ms, side, x, y);
            assert!(
                (f64::from(actual) - alpha).abs() < 1e-5,
                "{ms} {x} {y}: {actual} != {alpha}"
            );
        }
    }

    fn alpha(bitmap: &Bitmap, x: u32, y: u32) -> u8 {
        bitmap.pixel(x, y)[3]
    }

    #[test]
    fn a_frame_is_gold_inside_its_fade_and_clear_outside() {
        let side = 64;
        let bitmap = render(12345.0, side);
        assert_eq!((bitmap.width, bitmap.height), (side, side));
        assert_eq!(bitmap, render(12345.0, side));
        let half = side as f32 / 2.0;
        let mut visible = 0;
        for y in 0..side {
            for x in 0..side {
                let pixel = bitmap.pixel(x, y);
                assert_eq!(&pixel[..3], &[255, 209, 97]);
                let radius = (x as f32 + 0.5 - half).hypot(y as f32 + 0.5 - half) / half;
                if radius >= MINI_NEBULA_FADE_END as f32 {
                    assert_eq!(pixel[3], 0, "{x} {y}");
                }
                if pixel[3] > 0 {
                    visible += 1;
                }
            }
        }
        assert!(visible > 1000, "{visible}");
        for (x, y) in [(0, 0), (side - 1, 0), (0, side - 1), (side - 1, side - 1)] {
            assert_eq!(alpha(&bitmap, x, y), 0);
        }
    }

    #[test]
    fn the_nebula_moves_and_closes_its_loop() {
        let at = |ms| render(ms, 48);
        assert_eq!(at(12000.0), at(12000.0 + NEBULA_FULL_LOOP_MS));
        assert_eq!(at(0.0), at(NEBULA_FULL_LOOP_MS));
        assert_ne!(at(0.0), at(4000.0));
        assert_ne!(at(12000.0), at(12100.0));
        // Whole turns of the rotation (`NEBULA_SPEED / 5` per
        // `NEBULA_LOOP_DURATION`) and of the drift.
        let seconds = NEBULA_FULL_LOOP_MS / 1000.0;
        assert_eq!(seconds / NEBULA_LOOP_DURATION * (NEBULA_SPEED / 5.0), 64.0);
        assert_eq!(seconds / NEBULA_WARP_PERIOD, 25.0);
    }

    #[test]
    fn frames_are_quantized_to_the_refresh_step() {
        assert_eq!(refresh_step(0.0), 0);
        assert_eq!(refresh_step(99.9), 0);
        assert_eq!(refresh_step(100.0), 1);
        assert_eq!(refresh_step(12345.0), 123);
        assert_eq!(
            refresh_step(NEBULA_FULL_LOOP_MS - 1.0),
            MINI_NEBULA_STEPS - 1
        );
        assert_eq!(refresh_step(NEBULA_FULL_LOOP_MS + 150.0), 1);
        assert_eq!(refresh_step(-50.0), MINI_NEBULA_STEPS - 1);
        assert_eq!(refresh_step(f64::NAN), 0);
        assert_eq!(step_ms(123), 12300.0);
        assert_eq!(
            f64::from(MINI_NEBULA_STEPS) * MINI_NEBULA_REFRESH_MS,
            NEBULA_FULL_LOOP_MS
        );
    }

    #[test]
    fn the_nebula_covers_the_frame_centre_square_in_final_pixels() {
        assert_eq!(mini_nebula_side_px(240.0), 108);
        assert_eq!(mini_nebula_side_px(1.0), 1);
        for (width, height, half_size) in [(240.0, 240.0, 120.0), (320.0, 200.0, 100.0)] {
            let mut builder =
                FrameBuilder::new(width, height, crate::scenes::raphael::MINI_SCENE_ZOOM);
            draw_mini_nebula(&mut builder, 12345.0);
            let ops = builder.finish().ops;
            assert_eq!(
                ops,
                [Op::Stamp {
                    image: ImageId::MiniNebula {
                        step: 123,
                        side_px: mini_nebula_side_px(f64::from(height)),
                    },
                    centre: Point {
                        x: width / 2.0,
                        y: height / 2.0
                    },
                    half_size,
                    alpha: 1.0,
                }]
            );
        }
        let mut builder = FrameBuilder::new(0.0, 0.0, crate::scenes::raphael::MINI_SCENE_ZOOM);
        draw_mini_nebula(&mut builder, 0.0);
        assert!(builder.finish().ops.is_empty());
    }
}
