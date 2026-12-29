//! A netlist that takes part in a coupled experiment.
use crate::net::{Drive, Netlist, Node, State, Step};
use gnostic_coupler::*;
use std::collections::BTreeMap;

/// Where a port's own value is read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sense {
    /// Voltage of this capacitor, whose other end is the return.
    Capacitor(usize),
    /// Current through this inductor, which starts at the port.
    Inductor(usize),
    /// Nothing at the port stores energy, so the equations are solved at the instant.
    Solve,
}
#[derive(Clone, Debug)]
pub struct Port {
    pub name: String,
    pub node: Node,
    pub gives: Gives,
    pub sense: Sense,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trace {
    Volts(usize),
    Amps(usize),
    Control(usize),
}

pub struct Block {
    pub spec: ModelSpec,
    pub net: Netlist,
    ports: Vec<Port>,
    /// Forced nodes that are real supplies, by name.
    supplies: Vec<(String, usize)>,
    pub traces: Vec<(String, Trace)>,
    /// Longest internal step.
    pub step: Tick,
    /// Largest acceptable step error in volts and amperes.
    pub limits: (f64, f64),
    heat: Option<String>,
    temperature: Option<String>,
    pub kelvin: f64,
    pub state: State,
    pending: Option<(TrialId, StateRef)>,
    /// Refuse temperatures outside the range the models were written for.
    pub range: (f64, f64),
}

struct Run {
    state: State,
    /// For each port and trace, values at grid points and means between them.
    values: Vec<Vec<f64>>,
    means: Vec<Vec<f64>>,
    joules: Vec<f64>,
    port_energy: Vec<f64>,
    supply_energy: Vec<f64>,
    losses: Vec<f64>,
    steps: u32,
    event: Option<(Tick, Vec<usize>)>,
}

impl Block {
    /// Joins the ports to the netlist: a port that gives voltage is pushed current, and the other way round.
    pub fn new(
        name: &str,
        mut net: Netlist,
        ports: Vec<Port>,
        supplies: &[(&str, usize)],
        step: Tick,
    ) -> Self {
        for (k, p) in ports.iter().enumerate() {
            match p.gives {
                Gives::Voltage => net.inject(p.node, Drive::Input(k)),
                _ => _ = net.force(p.node, Drive::Input(k)),
            }
        }
        let spec = ModelSpec {
            name: name.into(),
            revision: 1,
            equations: vec!["Kirchhoff's laws, implicit midpoint rule".into()],
            regime: String::new(),
            spatial_support: "lumped".into(),
            state: vec![
                "capacitor voltages".into(),
                "inductor currents".into(),
                "line waves".into(),
                "control levels".into(),
            ],
            ports: ports
                .iter()
                .map(|p| PortSpec {
                    name: p.name.clone(),
                    gives: p.gives,
                    reference: if p.gives == Gives::Voltage {
                        "paired return"
                    } else {
                        "positive into this participant"
                    }
                    .into(),
                    support: format!("node {}", net.names[p.node]),
                })
                .collect(),
            losses: net.losses.iter().map(|l| format!("{name} {l}")).collect(),
            omitted: vec![],
            deterministic: true,
            max_step_ticks: step,
            local_tolerance: 1.0,
            invalidated_by: vec![format!("{name}.*")],
        };
        let mut state = net.start(0);
        net.fire(&mut state, &[]);
        Self {
            spec,
            ports,
            supplies: supplies.iter().map(|(n, k)| (n.to_string(), *k)).collect(),
            traces: vec![],
            step: step.min(net.longest_step()),
            limits: (2e-5, 2e-5),
            heat: None,
            temperature: None,
            kelvin: 300.0,
            state,
            net,
            pending: None,
            range: (250.0, 400.0),
        }
    }
    /// Start at another instant than tick 0, with whatever is commanded there.
    pub fn from_tick(mut self, tick: Tick) -> Self {
        self.state = self.net.start(tick);
        self.net.fire(&mut self.state, &[]);
        self
    }
    pub fn trace(mut self, name: &str, t: Trace) -> Self {
        self.traces.push((name.into(), t));
        self
    }
    /// Send all losses out as heat, and take back the temperature they lead to.
    pub fn thermal(mut self, heat: &str, temperature: &str) -> Self {
        let port = |name: &str, gives, reference: &str| PortSpec {
            name: name.into(),
            gives,
            reference: reference.into(),
            support: "whole participant".into(),
        };
        self.spec.ports.push(port(heat, Gives::Heat, "positive out"));
        self.spec.ports.push(port(temperature, Gives::TakesTemperature, "absolute zero"));
        (self.heat, self.temperature) = (Some(heat.into()), Some(temperature.into()));
        self
    }
    fn name(&self) -> &str {
        &self.spec.name
    }

