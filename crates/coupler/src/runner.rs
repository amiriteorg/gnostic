//! Block Gauss-Seidel over one window at a time, with rollback, event splitting and one atomic commit.
use crate::{contract::*, signal::Signal};
use gnostic_world::PortKind;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    panic::{AssertUnwindSafe, catch_unwind},
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Relaxation {
    Fixed(f64),
    /// Aitken's rule for the whole feedback vector, starting from `first` and kept within these bounds.
    Aitken {
        first: f64,
        least: f64,
        most: f64,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub relative: f64,
    pub volts: f64,
    pub amps: f64,
    pub kelvin: f64,
    pub joules: f64,
    pub outer: u32,
    pub reductions: u32,
    pub min_window: Tick,
    pub max_window: Tick,
    /// Intervals on the shared grid.
    pub parts: u32,
    pub relaxation: Relaxation,
    /// Repeat each window as two halves and compare the ends.
    pub double_check: bool,
    pub ledger_relative: f64,
    pub ledger_floor: f64,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            relative: 1e-4,
            volts: 1e-6,
            amps: 1e-9,
            kelvin: 1e-3,
            joules: 1e-18,
            outer: 12,
            reductions: 8,
            min_window: 1,
            max_window: Tick::MAX,
            parts: 4,
            relaxation: Relaxation::Fixed(1.0),
            double_check: false,
            ledger_relative: 1e-3,
            ledger_floor: 1e-18,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub from: String,
    pub to: String,
    pub kind: PortKind,
}

/// One direction of one link.
#[derive(Clone, Debug)]
struct Wire {
    sender: usize,
    out: String,
    receiver: usize,
    into: String,
    /// The receiver runs before the sender, so it works from a guess.
    feedback: bool,
    floor: f64,
    /// Kelvin has no useful relative scale, so temperatures are held to the absolute limit alone.
    relative: f64,
    flips: bool,
    kind: PortKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Generation {
    pub number: u64,
    pub start: Tick,
    pub end: Tick,
    pub iterations: u32,
    /// Largest interface residual over its tolerance, and where it was.
    pub residual: f64,
    pub worst: String,
    pub local_error: f64,
    /// Largest full-step against two-half-step difference over its tolerance.
    pub doubled: Option<f64>,
    pub rejected: u32,
    pub events: Vec<Event>,
    pub states: Vec<StateRef>,
    /// Energy by participant for this window.
    pub ledgers: BTreeMap<String, Ledger>,
    #[serde(skip)]
    pub traces: BTreeMap<String, Signal>,
}

/// Why one attempt at a window was given up.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Failure {
    Residual { at: String, history: Vec<f64> },
    LocalError { participant: String, ratio: f64 },
    Doubling { at: String, ratio: f64 },
    Ledger { at: String, imbalance: f64, gross: f64 },
    Forced,
    Fault { participant: String, fault: Fault },
}
impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Residual { at, history } => {
                let last: Vec<_> = history.iter().rev().take(3).rev().map(|r| format!("{r:.3e}")).collect();
                write!(f, "{at} did not settle; the last residuals were {} times the limit", last.join(", "))
            }
            Self::LocalError { participant, ratio } => {
                write!(f, "{participant}: step error {ratio:.3e} times the limit")
            }
            Self::Doubling { at, ratio } => {
                write!(f, "{at}: one step and two half steps differ by {ratio:.3e} times the limit")
            }
            Self::Ledger { at, imbalance, gross } => {
                write!(f, "{at}: energy is out of balance by {imbalance:.3e} J in {gross:.3e} J exchanged")
            }
            Self::Forced => write!(f, "rejected on request"),
            Self::Fault { participant, fault } => write!(f, "{participant}: {fault}"),
        }
    }
}

/// The run stopped. Everything up to `last` stands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stop {
    pub at: Tick,
    pub last: u64,
    pub why: Failure,
    pub tried: Vec<(Tick, String)>,
}
impl std::fmt::Display for Stop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "stopped at tick {} after generation {}: {}", self.at, self.last, self.why)
    }
}
impl std::error::Error for Stop {}

struct Accepted {
    trials: Vec<Trial>,
    used: Vec<Signal>,
    iterations: u32,
    residual: f64,
    worst: String,
}

