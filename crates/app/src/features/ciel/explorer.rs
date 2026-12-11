//! The native Explorer scene (mini variant): the frames of
//! [`gentle_core::scenes::explorer::Scene`] (Idle's under a blue tint, plus
//! rising sparks) painted by the native scene painter ([`SceneView`]). Its
//! images are Idle's, plain or tinted, and stream as Idle's do: the globe
//! (tinted) and the chroma fan, each baked off the UI thread one at a time;
//! the rest holds still and is cached by id.

use gentle_core::scenes::explorer::{self, Frame, ImageId, Scene};
use gentle_core::scenes::kit::raster::Bitmap;

use super::idle::Idle;
use super::painter::{SceneModel, SceneView};

/// The debug selector of the native Explorer scene, where it draws.
pub const SELECTOR: &str = "ciel-explorer-scene";

/// The Explorer scene as the painter draws it.
#[derive(Default)]
pub struct Explorer(Scene);

impl SceneModel for Explorer {
    type Image = ImageId;

    const SELECTOR: &'static str = SELECTOR;

    const ALERT_SCENE: gentle_core::scenes::alert::overlay::AlertScene =
        gentle_core::scenes::alert::overlay::AlertScene::Explorer;

    fn frame(&self, ms: f64, width: f32, height: f32, scale_factor: f32) -> Frame {
        self.0.frame(ms, width, height, scale_factor)
    }

    /// Idle's streams: a tinted globe streams as Idle's globe does.
    fn stream(image: &ImageId) -> Option<u8> {
        Idle::stream(image.idle())
    }

    fn bake(image: &ImageId) -> Bitmap {
        explorer::bake(image)
    }
}

/// The native Explorer scene in the Companion block.
pub type ExplorerView = SceneView<Explorer>;

#[cfg(test)]
mod tests {
    use super::*;
    use gentle_core::scenes::idle::ImageId as IdleImage;
    use gentle_core::scenes::idle::earth::EarthImage;
    use gentle_core::scenes::idle::light::LightImage;

    #[test]
    fn the_tinted_globe_and_the_fan_stream_apart_and_the_rest_holds_still() {
        let globe = IdleImage::Earth(EarthImage::Globe {
            longitude_step: 85,
            side_px: 67,
        });
        let fan = IdleImage::Light(LightImage::Fan {
            step: 10,
            width_px: 288,
            height_px: 288,
        });
        let tinted_globe = Explorer::stream(&ImageId::Tinted(globe));
        assert_eq!(tinted_globe, Idle::stream(&globe));
        assert!(tinted_globe.is_some());
        let fan = Explorer::stream(&ImageId::Plain(fan));
        assert!(fan.is_some());
        assert_ne!(tinted_globe, fan);
        let rim = ImageId::Tinted(IdleImage::Earth(EarthImage::Rim { side_px: 71 }));
        assert_eq!(Explorer::stream(&rim), None);
    }
}