    fn sense(&self, s: &State, kelvin: f64, input: &dyn Fn(usize) -> f64) -> Result<Vec<f64>, Fault> {
        let needs = self.ports.iter().any(|p| p.sense == Sense::Solve);
        let now = if needs { Some(self.net.instant(s, kelvin, input)?) } else { None };
        let port = |(k, p): (usize, &Port)| match p.sense {
            Sense::Capacitor(c) => s.volts[c],
            Sense::Inductor(l) => s.amps[l],
            Sense::Solve => self.port_mean(k, p, now.as_ref().unwrap()),
        };
        let trace = |t: &(String, Trace)| match t.1 {
            Trace::Volts(c) => s.volts[c],
            Trace::Amps(l) => s.amps[l],
            Trace::Control(c) => s.controls[c].at(s.tick),
        };
        Ok(self.ports.iter().enumerate().map(port).chain(self.traces.iter().map(trace)).collect())
    }
    /// A port's voltage or current from the averages of one solution.
    fn port_mean(&self, k: usize, p: &Port, s: &Step) -> f64 {
        if p.gives == Gives::Voltage { s.nodes[p.node] } else { s.drawn[self.forced(k)] }
    }
    fn forced(&self, port: usize) -> usize {
        self.net
            .forced
            .iter()
            .position(|(_, d)| *d == Drive::Input(port))
            .expect("current ports force their node")
    }