pub struct Runner {
    parts: Vec<Box<dyn Participant>>,
    names: Vec<String>,
    specs: Vec<ModelSpec>,
    wires: Vec<Wire>,
    links: Vec<Link>,
    order: Vec<Vec<usize>>,
    pub settings: Settings,
    tick_s: f64,
    now: Tick,
    window: Tick,
    attempt: u64,
    number: u64,
    /// What each wire carried in the last accepted window.
    carried: Vec<Option<Signal>>,
    pub totals: BTreeMap<String, Ledger>,
    link_energy: BTreeMap<String, [f64; 2]>,
    states: Vec<StateRef>,
    pub rejected: u64,
    pub trials: u64,
    /// Reject the first attempt at the window that reaches this tick. For tests of rollback.
    pub reject_at: Option<Tick>,
}

type Try<T> = Result<T, Failure>;

impl Runner {
    pub fn new(
        parts: Vec<Box<dyn Participant>>,
        links: Vec<Link>,
        tick_s: f64,
        start: Tick,
        first_window: Tick,
        settings: Settings,
    ) -> Result<Self, String> {
        let specs: Vec<_> = parts.iter().map(|p| p.describe()).collect();
        let names: Vec<_> = specs.iter().map(|s| s.name.clone()).collect();
        if names.iter().collect::<BTreeSet<_>>().len() != names.len() {
            return Err("two participants have the same name".into());
        }
        let mut owners = BTreeMap::new();
        for s in &specs {
            for l in &s.losses {
                if let Some(other) = owners.insert(l.clone(), s.name.clone()) {
                    return Err(format!("both {other} and {} charge the loss '{l}'", s.name));
                }
            }
        }
        let find = |full: &str| -> Result<(usize, &PortSpec), String> {
            let (who, port) = full.split_once('.').ok_or(format!("'{full}' is not a port name"))?;
            let i = names.iter().position(|n| n == who).ok_or(format!("no participant '{who}'"))?;
            let p = specs[i]
                .ports
                .iter()
                .find(|p| p.name == port)
                .ok_or(format!("{who} has no port '{port}'"))?;
            Ok((i, p))
        };
        let (mut wires, mut fed) = (vec![], BTreeSet::new());
        for l in &links {
            let ((a, pa), (b, pb)) = (find(&l.from)?, find(&l.to)?);
            for p in [pa, pb] {
                if !p.gives.fits(l.kind) {
                    return Err(format!(
                        "{} to {}: a {:?} port cannot carry {:?}",
                        l.from, l.to, p.gives, l.kind
                    ));
                }
            }
            for name in [&l.from, &l.to] {
                if !fed.insert(name.clone()) {
                    return Err(format!("{name} is joined twice"));
                }
            }
            let mut wire = |s: usize, sp: &PortSpec, r: usize, rp: &PortSpec| {
                wires.push(Wire {
                    sender: s,
                    out: sp.name.clone(),
                    receiver: r,
                    into: rp.name.clone(),
                    feedback: false,
                    floor: match sp.gives {
                        Gives::Voltage => settings.volts,
                        Gives::Current => settings.amps,
                        Gives::Temperature => settings.kelvin,
                        _ => settings.joules,
                    },
                    relative: if l.kind == PortKind::Temperature { 0.0 } else { settings.relative },
                    flips: sp.gives == Gives::Current,
                    kind: l.kind,
                });
            };
            if l.kind == PortKind::ElectricalPair {
                if pa.gives == pb.gives {
                    return Err(
                        format!("{} and {} both give the {:?}", l.from, l.to, pa.gives).to_lowercase()
                    );
                }
                wire(a, pa, b, pb);
                wire(b, pb, a, pa);
            } else if pa.gives.sends() && !pb.gives.sends() {
                wire(a, pa, b, pb);
            } else {
                return Err(format!("{} to {} runs the wrong way", l.from, l.to));
            }
        }
        for (s, n) in specs.iter().zip(&names) {
            for p in s.ports.iter().filter(|p| p.gives != Gives::Heat && p.gives != Gives::Temperature) {
                if !fed.contains(&format!("{n}.{}", p.name)) {
                    return Err(format!("{n}.{} is not joined to anything", p.name));
                }
            }
        }
        let order = components(parts.len(), &wires);
        let place: BTreeMap<_, _> = order.iter().flatten().enumerate().map(|(k, &p)| (p, k)).collect();
        for w in &mut wires {
            w.feedback = place[&w.receiver] < place[&w.sender];
        }
        let states = parts.iter().map(|p| p.checkpoint()).collect::<Result<Vec<_>, _>>();
        let states = states.map_err(|f| f.to_string())?;
        if let Some(s) = states.iter().find(|s| s.tick != start) {
            return Err(format!("{} starts at tick {}, not {start}", s.participant, s.tick));
        }
        Ok(Self {
            carried: vec![None; wires.len()],
            totals: names.iter().map(|n| (n.clone(), Ledger::default())).collect(),
            link_energy: links.iter().map(|l| (format!("{} to {}", l.from, l.to), [0.0; 2])).collect(),
            window: first_window.clamp(settings.min_window, settings.max_window),
            parts,
            names,
            specs,
            wires,
            links,
            order,
            settings,
            tick_s,
            now: start,
            attempt: 0,
            number: 0,
            states,
            rejected: 0,
            trials: 0,
            reject_at: None,
        })
    }

