//! The Companion's alert overlay (`shared/js/alert-overlay.js`, the keyed
//! mini path the app always took) as a native display list drawn above
//! whichever scene shows: "failed" when a tool, test or command fails and
//! "warning" while a decision waits for the user.
//!
//! Pieces: the overlay's themes, timeline and layout ([`overlay`]), the
//! title and module glyph outlines ([`glyphs`]) and the see-through raster
//! that would let the scene show inside the letters ([`see_through`],
//! left out for its cost: an empty placeholder).

pub mod glyphs;
pub mod overlay;
pub mod see_through;

/// Which alert the overlay shows (`THEMES` in `alert-overlay.js:65-91`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AlertKind {
    Failed,
    Warning,
}
