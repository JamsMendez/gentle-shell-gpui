//! Raphael's display list: the shared [`kit::frame`](crate::scenes::kit::frame)
//! types bound to Raphael's baked images ([`ImageId`]).

pub use crate::scenes::kit::frame::{Circle, LineCap, Point, Rgb, SceneLine, ScenePoint, Segment};

use super::central_core::RadialImage;

/// One draw call of a Raphael frame.
pub type Op = crate::scenes::kit::frame::Op<ImageId>;
/// One Raphael frame's display list, in paint order.
pub type Frame = crate::scenes::kit::frame::Frame<ImageId>;
/// Collects a Raphael frame's ops (zoom [`MINI_SCENE_ZOOM`](super::MINI_SCENE_ZOOM)).
pub type FrameBuilder = crate::scenes::kit::frame::FrameBuilder<ImageId>;

/// `WALLPAPER_PULSE_GLOW_LEVELS` (`sprites.js`): a pulsing glow is baked
/// at `level / LEVELS` for `level` in `0..=LEVELS` and the two nearest
/// levels are cross-faded.
pub const WALLPAPER_PULSE_GLOW_LEVELS: u8 = 8;
/// `WALLPAPER_DISC_GLOW_STEP` (`sprites.js`): glows are baked per 3% step
/// of `shadowBlur / shape radius`, so one bake serves every size.
pub const WALLPAPER_DISC_GLOW_STEP: f64 = 1.03;
/// `WALLPAPER_DISC_GLOW_RADIUS` (`sprites.js`): the shape radius glows are
/// baked at, in bake pixels.
pub const WALLPAPER_DISC_GLOW_RADIUS: f64 = 64.0;

/// A baked image a [`Op::Stamp`] draws. Every id is size independent: the
/// stamp's `half_size` scales it. [`raster::bake`](super::raster::bake)
/// rasterizes each one as its variant's spec function documents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageId {
    /// A radial-gradient disc of unit radius; pixels follow
    /// [`RadialImage::alpha_at`] tinted with
    /// [`RadialGradient::color`](super::central_core::RadialGradient::color).
    Radial(RadialImage),
    /// The hexadecagon's glow (its core stroke's `shadowBlur`, without the
    /// stroke) at pulse `level / WALLPAPER_PULSE_GLOW_LEVELS`; geometry from
    /// [`hexadecagon_glow_bake`](super::hexadecagon::hexadecagon_glow_bake).
    HexadecagonGlow { level: u8, blur_step: i16 },
    /// The central core's added light (inner bloom, hot halo, hot disc and
    /// its `shadowBlur`, summed as the JS `lighter` does) at pulse
    /// `level / WALLPAPER_PULSE_GLOW_LEVELS`; geometry from
    /// [`core_light_bake`](super::central_core::core_light_bake). Per size,
    /// at most 27 ids: nine levels times three size steps.
    CoreLight { level: u8, size_step: i16 },
    /// The five glyph-ring delimiters' glow (their `shadowBlur`, without the
    /// circles), with the edge fade folded in; geometry from
    /// [`glyph_ring_delimiter_glow_bake`](super::glyph_rings::glyph_ring_delimiter_glow_bake).
    GlyphRingDelimiterGlow { blur_step: i16, width_step: i16 },
    /// The mini's base disc of unit radius (its soft edge's outer radius),
    /// with the edge fade folded in; pixels from
    /// [`mini_scene_base_alpha`](super::scene_base::mini_scene_base_alpha).
    MiniSceneBase,
    /// Frame `step` of the gold mini nebula, `side_px` pixels square:
    /// [`nebula::render`](super::nebula::render) at
    /// [`step_ms`](super::nebula::step_ms)`(step)`.
    MiniNebula { step: u16, side_px: u16 },
}
