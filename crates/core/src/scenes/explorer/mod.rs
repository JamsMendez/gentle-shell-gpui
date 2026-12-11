//! The Explorer Companion scene, mini variant, as pure data: the Idle scene
//! ([`idle`](super::idle)) plus a blue ring tint and a field of rising
//! sparks (CielScenes `explorer/js/`, the path `renderFrame` takes for the
//! mini). Its `earth.js` and `rings.js` differ from Idle's only in
//! optimizations that draw the same pixels, so Idle's pieces draw here.
//!
//! Pieces: the rising star sparks ([`rising_sparks`]).
//!
//! Paint order of one frame ([`Scene::frame`], `animate.js` `renderFrame`
//! for the mini, no zoom, linear clock): Idle's frame
//! ([`idle::Scene::layers`]) with its rings and Earth, flare included,
//! tinted blue ([`tint`]; the ring bases, which the JS paints after the
//! tint with `destination-over`, stay as they are), then Idle's chroma fan
//! and glow sparks, then the rising sparks, never tinted.
//!
//! The tint (`drawBlueRingTint`) is a `source-atop` fill of
//! [`BLUE_LAYER_TINT_COLOR`] at [`MINI_BLUE_TINT_ALPHA`]: over a pixel it
//! leaves the alpha and moves the colour toward the blue by
//! [`MINI_BLUE_TINT_MIX`]. GPUI has no blend modes, so the tint is mixed
//! into every op under it, colours and baked images alike
//! ([`ImageId::Tinted`]). Alpha-over averages colours, so mixing each layer
//! is mixing their sum: the same pixels, up to rounding.

pub mod rising_sparks;

use crate::scenes::idle;
use crate::scenes::kit::frame::Rgb;
use crate::scenes::kit::raster::Bitmap;

/// `BLUE_LAYER_TINT_COLOR = 'rgba(25, 120, 175, 0.75)'`: the colour.
pub const BLUE_LAYER_TINT_COLOR: Rgb = Rgb::new(25, 120, 175);
/// `BLUE_LAYER_TINT_COLOR`'s alpha.
pub const BLUE_LAYER_TINT_ALPHA: f64 = 0.75;
/// The mini lays the tint over the drawn pixels at this share of its alpha.
pub const MINI_BLUE_TINT_ALPHA: f64 = 0.55;
/// How far the tint moves a colour toward [`BLUE_LAYER_TINT_COLOR`]:
/// `0.75 * 0.55`.
pub const MINI_BLUE_TINT_MIX: f64 = BLUE_LAYER_TINT_ALPHA * MINI_BLUE_TINT_ALPHA;

/// A baked image an Explorer [`Op::Stamp`](crate::scenes::kit::frame::Op::Stamp)
/// draws: one of Idle's, as Idle bakes it or under the blue tint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageId {
    Plain(idle::ImageId),
    /// Baked, then every pixel's colour [`tint`]ed (alpha unchanged).
    Tinted(idle::ImageId),
}

impl ImageId {
    /// The Idle image it is baked from.
    pub fn idle(&self) -> &idle::ImageId {
        match self {
            ImageId::Plain(image) | ImageId::Tinted(image) => image,
        }
    }
}

/// One draw call of an Explorer frame.
pub type Op = crate::scenes::kit::frame::Op<ImageId>;
/// One Explorer frame's display list, in paint order.
pub type Frame = crate::scenes::kit::frame::Frame<ImageId>;
/// Collects an Explorer frame's ops (zoom [`idle::MINI_SCENE_ZOOM`]).
pub type FrameBuilder = crate::scenes::kit::frame::FrameBuilder<ImageId>;

/// `color` under the blue tint: [`MINI_BLUE_TINT_MIX`] of the way to
/// [`BLUE_LAYER_TINT_COLOR`].
pub fn tint(color: Rgb) -> Rgb {
    let mix = |c: u8, blue: u8| {
        let (c, blue) = (f64::from(c), f64::from(blue));
        (c + (blue - c) * MINI_BLUE_TINT_MIX).round() as u8
    };
    let blue = BLUE_LAYER_TINT_COLOR;
    Rgb::new(
        mix(color.r, blue.r),
        mix(color.g, blue.g),
        mix(color.b, blue.b),
    )
}

