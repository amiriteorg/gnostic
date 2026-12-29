//! R01: a resistor that warms one heat capacity, and changes its resistance as it does.
use gnostic_coupler::*;
use gnostic_world::{Digest, Experiment, Gate};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, time::Instant};

pub const EXPERIMENT: &str = include_str!("../r01/experiment.json");
/// Docket 03 section 13B, in kelvin: time, 1 A, 10 V.
pub const TARGETS: [(f64, f64, f64); 4] = [
    (0.0, 300.0, 300.0),
    (1.0, 304.466661, 304.382365),
    (5.0, 314.855722, 313.740433),
    (20.0, 321.520612, 318.525781),
];
/// Declared for the partitioned run against the target table, which is itself rounded to 1e-6 K.
pub const LIMIT_K: f64 = 1e-5;
pub const WINDOWS_MS: [i64; 3] = [100, 50, 25];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Source {
    Current(f64),
    Voltage(f64),
}

#[derive(Clone, Copy, Debug)]
pub struct Physics {
    pub source: Source,
    pub ohms: f64,
    pub tcr: f64,
    pub reference: f64,
    pub capacity: f64,
    pub sink: f64,
    pub ambient: f64,
    pub start: f64,
    /// The negative control: resistance stays at its starting value.
    pub frozen: bool,
}
impl Physics {
    pub fn of(e: &Experiment, frozen: bool) -> Result<Self, String> {
        let (d, m) = (e.of("drive"), e.of("mass"));
        let get = |t: &BTreeMap<String, f64>, k: &str| t.get(k).copied().ok_or(format!("{k} is missing"));
        let source = match (d.get("current_A"), d.get("voltage_V")) {
            (Some(i), None) => Source::Current(*i),
            (None, Some(v)) => Source::Voltage(*v),
            _ => return Err("the drive needs exactly one of current_A and voltage_V".into()),
        };
        Ok(Self {
            source,
            ohms: get(&d, "resistance_ohm")?,
            tcr: get(&d, "tcr_per_K")?,
            reference: get(&d, "reference_K")?,
            capacity: get(&m, "capacity_J_K")?,
            sink: get(&m, "sink_W_K")?,
            ambient: get(&m, "ambient_K")?,
            start: get(&m, "start_K")?,
            frozen,
        })
    }
    pub fn power(&self, t: f64) -> f64 {
        let t = if self.frozen { self.start } else { t };
        let r = self.ohms * (1.0 + self.tcr * (t - self.reference));
        match self.source {
            Source::Current(i) => i * i * r,
            Source::Voltage(v) => v * v / r,
        }
    }
    /// The whole system as one equation, by classical Runge-Kutta. Returns temperature and supply work.
    pub fn monolithic(&self, seconds: f64, steps: usize) -> (f64, f64) {
        let h = seconds / steps.max(1) as f64;
        let rate = |t: f64| (self.power(t) - self.sink * (t - self.ambient)) / self.capacity;
        let (mut t, mut work) = (self.start, 0.0);
        for _ in 0..if seconds > 0.0 { steps } else { 0 } {
            let a = rate(t);
            let b = rate(t + 0.5 * h * a);
            let c = rate(t + 0.5 * h * b);
            let d = rate(t + h * c);
            let p = |x: f64| self.power(x);
            work += h / 6.0 * (p(t) + 2.0 * p(t + 0.5 * h * a) + 2.0 * p(t + 0.5 * h * b) + p(t + h * c));
            t += h / 6.0 * (a + 2.0 * b + 2.0 * c + d);
        }
        (t, work)
    }
    /// Closed form for the constant current drive.
    pub fn exact_current(&self, s: f64) -> Option<f64> {
        let Source::Current(i) = self.source else { return None };
        let slope = if self.frozen { 0.0 } else { i * i * self.ohms * self.tcr };
        let g = self.sink - slope;
        Some(self.start + self.power(self.start) / g * (1.0 - (-g * s / self.capacity).exp()))
    }
}

fn port(name: &str, gives: Gives, reference: &str) -> PortSpec {
    PortSpec { name: name.into(), gives, reference: reference.into(), support: "lumped".into() }
}
const LIMIT: Tick = Tick::MAX / 4;

