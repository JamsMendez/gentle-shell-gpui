//! CPU rasters of the images the mini stamps ([`ImageId`]): what GPUI
//! cannot draw as geometry. Radial gradients (`createRadialGradient`) and
//! the base disc are sampled from their alpha profiles; canvas
//! `shadowBlur` glows are the shape's anti-aliased coverage blurred with a
//! Gaussian of sigma `blur / 2` (three box passes per axis) and tinted; the
//! core light adds several such layers up as the JS `lighter` does
//! ([`add_light`]); the nebula comes from [`nebula::render`]. Each image is
//! baked once and cached by the app.
//!
//! Sizes: radial images are [`RADIAL_BAKE_SIDE`] square and glows at most
//! [`GLOW_BAKE_MAX_SIDE`] (their bake-pixel size when smaller). The mini's
//! stamps are 12 to 400 logical pixels wide, and none of these images
//! holds detail finer than a few of its pixels, so scaling them up stays
//! smooth while each bake keeps to 65,536 pixels (under 3 ms in release).

use std::f64::consts::PI;

use super::central_core::{
    CENTRAL_CORE_HOT_STOPS, CORE_LIGHT_BENEATH_TRUST, CoreLightBake, RadialGradient,
    core_light_bake, gradient_alpha,
};
use super::frame::ImageId;
use super::glyph_rings::glyph_ring_delimiter_glow_bake;
use super::hexadecagon::{hexadecagon_glow_bake, hexadecagon_vertices};
use super::nebula;
use super::scene_base::{MINI_SCENE_BASE_RGB, mini_scene_base_alpha};
use crate::scenes::kit::edge_fade::edge_fade_profile;
use crate::scenes::kit::raster::{
    Bitmap, GLOW_BAKE_MAX_SIDE, Grid, add_light, distance_sq_to_segment, gaussian_blur, length,
    radial_bake, shadow_bake,
};

/// Bakes `image` as its variant documents. The nebula is rendered at the
/// id's `side_px`; every other image at the sizes above.
pub fn bake(image: &ImageId) -> Bitmap {
    match *image {
        ImageId::Radial(radial) => radial_bake(radial.gradient.color(), |t| radial.alpha_at(t)),
        ImageId::MiniSceneBase => radial_bake(MINI_SCENE_BASE_RGB, mini_scene_base_alpha),
        ImageId::HexadecagonGlow { level, blur_step } => {
            let spec = hexadecagon_glow_bake(level, blur_step);
            let vertices = hexadecagon_vertices(spec.vertex_radius, 0.0);
            // The ring lies between its apothem and its vertex radius.
            let apothem = spec.vertex_radius * (PI / vertices.len() as f64).cos();
            shadow_bake(spec.half_size, spec.blur, spec.color, |grid, x, y| {
                let reach = spec.line_width / 2.0 + 1.0 / grid.scale;
                let from_centre = length(x, y);
                if from_centre < apothem - reach || from_centre > spec.vertex_radius + reach {
                    return 0.0;
                }
                let distance = (0..vertices.len())
                    .map(|i| {
                        let next = vertices[(i + 1) % vertices.len()];
                        distance_sq_to_segment((x, y), vertices[i], next)
                    })
                    .fold(f64::INFINITY, f64::min)
                    .sqrt();
                grid.stroke_coverage(distance, spec.line_width)
            })
        }
        ImageId::CoreLight { level, size_step } => {
            core_light_image(&core_light_bake(level, size_step))
        }
        ImageId::GlyphRingDelimiterGlow {
            blur_step,
            width_step,
        } => {
            let spec = glyph_ring_delimiter_glow_bake(blur_step, width_step);
            let mut bitmap = shadow_bake(spec.half_size, spec.blur, spec.color, |grid, x, y| {
                let from_centre = length(x, y);
                spec.radii
                    .iter()
                    .map(|radius| {
                        grid.stroke_coverage((from_centre - radius).abs(), spec.line_width)
                    })
                    .fold(0.0, f64::max)
            });
            let grid = Grid::new(bitmap.width, spec.half_size);
            for y in 0..bitmap.height {
                for x in 0..bitmap.width {
                    let (bx, by) = grid.centre_of(x, y);
                    let fade = edge_fade_profile(length(bx, by) / spec.fade_outer);
                    let at = 4 * (y * bitmap.width + x) as usize + 3;
                    bitmap.rgba[at] = (f64::from(bitmap.rgba[at]) * fade).round() as u8;
                }
            }
            bitmap
        }
        ImageId::MiniNebula { step, side_px } => {
            nebula::render(nebula::step_ms(step), u32::from(side_px))
        }
    }
}

