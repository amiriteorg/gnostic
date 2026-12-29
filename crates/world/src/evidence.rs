//! What a number is worth. Origin belongs to each quantity and is separate from how it is being looked at.
use crate::{Clock, Digest, FramePoint, Quantity, RunId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Evidence {
    Measured,
    Fitted,
    /// Declared as part of the experiment.
    Declared,
    Derived,
    Simulated,
    Sampled,
    Illustrative,
}

impl Evidence {
    pub fn label(self) -> &'static str {
        match self {
            Self::Measured => "Measured",
            Self::Fitted => "Fitted",
            Self::Declared => "Declared",
            Self::Derived => "Derived from equations",
            Self::Simulated => "Numerically simulated",
            Self::Sampled => "Statistically sampled",
            Self::Illustrative => "Illustration only",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// What a declared sensor would register.
    Instrument,
    /// Impossible access to modelled geometry.
    Section,
    /// A computed quantity through a declared colour mapping.
    Field,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Instrument => "Instrument",
            Self::Section => "Section",
            Self::Field => "Field",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeModel {
    Static,
    Equilibrium,
    Transient,
    Recorded,
}

/// The interval a reading covers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeWindow {
    /// The model has no clock, so the reading covers no interval.
    NoClock,
    Between(Clock, Clock),
}

/// Record of one state. The run ID covers the model, its revision, the parent and the state, so a changed
/// field no longer matches its own ID.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snapshot<S> {
    pub run: RunId,
    pub parent: Option<RunId>,
    pub model: String,
    pub model_revision: u32,
    pub time: TimeModel,
    pub state: S,
    pub state_digest: Digest,
}

impl<S: Serialize> Snapshot<S> {
    pub fn new(model: &str, model_revision: u32, time: TimeModel, parent: Option<RunId>, state: S) -> Self {
        let state_digest = Digest::of(&state);
        let run = RunId::of(model, model_revision, time, parent, state_digest);
        Self { run, parent, model: model.into(), model_revision, time, state, state_digest }
    }
    pub fn is_intact(&self) -> bool {
        self.state_digest == Digest::of(&self.state)
            && self.run
                == RunId::of(&self.model, self.model_revision, self.time, self.parent, self.state_digest)
    }
}

/// Region a reading averages over.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Support {
    /// The whole specimen, for quantities such as a ring's radius.
    Specimen,
    Point(FramePoint),
    /// A square of this width in metres, lying in the frame's x-y plane.
    Square {
        at: FramePoint,
        width: f64,
    },
}

/// One reading: what, where, when, how it was obtained and how far it can be trusted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Probe<O> {
    pub run: RunId,
    pub observable: O,
    /// `None` where the model has nothing to say. Never a stand-in zero.
    pub value: Option<Quantity>,
    pub support: Support,
    pub time: TimeWindow,
    pub evidence: Evidence,
    pub method: String,
    /// Largest known numerical error in SI units. Says nothing about how well the inputs are known.
    pub numerical_error: Option<f64>,
    /// Why the value is missing, or what limits it.
    pub validity: String,
}
