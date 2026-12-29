//! Scenes made of exact solids, and an offline path tracer in f64 that says what a camera would receive from them.
//!
//! Light is carried at three wavelengths that never mix. Radiance is in arbitrary linear units.
pub mod matter;
pub mod path;
pub mod solid;

pub use matter::{Matter, Measured, Shadowing};
pub use path::{BOUNCES, Camera, Image, Light, Scene, Sky};
pub use solid::{Bvh, Clip, Hit, Hole, Kind, Lattice, Node, Ray, Solid};

pub type Rgb = [f64; 3];
