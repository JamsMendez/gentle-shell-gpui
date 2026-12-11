//! Scene-agnostic building blocks of the native Companion scenes: the
//! display list and its builder ([`frame`]), shared math ([`math`]), the
//! mini edge fade ([`edge_fade`]), raster helpers ([`raster`]), the seeded
//! script glyphs ([`script_glyphs`]), glowing lines ([`glow`]) and the
//! nebula shader's density core ([`nebula`]).

pub mod edge_fade;
pub mod frame;
pub mod glow;
pub mod math;
pub mod nebula;
pub mod raster;
pub mod script_glyphs;