/// The resistor and its supply. It stores nothing, so its state is the clock.
pub struct Drive {
    pub physics: Physics,
    tick: Tick,
    pending: Option<(TrialId, StateRef)>,
}
impl Participant for Drive {
    fn describe(&self) -> ModelSpec {
        ModelSpec {
            name: "drive".into(),
            revision: 1,
            equations: vec!["R = R0 (1 + a (T - T0))".into(), "P = I^2 R or V^2 / R".into()],
            regime: "lumped resistor, no electrical storage".into(),
            spatial_support: "one temperature".into(),
            state: vec!["time".into()],
            ports: vec![
                port("temperature", Gives::TakesTemperature, "absolute zero"),
                port("loss", Gives::Heat, "positive out"),
            ],
            losses: vec!["resistor".into()],
            omitted: vec!["inductance".into(), "contact resistance".into()],
            deterministic: true,
            max_step_ticks: LIMIT,
            local_tolerance: 1e-9,
            invalidated_by: vec!["drive.*".into()],
        }
    }
    fn checkpoint(&self) -> Result<StateRef, Fault> {
        Ok(StateRef::of("drive", self.tick, &self.tick))
    }
    fn restore(&mut self, s: &StateRef) -> Result<(), Fault> {
        (self.tick, self.pending) = (s.open("drive")?, None);
        Ok(())
    }
    fn propose_step(&self, now: Tick) -> StepLimit {
        StepLimit { until: now + LIMIT }
    }
    fn trial(&mut self, w: Window, input: &Waveforms) -> Result<Trial, Fault> {
        let t = &input["temperature"];
        let p = |x: f64| self.physics.power(t.at(x));
        let (mut joules, mut values, mut means, mut watts) = (0.0, vec![0.0], vec![], vec![p(0.0)]);
        for g in t.ticks.windows(2) {
            let (a, h) = (t.since(g[0]), (g[1] - g[0]) as f64);
            let q = [0.0, 0.25, 0.5, 0.75, 1.0].map(|s| p(a + s * h));
            let h = h * w.tick_s;
            let half = h / 12.0 * (q[0] + 4.0 * q[1] + q[2]);
            let whole = half + h / 12.0 * (q[2] + 4.0 * q[3] + q[4]);
            // Mean of the running total over the interval, by Simpson's rule.
            means.push(joules + (4.0 * half + whole) / 6.0);
            joules += whole;
            values.push(joules);
            watts.push(q[4]);
        }
        let heat = Signal { ticks: t.ticks.clone(), values, means };
        let candidate = StateRef::of("drive", w.end, &w.end);
        self.pending = Some((TrialId(w.attempt), candidate.clone()));
        Ok(Trial {
            id: TrialId(w.attempt),
            attempt: w.attempt,
            reached: w.end,
            candidate,
            sent: BTreeMap::from([("loss".into(), heat)]),
            traces: BTreeMap::from([("power_W".into(), Signal::linear(t.ticks.clone(), watts))]),
            ledger: Ledger {
                ports: BTreeMap::from([("loss".into(), -joules)]),
                sources: BTreeMap::from([("supply".into(), joules)]),
                losses: BTreeMap::from([("resistor".into(), joules)]),
                ..Ledger::default()
            },
            steps: t.means.len() as u32,
            local_error: 0.0,
            event: None,
        })
    }
    fn commit(&mut self, id: TrialId) -> Result<StateRef, Fault> {
        take(&mut self.pending, id).inspect(|s| self.tick = s.tick)
    }
    fn observe(&self, _: &StateRef, p: &Probe) -> Result<Sample, Fault> {
        Err(Fault::Unsupported(format!("'{}' depends on the temperature, which mass holds", p.name)))
    }
}
pub(crate) fn take(pending: &mut Option<(TrialId, StateRef)>, id: TrialId) -> Result<StateRef, Fault> {
    match pending.take() {
        Some((mine, s)) if mine == id => Ok(s),
        _ => Err(Fault::Stale("that trial is not the pending one".into())),
    }
}

