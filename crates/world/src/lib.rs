//! Immutable state: identities, evidence, snapshots. Holds no GPU handles and no domain equations.
pub mod evidence;
pub mod experiment;
pub mod gate;
pub mod id;

pub use evidence::{Evidence, Mode, Probe, Snapshot, Support, TimeModel, TimeWindow};
pub use experiment::{Experiment, PortKind, Refusal};
pub use gate::{Gate, Level, Rule};
pub use gnostic_frames as frame;
pub use gnostic_frames::{FrameError, FrameId, FramePoint, FrameTree, Transform, Vec3};
pub use gnostic_units::*;
pub use id::{Digest, RunId};
