//! The green mini nebula: a CPU port of the WebGL fragment shader's mini
//! branch (`NEBULA_FRAGMENT_SHADER`, `processing/js/nebula.js:113-123`),
//! with the uniforms `renderNebula` sets (`:230-256`) and the buffer
//! `resizeNebula` sizes (`:223-228`, [`NEBULA_DPR_CAP`] of the CSS size);
//! tuning `config.js:250-264`. Everything up to the shader's `density` is
//! shared with Raphael and already ported in
//! [`kit::nebula`](crate::scenes::kit::nebula) ([`Flow::at`],
//! [`Flow::sample`], [`square_radius`], [`frag_coord`], [`refresh_step`],
//! [`step_ms`], [`mini_nebula_side_px`]); Raphael's gold raster
//! ([`raphael::nebula`](crate::scenes::raphael::nebula)) is the model.
//!
//! The mini branch writes `vec4(green * alpha, alpha)` (premultiplied)
//! with `green = mix(limeEmerald, emerald, smoothstep(0.35, 0.65,
//! screenRadius))` and `alpha = clamp(density * u_intensity * fade, 0, 1)`,
//! `fade = 1 - smoothstep(0.5, 0.9, squareRadius)`: no gain and no gold
//! zone, unlike Raphael's. The bitmap holds the straight colour `green`
//! (8 bits per channel) and that alpha. Math is `f32` like GLSL `highp`;
//! transcendental functions are evaluated in `f64` and rounded, so every
//! platform gets the same bits.
//!
//! The JS buffer is `W x H` times the cap and the shader normalizes by its
//! short side, so every visible pixel (inside 0.9 half short sides) lies in
//! the centred `min(W, H)` square: the bitmap covers that square only and
//! depends on time and its side, never on the frame size.
//!
//! Native only, for speed, with the same bits: what a pixel needs that
//! does not depend on the clock (its fade, its green and its
//! [`Flow::place`]) is computed once per bitmap side and kept for the last
//! [`SIDE_CACHE`] sides, and a pixel past the fade never reads the noise.
//!
//! Public API (T20 calls exactly these): [`bake`] and [`draw`].
//!
//! [`Flow::at`]: crate::scenes::kit::nebula::Flow::at
//! [`Flow::sample`]: crate::scenes::kit::nebula::Flow::sample
//! [`Flow::place`]: crate::scenes::kit::nebula::Flow::place
//! [`square_radius`]: crate::scenes::kit::nebula::square_radius
//! [`frag_coord`]: crate::scenes::kit::nebula::frag_coord
//! [`refresh_step`]: crate::scenes::kit::nebula::refresh_step
//! [`step_ms`]: crate::scenes::kit::nebula::step_ms
//! [`mini_nebula_side_px`]: crate::scenes::kit::nebula::mini_nebula_side_px
//! [`NEBULA_DPR_CAP`]: crate::scenes::kit::nebula::NEBULA_DPR_CAP

use std::sync::{Arc, Mutex, PoisonError};

use super::{FrameBuilder, ImageId};
use crate::scenes::kit::nebula::{
    Flow, Place, Sampler, frag_coord, mini_nebula_side_px, mix, refresh_step, smoothstep,
    square_radius, step_ms,
};
use crate::scenes::kit::raster::Bitmap;

/// The shader's `limeEmerald` (`nebula.js:105`): the green at the centre.
pub const NEBULA_LIME_EMERALD: [f32; 3] = [0.42, 0.86, 0.22];
/// The shader's `emerald` (`nebula.js:106`): the green from
/// `screenRadius` 0.65 out.
pub const NEBULA_EMERALD: [f32; 3] = [0.02, 0.60, 0.25];
/// `smoothstep(0.35, 0.65, screenRadius)` (`nebula.js:118`): where the
/// green turns from lime to emerald, in half short sides.
pub const MINI_NEBULA_GREEN_START: f32 = 0.35;
pub const MINI_NEBULA_GREEN_END: f32 = 0.65;
/// `1 - smoothstep(0.5, 0.9, squareRadius)` (`nebula.js:120`): the alpha
/// fade, in half short sides from the centre.
pub const MINI_NEBULA_FADE_START: f32 = 0.5;
pub const MINI_NEBULA_FADE_END: f32 = 0.9;

/// The bitmap sides whose [`Pixel`]s are kept: the block's size changes
/// the side, and two scenes may bake at once.
const SIDE_CACHE: usize = 4;

/// What one pixel of the mini branch needs that does not depend on the
/// clock: its fade, its straight green and its [`Place`].
#[derive(Clone, Copy, Debug)]
struct Pixel {
    fade: f32,
    green: [f32; 3],
    place: Place,
}