/// The heat capacity and its sink.
pub struct Mass {
    pub physics: Physics,
    tick: Tick,
    kelvin: f64,
    pending: Option<(TrialId, StateRef)>,
}
impl Participant for Mass {
    fn describe(&self) -> ModelSpec {
        ModelSpec {
            name: "mass".into(),
            revision: 1,
            equations: vec!["C dT/dt = P - G (T - Ta)".into()],
            regime: "one uniform temperature".into(),
            spatial_support: "one node".into(),
            state: vec!["time".into(), "temperature".into()],
            ports: vec![
                port("heat", Gives::TakesHeat, "positive in"),
                port("T", Gives::Temperature, "absolute zero"),
            ],
            losses: vec![],
            omitted: vec!["temperature gradients".into(), "radiation".into()],
            deterministic: true,
            max_step_ticks: LIMIT,
            local_tolerance: 1e-9,
            invalidated_by: vec!["mass.*".into()],
        }
    }
    fn checkpoint(&self) -> Result<StateRef, Fault> {
        Ok(StateRef::of("mass", self.tick, &(self.tick, self.kelvin)))
    }
    fn restore(&mut self, s: &StateRef) -> Result<(), Fault> {
        ((self.tick, self.kelvin), self.pending) = (s.open("mass")?, None);
        Ok(())
    }
    fn propose_step(&self, now: Tick) -> StepLimit {
        StepLimit { until: now + LIMIT }
    }
    fn trial(&mut self, w: Window, input: &Waveforms) -> Result<Trial, Fault> {
        const SUB: i32 = 4;
        let (heat, p) = (&input["heat"], &self.physics);
        let (mut t, mut values, mut means, mut lost) = (self.kelvin, vec![self.kelvin], vec![], 0.0);
        for g in heat.ticks.windows(2) {
            let (a, h) = (heat.since(g[0]), (g[1] - g[0]) as f64 / SUB as f64);
            let seconds = h * w.tick_s;
            let mut sum = 0.0;
            for k in 0..SUB {
                // Exact for constant power over the step.
                let from = a + k as f64 * h;
                let watts = (heat.at(from + h) - heat.at(from)) / seconds;
                let goal = p.ambient + watts / p.sink;
                let fall = -(-p.sink * seconds / p.capacity).exp_m1();
                let mean = goal + (t - goal) * fall * p.capacity / (p.sink * seconds);
                lost += p.sink * (mean - p.ambient) * seconds;
                sum += mean;
                t += (goal - t) * fall;
            }
            means.push(sum / SUB as f64);
            values.push(t);
        }
        let candidate = StateRef::of("mass", w.end, &(w.end, t));
        self.pending = Some((TrialId(w.attempt), candidate.clone()));
        let curve = Signal { ticks: heat.ticks.clone(), values, means };
        Ok(Trial {
            id: TrialId(w.attempt),
            attempt: w.attempt,
            reached: w.end,
            candidate,
            sent: BTreeMap::from([("T".into(), curve.clone())]),
            traces: BTreeMap::from([("T".into(), curve)]),
            ledger: Ledger {
                ports: BTreeMap::from([("heat".into(), heat.last())]),
                sources: BTreeMap::from([("sink".into(), -lost)]),
                stored: p.capacity * (t - self.kelvin),
                ..Ledger::default()
            },
            steps: SUB as u32 * heat.means.len() as u32,
            local_error: 0.0,
            event: None,
        })
    }
    fn commit(&mut self, id: TrialId) -> Result<StateRef, Fault> {
        let s = take(&mut self.pending, id)?;
        (self.tick, self.kelvin) = s.open("mass")?;
        Ok(s)
    }
    fn observe(&self, s: &StateRef, p: &Probe) -> Result<Sample, Fault> {
        let (tick, value): (Tick, f64) = s.open("mass")?;
        match p.name.as_str() {
            "T" | "port T" => Ok(Sample { tick, value, unit: "K".into() }),
            other => Err(Fault::Unsupported(format!("no probe '{other}'"))),
        }
    }
}

