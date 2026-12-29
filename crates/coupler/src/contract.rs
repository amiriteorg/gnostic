//! The contract between the runner and a solver. Every handle is owned, so a solver may live in another process.
use crate::Signal;
use gnostic_world::{Digest, PortKind};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{collections::BTreeMap, sync::Arc};

pub type Tick = i64;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Window {
    pub start: Tick,
    pub end: Tick,
    /// How many intervals the shared grid has. Fewer when the window is only a few ticks long.
    pub parts: u32,
    pub tick_s: f64,
    /// Counts every attempt. Work that comes back under another number is stale.
    pub attempt: u64,
}
impl Window {
    pub fn grid(&self) -> Vec<Tick> {
        let (n, len) = (self.parts as i64, self.end - self.start);
        let mut g: Vec<_> =
            (0..=n).map(|i| self.start + (len as i128 * i as i128 / n as i128) as i64).collect();
        g.dedup();
        g
    }
    pub fn seconds(&self) -> f64 {
        (self.end - self.start) as f64 * self.tick_s
    }
}

/// What a port sends. At an electrical pair one side sends the voltage and the other the current.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gives {
    /// Voltage relative to the paired return.
    Voltage,
    /// Current into this participant.
    Current,
    /// Heat leaving this participant, as joules since the window began.
    Heat,
    /// Heat arriving.
    TakesHeat,
    Temperature,
    TakesTemperature,
}
impl Gives {
    pub fn fits(self, kind: PortKind) -> bool {
        match kind {
            PortKind::ElectricalPair => matches!(self, Self::Voltage | Self::Current),
            PortKind::Energy => matches!(self, Self::Heat | Self::TakesHeat),
            PortKind::Temperature => matches!(self, Self::Temperature | Self::TakesTemperature),
        }
    }
    pub fn sends(self) -> bool {
        !matches!(self, Self::TakesHeat | Self::TakesTemperature)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PortSpec {
    pub name: String,
    pub gives: Gives,
    /// The reference node for a voltage, the direction of a positive flow, or the zero of a scale.
    pub reference: String,
    /// Where on the specimen the value holds.
    pub support: String,
}

/// What a solver is, before it is asked to do anything.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelSpec {
    pub name: String,
    pub revision: u32,
    pub equations: Vec<String>,
    pub regime: String,
    pub spatial_support: String,
    pub state: Vec<String>,
    pub ports: Vec<PortSpec>,
    /// Loss mechanisms this participant charges. No other participant may charge the same one.
    pub losses: Vec<String>,
    pub omitted: Vec<String>,
    pub deterministic: bool,
    pub max_step_ticks: Tick,
    pub local_tolerance: f64,
    /// Changing one of these makes earlier results invalid.
    pub invalidated_by: Vec<String>,
}

/// A complete state, carried by value and named by its content.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StateRef {
    pub participant: String,
    pub tick: Tick,
    pub digest: Digest,
    pub text: Arc<str>,
}
impl StateRef {
    pub fn of<T: Serialize>(participant: &str, tick: Tick, state: &T) -> Self {
        let text = serde_json::to_string(state).expect("plain data serialises");
        Self {
            participant: participant.into(),
            tick,
            digest: Digest::of_bytes(text.as_bytes()),
            text: text.into(),
        }
    }
    /// Read the state back, refusing one that was altered or belongs to someone else.
    pub fn open<T: DeserializeOwned>(&self, participant: &str) -> Result<T, Fault> {
        if self.participant != participant {
            return Err(Fault::Corrupt(format!("{participant} was given a state of {}", self.participant)));
        }
        if Digest::of_bytes(self.text.as_bytes()) != self.digest {
            return Err(Fault::Corrupt(format!("a state of {participant} does not match its digest")));
        }
        serde_json::from_str(&self.text).map_err(|e| Fault::Corrupt(e.to_string()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepLimit {
    /// The next instant this participant must not step across.
    pub until: Tick,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TrialId(pub u64);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub tick: Tick,
    pub name: String,
}

/// Signed energy in joules for one window.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ledger {
    /// Energy that entered through each port. Exported heat is negative.
    pub ports: BTreeMap<String, f64>,
    /// Energy that entered from outside the experiment. Negative when it left.
    pub sources: BTreeMap<String, f64>,
    /// Energy turned to heat, by mechanism.
    pub losses: BTreeMap<String, f64>,
    /// The part of those losses that no port exported.
    pub kept: f64,
    /// Change in stored energy.
    pub stored: f64,
}
impl Ledger {
    /// Entering minus leaving minus the change in store.
    pub fn imbalance(&self) -> f64 {
        self.ports.values().sum::<f64>() + self.sources.values().sum::<f64>() - self.kept - self.stored
    }
    pub fn gross(&self) -> f64 {
        self.ports.values().chain(self.sources.values()).map(|v| v.abs()).sum::<f64>()
    }
    pub fn add(&mut self, o: &Self) {
        for (mine, theirs) in
            [(&mut self.ports, &o.ports), (&mut self.sources, &o.sources), (&mut self.losses, &o.losses)]
        {
            for (k, v) in theirs {
                *mine.entry(k.clone()).or_default() += v;
            }
        }
        self.stored += o.stored;
        self.kept += o.kept;
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trial {
    pub id: TrialId,
    pub attempt: u64,
    /// Where the trial stopped: the end of the window, or an earlier event.
    pub reached: Tick,
    pub candidate: StateRef,
    /// What each sending port sent, on the window's grid.
    pub sent: BTreeMap<String, Signal>,
    /// Curves for recording, on the same grid.
    pub traces: BTreeMap<String, Signal>,
    pub ledger: Ledger,
    pub steps: u32,
    /// Largest estimated step error over its tolerance. At most 1 to pass.
    pub local_error: f64,
    pub event: Option<Event>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fault {
    /// Work from an earlier attempt, or a trial that is not the pending one.
    Stale(String),
    Corrupt(String),
    NotFinite(String),
    /// Outside the range the model was checked for.
    OutOfRange(String),
    Diverged(String),
    /// The solver itself is gone.
    Crashed(String),
    Unsupported(String),
}
impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (kind, why) = match self {
            Self::Stale(s) => ("stale", s),
            Self::Corrupt(s) => ("corrupt", s),
            Self::NotFinite(s) => ("not finite", s),
            Self::OutOfRange(s) => ("out of range", s),
            Self::Diverged(s) => ("diverged", s),
            Self::Crashed(s) => ("crashed", s),
            Self::Unsupported(s) => ("unsupported", s),
        };
        write!(f, "{kind}: {why}")
    }
}
impl std::error::Error for Fault {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Probe {
    pub name: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    pub tick: Tick,
    pub value: f64,
    pub unit: String,
}

pub type Waveforms = BTreeMap<String, Signal>;

pub trait Participant: Send {
    fn describe(&self) -> ModelSpec;
    fn checkpoint(&self) -> Result<StateRef, Fault>;
    fn restore(&mut self, state: &StateRef) -> Result<(), Fault>;
    fn propose_step(&self, now: Tick) -> StepLimit;
    fn trial(&mut self, window: Window, input: &Waveforms) -> Result<Trial, Fault>;
    fn commit(&mut self, trial: TrialId) -> Result<StateRef, Fault>;
    fn observe(&self, state: &StateRef, request: &Probe) -> Result<Sample, Fault>;
}