impl Pixel {
    /// The pixel at `gl_FragCoord` `(frag_x, frag_y)` of a square buffer
    /// `resolution` pixels wide, in `flow`'s scale.
    fn at(flow: &Flow, frag_x: f32, frag_y: f32, resolution: f32) -> Self {
        let fade = 1.0
            - smoothstep(
                MINI_NEBULA_FADE_START,
                MINI_NEBULA_FADE_END,
                square_radius(frag_x, frag_y, resolution),
            );
        let place = flow.place(frag_x, frag_y, resolution);
        let t = smoothstep(
            MINI_NEBULA_GREEN_START,
            MINI_NEBULA_GREEN_END,
            place.screen_radius,
        );
        let green = [0, 1, 2].map(|i| mix(NEBULA_LIME_EMERALD[i], NEBULA_EMERALD[i], t));
        Self { fade, green, place }
    }

    /// Straight `green` and `alpha`, both in `0..=1`, of the flow
    /// `sampler` was made from.
    fn shade(&self, sampler: &Sampler) -> ([f32; 3], f32) {
        if self.fade <= 0.0 {
            // Past the fade nothing else matters; skip the noise.
            return (self.green, 0.0);
        }
        let sample = sampler.sample(&self.place);
        let alpha = (sample.density * sampler.intensity() * self.fade).clamp(0.0, 1.0);
        (self.green, alpha)
    }
}

/// One pixel of the mini branch: straight `green` and `alpha`, both in
/// `0..=1`, at `gl_FragCoord` `(frag_x, frag_y)` of a square buffer
/// `resolution` pixels wide.
#[cfg(test)]
fn shade(flow: &Flow, frag_x: f32, frag_y: f32, resolution: f32) -> ([f32; 3], f32) {
    Pixel::at(flow, frag_x, frag_y, resolution).shade(&flow.sampler())
}

/// The [`Pixel`]s of a bitmap side, row by row from the top.
#[derive(Debug)]
struct Side {
    side: u32,
    /// The bits of the flow's `scale` they were computed in.
    scale: u32,
    pixels: Box<[Pixel]>,
}

/// The [`Pixel`]s of a `side`-pixel bitmap in `flow`'s scale: from the
/// cache of the last [`SIDE_CACHE`] sides, or computed (without holding
/// the lock) and kept.
fn side_pixels(side: u32, flow: &Flow) -> Arc<Side> {
    static SIDES: Mutex<Vec<Arc<Side>>> = Mutex::new(Vec::new());
    let scale = flow.scale.to_bits();
    let find = |sides: &mut Vec<Arc<Side>>| {
        let at = sides
            .iter()
            .position(|kept| kept.side == side && kept.scale == scale)?;
        // The most recent last.
        let kept = sides.remove(at);
        sides.push(Arc::clone(&kept));
        Some(kept)
    };
    if let Some(kept) = find(&mut SIDES.lock().unwrap_or_else(PoisonError::into_inner)) {
        return kept;
    }
    let resolution = side as f32;
    let pixels = (0..side)
        .flat_map(|y| (0..side).map(move |x| (x, y)))
        .map(|(x, y)| {
            let (frag_x, frag_y) = frag_coord(side, x, y);
            Pixel::at(flow, frag_x, frag_y, resolution)
        })
        .collect();
    let computed = Arc::new(Side {
        side,
        scale,
        pixels,
    });
    let mut sides = SIDES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(kept) = find(&mut sides) {
        // Another bake computed it meanwhile.
        return kept;
    }
    sides.push(Arc::clone(&computed));
    if sides.len() > SIDE_CACHE {
        sides.remove(0);
    }
    computed
}