/// Interface limits for this fixture. The board's 1 mK would hide the differences being measured here.
pub fn settings(window: Tick) -> Settings {
    Settings {
        relative: 1e-10,
        kelvin: 1e-9,
        joules: 1e-12,
        max_window: window,
        ledger_relative: 1e-9,
        ..Settings::default()
    }
}
pub fn mass(p: Physics) -> Mass {
    Mass { physics: p, tick: 0, kelvin: p.start, pending: None }
}
pub fn build(p: Physics, window: Tick) -> Result<Runner, String> {
    build_with(p, window, Box::new(mass(p)))
}
/// The same experiment with the heat capacity solved elsewhere.
pub fn build_with(p: Physics, window: Tick, mass: Box<dyn Participant>) -> Result<Runner, String> {
    let e = Experiment::from_json(EXPERIMENT).map_err(|e| e.to_string())?;
    let links = e.ports.iter().map(|(a, b, k)| Link { from: a.clone(), to: b.clone(), kind: *k }).collect();
    let parts: Vec<Box<dyn Participant>> = vec![Box::new(Drive { physics: p, tick: 0, pending: None }), mass];
    Runner::new(parts, links, e.quantum().unwrap().as_f64(), 0, window, settings(window))
}

#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub drive: &'static str,
    pub feedback: &'static str,
    pub arm: String,
    pub window_ms: f64,
    pub kelvin: [f64; 4],
    pub work_j: f64,
    pub rejected: u64,
    pub trials: u64,
    pub windows: u64,
    pub ledger_j: f64,
    pub seconds: f64,
    pub history: Digest,
}

/// Run one arm to 20 s, stopping at the four comparison times.
pub fn partitioned(p: Physics, window_ms: i64, reject_at_1s: bool) -> Result<Row, String> {
    let mut r = build(p, window_ms * 1000)?;
    if reject_at_1s {
        r.reject_at = Some(1_000_000);
    }
    let (clock, mut kelvin, mut history) = (Instant::now(), [0.0; 4], vec![]);
    for (k, (s, _, _)) in TARGETS.iter().enumerate() {
        r.run((s * 1e6) as Tick, |_, g| history.push((g.start, g.end, g.states)))
            .map_err(|e| e.to_string())?;
        kelvin[k] = r.observe("mass.T").map_err(|e| e.to_string())?.value;
    }
    let audit = r.audit();
    Ok(Row {
        drive: name(p.source),
        feedback: if p.frozen { "frozen" } else { "active" },
        arm: if reject_at_1s {
            "partitioned, one window rejected at 1 s".into()
        } else {
            "partitioned".into()
        },
        window_ms: window_ms as f64,
        kelvin,
        work_j: r.totals["drive"].sources["supply"],
        rejected: r.rejected,
        trials: r.trials,
        windows: history.len() as u64,
        ledger_j: audit.imbalance,
        seconds: clock.elapsed().as_secs_f64(),
        history: Digest::of(&history),
    })
}
fn name(s: Source) -> &'static str {
    if matches!(s, Source::Current(_)) { "1 A" } else { "10 V" }
}
pub fn single(p: Physics, steps_per_s: usize) -> Row {
    let clock = Instant::now();
    let runs = TARGETS.map(|(s, _, _)| p.monolithic(s, (s * steps_per_s as f64) as usize));
    Row {
        drive: name(p.source),
        feedback: if p.frozen { "frozen" } else { "active" },
        arm: "monolithic".into(),
        window_ms: 1000.0 / steps_per_s as f64,
        kelvin: runs.map(|r| r.0),
        work_j: runs[3].1,
        rejected: 0,
        trials: 0,
        windows: 20 * steps_per_s as u64,
        ledger_j: 0.0,
        seconds: clock.elapsed().as_secs_f64(),
        history: Digest::of(&runs.map(|r| r.0)),
    }
}

