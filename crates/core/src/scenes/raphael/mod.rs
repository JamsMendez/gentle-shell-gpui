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
pub mod frame;
pub mod glyph_rings;
pub mod hexadecagon;
pub mod nebula;
pub mod raster;
pub mod rays;
pub mod scene_base;
pub mod stars;
#[cfg(test)]
mod test_compositor;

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
        let mut builder = FrameBuilder::new(width, height, crate::scenes::raphael::MINI_SCENE_ZOOM);

        // Both in final pixels, outside the zoom. The JS draws the base disc
        // last with `destination-over`, which puts it under the scene.
        nebula::draw_mini_nebula(&mut builder, ms);
        scene_base::draw_mini_scene_base(&mut builder);

        stars::draw_stars(&mut builder, &self.stars, &clock);

        let rings = self.glyph_rings(builder.min_side());
        glyph_rings::draw_glyph_rings(&mut builder, &rings, clock.progress);

        hexadecagon::draw_golden_hexadecagon(&mut builder, clock.progress, clock.pulse);
        let centre = builder.centre();
        rays::draw_perspective_rays(
            &mut builder,
            &self.rays,
            clock.phase,
            centre,
            MINI_SCENE_ZOOM,
            &central_core::RAPHAEL_GLOW,
        );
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
                image: ImageId::CoreLight { .. },
                ..
            } => "core",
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
    fn a_frame_shows_the_scene_at_its_time_however_many_frames_came_before() {
        // The painter paints at the display's rate: a frame depends on the
        // elapsed time only, never on how many frames were painted.
        let busy = Scene::new();
        for i in 0..120 {
            busy.frame(f64::from(i) * 1000. / 60., 240.0, 240.0);
        }
        let fresh = Scene::new();
        assert_eq!(
            busy.frame(4321.5, 240.0, 240.0),
            fresh.frame(4321.5, 240.0, 240.0)
        );
        assert_ne!(
            fresh.frame(4321.5, 240.0, 240.0),
            fresh.frame(4321.5 + 1000. / 60., 240.0, 240.0)
        );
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
                "glare",
                "core"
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
        assert_eq!(wider.gold.glyphs.len(), 49);
        // A 240 x 420 frame keeps the 240 rings: only the short side counts.
        let _ = scene.frame(0.0, 420.0, 240.0);
        let again = scene.glyph_rings(240.0);
        assert_eq!(*again, *first);
    }

    /// The mean colour (`0..=255`) the frame paints over black on a circle
    /// of `radius` pixels around the centre.
    fn ring_mean(
        compositor: &mut test_compositor::Compositor,
        frame: &Frame,
        radius: f32,
    ) -> [f64; 3] {
        let angles = 360;
        let (cx, cy) = (frame.width / 2.0, frame.height / 2.0);
        let mut sum = [0.0; 3];
        for i in 0..angles {
            let a = i as f32 / angles as f32 * std::f32::consts::TAU + 0.05;
            let rgb = compositor.at(&frame.ops, cx + radius * a.cos(), cy + radius * a.sin());
            for c in 0..3 {
                sum[c] += rgb[c] * 255.0 / f64::from(angles);
            }
        }
        sum
    }

    #[test]
    fn on_black_the_core_is_white_hot_and_fades_out() {
        let frame = Scene::new().frame(6000.0, 288.0, 288.0);
        let mut compositor = test_compositor::Compositor::default();
        // The JS mini at 288 px on black: the mean colour of 2 px rings
        // around these radii (`ref-288.png`, 4 px bands), and how close the
        // native light comes. Past the white-hot core the native light stays
        // dimmer: the rays under the core light show only through what its
        // alpha leaves (see `CORE_LIGHT_BENEATH_TRUST`).
        for (radius, js, tolerance) in [
            (2.0, [255.0, 255.0, 255.0], 20.0),
            (6.0, [255.0, 255.0, 255.0], 20.0),
            (10.0, [255.0, 255.0, 220.0], 20.0),
            (14.0, [253.0, 244.0, 135.0], 20.0),
            (18.0, [242.0, 214.0, 93.0], 20.0),
            (25.0, [219.0, 178.0, 77.0], 35.0),
        ] {
            let native = ring_mean(&mut compositor, &frame, radius);
            for c in 0..3 {
                assert!(
                    (native[c] - js[c]).abs() <= tolerance,
                    "{radius} px: {native:?} != {js:?}"
                );
            }
        }
        let mut last = f64::INFINITY;
        for radius in (0..=40).step_by(2) {
            let [r, g, b] = ring_mean(&mut compositor, &frame, radius as f32);
            let light = r + g + b;
            assert!(light <= last + 3.0, "{radius} px: {light} > {last}");
            last = light;
        }
    }

    /// The distinct images the core's light stamps at 288 px for frames
    /// every `step_ms` from `from_ms` to `to_ms`.
    fn core_light_ids(from_ms: f64, to_ms: f64, step_ms: f64) -> Vec<ImageId> {
        let scene = Scene::new();
        let mut ids = Vec::new();
        let mut ms = from_ms;
        while ms <= to_ms {
            for op in scene.frame(ms, 288.0, 288.0).ops {
                if let Op::Stamp {
                    image: image @ ImageId::CoreLight { .. },
                    ..
                } = op
                    && !ids.contains(&image)
                {
                    ids.push(image);
                }
            }
            ms += step_ms;
        }
        ids
    }

    #[test]
    fn the_core_light_needs_few_images() {
        let frame = 1000.0 / 30.0;
        // One pulse: one image per pulse level (nine), at one or two size
        // steps.
        let pulse = core_light_ids(6000.0, 6850.0, frame);
        let levels = usize::from(frame::WALLPAPER_PULSE_GLOW_LEVELS) + 1;
        assert!(pulse.len() >= levels / 2, "{}", pulse.len());
        assert!(pulse.len() <= 2 * levels, "{}", pulse.len());
        // A whole animation cycle at one size: nine levels at three size
        // steps at most (the core radius breathes by under two steps).
        let cycle = core_light_ids(0.0, 30_000.0, 50.0);
        assert!(cycle.len() <= 27, "{}", cycle.len());
    }

    #[test]
    fn the_scene_holds_the_seeded_data() {
        let scene = Scene::default();
        assert_eq!(scene.stars().len(), stars::BACKGROUND_PARTICLE_COUNT);
        assert_eq!(scene.rays().len(), rays::FOREGROUND_INCLINED_RAY_COUNT);
    }
}
