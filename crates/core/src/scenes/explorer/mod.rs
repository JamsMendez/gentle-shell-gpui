//! The Explorer Companion scene, mini variant, as pure data: the Idle scene
//! ([`idle`](super::idle)) plus a blue ring tint and a field of rising
//! sparks (CielScenes `explorer/js/`, the path `renderFrame` takes for the
//! mini). The scene assembly and the tint come with the scene; this module
//! holds the Explorer-only layers.
//!
//! Pieces: the rising star sparks ([`rising_sparks`]).

pub mod rising_sparks;
