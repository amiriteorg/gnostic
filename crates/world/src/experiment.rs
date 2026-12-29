//! The experiment file: who takes part, how they are joined, what is recorded. Strict on purpose.
//! An unknown field, unit, participant or schema number is refused before anything runs.
use crate::{Digest, Rational, kind_of_name};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const SCHEMA: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PortKind {
    /// Shared terminal voltage relative to the paired return, and equal and opposite currents.
    #[serde(rename = "electrical_pair")]
    ElectricalPair,
    /// Heat delivered during a window. Extensive.
    #[serde(rename = "energy_J")]
    Energy,
    #[serde(rename = "temperature_K")]
    Temperature,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClockSpec {
    /// Seconds per tick as decimal text, so that it is exact.
    pub tick_s: String,
    pub first_window_ticks: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Experiment {
    pub schema: u32,
    pub id: String,
    pub clock: ClockSpec,
    pub participants: Vec<String>,
    pub ports: Vec<(String, String, PortKind)>,
    pub probes: Vec<String>,
    /// SI values under names that end in their unit.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parameters: BTreeMap<String, f64>,
    /// Where the values came from, by parameter or by participant.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sources: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub at: String,
    pub why: String,
}
impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.at, self.why)
    }
}
impl std::error::Error for Refusal {}
fn refuse<T>(at: impl Into<String>, why: impl Into<String>) -> Result<T, Refusal> {
    Err(Refusal { at: at.into(), why: why.into() })
}

/// "pcb.pad.V" belongs to participant "pcb" and is called "pad.V" there.
pub fn split_name(name: &str) -> Result<(&str, &str), Refusal> {
    match name.split_once('.') {
        Some((a, b)) if !a.is_empty() && !b.is_empty() => Ok((a, b)),
        _ => refuse(name, "expected a participant, a dot and a name"),
    }
}

