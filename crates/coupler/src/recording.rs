//! Everything a run showed on its way, kept as plain curves for checks and exports.
use crate::{Event, Generation, Runner, Signal, Stop, Tick};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct Recording {
    /// By trace name: tick and value, in order.
    pub curves: BTreeMap<String, Vec<(Tick, f64)>>,
    /// Joules delivered since the start by each named source, at every window's end.
    pub energy: BTreeMap<String, Vec<(Tick, f64)>>,
    pub events: Vec<Event>,
    pub windows: u64,
    pub iterations: u64,
    /// Largest full-step against two-half-step difference over its limit.
    pub doubled: f64,
}
impl Recording {
    pub fn of(r: &mut Runner, until: Tick) -> Result<Self, Stop> {
        let mut me = Self::default();
        r.run(until, |_, g| me.add(&g))?;
        Ok(me)
    }
    pub fn add_curves(&mut self, traces: &BTreeMap<String, Signal>) {
        for (name, s) in traces {
            let c = self.curves.entry(name.clone()).or_default();
            let skip = usize::from(!c.is_empty());
            c.extend(s.ticks.iter().copied().zip(s.values.iter().copied()).skip(skip));
        }
    }
    pub fn add(&mut self, g: &Generation) {
        self.add_curves(&g.traces);
        for (part, ledger) in &g.ledgers {
            for (source, joules) in &ledger.sources {
                let c = self.energy.entry(format!("{part}.{source}")).or_insert_with(|| vec![(g.start, 0.0)]);
                c.push((g.end, c[c.len() - 1].1 + joules));
            }
        }
        self.events.extend_from_slice(&g.events);
        self.windows += 1;
        self.iterations += g.iterations as u64;
        self.doubled = self.doubled.max(g.doubled.unwrap_or(0.0));
    }
    /// Joules a source delivered between two window ends.
    pub fn delivered(&self, source: &str, from: Tick, to: Tick) -> f64 {
        let c = &self.energy[source];
        let at = |t: Tick| {
            let k = c.partition_point(|p| p.0 < t).clamp(1, c.len() - 1);
            let (p, q) = (c[k - 1], c[k]);
            p.1 + (q.1 - p.1) * ((t - p.0) as f64 / (q.0 - p.0) as f64).clamp(0.0, 1.0)
        };
        at(to) - at(from)
    }
    /// The value at `t`, straight between samples. Panics on an unknown name, which is a mistake in the caller.
    pub fn at(&self, name: &str, t: Tick) -> f64 {
        let c = self.curves.get(name).unwrap_or_else(|| panic!("no curve '{name}'"));
        if c.len() < 2 {
            return c[0].1;
        }
        let k = c.partition_point(|p| p.0 < t).clamp(1, c.len() - 1);
        let (p, q) = (c[k - 1], c[k]);
        p.1 + (q.1 - p.1) * ((t - p.0) as f64 / (q.0 - p.0) as f64).clamp(0.0, 1.0)
    }
    /// Ticks after `from` at which the curve first passes `level` going up, or down.
    pub fn passes(&self, name: &str, level: f64, up: bool, from: Tick) -> Option<f64> {
        let sign = if up { 1.0 } else { -1.0 };
        self.curves[name].windows(2).filter(|w| w[1].0 > from).find_map(|w| {
            let (a, b) = (sign * (w[0].1 - level), sign * (w[1].1 - level));
            (a < 0.0 && b >= 0.0).then(|| (w[0].0 - from) as f64 + (w[1].0 - w[0].0) as f64 * a / (a - b))
        })
    }
    pub fn least(&self, name: &str) -> f64 {
        self.curves[name].iter().map(|p| p.1).fold(f64::MAX, f64::min)
    }
    pub fn most(&self, name: &str) -> f64 {
        self.curves[name].iter().map(|p| p.1).fold(f64::MIN, f64::max)
    }
}