    fn march(
        &self,
        grid: &[Tick],
        tick_s: f64,
        inputs: &[&Signal],
        heat: Option<&Signal>,
        coarse: bool,
    ) -> Result<Run, Fault> {
        let n = self.ports.len() + self.traces.len();
        let kelvin_at = |a: Tick, b: Tick| heat.map_or(self.kelvin, |t| t.mean(a, b));
        let mut s = self.state.clone();
        let first = self.sense(&s, kelvin_at(grid[0], grid[0]), &|k| inputs[k].mean(grid[0], grid[0]))?;
        let mut run = Run {
            values: first.iter().map(|v| vec![*v]).collect(),
            means: vec![vec![]; n],
            joules: vec![0.0],
            port_energy: vec![0.0; self.ports.len()],
            supply_energy: vec![0.0; self.supplies.len()],
            losses: vec![0.0; self.net.losses.len()],
            steps: 0,
            event: None,
            state: s.clone(),
        };
        let watched: Vec<usize> = (0..self.net.triggers.len()).filter(|k| s.armed[*k]).collect();
        for g in grid.windows(2) {
            // An even number of steps, so that the coarse run takes exactly two of them at a time.
            let fine = ((g[1] - g[0]) as u64).div_ceil(self.step as u64).max(2).next_multiple_of(2);
            let count = (if coarse { fine / 2 } else { fine }).min((g[1] - g[0]) as u64) as i64;
            let mut sums = vec![0.0; n];
            for k in 0..count {
                let to = g[0] + ((g[1] - g[0]) as i128 * (k + 1) as i128 / count as i128) as i64;
                let (a, b) = (s.tick, to);
                let kelvin = kelvin_at(a, b);
                let before = s.clone();
                let mut out = self.net.step(&mut s, to, tick_s, kelvin, &|k| inputs[k].mean(a, b))?;
                let past = |s: &State, w: usize| self.net.past(s, w).unwrap_or(-1.0);
                let hit: Vec<usize> = watched
                    .iter()
                    .copied()
                    .filter(|&w| past(&before, w) < 0.0 && past(&s, w) >= 0.0)
                    .collect();
                if !hit.is_empty() && !coarse {
                    // Find the first whole tick at which the level has been reached.
                    let (mut low, mut high) = (a, b);
                    while high - low > 1 {
                        let mid = low + (high - low) / 2;
                        let mut t = before.clone();
                        self.net.step(&mut t, mid, tick_s, kelvin, &|k| inputs[k].mean(a, mid))?;
                        if hit.iter().any(|&w| past(&t, w) >= 0.0) { high = mid } else { low = mid }
                    }
                    s = before.clone();
                    out = self.net.step(&mut s, high, tick_s, kelvin, &|k| inputs[k].mean(a, high))?;
                    let now: Vec<_> = hit.into_iter().filter(|&w| past(&s, w) >= 0.0).collect();
                    run.event = Some((high, now));
                }
                let h = (s.tick - a) as f64 * tick_s;
                for (k, p) in self.ports.iter().enumerate() {
                    let own = self.port_mean(k, p, &out);
                    let theirs = inputs[k].mean(a, s.tick);
                    sums[k] += own * h;
                    run.port_energy[k] += own * theirs * h;
                }
                for (k, (_, t)) in self.traces.iter().enumerate() {
                    let mean = match *t {
                        Trace::Volts(c) => 0.5 * (before.volts[c] + s.volts[c]),
                        Trace::Amps(l) => out.ind_amps[l],
                        Trace::Control(c) => s.controls[c].between(a, s.tick),
                    };
                    sums[self.ports.len() + k] += mean * h;
                }
                for (k, (_, f)) in self.supplies.iter().enumerate() {
                    run.supply_energy[k] += out.nodes[self.net.forced[*f].0] * out.drawn[*f] * h;
                }
                for (sum, j) in run.losses.iter_mut().zip(&out.losses) {
                    *sum += j;
                }
                run.steps += 1;
                if run.event.is_some() {
                    break;
                }
            }
            if run.event.as_ref().is_some_and(|e| e.0 < grid[grid.len() - 1]) {
                break;
            }
            let end = g[1];
            let now = self.sense(&s, kelvin_at(end, end), &|k| inputs[k].mean(end, end))?;
            let seconds = (g[1] - g[0]) as f64 * tick_s;
            for k in 0..n {
                run.values[k].push(now[k]);
                run.means[k].push(sums[k] / seconds);
            }
            run.joules.push(run.losses.iter().sum());
        }
        run.state = s;
        Ok(run)
    }
}

impl Participant for Block {
    fn describe(&self) -> ModelSpec {
        self.spec.clone()
    }
    fn checkpoint(&self) -> Result<StateRef, Fault> {
        Ok(StateRef::of(self.name(), self.state.tick, &self.state))
    }
    fn restore(&mut self, s: &StateRef) -> Result<(), Fault> {
        let state: State = s.open(self.name())?;
        if (state.volts.len(), state.amps.len(), state.waves.len())
            != (self.state.volts.len(), self.state.amps.len(), self.state.waves.len())
        {
            return Err(Fault::Corrupt(format!("the state belongs to another {}", self.name())));
        }
        (self.state, self.pending) = (state, None);
        Ok(())
    }
    fn propose_step(&self, now: Tick) -> StepLimit {
        StepLimit { until: self.net.next_corner(&self.state).unwrap_or(Tick::MAX).max(now + 1) }
    }
    fn trial(&mut self, w: Window, input: &Waveforms) -> Result<Trial, Fault> {
        let missing = |n: &str| Fault::Corrupt(format!("no signal for port {n}"));
        let inputs: Vec<&Signal> = self
            .ports
            .iter()
            .map(|p| input.get(&p.name).ok_or_else(|| missing(&p.name)))
            .collect::<Result<_, _>>()?;
        let warm = match &self.temperature {
            Some(t) => Some(input.get(t).ok_or_else(|| missing(t))?),
            None => None,
        };
        if let Some(t) = warm
            && let Some(v) = t.values.iter().find(|v| !(self.range.0..=self.range.1).contains(v))
        {
            return Err(Fault::OutOfRange(format!(
                "{v:.1} K is outside {:.0} to {:.0} K",
                self.range.0, self.range.1
            )));
        }
        let grid = w.grid();
        let mut fine = self.march(&grid, w.tick_s, &inputs, warm, false)?;
        let (mut event, mut reached) = (None, w.end);
        let mut fired = vec![];
        if let Some((tick, which)) = fine.event.take() {
            (reached, fired) = (tick, which);
        }
        let mut local_error = 0.0f64;
        if reached == w.end && fired.is_empty() {
            let rough = self.march(&grid, w.tick_s, &inputs, warm, true)?;
            // Second order: the difference is three times the error of the finer run.
            let worst = |a: &[f64], b: &[f64], limit: f64| {
                a.iter()
                    .zip(b)
                    .map(|(x, y)| (x - y).abs() / (3.0 * (limit + 1e-4 * x.abs())))
                    .fold(0.0, f64::max)
            };
            local_error = worst(&fine.state.volts, &rough.state.volts, self.limits.0).max(worst(
                &fine.state.amps,
                &rough.state.amps,
                self.limits.1,
            ));
        }
        let stored = self.net.stored(&fine.state, w.tick_s) - self.net.stored(&self.state, w.tick_s);
        let mut state = fine.state;
        let names = self.net.fire(&mut state, &fired);
        if !names.is_empty() {
            event = Some(Event { tick: reached, name: names.join(" and ") });
        }
        let candidate = StateRef::of(self.name(), reached, &state);
        let (id, joules) = (TrialId(w.attempt), fine.losses.iter().sum::<f64>());
        self.pending = Some((id, candidate.clone()));
        let (mut sent, mut traces) = (BTreeMap::new(), BTreeMap::new());
        let mut ports: BTreeMap<String, f64> = BTreeMap::new();
        if reached == w.end {
            let curve = |k: usize| Signal {
                ticks: grid.clone(),
                values: fine.values[k].clone(),
                means: fine.means[k].clone(),
            };
            for (k, p) in self.ports.iter().enumerate() {
                sent.insert(p.name.clone(), curve(k));
                traces.insert(format!("port {}", p.name), curve(k));
                ports.insert(p.name.clone(), fine.port_energy[k]);
            }
            for (k, (name, _)) in self.traces.iter().enumerate() {
                traces.insert(name.clone(), curve(self.ports.len() + k));
            }
            if let Some(h) = &self.heat {
                sent.insert(h.clone(), Signal::linear(grid.clone(), fine.joules.clone()));
                ports.insert(h.clone(), -joules);
            }
        }
        Ok(Trial {
            id,
            attempt: w.attempt,
            reached,
            candidate,
            sent,
            traces,
            ledger: Ledger {
                ports,
                sources: self.supplies.iter().map(|s| s.0.clone()).zip(fine.supply_energy).collect(),
                losses: self.net.losses.iter().cloned().zip(fine.losses).collect(),
                kept: if self.heat.is_some() { 0.0 } else { joules },
                stored,
            },
            steps: fine.steps,
            local_error,
            event,
        })
    }
    fn commit(&mut self, id: TrialId) -> Result<StateRef, Fault> {
        match self.pending.take() {
            Some((mine, s)) if mine == id => {
                self.state = s.open(self.name())?;
                Ok(s)
            }
            _ => Err(Fault::Stale("that trial is not the pending one".into())),
        }
    }
    fn observe(&self, s: &StateRef, p: &Probe) -> Result<Sample, Fault> {
        let state: State = s.open(self.name())?;
        let found = self.traces.iter().find(|t| t.0 == p.name).map(|t| t.1);
        let own = |sense: Sense| match sense {
            Sense::Capacitor(c) => Ok((state.volts[c], "V")),
            Sense::Inductor(l) => Ok((state.amps[l], "A")),
            Sense::Solve => Ok((0.0, "")),
        };
        let (value, unit) = match found {
            Some(Trace::Volts(c)) => (state.volts[c], "V"),
            Some(Trace::Amps(l)) => (state.amps[l], "A"),
            Some(Trace::Control(c)) => (state.controls[c].at(state.tick), ""),
            None => match self.ports.iter().find(|q| format!("port {}", q.name) == p.name) {
                Some(q) => own(q.sense)?,
                None => return Err(Fault::Unsupported(format!("{} has no probe '{}'", self.name(), p.name))),
            },
        };
        Ok(Sample { tick: state.tick, value, unit: unit.into() })
    }
}
