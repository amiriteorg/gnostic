//! A receipt holds everything needed to repeat a set of readings, sealed with a digest of its own contents.
use crate::{Diagnostic, History, Model};
use gnostic_world::{Digest, Probe, Snapshot};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

pub const SCHEMA: &str = "gnostic.receipt.v1";
/// Readings are closed forms evaluated with the same software maths everywhere, so replays should agree exactly.
/// This is the most a value may differ and still count as recovered.
pub const REPLAY_TOLERANCE: f64 = 1e-12;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Backend {
    /// "cpu", or the graphics API in use.
    pub api: String,
    pub adapter: String,
    pub driver: String,
    pub os: String,
    pub arch: String,
}
impl Backend {
    pub fn cpu() -> Self {
        Self { api: "cpu".into(), adapter: "none".into(), driver: "none".into(), ..Self::host() }
    }
    pub fn host() -> Self {
        let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
        Self {
            os: if os.is_empty() || os == "unknown" { "browser" } else { os }.into(),
            arch: arch.into(),
            ..Self::default()
        }
    }
}

/// A numerical check and the limit it was held to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub name: String,
    pub worst: f64,
    pub limit: f64,
    pub samples: usize,
}
impl Check {
    pub fn new(name: impl Into<String>, limit: f64, errors: impl IntoIterator<Item = f64>) -> Self {
        let (mut worst, mut samples) = (0.0f64, 0);
        for e in errors {
            // A NaN must fail the check, and `max` would drop it.
            worst = if e.is_nan() || worst.is_nan() { f64::NAN } else { worst.max(e.abs()) };
            samples += 1;
        }
        Self { name: name.into(), worst: if worst.is_nan() { f64::MAX } else { worst }, limit, samples }
    }
    pub fn passed(&self) -> bool {
        self.samples > 0 && self.worst <= self.limit
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound = "")]
pub struct Receipt<M: Model, V: Serialize + DeserializeOwned> {
    pub schema: String,
    pub pack: String,
    pub version: String,
    pub backend: Backend,
    pub assumptions: Vec<String>,
    pub seeds: Vec<u64>,
    pub replay_tolerance: f64,
    pub log: Vec<String>,
    pub runs: Vec<Snapshot<M::State>>,
    pub probes: Vec<Probe<M::Observable>>,
    pub checks: Vec<Check>,
    /// How the experiment was being looked at. Absent for headless runs.
    pub view: Option<V>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound = "")]
pub struct Sealed<M: Model, V: Serialize + DeserializeOwned> {
    pub receipt_digest: Digest,
    /// Digest of the readings alone, for comparing runs made on different machines.
    pub output_digest: Digest,
    pub receipt: Receipt<M, V>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Replay {
    pub readings: usize,
    pub identical: usize,
    /// Largest relative difference between a recorded and a recomputed value.
    pub largest: f64,
    pub problems: Vec<String>,
}
impl Replay {
    pub fn recovered(&self) -> bool {
        self.problems.is_empty()
    }
}

impl<M: Model, V: Serialize + DeserializeOwned> Receipt<M, V> {
    pub fn seal(self) -> Sealed<M, V> {
        let output: Vec<_> = self.probes.iter().map(|p| (p.run, &p.observable, p.support, p.value)).collect();
        Sealed { output_digest: Digest::of(&output), receipt_digest: Digest::of(&self), receipt: self }
    }
}

impl<M: Model, V: Serialize + DeserializeOwned> Sealed<M, V> {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("plain data serialises") + "\n"
    }
    /// Read a receipt and check that it is whole. Does not touch the network.
    pub fn from_json(text: &str) -> Result<Self, Diagnostic> {
        let refuse = |why: String| Diagnostic::new("receipt", why);
        let raw: serde_json::Value =
            serde_json::from_str(text).map_err(|e| refuse(format!("not JSON: {e}")))?;
        match raw["receipt"]["schema"].as_str() {
            Some(SCHEMA) => {}
            Some(other) => {
                return Err(refuse(format!("schema {other} is not supported here; this reads {SCHEMA}")));
            }
            None => return Err(refuse("this file is not a gnostic receipt".into())),
        }
        let sealed: Self = serde_json::from_str(text).map_err(|e| refuse(e.to_string()))?;
        if sealed.receipt.pack != M::NAME {
            return Err(refuse(format!("it belongs to the '{}' experiment", sealed.receipt.pack)));
        }
        let Self { receipt_digest, output_digest, receipt } = sealed;
        let again = receipt.seal();
        if (again.receipt_digest, again.output_digest) != (receipt_digest, output_digest) {
            return Err(refuse("its contents were changed after it was written".into()));
        }
        Ok(again)
    }
    /// Recompute every reading from the recorded inputs.
    pub fn replay(&self) -> Result<(History<M>, Replay), Diagnostic> {
        let history = History::<M>::restore(self.receipt.runs.clone())?;
        let mut out = Replay { readings: 0, identical: 0, largest: 0.0, problems: vec![] };
        for (i, old) in self.receipt.probes.iter().enumerate() {
            out.readings += 1;
            let fresh = history
                .get(old.run)
                .ok_or_else(|| Diagnostic::new("probe", "its run is missing"))
                .and_then(|run| M::sample(run, old.support, &old.observable));
            let difference = match fresh.map(|p| p.value) {
                Err(e) => Err(e.to_string()),
                Ok(now) if now == old.value => {
                    out.identical += 1;
                    Ok(0.0)
                }
                Ok(now) => match (now, old.value) {
                    (Some(a), Some(b)) if a.kind == b.kind => {
                        Ok((a.si - b.si).abs() / a.si.abs().max(b.si.abs()).max(f64::MIN_POSITIVE))
                    }
                    (a, b) => Err(format!("recorded {b:?}, now {a:?}")),
                },
            };
            match difference {
                Ok(d) => {
                    out.largest = out.largest.max(d);
                    if d > REPLAY_TOLERANCE {
                        out.problems.push(format!("reading {} differs by {d:e} of its value", i + 1));
                    }
                }
                Err(e) => out.problems.push(format!("reading {}: {e}", i + 1)),
            }
        }
        Ok((history, out))
    }
}
