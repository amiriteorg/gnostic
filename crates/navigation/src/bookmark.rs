use gnostic_world::{FrameError, FrameId, FramePoint, FrameTree, Vec3};
use serde::{Deserialize, Serialize};

/// A material point. It is stored in the frame of the body it sits on, so it moves only if that body moves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bookmark {
    pub name: String,
    /// The body the point is fixed to, for people.
    pub body: String,
    pub point: FramePoint,
}

impl Bookmark {
    pub fn position(&self, frames: &FrameTree, seen_from: FrameId) -> Result<Vec3, FrameError> {
        frames.convert(self.point, seen_from)
    }
}
