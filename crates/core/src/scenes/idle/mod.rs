//! The Idle Companion scene, mini variant, as pure data: the JS canvas
//! scene (CielScenes `idle/js/`, the path `renderFrame` takes for the mini)
//! ported to the shared display list ([`kit::frame`](super::kit::frame)).
//! The Explorer scene is this scene plus a blue ring tint and rising
//! sparks.
//!
//! Pieces: the Earth globe ([`earth`]), the rotating rings ([`rings`]) and
//! the added light, the chroma fan and the glow sparks ([`light`]).

pub mod earth;
pub mod light;
pub mod rings;
