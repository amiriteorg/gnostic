//! How a computed quantity becomes something to look at: averaging over a pixel, the display transform, and
//! declared colour mappings. Knows nothing about solvers or particular experiments.
pub mod colour;
pub mod footprint;

pub use colour::{FieldMap, spectral_rgb, srgb8};
pub use footprint::Patch;