/// The pixels of `image` (straight RGBA).
pub fn bake(image: &ImageId) -> Bitmap {
    match image {
        ImageId::Plain(image) => idle::bake(image),
        ImageId::Tinted(image) => {
            let mut bitmap = idle::bake(image);
            for pixel in bitmap.rgba.as_chunks_mut::<4>().0 {
                let Rgb { r, g, b } = tint(Rgb::new(pixel[0], pixel[1], pixel[2]));
                pixel[..3].copy_from_slice(&[r, g, b]);
            }
            bitmap
        }
    }
}

/// The Explorer scene: Idle's seeded rings, which it draws.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    idle: idle::Scene,
}

impl Scene {
    pub fn new() -> Self {
        Self::default()
    }

    /// The display list at `ms` milliseconds of scene time for a
    /// `width x height` logical-pixel frame shown at `scale_factor`
    /// ([`idle::Scene::frame`]'s arguments).
    pub fn frame(&self, ms: f64, width: f32, height: f32, scale_factor: f32) -> Frame {
        let t = if ms.is_finite() { ms / 1000.0 } else { 0.0 };
        let layers = self.idle.layers(ms, width, height, scale_factor);
        let mut ops =
            Vec::with_capacity(layers.bases.len() + layers.under_tint.len() + layers.light.len());
        let plain = |color| color;
        ops.extend(
            layers
                .bases
                .into_iter()
                .map(|op| map_op(op, plain, ImageId::Plain)),
        );
        ops.extend(
            layers
                .under_tint
                .into_iter()
                .map(|op| map_op(op, tint, ImageId::Tinted)),
        );
        ops.extend(
            layers
                .light
                .into_iter()
                .map(|op| map_op(op, plain, ImageId::Plain)),
        );
        let mut sparks = FrameBuilder::new(width, height, idle::MINI_SCENE_ZOOM);
        rising_sparks::draw(&mut sparks, t);
        ops.extend(sparks.finish().ops);
        Frame {
            width: layers.width,
            height: layers.height,
            ops,
        }
    }
}

