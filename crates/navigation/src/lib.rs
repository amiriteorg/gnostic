//! Where the observer is and what they point at. Reads geometry, never changes physical state.
pub mod bookmark;
pub mod flight;
pub mod orbit;
pub mod stress;
pub mod view;

pub use bookmark::Bookmark;
pub use flight::Flight;
pub use orbit::Orbit;
pub use view::{Limits, Ray, View, Viewport, scale_bar};
