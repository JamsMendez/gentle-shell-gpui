//! The mini's dark base disc (`drawMiniSceneBase` / `miniSceneBaseGradient`,
//! `render-loop.js`, sized in `main.js`): `rgba(1,4,10,0.9)` under the
//! whole ring system, solid to the blue ring's rim as drawn and soft to
//! `rim * 1.06`.
//!
//! The JS fills it in final pixels (outside the zoom) and then masks the
//! whole canvas with `applyMiniEdgeFade`, whose ramp starts inside the
//! disc's soft edge. Both radii are fixed fractions of the short side, so
//! the fade is folded into the one baked image ([`mini_scene_base_alpha`])
//! and the stamp itself is not faded.

use super::MINI_SCENE_ZOOM;
use super::central_core::gradient_alpha;
use super::frame::{FrameBuilder, ImageId, Rgb};
use super::glyph_rings::glyph_ring_annuli;
use super::hexadecagon::core_radius;
use crate::scenes::kit::edge_fade::{MINI_EDGE_FADE_OUTER, edge_fade_profile};

/// `MINI_SCENE_BASE_RGB` (`"1,4,10"`).
pub const MINI_SCENE_BASE_RGB: Rgb = Rgb::new(1, 4, 10);
/// `MINI_SCENE_BASE_ALPHA`.
pub const MINI_SCENE_BASE_ALPHA: f64 = 0.9;
/// The soft edge's outer radius over the rim (`rimRadius * 1.06` in `main.js`).
pub const MINI_SCENE_BASE_FALLOFF_FACTOR: f64 = 1.06;

/// `rimRadius`: the blue ring's outer edge as drawn, in final pixels.
pub fn mini_scene_rim_radius(min_d: f64) -> f64 {
    let annuli = glyph_ring_annuli(core_radius(min_d));
    annuli[annuli.len() - 1].outer_radius * MINI_SCENE_ZOOM
}

/// The base image's alpha at `t`, the distance from the centre over the
/// falloff radius: `miniSceneBaseGradient` (solid to the rim, linear to 0
/// at the falloff radius) times the edge fade at that distance.
pub fn mini_scene_base_alpha(t: f64) -> f64 {
    let stops = [
        (0.0, MINI_SCENE_BASE_ALPHA),
        (1.0 / MINI_SCENE_BASE_FALLOFF_FACTOR, MINI_SCENE_BASE_ALPHA),
        (1.0, 0.0),
    ];
    // The falloff radius over the fade's outer radius, the same at every size.
    let falloff_over_fade =
        mini_scene_rim_radius(1.0) * MINI_SCENE_BASE_FALLOFF_FACTOR / MINI_EDGE_FADE_OUTER;
    gradient_alpha(&stops, t) * edge_fade_profile(t * falloff_over_fade)
}

/// `drawMiniSceneBase` (mini): [`ImageId::MiniSceneBase`] at the frame
/// centre, as wide as the soft edge.
pub fn draw_mini_scene_base(builder: &mut FrameBuilder) {
    let min_d = builder.min_side();
    if min_d <= 0.0 {
        return;
    }
    let falloff = mini_scene_rim_radius(min_d) * MINI_SCENE_BASE_FALLOFF_FACTOR;
    builder.stamp_screen(ImageId::MiniSceneBase, builder.centre(), falloff, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::kit::edge_fade::edge_fade;
    use crate::scenes::raphael::frame::{ImageId, Op, Point};

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    #[test]
    fn the_rim_is_the_blue_ring_as_drawn() {
        close(mini_scene_rim_radius(240.0), 96.0);
        close(mini_scene_rim_radius(200.0), 80.0);
    }

    #[test]
    fn the_base_is_solid_to_the_rim_then_soft_under_the_edge_fade() {
        let min_d = 240.0;
        let falloff = 96.0 * 1.06;
        for distance in [0.0, 50.0, 95.9, 96.0] {
            close(mini_scene_base_alpha(distance / falloff), 0.9);
        }
        // Linear from the rim to the falloff radius, then the edge fade
        // (from 98.4 px) on top, as `applyMiniEdgeFade` does after it.
        close(
            mini_scene_base_alpha(97.0 / falloff),
            0.9 * (falloff - 97.0) / (falloff - 96.0),
        );
        let distance = 100.0;
        close(
            mini_scene_base_alpha(distance / falloff),
            0.9 * (falloff - distance) / (falloff - 96.0) * edge_fade(distance, min_d),
        );
        close(mini_scene_base_alpha(1.0), 0.0);
        close(mini_scene_base_alpha(1.5), 0.0);
    }

    #[test]
    fn the_base_is_stamped_at_the_centre_in_final_pixels() {
        for (width, height, half_size) in [(240.0, 240.0, 101.76), (320.0, 200.0, 84.8)] {
            let mut builder =
                FrameBuilder::new(width, height, crate::scenes::raphael::MINI_SCENE_ZOOM);
            draw_mini_scene_base(&mut builder);
            let ops = builder.finish().ops;
            let [
                Op::Stamp {
                    image,
                    centre,
                    half_size: size,
                    alpha,
                },
            ] = ops.as_slice()
            else {
                panic!("{ops:?}");
            };
            assert_eq!(*image, ImageId::MiniSceneBase);
            assert_eq!(
                *centre,
                Point {
                    x: width / 2.0,
                    y: height / 2.0
                }
            );
            assert!((f64::from(*size) - half_size).abs() < 1e-4, "{size}");
            assert_eq!(*alpha, 1.0);
        }
        let mut builder = FrameBuilder::new(0.0, 0.0, crate::scenes::raphael::MINI_SCENE_ZOOM);
        draw_mini_scene_base(&mut builder);
        assert!(builder.finish().ops.is_empty());
    }
}
