//! T16 (stub): the green mini nebula, a CPU raster of the WebGL shader's
//! mini branch, owned by this file alone.
//!
//! Source: `processing/js/nebula.js:19-123` (`NEBULA_FRAGMENT_SHADER`; the
//! mini branch is `:113-122`), `renderNebula` `:230-256`, `resizeNebula`
//! `:223-228`; tuning `config.js:250-264`. Everything up to the shader's
//! `density` is shared with Raphael and already ported:
//! [`kit::nebula`](crate::scenes::kit::nebula) ([`Flow::at`], [`Flow::sample`],
//! [`square_radius`], [`frag_coord`], [`refresh_step`], [`step_ms`],
//! [`mini_nebula_side_px`], GLSL `mix` / `smoothstep`). Raphael's gold
//! raster ([`raphael::nebula`](crate::scenes::raphael::nebula)) is the
//! model to follow.
//!
//! Public API (T20 calls exactly these):
//!
//! - `pub fn bake(step: u16, side_px: u16) -> Bitmap`: the
//!   [`ImageId::Nebula`](super::ImageId::Nebula) bitmap as that variant
//!   documents (per-pixel green, straight RGBA, `side_px` square). Pure
//!   and thread-safe (the app bakes it off the UI thread).
//! - `pub fn draw(builder: &mut FrameBuilder, ms: f64)`: nothing on an
//!   empty frame; otherwise `builder.stamp_screen(ImageId::Nebula { step:
//!   refresh_step(ms), side_px: mini_nebula_side_px(min_d) },
//!   builder.centre(), min_d / 2.0, 1.0)`. The nebula is its own canvas
//!   centred on the frame (not on the scene's off-centre point) and the
//!   edge fade does not touch it.
//!
//! [`Flow::at`]: crate::scenes::kit::nebula::Flow::at
//! [`Flow::sample`]: crate::scenes::kit::nebula::Flow::sample
//! [`square_radius`]: crate::scenes::kit::nebula::square_radius
//! [`frag_coord`]: crate::scenes::kit::nebula::frag_coord
//! [`refresh_step`]: crate::scenes::kit::nebula::refresh_step
//! [`step_ms`]: crate::scenes::kit::nebula::step_ms
//! [`mini_nebula_side_px`]: crate::scenes::kit::nebula::mini_nebula_side_px

use crate::scenes::kit::raster::Bitmap;

/// Stub until T16: an empty bitmap.
pub fn bake(_step: u16, _side_px: u16) -> Bitmap {
    Bitmap::default()
}
