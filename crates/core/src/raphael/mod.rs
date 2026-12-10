//! The Raphael Companion scene, mini variant, as pure data: the JS canvas
//! scene (CielScenes `raphael/js/`, the path taken when `isMiniVariant`)
//! ported to a renderer-agnostic display list ([`frame::Frame`]) the app
//! paints with GPUI. No GPUI, no rasterization: seeded data, geometry, the
//! clock and the edge fade.
//!
//! Paint order of one frame ([`Scene::frame`]), from the feature design:
//! 1. gold nebula and 2. base disc (T3, not here yet),
//! 3. stars ([`stars`]),
//! 4. glyph rings (T2, not here yet),
//! 5. golden hexadecagon ([`hexadecagon`]),
//! 6. perspective rays ([`rays`]),
//! 7. central core ([`central_core`]),
//! 8. edge fade ([`edge_fade`], folded into every op by
//!    [`frame::FrameBuilder`]).

pub mod central_core;
pub mod clock;
pub mod edge_fade;
pub mod frame;
pub mod hexadecagon;
pub mod math;
pub mod rays;
pub mod stars;

use clock::Clock;
use frame::{Frame, FrameBuilder};
use rays::InclinedRay;
use stars::Star;

/// `TAU` (`config.js`).
pub const TAU: f64 = std::f64::consts::TAU;
/// The mini magnifies the composition about its centre by this.
pub const MINI_SCENE_ZOOM: f64 = 1.3507;
/// The blue ring's outer edge, as drawn, over the short side.
pub const MINI_RING_RADIUS_FRACTION: f64 = 0.40;
/// The blue glyph ring's outer radius over the hexadecagon radius
/// (`glyph-rings.js`); `coreRadius` derives from it.
pub const GLYPH_RING_BLUE_OUTER_FACTOR: f64 = 2.35;

/// The scene's seeded data, built once.
#[derive(Clone, Debug)]
pub struct Scene {
    stars: Vec<Star>,
    rays: Vec<InclinedRay>,
}

impl Default for Scene {
    fn default() -> Self {
        Self::new()
    }
}

impl Scene {
    pub fn new() -> Self {
        Self {
            stars: stars::seeded_stars(),
            rays: rays::create_foreground_inclined_rays(rays::FOREGROUND_INCLINED_RAY_COUNT),
        }
    }

    pub fn stars(&self) -> &[Star] {
        &self.stars
    }

    pub fn rays(&self) -> &[InclinedRay] {
        &self.rays
    }

    /// The display list at `ms` milliseconds of scene time for a
    /// `width x height` logical-pixel frame.
    pub fn frame(&self, ms: f64, width: f32, height: f32) -> Frame {
        let clock = Clock::at(ms);
        let mut builder = FrameBuilder::new(width, height);

        // T3 insertion point (design steps 1-2): the gold mini nebula image
        // and the base disc (`drawMiniSceneBase`, `rgba(1,4,10,0.9)` to the
        // outer ring's rim, soft to `rim * 1.06`) go here, before the stars.
        // Both are drawn outside the JS zoom transform, in final pixels.

        stars::draw_stars(&mut builder, &self.stars, &clock);

        // T2 insertion point (design step 4): the five ring delimiters, the
        // gold glyph ring and the blue glyph ring (`drawGlyphRings`, from
        // `clock.progress`) go here, between the stars and the hexadecagon.

        hexadecagon::draw_golden_hexadecagon(&mut builder, clock.progress, clock.pulse);
        rays::draw_perspective_rays(&mut builder, &self.rays, clock.phase);
        central_core::draw_central_core(&mut builder, clock.phase, clock.pulse);
        builder.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::frame::{ImageId, Op};
    use super::*;
    use central_core::RadialGradient;

    fn label(op: &Op) -> &'static str {
        match op {
            Op::Circles { .. } => "stars",
            Op::Polyline { .. } => "hexadecagon",
            Op::Stamp {
                image: ImageId::HexadecagonGlow { .. },
                ..
            } => "hexadecagon",
            Op::Segments { color, .. } if *color == central_core::CENTRAL_CORE_GLARE_COLOR => {
                "glare"
            }
            Op::Segments { .. } => "lines",
            Op::Stamp {
                image: ImageId::Radial(image),
                ..
            } => match image.gradient {
                RadialGradient::BloomOuter | RadialGradient::BloomInner => "bloom",
                RadialGradient::HotHalo | RadialGradient::HotDisc => "hot",
            },
            Op::Stamp {
                image: ImageId::HotDiscGlow { .. },
                ..
            } => "hot",
            Op::Polygons { .. } => "polygons",
        }
    }

    #[test]
    fn a_frame_paints_the_layers_in_design_order() {
        let frame = Scene::new().frame(12345.678, 240.0, 240.0);
        let mut order: Vec<&str> = frame.ops.iter().map(label).collect();
        order.dedup();
        assert_eq!(
            order,
            [
                "stars",
                "hexadecagon",
                "lines",
                "bloom",
                "hot",
                "glare",
                "hot"
            ]
        );
        assert_eq!((frame.width, frame.height), (240.0, 240.0));
    }

    #[test]
    fn nothing_is_painted_past_the_edge_fade() {
        let frame = Scene::new().frame(12345.678, 240.0, 240.0);
        let distance = |p: frame::Point| f64::from(p.x - 120.0).hypot(f64::from(p.y - 120.0));
        for op in &frame.ops {
            match op {
                Op::Circles { circles, .. } => {
                    for c in circles {
                        assert!(distance(c.centre) < 115.2);
                        assert!(c.alpha > 0.0 && c.alpha <= 1.0);
                    }
                }
                Op::Segments { segments, .. } => {
                    for s in segments {
                        assert!(distance(s.from) <= 115.201 && distance(s.to) <= 115.201);
                        assert!(s.alpha > 0.0 && s.alpha <= 1.0);
                    }
                }
                Op::Polyline { points, alpha, .. } => {
                    assert!(points.iter().all(|p| distance(*p) < 98.4));
                    assert!(*alpha > 0.0);
                }
                Op::Stamp { alpha, .. } => assert!(*alpha > 0.0 && *alpha <= 1.0),
                Op::Polygons { .. } => panic!("no polygons before T2"),
            }
        }
        // The stars that stay visible: some fly out of the fade.
        let stars: usize = frame
            .ops
            .iter()
            .map(|op| match op {
                Op::Circles { circles, .. } => circles.len(),
                _ => 0,
            })
            .sum();
        assert!(stars > 0 && stars < 794, "{stars}");
    }

    #[test]
    fn an_empty_frame_paints_nothing() {
        assert!(Scene::new().frame(1000.0, 0.0, 0.0).ops.is_empty());
    }

    #[test]
    fn the_scene_holds_the_seeded_data() {
        let scene = Scene::default();
        assert_eq!(scene.stars().len(), stars::BACKGROUND_PARTICLE_COUNT);
        assert_eq!(scene.rays().len(), rays::FOREGROUND_INCLINED_RAY_COUNT);
    }
}
