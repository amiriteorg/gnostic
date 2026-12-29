//! Newton's rings: a plano-convex lens above a flat plate, at normal incidence, in one wavelength.
pub mod film;
pub mod fixtures;
pub mod model;
pub mod scene;

pub use film::Film;
pub use model::{Action, Observable, Rings, RingsState};

/// Limits of the reference case, shown wherever a reading is inspected.
pub const ASSUMPTIONS: [&str; 7] = [
    "Light arrives at normal incidence, in a single wavelength with unlimited coherence.",
    "At each point the gap is treated as a film between parallel surfaces. The real slope reaches 1 in 100 at the edge.",
    "Both pieces of glass have the same index, and neither absorbs.",
    "Surfaces are perfectly smooth: no roughness and no dust.",
    "The lens is not flattened where it touches the plate.",
    "Reflections from the outer faces of the glass are left out.",
    "Inputs are declared, not measured. No laboratory image has been compared.",
];