impl Experiment {
    pub fn from_json(text: &str) -> Result<Self, Refusal> {
        let raw: serde_json::Value =
            serde_json::from_str(text).or_else(|e| refuse("file", format!("not JSON: {e}")))?;
        match raw["schema"].as_u64() {
            Some(n) if n == SCHEMA as u64 => {}
            Some(n) => return refuse("schema", format!("version {n} is not supported; this reads {SCHEMA}")),
            None => return refuse("schema", "missing"),
        }
        let e: Self = serde_json::from_value(raw).or_else(|e| refuse("file", e.to_string()))?;
        e.check()?;
        Ok(e)
    }
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("plain data serialises") + "\n"
    }
    pub fn digest(&self) -> Digest {
        Digest::of(self)
    }
    pub fn quantum(&self) -> Result<Rational, Refusal> {
        match Rational::from_decimal(&self.clock.tick_s) {
            Some(q) if q.as_f64() > 0.0 => Ok(q),
            _ => refuse("clock.tick_s", format!("'{}' is not a positive decimal number", self.clock.tick_s)),
        }
    }
    pub fn check(&self) -> Result<(), Refusal> {
        self.quantum()?;
        if self.clock.first_window_ticks <= 0 {
            return refuse("clock.first_window_ticks", "must be positive");
        }
        let names: BTreeSet<_> = self.participants.iter().map(String::as_str).collect();
        if names.is_empty() || names.len() != self.participants.len() {
            return refuse("participants", "need at least one, each named once");
        }
        let owner = |name: &str| match split_name(name)?.0 {
            p if names.contains(p) => Ok(p.to_owned()),
            p => refuse(name, format!("there is no participant '{p}'")),
        };
        let mut used = BTreeSet::new();
        for (from, to, _) in &self.ports {
            if owner(from)? == owner(to)? {
                return refuse(from, "a participant cannot be joined to itself");
            }
            for p in [from, to] {
                if !used.insert(p) {
                    return refuse(p, "joined more than once");
                }
            }
        }
        for p in &self.probes {
            owner(p)?;
        }
        for (name, v) in &self.parameters {
            owner(name)?;
            kind_of_name(name).or_else(|_| refuse(name, "the name does not end in a known unit"))?;
            if !v.is_finite() {
                return refuse(name, "not a finite number");
            }
            if name.ends_with("_K") && !name.ends_with("per_K") && *v < 0.0 && !name.contains("_W_") {
                return refuse(name, "below absolute zero");
            }
        }
        for name in self.sources.keys() {
            // A source may cover one parameter or everything about a participant.
            if !names.contains(name.as_str()) && !self.parameters.contains_key(name) {
                return refuse(name, "a source for something this experiment does not have");
            }
        }
        Ok(())
    }
    /// A changed copy. Only a parameter that already exists can be set.
    pub fn with(&self, name: &str, value: f64) -> Result<Self, Refusal> {
        let mut e = self.clone();
        match e.parameters.get_mut(name) {
            Some(v) => *v = value,
            None => return refuse(name, "this experiment has no such parameter"),
        }
        e.check()?;
        Ok(e)
    }
    /// The parameters of one participant, without its name.
    pub fn of(&self, participant: &str) -> BTreeMap<String, f64> {
        let mine = |k: &str| k.strip_prefix(participant)?.strip_prefix('.').map(str::to_owned);
        self.parameters.iter().filter_map(|(k, v)| Some((mine(k)?, *v))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fixture exactly as docket 02 prints it.
    fn docket() -> String {
        let text = include_str!("../../../docs/docket-02.md");
        let a = text.find("First integration fixture").unwrap();
        let (open, close) = (text[a..].find("\n{\n").unwrap(), text[a..].find("\n}\n").unwrap());
        text[a + open..a + close + 3].to_owned()
    }

    #[test]
    fn the_docket_fixture_reads_and_survives_a_round_trip() {
        let e = Experiment::from_json(&docket()).unwrap();
        assert_eq!((e.id.as_str(), e.participants.len(), e.ports.len()), ("board-read-01", 5, 9));
        assert_eq!(e.quantum().unwrap(), Rational::new(1, 1_000_000_000_000_000).unwrap());
        assert_eq!(e.ports[2], ("package.out".into(), "dram.vdd".into(), PortKind::ElectricalPair));
        let again = Experiment::from_json(&e.to_json()).unwrap();
        assert_eq!(again, e);
        assert_eq!(again.digest(), e.digest());
    }
    #[test]
    fn mistakes_are_refused_by_name() {
        let good = docket();
        for (from, to, at) in [
            ("\"schema\": 1", "\"schema\": 2", "schema"),
            ("\"id\":", "\"name\": 3, \"id\":", "file"),
            ("1e-15", "-1e-15", "clock.tick_s"),
            ("10000", "0", "clock.first_window_ticks"),
            ("\"energy_J\"", "\"energy_cal\"", "file"),
            ("\"heat.board\"", "\"stove.board\"", "stove.board"),
            ("\"heat.board\"", "\"heat.die\"", "heat.die"),
            ("\"heat.board\"", "\"pcb.board\"", "pcb.loss"),
            ("\"pcb.pad.V\"", "\"pad\"", "pad"),
            ("\"dram\", \"heat\"", "\"dram\", \"dram\"", "participants"),
        ] {
            let bad = good.replacen(from, to, 1);
            assert_ne!(bad, good, "{from} not found");
            let e = Experiment::from_json(&bad).expect_err(&format!("{to} was accepted"));
            assert_eq!(e.at, at, "{e}");
        }
    }
    #[test]
    fn parameters_need_a_unit_and_an_owner() {
        let mut e = Experiment::from_json(&docket()).unwrap();
        e.parameters.insert("heat.h_W_m2K".into(), 10.0);
        e.check().unwrap();
        assert_eq!(e.with("heat.h_W_m2K", 25.0).unwrap().of("heat")["h_W_m2K"], 25.0);
        assert_ne!(e.with("heat.h_W_m2K", 25.0).unwrap().digest(), e.digest());
        assert!(e.with("heat.h_W_m2K", f64::NAN).is_err());
        assert!(e.with("heat.missing_W", 1.0).is_err());
        for (name, v) in [("heat.h", 1.0), ("stove.h_W_m2K", 1.0), ("heat.ambient_K", -1.0)] {
            let mut bad = e.clone();
            bad.parameters.insert(name.into(), v);
            assert_eq!(bad.check().unwrap_err().at, name);
        }
    }
}