    pub fn now(&self) -> Tick {
        self.now
    }
    pub fn seconds(&self) -> f64 {
        self.now as f64 * self.tick_s
    }
    pub fn specs(&self) -> &[ModelSpec] {
        &self.specs
    }
    pub fn states(&self) -> &[StateRef] {
        &self.states
    }
    /// Whether every solver really holds the state on record.
    pub fn parts_agree_with_states(&self) -> bool {
        self.parts.iter().zip(&self.states).all(|(p, s)| p.checkpoint().is_ok_and(|c| c.digest == s.digest))
    }
    /// The groups solved together, in the order they run.
    pub fn order(&self) -> Vec<Vec<&str>> {
        self.order.iter().map(|c| c.iter().map(|&i| self.names[i].as_str()).collect()).collect()
    }
    /// Start again from recorded states, for a branch or after a crash. Energy totals start from zero.
    pub fn resume(&mut self, states: &[StateRef], number: u64) -> Result<(), Fault> {
        for (p, name) in self.parts.iter_mut().zip(&self.names) {
            let s = states.iter().find(|s| &s.participant == name);
            p.restore(s.ok_or_else(|| Fault::Corrupt(format!("no recorded state for {name}")))?)?;
        }
        self.states = self.parts.iter().map(|p| p.checkpoint()).collect::<Result<_, _>>()?;
        self.now = self.states[0].tick;
        if self.states.iter().any(|s| s.tick != self.now) {
            return Err(Fault::Corrupt("the recorded states belong to different instants".into()));
        }
        (self.number, self.carried) = (number, vec![None; self.wires.len()]);
        Ok(())
    }
    pub fn observe(&self, name: &str) -> Result<Sample, Fault> {
        let missing = || Fault::Unsupported(format!("no probe '{name}'"));
        let (who, what) = name.split_once('.').ok_or_else(missing)?;
        let i = self.names.iter().position(|n| n == who).ok_or_else(missing)?;
        self.parts[i].observe(&self.states[i], &Probe { name: what.into() })
    }

    /// Advance to exactly `until`, handing over each generation as it is published.
    pub fn run(&mut self, until: Tick, mut each: impl FnMut(&Self, Generation)) -> Result<(), Stop> {
        while self.now < until {
            let g = self.step(until)?;
            each(self, g);
        }
        Ok(())
    }