/// An 8-bit channel of a `0..=1` value.
fn byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The [`ImageId::Nebula`] bitmap: frame `step` (scene time
/// [`step_ms`]`(step)`) of the green mini nebula, `side_px` pixels square,
/// covering the frame's centred `min(W, H)` square. Straight RGBA, colour
/// per pixel; transparent from 0.9 half sides out, so every corner is
/// clear. Pure and thread-safe: the app bakes it off the UI thread.
pub fn bake(step: u16, side_px: u16) -> Bitmap {
    let side = u32::from(side_px);
    let flow = Flow::at(step_ms(step));
    let sampler = flow.sampler();
    let pixels = side_pixels(side, &flow);
    let mut rgba = Vec::with_capacity(4 * side as usize * side as usize);
    for pixel in pixels.pixels.iter() {
        let (green, alpha) = pixel.shade(&sampler);
        // Transparent pixels keep their green, so filtering never
        // darkens the soft edge.
        rgba.extend_from_slice(&[byte(green[0]), byte(green[1]), byte(green[2]), byte(alpha)]);
    }
    Bitmap {
        width: side,
        height: side,
        rgba,
    }
}

/// `renderNebula` (mini, `main.js:122`): the nebula frame for `ms` over
/// the frame's centred square, in final pixels. Its own canvas centred on
/// the frame (not on the scene's off-centre point), so the edge fade does
/// not touch it (its own fade ends at 0.45 of the short side, inside the
/// edge fade's 0.48). Nothing on an empty frame.
pub fn draw(builder: &mut FrameBuilder, ms: f64) {
    let min_d = builder.min_side();
    if min_d <= 0.0 {
        return;
    }
    let image = ImageId::Nebula {
        step: refresh_step(ms),
        side_px: mini_nebula_side_px(min_d),
    };
    builder.stamp_screen(image, builder.centre(), min_d / 2.0, 1.0);
}

#[cfg(test)]
mod tests {
    use super::super::{MINI_SCENE_ZOOM, Op};
    use super::*;
    use crate::scenes::kit::frame::Point;
    use crate::scenes::kit::nebula::{MINI_NEBULA_STEPS, NEBULA_FULL_LOOP_MS};

    /// The unrounded pixel `(x, y)` (top-left origin) of frame `step`.
    fn pixel(step: u16, side: u32, x: u32, y: u32) -> ([f32; 3], f32) {
        let (frag_x, frag_y) = frag_coord(side, x, y);
        shade(&Flow::at(step_ms(step)), frag_x, frag_y, side as f32)
    }

    /// The bitmap [`bake`] makes, pixel by pixel as before the side cache:
    /// [`Flow::sample`] per pixel, no [`Pixel`] and no cache.
    fn bake_directly(step: u16, side: u32) -> Vec<u8> {
        let flow = Flow::at(step_ms(step));
        let resolution = side as f32;
        let mut rgba = Vec::new();
        for y in 0..side {
            for x in 0..side {
                let (frag_x, frag_y) = frag_coord(side, x, y);
                let fade = 1.0
                    - smoothstep(
                        MINI_NEBULA_FADE_START,
                        MINI_NEBULA_FADE_END,
                        square_radius(frag_x, frag_y, resolution),
                    );
                let sample = flow.sample(frag_x, frag_y, resolution);
                let t = smoothstep(
                    MINI_NEBULA_GREEN_START,
                    MINI_NEBULA_GREEN_END,
                    sample.screen_radius,
                );
                let green = [0, 1, 2].map(|i| mix(NEBULA_LIME_EMERALD[i], NEBULA_EMERALD[i], t));
                let alpha = if fade <= 0.0 {
                    0.0
                } else {
                    (sample.density * flow.intensity * fade).clamp(0.0, 1.0)
                };
                rgba.extend([byte(green[0]), byte(green[1]), byte(green[2]), byte(alpha)]);
            }
        }
        rgba
    }

    #[test]
    fn the_kept_sides_bake_what_each_pixel_computes() {
        // More sides than the cache keeps, so it evicts, then hits again.
        let sides = [9u16, 12, 17, 20, 23, 12, 26, 9, 17, 9, 31, 20];
        let distinct: std::collections::BTreeSet<u16> = sides.into_iter().collect();
        assert!(distinct.len() > SIDE_CACHE);
        for (k, side) in sides.into_iter().enumerate() {
            for step in [0u16, 1, 123, 2999 + k as u16] {
                let bitmap = bake(step, side);
                assert_eq!(
                    bitmap.rgba,
                    bake_directly(step, u32::from(side)),
                    "{step} {side}"
                );
            }
        }
    }

    #[test]
    fn pixels_match_the_mini_shader() {
        // The GLSL `main()` mini branch transcribed to JS with
        // `Math.fround` and run under node, at `ms = step * 100`.
        for (step, side, x, y, green, alpha) in PINS {
            let (actual_green, actual_alpha) = pixel(step, side, x, y);
            assert!(
                (f64::from(actual_alpha) - alpha).abs() < 1e-5,
                "{step} {x} {y}: alpha {actual_alpha} != {alpha}"
            );
            for (actual, expected) in actual_green.iter().zip(green) {
                assert!(
                    (f64::from(*actual) - expected).abs() < 1e-6,
                    "{step} {x} {y}: green {actual_green:?} != {green:?}"
                );
            }
        }
    }

    #[test]
    fn a_frame_is_green_inside_its_fade_and_clear_outside() {
        let side = 64u16;
        let bitmap = bake(123, side);
        assert_eq!((bitmap.width, bitmap.height), (64, 64));
        assert_eq!(bitmap.rgba.len(), 4 * 64 * 64);
        assert_eq!(bitmap, bake(123, side));
        let half = 32.0f32;
        let (mut visible, mut lime, mut emerald) = (0, false, false);
        for y in 0..64 {
            for x in 0..64 {
                let [r, g, b, a] = bitmap.pixel(x, y);
                let radius = (x as f32 + 0.5 - half).hypot(y as f32 + 0.5 - half) / half;
                if radius >= MINI_NEBULA_FADE_END {
                    assert_eq!(a, 0, "{x} {y}");
                }
                // Every colour lies between lime emerald and emerald.
                assert!(
                    (5..=107).contains(&r) && (153..=219).contains(&g),
                    "{x} {y}"
                );
                assert!((56..=64).contains(&b), "{x} {y}");
                if a == 0 {
                    continue;
                }
                visible += 1;
                lime |= [r, g, b] == [107, 219, 56];
                emerald |= [r, g, b] == [5, 153, 64];
            }
        }
        assert!(visible > 1000, "{visible}");
        assert!(lime && emerald);
    }

    #[test]
    fn the_nebula_moves_and_closes_its_loop() {
        assert_eq!(bake(0, 48), bake(MINI_NEBULA_STEPS, 48));
        assert_ne!(bake(0, 48), bake(40, 48));
        assert_ne!(bake(120, 48), bake(121, 48));
        assert_eq!(f64::from(MINI_NEBULA_STEPS) * 100.0, NEBULA_FULL_LOOP_MS);
    }

    #[test]
    fn an_empty_side_bakes_an_empty_bitmap() {
        assert_eq!(bake(5, 0), Bitmap::default());
    }

    #[test]
    fn the_nebula_covers_the_frame_centre_square_in_final_pixels() {
        // The 288 px Companion: a 130 px bitmap (`0.45 * 288`).
        assert_eq!(mini_nebula_side_px(288.0), 130);
        for (width, height, half_size, side_px) in
            [(288.0, 288.0, 144.0, 130), (320.0, 200.0, 100.0, 90)]
        {
            let mut builder = FrameBuilder::new(width, height, MINI_SCENE_ZOOM);
            draw(&mut builder, 12345.0);
            assert_eq!(
                builder.finish().ops,
                [Op::Stamp {
                    image: ImageId::Nebula { step: 123, side_px },
                    centre: Point {
                        x: width / 2.0,
                        y: height / 2.0
                    },
                    half_size,
                    alpha: 1.0,
                }]
            );
        }
        let mut builder = FrameBuilder::new(0.0, 120.0, MINI_SCENE_ZOOM);
        draw(&mut builder, 0.0);
        assert!(builder.finish().ops.is_empty());
    }

    #[test]
    fn the_scene_bake_dispatches_here() {
        let image = ImageId::Nebula {
            step: 7,
            side_px: 40,
        };
        assert_eq!(super::super::bake(&image), bake(7, 40));
    }

    /// `(step, side, x, y, green, alpha)`.
    type Pin = (u16, u32, u32, u32, [f64; 3], f64);
    const PINS: [Pin; 7] = [
        (
            123,
            96,
            48,
            30,
            [0.41720089316368103, 0.858180582523346, 0.22020992636680603],
            0.28733351826667786,
        ),
        (
            123,
            96,
            20,
            60,
            [0.02543739788234234, 0.6035342812538147, 0.24959219992160797],
            0.290629506111145,
        ),
        // The clear centre: lime emerald, no alpha.
        (
            0,
            128,
            64,
            64,
            [0.41999998688697815, 0.8600000143051147, 0.2199999988079071],
            0.0,
        ),
        (
            40,
            128,
            90,
            40,
            [0.11767567694187164, 0.6634892225265503, 0.242674320936203],
            0.22548601031303406,
        ),
        (
            2500,
            96,
            60,
            70,
            [0.14894764125347137, 0.6838159561157227, 0.24032893776893616],
            0.4136148989200592,
        ),
        (
            777,
            130,
            30,
            80,
            [0.07251057028770447, 0.634131908416748, 0.24606171250343323],
            0.3764713406562805,
        ),
        (
            5999,
            130,
            100,
            52,
            [0.07657700777053833, 0.6367750763893127, 0.24575671553611755],
            0.11663780361413956,
        ),
    ];
}
