//! Glyph outlines the overlay fills as polygons: the titles "FAILED" and
//! "WARNING" in Archivo Black and the modules' monospace text.

use super::AlertKind;
use crate::scenes::kit::frame::ScenePoint;

/// One glyph run laid out in em units (1.0 = the font size), y down from
/// the alphabetic baseline, x from the run's left edge, as convex pieces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GlyphRun {
    /// Advance width of the whole run, in em.
    pub advance: f64,
    /// Convex pieces (triangles are fine), in em.
    pub pieces: Vec<Vec<ScenePoint>>,
}

/// The title run for `kind`, in Archivo Black.
pub fn title(_kind: AlertKind) -> GlyphRun {
    GlyphRun::default()
}

/// `text` in the modules' monospace face (characters `0-9`, `:`, space).
pub fn module_text(_text: &str) -> GlyphRun {
    GlyphRun::default()
}