    /// Accept one window, or stop with everything as it was.
    pub fn step(&mut self, until: Tick) -> Result<Generation, Stop> {
        let limit =
            self.parts.iter().map(|p| p.propose_step(self.now).until).min().unwrap_or(until).min(until);
        let mut length = self.window.min(self.settings.max_window).min(limit - self.now).max(1);
        // Never leave a sliver behind that is smaller than the solver may step.
        if limit - self.now - length < length / 8 {
            length = limit - self.now;
        }
        let (start, before) = (self.now, self.states.clone());
        let (mut tried, mut reductions) = (vec![], 0);
        loop {
            let why = match self.attempt_window(start, start + length, &before) {
                Ok(mut g) => {
                    g.rejected = tried.len() as u32;
                    self.window = if g.iterations <= 4 && tried.is_empty() && g.events.is_empty() {
                        (length * 2).max(self.window)
                    } else if tried.is_empty() {
                        self.window
                    } else {
                        length
                    };
                    return Ok(g);
                }
                Err(e) => e,
            };
            self.rejected += 1;
            tried.push((length, why.to_string()));
            // A failed attempt must leave nothing behind.
            for (p, s) in self.parts.iter_mut().zip(&before) {
                if let Err(fault) = p.restore(s) {
                    let why = Failure::Fault { participant: s.participant.clone(), fault };
                    return Err(Stop { at: start, last: self.number, why, tried });
                }
            }
            let gone = matches!(&why, Failure::Fault { fault: Fault::Crashed(_) | Fault::Corrupt(_), .. });
            if why == Failure::Forced {
                continue;
            }
            reductions += 1;
            if gone || reductions > self.settings.reductions || length / 2 < self.settings.min_window {
                return Err(Stop { at: start, last: self.number, why, tried });
            }
            length /= 2;
        }
    }

    fn attempt_window(&mut self, start: Tick, mut end: Tick, before: &[StateRef]) -> Try<Generation> {
        let full = loop {
            match self.converge(start, end, before, &self.carried.clone())? {
                Ok(a) => break a,
                // Someone met an event first. Everyone goes back and the window ends there.
                Err(event) => end = event,
            }
        };
        if self.reject_at.is_some_and(|t| end >= t) {
            self.reject_at = None;
            return Err(Failure::Forced);
        }
        for t in &full.trials {
            if t.local_error.is_nan() || t.local_error > 1.0 {
                let (participant, ratio) = (t.candidate.participant.clone(), t.local_error);
                return Err(Failure::LocalError { participant, ratio });
            }
        }
        let mut doubled = None;
        if self.settings.double_check && end - start >= 2 * self.settings.min_window.max(2) {
            doubled = Some(self.compare_with_halves(start, end, before, &full)?);
            // Go back to the full step, whose trials are the ones to be committed.
            let again =
                self.converge(start, end, before, &full.used.iter().cloned().map(Some).collect::<Vec<_>>())?;
            return self.publish(start, end, again.unwrap_or(full), doubled);
        }
        self.publish(start, end, full, doubled)
    }

    /// Repeat the window in two halves and compare what the ports show at its end.
    fn compare_with_halves(
        &mut self,
        start: Tick,
        end: Tick,
        before: &[StateRef],
        full: &Accepted,
    ) -> Try<f64> {
        let middle = start + (end - start) / 2;
        let (mut states, mut carried) = (before.to_vec(), self.carried.clone());
        let mut last = None;
        for (mut a, b) in [(start, middle), (middle, end)] {
            // An event may shift by a few ticks between the two resolutions, so a half may need splitting again.
            while a < b {
                let mut to = b;
                let half = loop {
                    match self.converge(a, to, &states, &carried)? {
                        Ok(h) => break h,
                        Err(event) => to = event,
                    }
                };
                states = half.trials.iter().map(|t| t.candidate.clone()).collect();
                carried = half.used.iter().cloned().map(Some).collect();
                (a, last) = (to, Some(half));
            }
        }
        let halves = last.expect("at least one half was run");
        let (mut ratio, mut at) = (0.0f64, String::new());
        for (w, (x, y)) in self.wires.iter().zip(full.used.iter().zip(&halves.used)) {
            if w.kind == PortKind::Energy {
                continue;
            }
            let r = residual(x.last(), y.last(), w.floor, w.relative);
            if r > ratio || r.is_nan() {
                (ratio, at) = (r, format!("{}.{}", self.names[w.sender], w.out));
            }
        }
        if ratio <= 1.0 { Ok(ratio) } else { Err(Failure::Doubling { at, ratio }) }
    }

