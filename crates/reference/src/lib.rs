//! Scenes made of exact solids, and an offline path tracer in f64 that says what a camera would receive from them.
//!
//! Light is carried at three wavelengths that never mix. Radiance is in arbitrary linear units.
pub mod electron;
pub mod matter;
pub mod path;
pub mod relief;
pub mod solid;
pub mod surface;

pub use electron::{Beam, Element, Target};
pub use matter::{Layered, Matter, Measured, Shadowing};
pub use path::{BOUNCES, Backdrop, Camera, Floor, Image, Lens, Light, Scene, Sky};
pub use relief::{Cloth, Grain, Pattern, Relief};
pub use solid::{Bvh, Clip, Hit, Hole, Kind, Lattice, Node, Ray, Sight, Solid, Within};

pub type Rgb = [f64; 3];
