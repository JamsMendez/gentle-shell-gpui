//! The Idle Companion scene, mini variant, as pure data: the JS canvas
//! scene (CielScenes `idle/js/`, the path `renderFrame` takes for the mini)
//! ported to the shared display list ([`kit::frame`](super::kit::frame)).
//! The Explorer scene is this scene plus a blue ring tint and rising
//! sparks.
//!
//! Pieces: the Earth globe ([`earth`]), the rotating rings ([`rings`]) and
//! the added light, the chroma fan and the glow sparks ([`light`]).
//!
//! Paint order of one frame ([`Scene::frame`], `animate.js` `renderFrame`
//! for the mini, no zoom, linear clock):
//! 1. ring bases (the JS paints them last with `destination-over`, which
//!    puts them under everything: here they are painted first),
//! 2. disc border, the six rotating rings and the inner ring
//!    ([`rings::Rings::draw`]),
//! 3. Earth: globe, rim light, then its flare ([`earth::draw`], the flare
//!    through [`light::draw_spark`]),
//! 4. chroma fan and glow sparks ([`light::draw`]),
//! 5. edge fade, folded into every op by the builder.
//!
//! [`Scene::layers`] hands the same ops out in three [`Layers`] (the
//! bases, what the Explorer's blue tint covers, the light), so the Explorer
//! scene assembles on Idle's frame instead of a copy of it.

pub mod earth;
pub mod light;
pub mod rings;

use crate::scenes::kit::raster::Bitmap;
use earth::EarthImage;
use light::{LightImage, Spark};
use rings::Rings;

/// The mini draws at the frame's own scale (`renderFrame` has no zoom).
pub const MINI_SCENE_ZOOM: f64 = 1.0;

/// A baked image an Idle [`Op::Stamp`](crate::scenes::kit::frame::Op::Stamp)
/// draws; [`bake`] renders each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageId {
    Earth(EarthImage),
    Light(LightImage),
}

/// One draw call of an Idle frame.
pub type Op = crate::scenes::kit::frame::Op<ImageId>;
/// One Idle frame's display list, in paint order.
pub type Frame = crate::scenes::kit::frame::Frame<ImageId>;
/// Collects an Idle frame's ops (zoom [`MINI_SCENE_ZOOM`]).
pub type FrameBuilder = crate::scenes::kit::frame::FrameBuilder<ImageId>;

/// The pixels of `image` (straight RGBA).
pub fn bake(image: &ImageId) -> Bitmap {
    match image {
        ImageId::Earth(image) => earth::bake(image),
        ImageId::Light(image) => light::bake(image),
    }
}

/// One Idle frame split where the Explorer's blue tint (`drawBlueRingTint`,
/// drawn right after the Earth) begins and ends. Each layer is in paint
/// order, all three at the frame's size; [`Layers::into_frame`] is the
/// Idle frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Layers {
    pub width: f32,
    pub height: f32,
    /// The ring bases: the JS paints them after the tint with
    /// `destination-over`, so the tint never reaches them.
    pub bases: Vec<Op>,
    /// Disc border, rings, inner ring, then the Earth (globe, rim, flare):
    /// everything the tint's `source-atop` covers.
    pub under_tint: Vec<Op>,
    /// The chroma fan and the glow sparks, drawn after the tint.
    pub light: Vec<Op>,
}

impl Layers {
    /// The layers in paint order: one frame.
    pub fn into_frame(self) -> Frame {
        let mut ops = self.bases;
        ops.extend(self.under_tint);
        ops.extend(self.light);
        Frame {
            width: self.width,
            height: self.height,
            ops,
        }
    }
}

/// The scene's seeded rings, with their layout for the last frame size.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    rings: Rings,
}

impl Scene {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn rings(&self) -> &Rings {
        &self.rings
    }

    /// The display list at `ms` milliseconds of scene time (the JS
    /// `timeSeconds` is `ms / 1000`) for a `width x height` logical-pixel
    /// frame shown at `scale_factor` device pixels per logical pixel (the
    /// JS `DPR`, which sizes the globe and rim rasters).
    pub fn frame(&self, ms: f64, width: f32, height: f32, scale_factor: f32) -> Frame {
        self.layers(ms, width, height, scale_factor).into_frame()
    }

