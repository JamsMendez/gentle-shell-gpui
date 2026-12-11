//! The native Raphael scene (mini variant): the frames of
//! [`gentle_core::scenes::raphael::Scene`] painted by the native scene
//! painter ([`SceneView`]). Its nebula changes every 100 ms and is the one
//! stream of images baked off the UI thread; every other image holds still
//! and is cached by id.

use gentle_core::scenes::kit::raster::Bitmap;
use gentle_core::scenes::raphael::Scene;
use gentle_core::scenes::raphael::frame::{Frame, ImageId};
use gentle_core::scenes::raphael::raster;

use super::painter::{SceneModel, SceneView};

/// The debug selector of the native Raphael scene, where it draws.
pub const SELECTOR: &str = "ciel-raphael-scene";

/// The Raphael scene as the painter draws it.
#[derive(Default)]
pub struct Raphael(Scene);

impl SceneModel for Raphael {
    type Image = ImageId;

    const SELECTOR: &'static str = SELECTOR;

    const ALERT_SCENE: gentle_core::scenes::alert::overlay::AlertScene =
        gentle_core::scenes::alert::overlay::AlertScene::Raphael;

    fn frame(&self, ms: f64, width: f32, height: f32, _scale_factor: f32) -> Frame {
        self.0.frame(ms, width, height)
    }

    fn stream(image: &ImageId) -> Option<u8> {
        matches!(image, ImageId::MiniNebula { .. }).then_some(0)
    }

    fn bake(image: &ImageId) -> Bitmap {
        raster::bake(image)
    }
}

/// The native Raphael scene in the Companion block.
pub type RaphaelView = SceneView<Raphael>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_nebula_streams() {
        let nebula = ImageId::MiniNebula {
            step: 3,
            side_px: 108,
        };
        assert_eq!(Raphael::stream(&nebula), Some(0));
        assert_eq!(Raphael::stream(&ImageId::MiniSceneBase), None);
        let light = ImageId::CoreLight {
            level: 2,
            size_step: 0,
        };
        assert_eq!(Raphael::stream(&light), None);
    }
}
