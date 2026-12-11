//! Scene-agnostic building blocks of the native Companion scenes: the
//! display list and its builder ([`frame`]), shared math ([`math`]), the
//! mini edge fade ([`edge_fade`]), raster helpers ([`raster`]) and the
//! seeded script glyphs ([`script_glyphs`]).

pub mod edge_fade;
pub mod frame;
pub mod math;
pub mod raster;
pub mod script_glyphs;