    /// Iterate one window until every interface agrees. `Ok(Err(t))` reports an event at `t` inside it.
    fn converge(
        &mut self,
        start: Tick,
        end: Tick,
        before: &[StateRef],
        carried: &[Option<Signal>],
    ) -> Try<Result<Accepted, Tick>> {
        let probe = Window { start, end, parts: self.settings.parts, tick_s: self.tick_s, attempt: 0 };
        let grid = probe.grid();
        let mut guess: Vec<Option<Signal>> = carried
            .iter()
            .zip(&self.wires)
            .map(|(c, w)| {
                let c = c.as_ref()?;
                Some(match w.kind {
                    _ if c.start() == start && c.end() >= end => c.onto(&grid),
                    // Joules since the window began: carry on at the last window's average power.
                    PortKind::Energy => {
                        let power = c.last() / (c.end() - c.start()) as f64;
                        Signal::linear(
                            grid.clone(),
                            grid.iter().map(|t| power * (t - start) as f64).collect(),
                        )
                    }
                    _ => c.extended(&grid, true),
                })
            })
            .collect();
        let n = self.parts.len();
        let mut trials: Vec<Option<Trial>> = vec![None; n];
        let mut used: Vec<Option<Signal>> = vec![None; self.wires.len()];
        let (mut most, mut worst, mut count) = (0.0f64, String::new(), 0);
        for group in self.order.clone() {
            let inside = |w: &Wire| group.contains(&w.receiver) && group.contains(&w.sender);
            let mut omega = match self.settings.relaxation {
                Relaxation::Fixed(w) => w,
                Relaxation::Aitken { first, .. } => first,
            };
            let (mut history, mut last_gap): (Vec<f64>, Vec<f64>) = (vec![], vec![]);
            let mut settled = false;
            for iteration in 1..=self.settings.outer {
                count = count.max(iteration);
                for &i in &group {
                    let mut input = Waveforms::new();
                    for (k, w) in self.wires.iter().enumerate().filter(|(_, w)| w.receiver == i) {
                        let g = match &guess[k] {
                            Some(g) => g.clone(),
                            // Nothing is known yet: ask the sender what its port shows now.
                            None => Signal::constant(&grid, self.port_now(w, before)?),
                        };
                        used[k] = Some(g.clone());
                        input.insert(w.into.clone(), g);
                    }
                    let t = self.trial(i, start, end, &before[i], &input)?;
                    if t.reached < end {
                        return Ok(Err(t.reached));
                    }
                    for (k, w) in self.wires.iter().enumerate().filter(|(_, w)| w.sender == i && !w.feedback)
                    {
                        guess[k] = Some(sent(&t, w));
                    }
                    trials[i] = Some(t);
                }
                let (mut top, mut place, mut gap) = (0.0f64, String::new(), vec![]);
                for (k, w) in self.wires.iter().enumerate().filter(|(_, w)| inside(w)) {
                    let (now, was) = (sent(trials[w.sender].as_ref().unwrap(), w), used[k].as_ref().unwrap());
                    for (a, b) in now.numbers().zip(was.numbers()) {
                        let r = residual(a, b, w.floor, w.relative);
                        if r > top || r.is_nan() {
                            (top, place) = (
                                if r.is_nan() { f64::MAX } else { r },
                                format!("{}.{}", self.names[w.sender], w.out),
                            );
                        }
                        if w.feedback {
                            gap.push((a - b) / (w.floor + w.relative * a.abs().max(b.abs())));
                        }
                    }
                }
                history.push(top);
                if top <= 1.0 {
                    settled = true;
                    if top >= most {
                        (most, worst) = (top, place);
                    }
                    break;
                }
                if let Relaxation::Aitken { least, most, .. } = self.settings.relaxation
                    && last_gap.len() == gap.len()
                {
                    let change: Vec<f64> = gap.iter().zip(&last_gap).map(|(a, b)| a - b).collect();
                    let size: f64 = change.iter().map(|c| c * c).sum();
                    if size > 0.0 {
                        let along: f64 = last_gap.iter().zip(&change).map(|(r, c)| r * c).sum();
                        omega = (-omega * along / size).clamp(least, most);
                    }
                }
                last_gap = gap;
                for (k, w) in self.wires.iter().enumerate().filter(|(_, w)| w.feedback && inside(w)) {
                    let now = sent(trials[w.sender].as_ref().unwrap(), w);
                    let mut next = used[k].clone().unwrap();
                    for (g, v) in next.numbers_mut().zip(now.numbers()) {
                        *g += omega * (v - *g);
                    }
                    guess[k] = Some(next);
                }
                if iteration == self.settings.outer || !top.is_finite() {
                    return Err(Failure::Residual { at: place, history });
                }
            }
            debug_assert!(settled || group.is_empty());
        }
        let trials = trials.into_iter().map(Option::unwrap).collect();
        let used = used.into_iter().map(Option::unwrap).collect();
        Ok(Ok(Accepted { trials, used, iterations: count, residual: most, worst }))
    }