/// `op` with its colour through `color` and its image through `image`;
/// geometry and alpha as they are.
fn map_op(
    op: idle::Op,
    color: impl Fn(Rgb) -> Rgb,
    image: impl Fn(idle::ImageId) -> ImageId,
) -> Op {
    use crate::scenes::kit::frame::Op as O;
    match op {
        O::Circles { color: c, circles } => O::Circles {
            color: color(c),
            circles,
        },
        O::Polygons {
            color: c,
            alpha,
            polygons,
        } => O::Polygons {
            color: color(c),
            alpha,
            polygons,
        },
        O::Polyline {
            color: c,
            alpha,
            width,
            closed,
            points,
        } => O::Polyline {
            color: color(c),
            alpha,
            width,
            closed,
            points,
        },
        O::Segments {
            color: c,
            width,
            segments,
        } => O::Segments {
            color: color(c),
            width,
            segments,
        },
        O::Stamp {
            image: id,
            centre,
            half_size,
            alpha,
        } => O::Stamp {
            image: image(id),
            centre,
            half_size,
            alpha,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::idle::earth::EarthImage;
    use crate::scenes::idle::light::LightImage;
    use crate::scenes::kit::frame::Op as O;
    use rising_sparks::{RISING_SPARK_COLOR, RISING_SPARK_HEAD_COLOR};

    const WHITE: Rgb = Rgb::new(255, 255, 255);

    fn color_of<I>(op: &O<I>) -> Option<Rgb> {
        match op {
            O::Circles { color, .. }
            | O::Polygons { color, .. }
            | O::Polyline { color, .. }
            | O::Segments { color, .. } => Some(*color),
            O::Stamp { .. } => None,
        }
    }

    #[test]
    fn the_tint_moves_a_colour_0_4125_of_the_way_to_the_blue() {
        assert!((MINI_BLUE_TINT_MIX - 0.4125).abs() < 1e-12);
        // 255 + (25 - 255) * 0.4125 = 160.125, …
        assert_eq!(tint(WHITE), Rgb::new(160, 199, 222));
        assert_eq!(tint(Rgb::new(210, 210, 210)), Rgb::new(134, 173, 196));
        assert_eq!(tint(Rgb::new(0, 0, 0)), Rgb::new(10, 50, 72));
        assert_eq!(tint(BLUE_LAYER_TINT_COLOR), BLUE_LAYER_TINT_COLOR);
    }

    #[test]
    fn a_frame_is_idles_tinted_up_to_the_earth_then_the_light_and_the_rising_sparks() {
        let explorer = Scene::new().frame(10_000.0, 288.0, 288.0, 1.0);
        let idle = idle::Scene::new().layers(10_000.0, 288.0, 288.0, 1.0);
        assert_eq!((explorer.width, explorer.height), (288.0, 288.0));
        let (bases, under_tint, light) =
            (idle.bases.len(), idle.under_tint.len(), idle.light.len());

        // The ring bases stay as Idle paints them, under everything.
        let O::Polygons { color, alpha, .. } = &explorer.ops[0] else {
            panic!("{:?}", explorer.ops[0]);
        };
        assert_eq!((*color, *alpha), (Rgb::new(1, 4, 10), 0.9));
        assert_eq!(bases, 1);

        // Rings: Idle's geometry and alpha, colours tinted; the inner ring
        // (210, 210, 210) last.
        for (ours, theirs) in explorer.ops[bases..bases + under_tint]
            .iter()
            .zip(&idle.under_tint)
        {
            if let (Some(ours), Some(theirs)) = (color_of(ours), color_of(theirs)) {
                assert_eq!(ours, tint(theirs));
            }
        }
        let O::Polyline { color, alpha, .. } = &explorer.ops[bases + under_tint - 5] else {
            panic!("{:?}", explorer.ops[bases + under_tint - 5]);
        };
        let O::Polyline {
            alpha: idle_alpha, ..
        } = &idle.under_tint[under_tint - 5]
        else {
            panic!("the inner ring");
        };
        assert_eq!((*color, *alpha), (Rgb::new(134, 173, 196), *idle_alpha));

        // The Earth and its flare tinted, then the fan and the glow
        // sparks as Idle bakes them.
        let images: Vec<ImageId> = explorer.ops[bases + under_tint - 4..]
            .iter()
            .filter_map(|op| match op {
                O::Stamp { image, .. } => Some(*image),
                _ => None,
            })
            .collect();
        assert_eq!(
            images[..5],
            [
                ImageId::Tinted(idle::ImageId::Earth(EarthImage::Globe {
                    longitude_step: 85,
                    side_px: 67,
                })),
                ImageId::Tinted(idle::ImageId::Earth(EarthImage::Rim { side_px: 71 })),
                ImageId::Tinted(idle::ImageId::Light(LightImage::SparkCore(WHITE))),
                ImageId::Tinted(idle::ImageId::Light(LightImage::SparkRays {
                    color: WHITE,
                    width_step: -25,
                })),
                ImageId::Plain(idle::ImageId::Light(LightImage::Fan {
                    step: 10,
                    width_px: 288,
                    height_px: 288,
                })),
            ]
        );
        assert_eq!(images.len(), 4 + light);
        assert!(
            images[5..]
                .iter()
                .all(|image| matches!(image, ImageId::Plain(_)))
        );

        // Last, the rising sparks, never tinted: strokes, then the heads.
        let sparks = &explorer.ops[bases + under_tint + light..];
        let (heads, strokes) = sparks.split_last().expect("rising sparks at 10 s");
        assert!(!strokes.is_empty());
        assert!(strokes.iter().all(|op| matches!(
            op,
            O::Segments { color, .. } if *color == RISING_SPARK_COLOR
        )));
        assert!(matches!(heads, O::Circles { color, .. } if *color == RISING_SPARK_HEAD_COLOR));
    }

    #[test]
    fn a_tinted_image_keeps_its_alpha_and_tints_its_colour() {
        let core = idle::ImageId::Light(LightImage::SparkCore(WHITE));
        let plain = bake(&ImageId::Plain(core));
        assert_eq!(plain, idle::bake(&core));
        let tinted = bake(&ImageId::Tinted(core));
        assert_eq!((tinted.width, tinted.height), (plain.width, plain.height));
        let middle = plain.width / 2;
        let [r, g, b, a] = plain.pixel(middle, middle);
        assert_eq!((r, g, b), (255, 255, 255));
        assert!(a > 0);
        assert_eq!(tinted.pixel(middle, middle), [160, 199, 222, a]);
        for (ours, theirs) in tinted.rgba.chunks(4).zip(plain.rgba.chunks(4)) {
            assert_eq!(ours[3], theirs[3]);
        }
        assert_eq!(ImageId::Tinted(core).idle(), &core);
    }

    #[test]
    fn an_empty_frame_paints_nothing() {
        assert!(Scene::new().frame(1_000.0, 0.0, 0.0, 1.0).ops.is_empty());
    }
}