/// [`ImageId::CoreLight`]: every layer of [`CoreLightBake::layers_at`]
/// added ([`add_light`]) with the light beneath. The image is round, so it
/// is worked out every quarter bitmap pixel along one radius, then drawn
/// round; the hot disc's shadow comes from the disc blurred on a grid of
/// half the side, which a blur this wide does not miss.
fn core_light_image(spec: &CoreLightBake) -> Bitmap {
    let side = (2.0 * spec.half_size)
        .ceil()
        .clamp(1.0, f64::from(GLOW_BAKE_MAX_SIDE)) as u32;
    let grid = Grid::new(side, spec.half_size);

    let shadow_side = side.div_ceil(2);
    let shadow_grid = Grid::new(shadow_side, spec.half_size);
    let m = shadow_side as usize;
    let mut shadow = vec![0.0_f32; m * m];
    for y in 0..shadow_side {
        for x in 0..shadow_side {
            let (bx, by) = shadow_grid.centre_of(x, y);
            let alpha = gradient_alpha(&CENTRAL_CORE_HOT_STOPS, length(bx, by) / spec.disc_radius);
            shadow[y as usize * m + x as usize] = alpha as f32;
        }
    }
    gaussian_blur(&mut shadow, m, spec.blur / 2.0 * shadow_grid.scale);
    // Along the rows through the centre, linearly between pixel centres.
    let shadow_at = |distance: f64| -> f64 {
        let half = f64::from(shadow_side) / 2.0;
        let at =
            (half + distance * shadow_grid.scale - 0.5).clamp(0.0, f64::from(shadow_side) - 1.0);
        let i = (at.floor() as usize).min(m.saturating_sub(2));
        let f = (at - i as f64).clamp(0.0, 1.0);
        let rows = [m.saturating_sub(1) / 2, m / 2];
        rows.iter()
            .map(|row| {
                let line = &shadow[row * m..(row + 1) * m];
                let next = line.get(i + 1).copied().unwrap_or(line[i]);
                f64::from(line[i]) * (1.0 - f) + f64::from(next) * f
            })
            .sum::<f64>()
            / 2.0
    };

    let fallback = RadialGradient::BloomInner.color();
    let step = 0.25 / grid.scale;
    let reach = f64::from(side) / grid.scale * std::f64::consts::FRAC_1_SQRT_2;
    let profile: Vec<[u8; 4]> = (0..=(reach / step).ceil() as usize + 1)
        .map(|i| {
            let distance = i as f64 * step;
            add_light(
                &spec.layers_at(distance, shadow_at(distance)),
                spec.light_beneath(distance),
                CORE_LIGHT_BENEATH_TRUST,
                fallback,
            )
        })
        .collect();
    let mut rgba = Vec::with_capacity(4 * side as usize * side as usize);
    for y in 0..side {
        for x in 0..side {
            let (bx, by) = grid.centre_of(x, y);
            let i = ((length(bx, by) / step).round() as usize).min(profile.len() - 1);
            rgba.extend_from_slice(&profile[i]);
        }
    }
    Bitmap {
        width: side,
        height: side,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::kit::frame::Rgb;
    use crate::scenes::kit::raster::RADIAL_BAKE_SIDE;
    use crate::scenes::raphael::central_core::{
        CENTRAL_CORE_BLOOM_INNER_STOPS, CENTRAL_CORE_DISC_GLOW_ALPHA, CENTRAL_CORE_DISC_GLOW_COLOR,
        CORE_LIGHT_BENEATH_TRUST, RadialGradient, RadialImage, core_light_bake,
    };
    use crate::scenes::raphael::glyph_rings::{
        GLYPH_RING_DELIMITER_GLOW_COLOR, glyph_ring_delimiter_glow_bake,
    };
    use crate::scenes::raphael::hexadecagon::{HEXADECAGON_RING_GLOW_COLOR, hexadecagon_glow_bake};
    use crate::scenes::raphael::scene_base::MINI_SCENE_BASE_RGB;

    fn alpha(bitmap: &Bitmap, x: u32, y: u32) -> u8 {
        bitmap.pixel(x, y)[3]
    }

    fn assert_square(bitmap: &Bitmap, side: u32) {
        assert_eq!((bitmap.width, bitmap.height), (side, side));
        assert_eq!(bitmap.rgba.len(), (4 * side * side) as usize);
    }

    fn assert_tinted(bitmap: &Bitmap, color: Rgb) {
        for pixel in bitmap.rgba.as_chunks::<4>().0 {
            assert_eq!(&pixel[..3], &[color.r, color.g, color.b]);
        }
    }

    /// The alpha at `t` of the radius along the row through the centre.
    fn alpha_at_t(bitmap: &Bitmap, t: f64) -> u8 {
        let half = f64::from(bitmap.width) / 2.0;
        let x = (half + t * half).floor().min(f64::from(bitmap.width - 1)) as u32;
        alpha(bitmap, x, bitmap.height / 2)
    }

    fn near(actual: u8, expected: f64) {
        let expected = expected * 255.0;
        assert!(
            (f64::from(actual) - expected).abs() <= 3.0,
            "{actual} != {expected}"
        );
    }

    #[test]
    fn a_radial_bake_follows_the_gradient_stops() {
        let image = ImageId::Radial(RadialImage {
            gradient: RadialGradient::HotHalo,
            edge_fade_step: None,
        });
        let bitmap = bake(&image);
        assert_square(&bitmap, RADIAL_BAKE_SIDE);
        assert_tinted(&bitmap, RadialGradient::HotHalo.color());
        // `CENTRAL_CORE_HOT_STOPS`: 1 at the centre, 0.92 at 0.35, 0.45 at
        // 0.70, 0 at the rim and beyond.
        near(alpha_at_t(&bitmap, 0.0), 1.0);
        near(alpha_at_t(&bitmap, 0.35), 0.92);
        near(alpha_at_t(&bitmap, 0.70), 0.45);
        near(alpha_at_t(&bitmap, 0.99), 0.015);
        assert_eq!(alpha(&bitmap, 0, 0), 0);
        assert_eq!(alpha(&bitmap, 30, 30), 0);
        // The same ring of pixels has the same alpha all round.
        let side = RADIAL_BAKE_SIDE;
        let x = side / 2 + 60;
        assert_eq!(alpha(&bitmap, x, side / 2), alpha(&bitmap, side / 2, x));
        assert_eq!(
            alpha(&bitmap, x, side / 2),
            alpha(&bitmap, side - 1 - x, side / 2)
        );
    }

    #[test]
    fn a_radial_bake_folds_its_edge_fade() {
        let plain = bake(&ImageId::Radial(RadialImage {
            gradient: RadialGradient::BloomOuter,
            edge_fade_step: None,
        }));
        // The fade ends at 1.03^-18 = 0.587 of the radius here.
        let faded = bake(&ImageId::Radial(RadialImage {
            gradient: RadialGradient::BloomOuter,
            edge_fade_step: Some(-18),
        }));
        assert_tinted(&faded, RadialGradient::BloomOuter.color());
        near(alpha_at_t(&plain, 0.3), 0.11);
        near(alpha_at_t(&faded, 0.0), 0.24);
        assert!(alpha_at_t(&plain, 0.6) > 0);
        assert_eq!(alpha_at_t(&faded, 0.6), 0);
    }

    /// Checks a shadow bake: `color` everywhere, mirror symmetric, no hard
    /// edge at the border, and fading monotonically from `from_x` (on the
    /// outermost shape, on the centre row) out to the right border.
    fn check_shadow(bitmap: &Bitmap, color: Rgb, from_x: u32) {
        assert_tinted(bitmap, color);
        let (w, h) = (bitmap.width, bitmap.height);
        assert_eq!(w, h);
        for y in 0..h {
            for x in 0..w {
                let a = i32::from(alpha(bitmap, x, y));
                assert!((a - i32::from(alpha(bitmap, w - 1 - x, y))).abs() <= 1);
                assert!((a - i32::from(alpha(bitmap, x, h - 1 - y))).abs() <= 1);
                assert!((a - i32::from(alpha(bitmap, y, x))).abs() <= 1);
            }
        }
        let border = (0..w)
            .flat_map(|i| [(i, 0), (i, h - 1), (0, i), (w - 1, i)])
            .map(|(x, y)| alpha(bitmap, x, y))
            .max()
            .unwrap();
        assert!(border <= 2, "border alpha {border}");
        let row = h / 2;
        let from = alpha(bitmap, from_x, row);
        assert!(from > 0);
        for x in from_x..w - 1 {
            assert!(alpha(bitmap, x + 1, row) <= alpha(bitmap, x, row), "x {x}");
        }
        assert!(alpha(bitmap, (from_x + w) / 2, row) < from / 2);
    }

    /// The strongest pixel of the bake is `(x, centre row)`, give or take
    /// rounding.
    fn check_peak(bitmap: &Bitmap, x: u32) {
        let peak = alpha(bitmap, x, bitmap.height / 2);
        let max = bitmap
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[3])
            .max()
            .unwrap();
        assert!(peak > 0 && peak + 2 >= max, "peak {peak} max {max}");
    }

    /// The bitmap x of bake distance `distance` right of the centre.
    fn bake_x(bitmap: &Bitmap, half_size: f64, distance: f64) -> u32 {
        let scale = f64::from(bitmap.width) / (2.0 * half_size);
        (f64::from(bitmap.width) / 2.0 + distance * scale).floor() as u32
    }

    #[test]
    fn the_hexadecagon_glow_is_the_blurred_ring() {
        // The glow of a 240 px mini between pulses.
        let (level, blur_step) = (0, -15);
        let spec = hexadecagon_glow_bake(level, blur_step);
        let bitmap = bake(&ImageId::HexadecagonGlow { level, blur_step });
        assert_square(&bitmap, GLOW_BAKE_MAX_SIDE);
        // The ring passes the row through the centre at a vertex.
        let peak_x = bake_x(&bitmap, spec.half_size, spec.vertex_radius);
        check_shadow(&bitmap, HEXADECAGON_RING_GLOW_COLOR.0, peak_x);
        check_peak(&bitmap, peak_x);
        // A thin line blurred wide: well under full alpha.
        assert!(alpha(&bitmap, peak_x, bitmap.height / 2) < 64);
    }

    #[test]
    fn added_light_keeps_its_colour_over_black() {
        let white = Rgb::new(255, 255, 255);
        let gold = Rgb::new(255, 150, 20);
        let black = [0.0; 3];
        // Two half-white layers add up to white, which alpha-over can only
        // paint opaque.
        assert_eq!(
            add_light(&[(white, 0.5), (white, 0.5)], black, 1.0, gold),
            [255; 4]
        );
        // One layer is itself.
        assert_eq!(
            add_light(&[(gold, 0.24)], black, 1.0, white),
            [255, 150, 20, 61]
        );
        // Layers add up: red to 76.5, more than their joint coverage (0.28).
        let [r, g, b, a] = add_light(&[(gold, 0.2), (gold, 0.1)], black, 1.0, white);
        assert_eq!(a, 77);
        let premultiplied = [r, g, b].map(|c| f64::from(c) * f64::from(a) / 255.0);
        for (got, want) in premultiplied.into_iter().zip([76.5, 45.0, 6.0]) {
            assert!((got - want).abs() <= 1.0, "{premultiplied:?}");
        }
        // Dim layers keep their joint coverage.
        let [.., dim] = add_light(
            &[(Rgb::new(20, 20, 20), 0.2), (gold, 0.1)],
            black,
            1.0,
            white,
        );
        assert_eq!(dim, 71);
        assert_eq!(
            add_light(&[(gold, 0.0)], [1.0; 3], 1.0, white),
            [255, 255, 255, 0]
        );
    }

    #[test]
    fn added_light_adds_to_what_it_covers() {
        let white = Rgb::new(255, 255, 255);
        let gold = Rgb::new(255, 150, 20);
        let grey = [0.5; 3];
        let painted = |[r, g, b, a]: [u8; 4]| {
            let a = f64::from(a) / 255.0;
            [r, g, b].map(|c| f64::from(c) * a + (1.0 - a) * 127.5)
        };
        // Full trust: over half grey the pixel paints grey plus the layer,
        // 127.5 + (61.2, 36, 4.8), with red's need setting the alpha.
        let exact = add_light(&[(gold, 0.24)], grey, 1.0, white);
        assert_eq!(exact[3], 122);
        for (got, want) in painted(exact).into_iter().zip([188.7, 163.5, 132.3]) {
            assert!((got - want).abs() <= 1.0, "{exact:?}");
        }
        // No trust: the layer's own alpha, lighter than plain alpha-over
        // (125.1, 102.9, 81.9) yet short of the sum where it saturates.
        let own = add_light(&[(gold, 0.24)], grey, 0.0, white);
        assert_eq!(own[3], 61);
        for (got, want) in painted(own).into_iter().zip([158.1, 158.1, 132.3]) {
            assert!((got - want).abs() <= 1.0, "{own:?}");
        }
        // Halfway between.
        let half = add_light(&[(gold, 0.24)], grey, 0.5, white);
        assert_eq!(half[3], 92);
        // Light already as bright as it gets needs no more than its own.
        assert_eq!(add_light(&[(gold, 0.5)], [1.0; 3], 1.0, white)[3], 128);
    }

    #[test]
    fn the_core_light_is_round_white_hot_and_fades_out() {
        let bitmap = bake(&ImageId::CoreLight {
            level: 3,
            size_step: 8,
        });
        let (w, h) = (bitmap.width, bitmap.height);
        for y in 0..h {
            for x in 0..w {
                let a = i32::from(alpha(&bitmap, x, y));
                assert!((a - i32::from(alpha(&bitmap, w - 1 - x, y))).abs() <= 1);
                assert!((a - i32::from(alpha(&bitmap, y, x))).abs() <= 1);
            }
        }
        let row = h / 2;
        assert_eq!(bitmap.pixel(w / 2, row), [255; 4]);
        for x in w / 2..w - 1 {
            assert!(
                alpha(&bitmap, x + 1, row) <= alpha(&bitmap, x, row),
                "x {x}"
            );
        }
        let border = (0..w)
            .flat_map(|i| [(i, 0), (i, h - 1), (0, i), (w - 1, i)])
            .map(|(x, y)| alpha(&bitmap, x, y))
            .max()
            .unwrap();
        assert!(border <= 2, "border alpha {border}");
    }

    #[test]
    fn the_delimiter_glow_is_the_blurred_circles_under_the_edge_fade() {
        // The glow of a 240 px mini.
        let (blur_step, width_step) = (-48, -92);
        let spec = glyph_ring_delimiter_glow_bake(blur_step, width_step);
        let bitmap = bake(&ImageId::GlyphRingDelimiterGlow {
            blur_step,
            width_step,
        });
        assert_square(&bitmap, GLOW_BAKE_MAX_SIDE);
        let row = bitmap.height / 2;
        // The isolated outer circle is a local maximum along the row; the
        // inner ones blur into each other.
        let outer = bake_x(&bitmap, spec.half_size, spec.radii[4]);
        let around = (outer - 4..=outer + 4)
            .map(|x| alpha(&bitmap, x, row))
            .max()
            .unwrap();
        assert!(alpha(&bitmap, outer, row) + 2 >= around);
        for radius in spec.radii {
            assert!(alpha(&bitmap, bake_x(&bitmap, spec.half_size, radius), row) > 0);
        }
        check_shadow(&bitmap, GLYPH_RING_DELIMITER_GLOW_COLOR.0, outer);
        // Nothing past the edge fade.
        let x = bake_x(&bitmap, spec.half_size, spec.fade_outer) + 1;
        assert!((x..bitmap.width).all(|x| alpha(&bitmap, x, row) == 0));
    }

    #[test]
    fn the_base_disc_is_solid_to_the_rim_then_soft() {
        let bitmap = bake(&ImageId::MiniSceneBase);
        assert_square(&bitmap, RADIAL_BAKE_SIDE);
        assert_tinted(&bitmap, MINI_SCENE_BASE_RGB);
        // Solid `0.9` out to the rim (`1 / 1.06` of the image radius).
        for t in [0.0, 0.5, 0.9, 0.93] {
            assert_eq!(alpha_at_t(&bitmap, t), 230, "{t}");
        }
        let soft: Vec<u8> = [0.95, 0.97, 0.99]
            .into_iter()
            .map(|t| alpha_at_t(&bitmap, t))
            .collect();
        assert!(
            soft[0] < 230 && soft[1] < soft[0] && soft[2] < soft[1],
            "{soft:?}"
        );
        assert!(alpha_at_t(&bitmap, 1.0) < 20);
        assert_eq!(alpha(&bitmap, 0, 0), 0);
        assert_eq!(alpha(&bitmap, 30, 30), 0);
    }

    /// The canvas shadow of the hot disc at `(x, y)`: its alpha blurred
    /// with a Gaussian of `sigma`, integrated numerically over the disc.
    fn hot_disc_shadow(x: f64, y: f64, disc_radius: f64, sigma: f64) -> f64 {
        let cell = disc_radius / 48.0;
        let mut sum = 0.0;
        for i in -48..48 {
            for j in -48..48 {
                let (qx, qy) = ((f64::from(i) + 0.5) * cell, (f64::from(j) + 0.5) * cell);
                let alpha = gradient_alpha(&CENTRAL_CORE_HOT_STOPS, length(qx, qy) / disc_radius);
                let d2 = (x - qx).powi(2) + (y - qy).powi(2);
                sum += alpha * (-d2 / (2.0 * sigma * sigma)).exp() * cell * cell;
            }
        }
        sum / (2.0 * PI * sigma * sigma)
    }

    #[test]
    fn the_core_light_adds_up_its_layers() {
        for (level, size_step) in [(0, 7), (8, 7), (4, 10)] {
            let spec = core_light_bake(level, size_step);
            let bitmap = bake(&ImageId::CoreLight { level, size_step });
            assert_square(&bitmap, GLOW_BAKE_MAX_SIDE);
            let side = bitmap.width;
            let scale = f64::from(side) / (2.0 * spec.half_size);
            let row = side / 2;
            let y = 0.5 / scale;
            // From the centre out past the outer edge of every layer.
            for x in (row..side).step_by(4) {
                let x_bake = (f64::from(x) + 0.5 - f64::from(side) / 2.0) / scale;
                let d = length(x_bake, y);
                let layers = [
                    (
                        RadialGradient::BloomInner.color(),
                        gradient_alpha(&CENTRAL_CORE_BLOOM_INNER_STOPS, d / spec.bloom_radius),
                    ),
                    (
                        RadialGradient::HotHalo.color(),
                        gradient_alpha(&CENTRAL_CORE_HOT_STOPS, d / spec.halo_radius),
                    ),
                    (
                        CENTRAL_CORE_DISC_GLOW_COLOR,
                        CENTRAL_CORE_DISC_GLOW_ALPHA
                            * hot_disc_shadow(x_bake, y, spec.disc_radius, spec.blur / 2.0),
                    ),
                    (
                        RadialGradient::HotDisc.color(),
                        gradient_alpha(&CENTRAL_CORE_HOT_STOPS, d / spec.disc_radius),
                    ),
                ];
                let want = add_light(
                    &layers,
                    spec.light_beneath(d),
                    CORE_LIGHT_BENEATH_TRUST,
                    RadialGradient::BloomInner.color(),
                );
                let got = bitmap.pixel(x, row);
                // Premultiplied, so a faint pixel's colour weighs little.
                let premultiplied =
                    |p: [u8; 4]| [p[0], p[1], p[2]].map(|c| f64::from(c) * f64::from(p[3]) / 255.0);
                let (got_p, want_p) = (premultiplied(got), premultiplied(want));
                for c in 0..3 {
                    assert!(
                        (got_p[c] - want_p[c]).abs() <= 4.0,
                        "level {level} step {size_step} at {d:.1}: {got:?} != {want:?}"
                    );
                }
                assert!(
                    got[3].abs_diff(want[3]) <= 4,
                    "at {d:.1}: {got:?} != {want:?}"
                );
            }
            // The outer edge is transparent.
            assert_eq!(alpha(&bitmap, side - 1, row), 0);
        }
        // The pulse grows the blooms and the shadow, not the hot disc.
        let quiet = core_light_bake(0, 7);
        let flared = core_light_bake(8, 7);
        assert!((flared.bloom_radius / quiet.bloom_radius - 1.35).abs() < 1e-9);
        assert!((flared.halo_radius / quiet.halo_radius - 1.35).abs() < 1e-9);
        assert!((flared.blur / quiet.blur - 1.35).abs() < 1e-9);
        assert_eq!(flared.disc_radius, quiet.disc_radius);
    }

    #[test]
    fn a_nebula_image_is_one_nebula_frame() {
        let image = ImageId::MiniNebula {
            step: 123,
            side_px: 40,
        };
        assert_eq!(
            bake(&image),
            crate::scenes::raphael::nebula::render(
                crate::scenes::raphael::nebula::step_ms(123),
                40
            )
        );
    }
}
