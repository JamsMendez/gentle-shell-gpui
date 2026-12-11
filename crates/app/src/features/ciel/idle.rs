//! The native Idle scene (mini variant): the frames of
//! [`gentle_core::scenes::idle::Scene`] painted by the native scene painter
//! ([`SceneView`]). Two images change as it runs and stream, baked off the
//! UI thread one at a time while the newest ready one draws (so GPUI's
//! atlas holds one of each): the globe, a new longitude step about every
//! 117 ms, and the chroma fan, a new flow step every 100 ms (about 3 ms a
//! bake at 288 px). The rim and the sparks hold still and are cached by id.
//! The rings, which only turn, draw from masks once they keep their shape.

use gentle_core::scenes::idle::earth::EarthImage;
use gentle_core::scenes::idle::light::LightImage;
use gentle_core::scenes::idle::{self, Frame, ImageId, Scene};
use gentle_core::scenes::kit::raster::Bitmap;

use super::painter::{SceneModel, SceneView};

/// The debug selector of the native Idle scene, where it draws.
pub const SELECTOR: &str = "ciel-idle-scene";

/// The globe's stream ([`SceneModel::stream`]).
const GLOBE: u8 = 0;
/// The chroma fan's stream.
const FAN: u8 = 1;

/// The Idle scene as the painter draws it.
#[derive(Default)]
pub struct Idle(Scene);

impl SceneModel for Idle {
    type Image = ImageId;

    const SELECTOR: &'static str = SELECTOR;

    const ALERT_SCENE: gentle_core::scenes::alert::overlay::AlertScene =
        gentle_core::scenes::alert::overlay::AlertScene::Idle;

    fn frame(&self, ms: f64, width: f32, height: f32, scale_factor: f32) -> Frame {
        self.0.frame(ms, width, height, scale_factor)
    }

    fn stream(image: &ImageId) -> Option<u8> {
        match image {
            ImageId::Earth(EarthImage::Globe { .. }) => Some(GLOBE),
            ImageId::Light(LightImage::Fan { .. }) => Some(FAN),
            _ => None,
        }
    }

    fn bake(image: &ImageId) -> Bitmap {
        idle::bake(image)
    }
}

/// The native Idle scene in the Companion block.
pub type IdleView = SceneView<Idle>;

#[cfg(test)]
mod tests {
    use super::*;
    use gentle_core::scenes::kit::frame::Rgb;

    #[test]
    fn the_globe_and_the_fan_stream_and_the_rest_holds_still() {
        let globe = ImageId::Earth(EarthImage::Globe {
            longitude_step: 85,
            side_px: 67,
        });
        let fan = ImageId::Light(LightImage::Fan {
            step: 10,
            width_px: 288,
            height_px: 288,
        });
        assert_eq!(Idle::stream(&globe), Some(GLOBE));
        assert_eq!(Idle::stream(&fan), Some(FAN));
        assert_ne!(GLOBE, FAN);
        let rim = ImageId::Earth(EarthImage::Rim { side_px: 71 });
        let core = ImageId::Light(LightImage::SparkCore(Rgb::new(255, 255, 255)));
        assert_eq!(Idle::stream(&rim), None);
        assert_eq!(Idle::stream(&core), None);
    }
}