    /// [`Self::frame`]'s ops in its three [`Layers`].
    pub fn layers(&self, ms: f64, width: f32, height: f32, scale_factor: f32) -> Layers {
        let t = if ms.is_finite() { ms / 1000.0 } else { 0.0 };
        let new_builder = || FrameBuilder::new(width, height, MINI_SCENE_ZOOM);
        let mut bases = new_builder();
        self.rings.draw_bases(&mut bases);
        let mut builder = new_builder();
        self.rings.draw(&mut builder, t);
        let flare = earth::draw(&mut builder, t, f64::from(scale_factor), ImageId::Earth);
        let flare = Spark {
            x: flare.centre.0,
            y: flare.centre.1,
            size: flare.size,
            intensity: flare.intensity,
            color: flare.color,
            alpha: flare.alpha,
            ray_length: Some(flare.ray_length),
        };
        light::draw_spark(&mut builder, &flare, ImageId::Light);
        let mut light = new_builder();
        light::draw(&mut light, t, ImageId::Light);
        let under_tint = builder.finish();
        Layers {
            width: under_tint.width,
            height: under_tint.height,
            bases: bases.finish().ops,
            under_tint: under_tint.ops,
            light: light.finish().ops,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::kit::frame::{Op, Rgb};

    /// The stamps of `frame`, in order, with their index among the ops.
    fn stamps(frame: &Frame) -> Vec<(usize, ImageId)> {
        frame
            .ops
            .iter()
            .enumerate()
            .filter_map(|(at, op)| match op {
                Op::Stamp { image, .. } => Some((at, *image)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_frame_paints_bases_rings_earth_flare_then_the_fan_and_sparks() {
        let scene = Scene::new();
        let frame = scene.frame(10_000.0, 288.0, 288.0, 1.0);
        assert_eq!((frame.width, frame.height), (288.0, 288.0));

        // The ring bases first, under everything.
        let Op::Polygons { color, alpha, .. } = &frame.ops[0] else {
            panic!("{:?}", frame.ops[0]);
        };
        assert_eq!(*color, Rgb::new(1, 4, 10));
        assert!((alpha - 0.9).abs() < 1e-6);

        // Then the rings only (no stamp) up to the inner ring, then the
        // Earth, its flare, the fan and the sparks: stamps only.
        let stamps = stamps(&frame);
        let first = stamps[0].0;
        assert!(
            frame.ops[..first]
                .iter()
                .all(|op| !matches!(op, Op::Stamp { .. }))
        );
        let Op::Polyline { color, closed, .. } = &frame.ops[first - 1] else {
            panic!("{:?}", frame.ops[first - 1]);
        };
        assert_eq!((*color, *closed), (Rgb::new(210, 210, 210), true));
        assert_eq!(stamps.len(), frame.ops.len() - first);
        assert_eq!(frame.ops.len(), first + 19);

        let images: Vec<ImageId> = stamps.iter().map(|(_, image)| *image).collect();
        assert_eq!(
            images[..5],
            [
                ImageId::Earth(EarthImage::Globe {
                    longitude_step: 85,
                    side_px: 67,
                }),
                ImageId::Earth(EarthImage::Rim { side_px: 71 }),
                ImageId::Light(LightImage::SparkCore(Rgb::new(255, 255, 255))),
                ImageId::Light(LightImage::SparkRays {
                    color: Rgb::new(255, 255, 255),
                    width_step: -25,
                }),
                ImageId::Light(LightImage::Fan {
                    step: 10,
                    width_px: 288,
                    height_px: 288,
                }),
            ]
        );
        // The glow sparks: a core and a cross each.
        assert!(images[5..].iter().all(|image| matches!(
            image,
            ImageId::Light(LightImage::SparkCore(_) | LightImage::SparkRays { .. })
        )));
    }

    #[test]
    fn the_clock_is_linear_and_the_scale_sizes_the_earth_rasters() {
        let scene = Scene::new();
        let globe = |ms: f64, scale: f32| {
            stamps(&scene.frame(ms, 288.0, 288.0, scale))
                .into_iter()
                .find_map(|(_, image)| match image {
                    ImageId::Earth(EarthImage::Globe {
                        longitude_step,
                        side_px,
                    }) => Some((longitude_step, side_px)),
                    _ => None,
                })
                .expect("a globe")
        };
        assert_eq!(globe(0.0, 1.0), (0, 67));
        // 4.8 degrees a second, no ping-pong: 85.33 steps at 10 s, a whole
        // turn (640 steps) every 75 s.
        assert_eq!(globe(10_000.0, 1.0), (85, 67));
        assert_eq!(globe(85_000.0, 1.0), (85, 67));
        assert_eq!(globe(10_000.0, 2.0), (85, 132));
        assert_eq!(globe(f64::NAN, 1.0), (0, 67));
    }

    #[test]
    fn the_layers_split_the_frame_at_the_tint() {
        let scene = Scene::new();
        let layers = scene.layers(10_000.0, 288.0, 288.0, 1.0);
        let (bases, under_tint, light) = (
            layers.bases.len(),
            layers.under_tint.len(),
            layers.light.len(),
        );
        assert!(bases > 0 && under_tint > 0 && light > 0);
        // Bases: the base fill only; under the tint: rings, then the
        // Earth's four stamps (globe, rim, flare core and rays) last;
        // light: the fan first.
        assert!(
            layers
                .bases
                .iter()
                .all(|op| matches!(op, Op::Polygons { .. }))
        );
        let earth = &layers.under_tint[under_tint - 4..];
        assert!(earth.iter().all(|op| matches!(op, Op::Stamp { .. })));
        assert!(matches!(
            layers.under_tint[under_tint - 5],
            Op::Polyline { .. }
        ));
        assert!(matches!(
            layers.light[0],
            Op::Stamp {
                image: ImageId::Light(LightImage::Fan { .. }),
                ..
            }
        ));
        let frame = layers.clone().into_frame();
        assert_eq!(frame, scene.frame(10_000.0, 288.0, 288.0, 1.0));
        assert_eq!(frame.ops.len(), bases + under_tint + light);
        assert_eq!(frame.ops[..bases], layers.bases[..]);
        assert_eq!(frame.ops[bases + under_tint..], layers.light[..]);
    }

    #[test]
    fn an_empty_frame_paints_nothing_and_images_bake_by_kind() {
        assert!(Scene::new().frame(1_000.0, 0.0, 0.0, 1.0).ops.is_empty());
        let rim = EarthImage::Rim { side_px: 40 };
        assert_eq!(bake(&ImageId::Earth(rim)), earth::bake(&rim));
        let core = LightImage::SparkCore(Rgb::new(255, 250, 235));
        assert_eq!(bake(&ImageId::Light(core)), light::bake(&core));
    }
}
