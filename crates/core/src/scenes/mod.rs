//! The Companion's native scenes: pure scene models (seeded data, geometry,
//! clocks, CPU rasters) that each produce a renderer-agnostic display list
//! the app paints with GPUI. [`kit`] holds what every scene shares.

pub mod alert;
pub mod explorer;
pub mod idle;
pub mod kit;
pub mod processing;
pub mod raphael;
