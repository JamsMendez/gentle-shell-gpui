//! The native Processing scene (mini variant): the frames of
//! [`gentle_core::scenes::processing::Scene`] painted by the native scene
//! painter ([`SceneView`]). Its green nebula changes every 100 ms (about
//! 12 ms a bake at 288 px) and is the one stream of images, baked off the
//! UI thread while the newest ready one draws; the base disc and the core's
//! glows hold still and are cached by id. Everything else (sphere, bands,
//! orbit blocks, octagon, tetrahedron, rays, spokes) is paths drawn anew
//! each frame: it turns about the off-centre scene centre, so nothing
//! settles into a mask.

use gentle_core::scenes::kit::raster::Bitmap;
use gentle_core::scenes::processing::{self, Frame, ImageId, Scene};

use super::painter::{SceneModel, SceneView};

/// The debug selector of the native Processing scene, where it draws.
pub const SELECTOR: &str = "ciel-processing-scene";

/// The Processing scene as the painter draws it.
#[derive(Default)]
pub struct Processing(Scene);

impl SceneModel for Processing {
    type Image = ImageId;

    const SELECTOR: &'static str = SELECTOR;

    const ALERT_SCENE: gentle_core::scenes::alert::overlay::AlertScene =
        gentle_core::scenes::alert::overlay::AlertScene::Processing;

    fn frame(&self, ms: f64, width: f32, height: f32, scale_factor: f32) -> Frame {
        self.0.frame(ms, width, height, scale_factor)
    }

    fn stream(image: &ImageId) -> Option<u8> {
        matches!(image, ImageId::Nebula { .. }).then_some(0)
    }

    fn bake(image: &ImageId) -> Bitmap {
        processing::bake(image)
    }
}

/// The native Processing scene in the Companion block.
pub type ProcessingView = SceneView<Processing>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_nebula_streams() {
        let nebula = ImageId::Nebula {
            step: 3,
            side_px: 130,
        };
        assert_eq!(Processing::stream(&nebula), Some(0));
        assert_eq!(Processing::stream(&ImageId::SceneBase), None);
        assert_eq!(Processing::stream(&ImageId::CoreGlow), None);
        assert_eq!(
            Processing::stream(&ImageId::CoreDiscGlow { blur_step: 0 }),
            None
        );
    }
}
