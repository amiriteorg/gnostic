use gnostic_world::{Probe, RunId, Snapshot, Support, TimeModel};
use serde::{Serialize, de::DeserializeOwned};
use std::fmt::Debug;

/// Why an input, a reading or an action was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub field: &'static str,
    pub reason: String,
}
impl Diagnostic {
    pub fn new(field: &'static str, reason: impl Into<String>) -> Self {
        Self { field, reason: reason.into() }
    }
}
impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.field, self.reason)
    }
}
impl std::error::Error for Diagnostic {}

/// The internal contract between an experiment and everything that uses it.
pub trait Model: Clone + Debug + PartialEq {
    type State: Clone + Debug + PartialEq + Serialize + DeserializeOwned;
    type Observable: Clone + Debug + PartialEq + Serialize + DeserializeOwned;
    type Action;
    const NAME: &'static str;
    const REVISION: u32;
    const TIME: TimeModel;

    /// Everything wrong with these inputs. Empty means they are accepted.
    fn validate(state: &Self::State) -> Vec<Diagnostic>;
    fn sample(
        snapshot: &Snapshot<Self::State>,
        support: Support,
        observable: &Self::Observable,
    ) -> Result<Probe<Self::Observable>, Diagnostic>;
    /// The state after an action. The caller forks a run from it.
    fn intervene(state: &Self::State, action: Self::Action) -> Result<Self::State, Diagnostic>;

    fn snapshot(parent: Option<RunId>, state: Self::State) -> Result<Snapshot<Self::State>, Diagnostic> {
        match Self::validate(&state).into_iter().next() {
            Some(problem) => Err(problem),
            None => Ok(Snapshot::new(Self::NAME, Self::REVISION, Self::TIME, parent, state)),
        }
    }
    /// Only transient models have a next instant.
    fn advance(_: &Snapshot<Self::State>) -> Result<Snapshot<Self::State>, Diagnostic> {
        Err(Diagnostic::new(
            "time",
            format!("a {:?} model has no clock to advance", Self::TIME).to_lowercase(),
        ))
    }
}
