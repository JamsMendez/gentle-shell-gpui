//! The Raphael Companion scene, mini variant, as pure data: the JS canvas
//! scene (CielScenes `raphael/js/`, the path taken when `isMiniVariant`)
//! ported to a renderer-agnostic display list ([`frame::Frame`]) the app
//! paints with GPUI. No GPUI: seeded data, geometry, the clock, the edge
//! fade, and CPU rasters of the images the display list stamps
//! ([`raster`]).
//!
//! Paint order of one frame ([`Scene::frame`]), from the feature design:
//! 1. gold nebula ([`nebula`]),
//! 2. base disc ([`scene_base`]),
//! 3. stars ([`stars`]),
//! 4. glyph-ring delimiters and the gold and blue glyph rings
//!    ([`glyph_rings`], glyphs from [`script_glyphs`]),
//! 5. golden hexadecagon ([`hexadecagon`]),
//! 6. perspective rays ([`rays`]),
//! 7. central core ([`central_core`]),
//! 8. edge fade ([`edge_fade`], folded into every op by
//!    [`frame::FrameBuilder`]).

pub mod central_core;
pub mod clock;
pub mod edge_fade;
pub mod frame;
pub mod glyph_rings;
pub mod hexadecagon;
pub mod math;
pub mod nebula;
pub mod raster;
pub mod rays;
pub mod scene_base;
pub mod script_glyphs;
pub mod stars;

use std::sync::{Arc, Mutex, PoisonError};

use clock::Clock;
use frame::{Frame, FrameBuilder};
use glyph_rings::GlyphRings;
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

/// The scene's seeded data, built once, plus the glyph rings of the last
/// short side painted (their layout depends on it, like the JS sprites).
#[derive(Debug)]
pub struct Scene {
    stars: Vec<Star>,
    rays: Vec<InclinedRay>,
    glyph_rings: Mutex<Option<Arc<GlyphRings>>>,
}

impl Clone for Scene {
    fn clone(&self) -> Self {
        Self {
            stars: self.stars.clone(),
            rays: self.rays.clone(),
            glyph_rings: Mutex::new(self.cached_glyph_rings()),
        }
    }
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
            glyph_rings: Mutex::new(None),
        }
    }

    pub fn stars(&self) -> &[Star] {
        &self.stars
    }

    pub fn rays(&self) -> &[InclinedRay] {
        &self.rays
    }

    fn cached_glyph_rings(&self) -> Option<Arc<GlyphRings>> {
        self.glyph_rings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The glyph rings for a short side of `min_d`, built on the first frame
    /// of that size (a few milliseconds) and reused while it lasts; every
    /// other frame only rotates them.
    pub fn glyph_rings(&self, min_d: f64) -> Arc<GlyphRings> {
        let mut cache = self
            .glyph_rings
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(rings) = cache.as_ref().filter(|rings| rings.min_d == min_d) {
            return Arc::clone(rings);
        }
        let rings = Arc::new(GlyphRings::new(min_d));
        *cache = Some(Arc::clone(&rings));
        rings
    }

    /// The display list at `ms` milliseconds of scene time for a
    /// `width x height` logical-pixel frame.
    pub fn frame(&self, ms: f64, width: f32, height: f32) -> Frame {
        let clock = Clock::at(ms);
        let mut builder = FrameBuilder::new(width, height);

        // Both in final pixels, outside the zoom. The JS draws the base disc
        // last with `destination-over`, which puts it under the scene.
        nebula::draw_mini_nebula(&mut builder, ms);
        scene_base::draw_mini_scene_base(&mut builder);

        stars::draw_stars(&mut builder, &self.stars, &clock);

        let rings = self.glyph_rings(builder.min_side());
        glyph_rings::draw_glyph_rings(&mut builder, &rings, clock.progress);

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
            Op::Polyline { color, .. } if *color == glyph_rings::GLYPH_RING_DELIMITER_COLOR.0 => {
                "delimiters"
            }
            Op::Stamp {
                image: ImageId::GlyphRingDelimiterGlow { .. },
                ..
            } => "delimiters",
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
            Op::Polygons { .. } => "glyphs",
            Op::Stamp {
                image: ImageId::MiniNebula { .. },
                ..
            } => "nebula",
            Op::Stamp {
                image: ImageId::MiniSceneBase,
                ..
            } => "base",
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
                "nebula",
                "base",
                "stars",
                "delimiters",
                "glyphs",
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
                Op::Polygons {
                    polygons, alpha, ..
                } => {
                    assert!(polygons.iter().flatten().all(|p| distance(*p) < 98.4));
                    assert!(*alpha > 0.0 && *alpha <= 1.0);
                }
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
    fn glyph_rings_are_built_once_per_short_side() {
        let scene = Scene::new();
        let first = scene.glyph_rings(240.0);
        assert!(Arc::ptr_eq(&first, &scene.glyph_rings(240.0)));
        assert!(Arc::ptr_eq(&first, &scene.clone().glyph_rings(240.0)));
        let wider = scene.glyph_rings(320.0);
        assert_eq!(wider.min_d, 320.0);
        assert_eq!(wider.gold.glyphs.len(), 51);
        // A 240 x 420 frame keeps the 240 rings: only the short side counts.
        let _ = scene.frame(0.0, 420.0, 240.0);
        let again = scene.glyph_rings(240.0);
        assert_eq!(*again, *first);
    }

    #[test]
    fn the_scene_holds_the_seeded_data() {
        let scene = Scene::default();
        assert_eq!(scene.stars().len(), stars::BACKGROUND_PARTICLE_COUNT);
        assert_eq!(scene.rays().len(), rays::FOREGROUND_INCLINED_RAY_COUNT);
    }
}