/// Every arm this program runs itself, and the gates they have to pass.
pub fn verify() -> Result<(Vec<Row>, Vec<Gate>), String> {
    let base = Experiment::from_json(EXPERIMENT).map_err(|e| e.to_string())?;
    let mut volts = base.clone();
    volts.parameters.remove("drive.current_A");
    volts.parameters.insert("drive.voltage_V".into(), 10.0);
    volts.check().map_err(|e| e.to_string())?;
    let (mut rows, mut gates) = (vec![], vec![]);
    for (e, column) in [(&base, 0), (&volts, 1)] {
        let target = |k: usize| if column == 0 { TARGETS[k].1 } else { TARGETS[k].2 };
        let p = Physics::of(e, false)?;
        let case = name(p.source);
        let worst = |row: &Row| (0..4).map(|k| (row.kelvin[k] - target(k)).abs()).fold(0.0, f64::max);
        let whole = single(p, 1000);
        gates.push(Gate::at_most(
            case,
            "monolithic: largest temperature error",
            "K",
            1e-6,
            worst(&whole),
            "docket 03 table",
        ));
        if let Some(exact) = p.exact_current(20.0) {
            let e = (whole.kelvin[3] - exact).abs();
            gates.push(Gate::at_most(
                case,
                "monolithic against the closed form at 20 s",
                "K",
                1e-9,
                e,
                "closed form",
            ));
        }
        let mut last = f64::MAX;
        for ms in WINDOWS_MS {
            let row = partitioned(p, ms, false)?;
            let e = worst(&row);
            let name = format!("partitioned, {ms} ms windows: largest temperature error");
            gates.push(Gate::at_most(case, &name, "K", LIMIT_K, e, "docket 03 table"));
            let fine = (0..4).map(|k| (row.kelvin[k] - whole.kelvin[k]).abs()).fold(0.0, f64::max);
            let name = format!("partitioned, {ms} ms windows: error falls with the window");
            gates.push(Gate::at_most(case, &name, "K", last, fine, "against the monolithic run"));
            last = fine;
            let name = format!("partitioned, {ms} ms windows: supply work");
            gates.push(Gate::within(
                case,
                &name,
                "J",
                whole.work_j,
                row.work_j,
                1e-5 * whole.work_j,
                "monolithic run",
            ));
            let name = format!("partitioned, {ms} ms windows: energy out of balance");
            gates.push(Gate::at_most(
                case,
                &name,
                "J",
                1e-3 * row.work_j,
                row.ledger_j.abs(),
                "0.1% of the supply work",
            ));
            rows.push(row);
        }
        let again = partitioned(p, 50, true)?;
        let base50 = rows.iter().rev().find(|r| r.window_ms == 50.0).unwrap();
        gates.push(Gate::within(
            case,
            "windows rejected when one is forced at 1 s",
            "1",
            1.0,
            again.rejected as f64,
            0.0,
            "13B",
        ));
        gates.push(Gate::holds(
            case,
            "history after the forced rejection is identical",
            again.history == base50.history,
            "13B",
        ));
        rows.push(again);
        // Positive temperature coefficient: a current source heats more as it warms, a voltage source less.
        let (hot, cold) = (p.power(whole.kelvin[3]), p.power(p.start));
        gates.push(Gate::holds(
            case,
            "power feedback has the right direction",
            (hot > cold) == (column == 0),
            "13A",
        ));
        let frozen = Physics::of(e, true)?;
        let f = partitioned(frozen, 50, false)?;
        // 20 s is five time constants, so the control is compared with its own exact curve and its limit.
        let exact = 300.0 + 20.0 * (1.0 - (-0.25f64 * 20.0).exp());
        gates.push(Gate::within(
            case,
            "frozen feedback at 20 s",
            "K",
            exact,
            f.kelvin[3],
            LIMIT_K,
            "closed form",
        ));
        let mut r = build(frozen, 100_000)?;
        r.run(100_000_000, |_, _| {}).map_err(|e| e.to_string())?;
        let end = r.observe("mass.T").map_err(|e| e.to_string())?.value;
        gates.push(Gate::within(
            case,
            "frozen feedback tends to 320 K (at 100 s)",
            "K",
            320.0,
            end,
            LIMIT_K,
            "13B",
        ));
        gates.push(Gate::at_least(
            case,
            "active feedback differs from the frozen control",
            "K",
            1.0,
            (f.kelvin[3] - rows.iter().rev().find(|r| r.feedback == "active").unwrap().kelvin[3]).abs(),
            "13B",
        ));
        rows.push(f);
        rows.push(whole);
    }
    Ok((rows, gates))
}

#[cfg(test)]
mod tests {
    #[test]
    fn all_gates_pass() {
        let (rows, gates) = super::verify().unwrap();
        for r in &rows {
            println!("{r:?}");
        }
        for g in &gates {
            println!("{g}");
        }
        assert!(gates.iter().all(|g| g.passed()));
    }
}