    /// What a port shows at the start of the first window, before anything has been sent.
    fn port_now(&self, w: &Wire, before: &[StateRef]) -> Try<f64> {
        if w.kind == PortKind::Energy {
            return Ok(0.0);
        }
        let name = Probe { name: format!("port {}", w.out) };
        let s = self.parts[w.sender].observe(&before[w.sender], &name);
        let v = s.map_err(|fault| Failure::Fault { participant: self.names[w.sender].clone(), fault })?.value;
        Ok(if w.flips { -v } else { v })
    }

    fn trial(&mut self, i: usize, start: Tick, end: Tick, from: &StateRef, input: &Waveforms) -> Try<Trial> {
        self.attempt += 1;
        self.trials += 1;
        let w = Window { start, end, parts: self.settings.parts, tick_s: self.tick_s, attempt: self.attempt };
        let (p, name) = (&mut self.parts[i], &self.names[i]);
        let fail = |fault| Failure::Fault { participant: name.clone(), fault };
        let t = catch_unwind(AssertUnwindSafe(|| {
            p.restore(from)?;
            let back = p.checkpoint()?;
            if back.digest != from.digest {
                return Err(Fault::Corrupt("restoring a state did not bring back the same state".into()));
            }
            p.trial(w, input)
        }))
        .unwrap_or_else(|_| Err(Fault::Crashed("the solver panicked".into())))
        .map_err(fail)?;
        if t.attempt != w.attempt {
            return Err(fail(Fault::Stale(format!(
                "sent attempt {} when {} was asked for",
                t.attempt, w.attempt
            ))));
        }
        if t.candidate.participant != *name || t.candidate.tick != t.reached {
            return Err(fail(Fault::Stale("the candidate state belongs to another trial".into())));
        }
        if t.reached > end || t.reached <= start || (t.reached < end && t.event.is_none()) {
            return Err(fail(Fault::Diverged(format!("stopped at tick {} of {start} to {end}", t.reached))));
        }
        if t.reached < end {
            return Ok(t);
        }
        let grid = w.grid();
        for p in self.specs[i].ports.iter().filter(|p| p.gives.sends()) {
            match t.sent.get(&p.name) {
                Some(s) if s.is_sound() && s.ticks == grid => {}
                Some(s) if s.ticks == grid => return Err(fail(Fault::NotFinite(p.name.clone()))),
                _ => {
                    return Err(fail(Fault::Corrupt(format!(
                        "port {} is missing or on another grid",
                        p.name
                    ))));
                }
            }
        }
        let l = &t.ledger;
        if !(l.imbalance().is_finite() && l.gross().is_finite()) {
            return Err(fail(Fault::NotFinite("energy ledger".into())));
        }
        Ok(t)
    }

