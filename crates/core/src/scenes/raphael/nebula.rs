//! The gold mini nebula: a CPU port of the WebGL fragment shader in
//! `nebula.js` (`NEBULA_FRAGMENT_SHADER`), restricted to what its `u_mini`
//! branch outputs, with the uniforms `renderNebula` sets for the mini.
//! The stream density, the noise and the timing are the shader's shared
//! core ([`kit::nebula`](crate::scenes::kit::nebula), re-exported here).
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

use super::frame::{FrameBuilder, ImageId, Rgb};
use super::hexadecagon::core_radius;
use crate::scenes::kit::nebula::{Flow, frag_coord, smoothstep, square_radius};
pub use crate::scenes::kit::nebula::{
    MINI_NEBULA_REFRESH_MS, MINI_NEBULA_STEPS, NEBULA_DPR_CAP, NEBULA_FULL_LOOP_MS,
    NEBULA_INTENSITY, NEBULA_LOOP_DURATION, NEBULA_SCALE, NEBULA_SPEED, NEBULA_THICKNESS,
    NEBULA_WARP_PERIOD, NEBULA_WARP_STRENGTH, fbm, hash, mini_nebula_side_px, noise, refresh_step,
    step_ms,
};
use crate::scenes::kit::raster::Bitmap;

pub const NEBULA_GOLD_ZONE_EXTENT_FACTOR: f64 = 1.6;
pub const NEBULA_GOLD_ZONE_INTENSITY: f64 = 0.55;
pub const NEBULA_GOLD_ZONE_NOISE_SCALE: f64 = 2.2;
/// The alpha fade, in half short sides from the centre.
pub const MINI_NEBULA_FADE_START: f64 = 0.68;
pub const MINI_NEBULA_FADE_END: f64 = 0.89;
pub const MINI_NEBULA_GAIN: f64 = 1.4;

/// The shader's `gold` (`vec3(1.0, 0.82, 0.38)`) in 8 bits: the straight
/// colour of every pixel (the shader writes it premultiplied).
pub const MINI_NEBULA_COLOR: Rgb = Rgb::new(255, 209, 97);

/// The uniforms `renderNebula` sets for the mini, as the `f32` GLSL reads:
/// the shared [`Flow`] plus Raphael's gold zone and mini fade.
#[derive(Clone, Copy, Debug)]
struct Uniforms {
    flow: Flow,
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
        Self {
            flow: Flow::at(ms),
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
        // The mini fade: 0 from `u_miniFadeEnd` out, whatever the rest is.
        let fade = 1.0
            - smoothstep(
                self.fade_start,
                self.fade_end,
                square_radius(frag_x, frag_y, resolution),
            );
        if fade <= 0.0 {
            return 0.0;
        }
        let sample = self.flow.sample(frag_x, frag_y, resolution);

        let gold_zone_outer = self.core_radius_norm * self.gold_zone_extent;
        let gold_zone_noise =
            sample.field(self.gold_zone_noise_scale, (2.4, -1.8), 0.5, (0.0, 0.0));
        let gold_zone_radial = 1.0
            - smoothstep(
                self.core_radius_norm * 0.5,
                gold_zone_outer,
                sample.screen_radius,
            );
        let gold_zone = gold_zone_radial * (0.5 + 0.5 * gold_zone_noise) * self.gold_zone_intensity;

        ((sample.density * self.flow.intensity + gold_zone) * self.gain).clamp(0.0, 1.0) * fade
    }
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