    /// Check the energy, then commit every participant or none.
    fn publish(&mut self, start: Tick, end: Tick, a: Accepted, doubled: Option<f64>) -> Try<Generation> {
        let (limit, floor) = (self.settings.ledger_relative, self.settings.ledger_floor);
        let over = |imbalance: f64, gross: f64| imbalance.abs() > limit * gross + floor;
        let mut totals = self.totals.clone();
        for (t, name) in a.trials.iter().zip(&self.names) {
            let sum = totals.get_mut(name).unwrap();
            sum.add(&t.ledger);
            for l in [&t.ledger, sum] {
                if over(l.imbalance(), l.gross()) {
                    return Err(Failure::Ledger {
                        at: name.clone(),
                        imbalance: l.imbalance(),
                        gross: l.gross(),
                    });
                }
            }
        }
        let mut links = self.link_energy.clone();
        for l in &self.links {
            if l.kind == PortKind::Temperature {
                continue;
            }
            let at = format!("{} to {}", l.from, l.to);
            let sum = links.get_mut(&at).unwrap();
            let mut here = [0.0; 2];
            for (k, full) in [&l.from, &l.to].into_iter().enumerate() {
                let (who, port) = full.split_once('.').unwrap();
                let i = self.names.iter().position(|n| n == who).unwrap();
                here[k] = *a.trials[i].ledger.ports.get(port).unwrap_or(&f64::NAN);
                sum[k] += here[k];
            }
            // The two sides must report equal and opposite amounts.
            for [x, y] in [here, *sum] {
                if !(x + y).is_finite() || over(x + y, x.abs().max(y.abs())) {
                    return Err(Failure::Ledger { at, imbalance: x + y, gross: x.abs().max(y.abs()) });
                }
            }
        }
        // Every candidate is ready. If one commit fails, `step` puts everyone back.
        let mut states = Vec::with_capacity(self.parts.len());
        for ((p, t), name) in self.parts.iter_mut().zip(&a.trials).zip(&self.names) {
            let s = p.commit(t.id).map_err(|fault| Failure::Fault { participant: name.clone(), fault })?;
            if s != t.candidate {
                let fault = Fault::Stale("committed another state than the one that was checked".into());
                return Err(Failure::Fault { participant: name.clone(), fault });
            }
            states.push(s);
        }
        self.number += 1;
        (self.now, self.states, self.totals, self.link_energy) = (end, states.clone(), totals, links);
        self.carried = a.used.into_iter().map(Some).collect();
        let local_error = a.trials.iter().map(|t| t.local_error).fold(0.0, f64::max);
        let (mut events, mut traces, mut ledgers) = (vec![], BTreeMap::new(), BTreeMap::new());
        for (t, name) in a.trials.into_iter().zip(&self.names) {
            events.extend(t.event.map(|e| Event { name: format!("{name}.{}", e.name), ..e }));
            traces.extend(t.traces.into_iter().map(|(k, v)| (format!("{name}.{k}"), v)));
            ledgers.insert(name.clone(), t.ledger);
        }
        Ok(Generation {
            number: self.number,
            start,
            end,
            iterations: a.iterations,
            residual: a.residual,
            worst: a.worst,
            local_error,
            doubled,
            rejected: 0,
            events,
            states,
            ledgers,
            traces,
        })
    }

    /// Energy over the whole run so far: from outside, stored, kept as heat, and what does not add up.
    pub fn audit(&self) -> Audit {
        let mut a = Audit::default();
        for l in self.totals.values() {
            a.entered += l.sources.values().sum::<f64>();
            a.stored += l.stored;
            a.kept += l.kept;
            a.gross += l.sources.values().map(|v| v.abs()).sum::<f64>()
                + l.ports.values().map(|v| v.abs()).sum::<f64>();
        }
        a.imbalance = a.entered - a.stored - a.kept;
        a
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Audit {
    pub entered: f64,
    pub stored: f64,
    pub kept: f64,
    pub gross: f64,
    pub imbalance: f64,
}

pub fn residual(a: f64, b: f64, floor: f64, relative: f64) -> f64 {
    (a - b).abs() / (floor + relative * a.abs().max(b.abs()))
}

fn sent(t: &Trial, w: &Wire) -> Signal {
    let s = &t.sent[&w.out];
    if w.flips { s.negated() } else { s.clone() }
}

/// Participants that depend on each other form one group. Groups run in the order the signals flow.
fn components(n: usize, wires: &[Wire]) -> Vec<Vec<usize>> {
    let reach = |from: usize| {
        let (mut seen, mut queue) = (BTreeSet::from([from]), VecDeque::from([from]));
        while let Some(i) = queue.pop_front() {
            for w in wires.iter().filter(|w| w.sender == i) {
                if seen.insert(w.receiver) {
                    queue.push_back(w.receiver);
                }
            }
        }
        seen
    };
    let down: Vec<_> = (0..n).map(reach).collect();
    let mut groups: Vec<Vec<usize>> = vec![];
    for i in 0..n {
        match groups.iter_mut().find(|g| down[i].contains(&g[0]) && down[g[0]].contains(&i)) {
            Some(g) => g.push(i),
            None => groups.push(vec![i]),
        }
    }
    let mut order = vec![];
    while !groups.is_empty() {
        let free = |g: &Vec<usize>| groups.iter().all(|h| h == g || !down[h[0]].contains(&g[0]));
        let k = groups.iter().position(free).expect("groups cannot depend on each other in a circle");
        order.push(groups.remove(k));
    }
    order
}
