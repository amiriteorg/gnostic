use gnostic_coupler::{Fault, Tick};
use serde::{Deserialize, Serialize};

pub type Node = usize;
pub const GROUND: Node = 0;

/// Where a value comes from during a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drive {
    Fixed(f64),
    /// A level moved by triggers, such as a word line.
    Control(usize),
    /// A signal from a neighbouring participant.
    Input(usize),
    Node(Node),
}

/// A symmetric transistor that is smooth from subthreshold to saturation (the EKV interpolation).
/// Its own capacitances are left out and belong to the nodes as fixed capacitors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mos {
    pub drain: Node,
    pub gate: Drive,
    pub source: Node,
    pub bulk: Node,
    /// False for a p-channel device.
    pub n_type: bool,
    /// Transconductance parameter in A/V^2 at 300 K, for the whole group of identical devices.
    pub beta: f64,
    pub threshold: f64,
    pub slope: f64,
    pub loss: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Resistor {
    a: Node,
    b: Node,
    ohms: f64,
    /// Per kelvin, from 300 K.
    tcr: f64,
    /// How much warmer than the block's temperature this one is.
    warmer: f64,
    loss: usize,
}
impl Resistor {
    fn at(&self, kelvin: f64) -> f64 {
        self.ohms * (1.0 + self.tcr * (kelvin + self.warmer - 300.0))
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Store {
    a: Node,
    b: Node,
    size: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Line {
    a: Node,
    b: Node,
    ohms: f64,
    delay: Tick,
}

/// A level that moves in straight lines: held at `from` until `start`, at `to` after `end`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Segment {
    pub start: Tick,
    pub from: f64,
    pub end: Tick,
    pub to: f64,
}
impl Segment {
    pub fn held(v: f64) -> Self {
        Self { start: Tick::MIN, from: v, end: Tick::MIN, to: v }
    }
    /// The level halfway between two ticks.
    pub fn between(&self, a: Tick, b: Tick) -> f64 {
        let twice = |since: Tick| a as i128 + b as i128 - 2 * since as i128;
        if twice(self.end) >= 0 {
            self.to
        } else if twice(self.start) <= 0 {
            self.from
        } else {
            let part = twice(self.start) as f64 / (2 * (self.end - self.start)) as f64;
            self.from + (self.to - self.from) * part
        }
    }
    pub fn at(&self, t: Tick) -> f64 {
        self.between(t, t)
    }
}

/// Ticks at which something is commanded: the same offsets in every cycle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Program {
    pub first: Tick,
    pub period: Tick,
    pub count: u32,
}
impl Program {
    pub fn once(at: Tick) -> Self {
        Self { first: at, period: 1, count: 1 }
    }
    /// The first command strictly after `t`.
    pub fn next(&self, t: Tick) -> Option<Tick> {
        if t < self.first {
            return (self.count > 0).then_some(self.first);
        }
        let k = (t - self.first) / self.period + 1;
        (k < self.count as i64).then_some(self.first + k * self.period)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum When {
    At(Program),
    /// While armed: capacitor `a` minus capacitor `b` passes `level`, in size, on the way up.
    Reaches {
        a: usize,
        b: Option<usize>,
        level: f64,
    },
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Ramp { control: usize, delay: Tick, ramp: Tick, to: f64 },
    Arm(usize),
    Disarm(usize),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Trigger {
    pub name: String,
    pub when: When,
    pub actions: Vec<Action>,
}

/// One travelling wave stored in a line: means of v + Z i over past steps.
type Wave = Vec<(Tick, f64)>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub tick: Tick,
    /// Capacitor voltages and inductor currents, in the order they were added.
    pub volts: Vec<f64>,
    pub amps: Vec<f64>,
    /// For each line, the waves sent from end a and from end b.
    pub waves: Vec<[Wave; 2]>,
    pub controls: Vec<Segment>,
    pub armed: Vec<bool>,
}

/// Averages over one accepted step.
#[derive(Clone, Debug, Default)]
pub struct Step {
    /// Mean node voltages.
    pub nodes: Vec<f64>,
    /// Mean current drawn from each forced node.
    pub drawn: Vec<f64>,
    /// Mean current into each capacitor and inductor.
    pub cap_amps: Vec<f64>,
    pub ind_amps: Vec<f64>,
    /// Joules by loss mechanism.
    pub losses: Vec<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct Netlist {
    pub names: Vec<String>,
    resistors: Vec<Resistor>,
    capacitors: Vec<Store>,
    inductors: Vec<Store>,
    lines: Vec<Line>,
    mosfets: Vec<Mos>,
    /// Current pushed into a node.
    pub(crate) injected: Vec<(Node, Drive)>,
    /// Nodes held at a given voltage.
    pub(crate) forced: Vec<(Node, Drive)>,
    pub losses: Vec<String>,
    pub triggers: Vec<Trigger>,
    pub levels: Vec<f64>,
    /// Resistors added from now on are this much warmer than the block. For circuits that span several bodies.
    pub warmer: f64,
    /// Voltages and currents to start from.
    start: (Vec<f64>, Vec<f64>),
}

const BOLTZMANN_OVER_CHARGE: f64 = 8.617333262e-5;

impl Netlist {
    pub fn new() -> Self {
        Self { names: vec!["return".into()], ..Self::default() }
    }
    pub fn node(&mut self, name: &str) -> Node {
        self.names.push(name.into());
        self.names.len() - 1
    }
    pub fn loss(&mut self, name: &str) -> usize {
        if let Some(i) = self.losses.iter().position(|l| l == name) {
            return i;
        }
        self.losses.push(name.into());
        self.losses.len() - 1
    }
    pub fn resistor(&mut self, a: Node, b: Node, ohms: f64, tcr: f64, loss: usize) {
        self.resistors.push(Resistor { a, b, ohms, tcr, warmer: self.warmer, loss });
    }
    /// Returns the capacitor's place in the state.
    pub fn capacitor(&mut self, a: Node, b: Node, farads: f64, volts: f64) -> usize {
        self.capacitors.push(Store { a, b, size: farads });
        self.start.0.push(volts);
        self.capacitors.len() - 1
    }
    pub fn inductor(&mut self, a: Node, b: Node, henries: f64, amps: f64) -> usize {
        self.inductors.push(Store { a, b, size: henries });
        self.start.1.push(amps);
        self.inductors.len() - 1
    }
    pub fn line(&mut self, a: Node, b: Node, ohms: f64, delay: Tick) {
        self.lines.push(Line { a, b, ohms, delay });
    }
    pub fn mos(&mut self, m: Mos) {
        self.mosfets.push(m);
    }
    pub fn force(&mut self, n: Node, v: Drive) -> usize {
        self.forced.push((n, v));
        self.forced.len() - 1
    }
    pub fn inject(&mut self, n: Node, i: Drive) {
        self.injected.push((n, i));
    }
    pub fn control(&mut self, level: f64) -> usize {
        self.levels.push(level);
        self.levels.len() - 1
    }
    pub fn trigger(&mut self, name: &str, when: When, actions: Vec<Action>) -> usize {
        self.triggers.push(Trigger { name: name.into(), when, actions });
        self.triggers.len() - 1
    }
    pub fn start(&self, tick: Tick) -> State {
        State {
            tick,
            volts: self.start.0.clone(),
            amps: self.start.1.clone(),
            waves: self
                .lines
                .iter()
                .map(|l| [vec![(tick - l.delay, 0.0), (tick, 0.0)], vec![(tick - l.delay, 0.0), (tick, 0.0)]])
                .collect(),
            controls: self.levels.iter().map(|v| Segment::held(*v)).collect(),
            armed: vec![false; self.triggers.len()],
        }
    }
    /// Longest step that keeps every line's far end in the past.
    pub fn longest_step(&self) -> Tick {
        self.lines.iter().map(|l| l.delay).min().unwrap_or(Tick::MAX)
    }
    /// Voltage across a capacitor's two nodes, for naming.
    pub fn capacitor_size(&self, i: usize) -> f64 {
        self.capacitors[i].size
    }

    pub fn stored(&self, s: &State, tick_s: f64) -> f64 {
        let half = |x: &[Store], v: &[f64]| x.iter().zip(v).map(|(e, v)| 0.5 * e.size * v * v).sum::<f64>();
        let wave = |w: &Wave, l: &Line| {
            let from = s.tick - l.delay;
            let part = |p: &[(Tick, f64)]| {
                let (a, b) = (p[0].0.max(from), p[1].0);
                if b > a { p[1].1 * p[1].1 * (b - a) as f64 * tick_s / (4.0 * l.ohms) } else { 0.0 }
            };
            w.windows(2).map(part).sum::<f64>()
        };
        let lines: f64 = s.waves.iter().zip(&self.lines).map(|(w, l)| wave(&w[0], l) + wave(&w[1], l)).sum();
        half(&self.capacitors, &s.volts) + half(&self.inductors, &s.amps) + lines
    }

    /// Take one step to `to`. `input` gives a neighbour's mean value over the step.
    pub fn step(
        &self,
        s: &mut State,
        to: Tick,
        tick_s: f64,
        kelvin: f64,
        input: &dyn Fn(usize) -> f64,
    ) -> Result<Step, Fault> {
        let h = (to - s.tick) as f64 * tick_s;
        let out = self.solve(s, Some((h, to)), kelvin, input)?;
        for (k, c) in self.capacitors.iter().enumerate() {
            s.volts[k] = 2.0 * (out.nodes[c.a] - out.nodes[c.b]) - s.volts[k];
        }
        for (k, i) in s.amps.iter_mut().enumerate() {
            *i = 2.0 * out.ind_amps[k] - *i;
        }
        for (l, w) in self.lines.iter().zip(&mut s.waves) {
            let arriving = [
                delayed(&w[1], s.tick - l.delay, to - l.delay),
                delayed(&w[0], s.tick - l.delay, to - l.delay),
            ];
            for (k, n) in [l.a, l.b].into_iter().enumerate() {
                // v = (sent + arriving) / 2, so sent = 2 v - arriving.
                w[k].push((to, 2.0 * out.nodes[n] - arriving[k]));
                let old = w[k].partition_point(|p| p.0 <= to - l.delay);
                // One more than the delay needs, so that a reading can interpolate.
                w[k].drain(..old.saturating_sub(2));
            }
        }
        s.tick = to;
        if s.volts.iter().chain(&s.amps).all(|v| v.is_finite()) {
            Ok(out)
        } else {
            Err(Fault::NotFinite("circuit state".into()))
        }
    }

    /// Node voltages and currents at the instant `s`, with every capacitor and inductor holding its value.
    pub fn instant(&self, s: &State, kelvin: f64, input: &dyn Fn(usize) -> f64) -> Result<Step, Fault> {
        self.solve(s, None, kelvin, input)
    }

    fn solve(
        &self,
        s: &State,
        step: Option<(f64, Tick)>,
        kelvin: f64,
        input: &dyn Fn(usize) -> f64,
    ) -> Result<Step, Fault> {
        let nodes = self.names.len();
        let value = |d: Drive, v: &[f64]| match d {
            Drive::Fixed(x) => x,
            Drive::Control(k) => s.controls[k].between(s.tick, step.map_or(s.tick, |x| x.1)),
            Drive::Input(k) => input(k),
            Drive::Node(n) => v[n],
        };
        // Known nodes keep their value; the rest get a row. At an instant each capacitor adds a row for its current.
        let mut row = vec![usize::MAX; nodes];
        let mut v = vec![0.0; nodes];
        let mut known = vec![false; nodes];
        known[GROUND] = true;
        for (n, d) in &self.forced {
            (known[*n], v[*n]) = (true, value(*d, &v));
        }
        let mut free = 0;
        for n in 0..nodes {
            if !known[n] {
                row[n] = free;
                free += 1;
            }
        }
        let size = free + if step.is_none() { self.capacitors.len() } else { 0 };
        // Start from what the grounded capacitors say.
        for (c, x) in self.capacitors.iter().zip(&s.volts) {
            if c.b == GROUND && !known[c.a] {
                v[c.a] = *x;
            }
        }
        let thermal = BOLTZMANN_OVER_CHARGE * kelvin;
        let siemens = |r: &Resistor| 1.0 / r.at(kelvin);
        let arriving: Vec<[f64; 2]> = self
            .lines
            .iter()
            .zip(&s.waves)
            .map(|(l, w)| match step {
                Some((_, to)) => [&w[1], &w[0]].map(|w| delayed(w, s.tick - l.delay, to - l.delay)),
                None => [&w[1], &w[0]].map(|w| delayed_now(w, s.tick - l.delay)),
            })
            .collect();
        let (mut m, mut rhs) = (vec![0.0; size * size], vec![0.0; size]);
        let linear = self.mosfets.is_empty();
        for round in 0..60 {
            m.fill(0.0);
            rhs.fill(0.0);
            {
                let mut join = |a: Node, b: Node, g: f64| {
                    for (x, y) in [(a, b), (b, a)] {
                        if row[x] != usize::MAX {
                            m[row[x] * size + row[x]] += g;
                            if row[y] != usize::MAX {
                                m[row[x] * size + row[y]] -= g
                            } else {
                                rhs[row[x]] += g * v[y]
                            }
                        }
                    }
                };
                self.resistors.iter().for_each(|r| join(r.a, r.b, siemens(r)));
                for l in &self.lines {
                    join(l.a, GROUND, 1.0 / l.ohms);
                    join(l.b, GROUND, 1.0 / l.ohms);
                }
                if let Some((h, _)) = step {
                    self.capacitors.iter().for_each(|c| join(c.a, c.b, 2.0 * c.size / h));
                    self.inductors.iter().for_each(|l| join(l.a, l.b, h / (2.0 * l.size)));
                }
            }
            let mut push = |n: Node, i: f64| {
                if row[n] != usize::MAX {
                    rhs[row[n]] += i;
                }
            };
            for (n, d) in &self.injected {
                push(*n, value(*d, &v));
            }
            for (l, e) in self.lines.iter().zip(&arriving) {
                push(l.a, e[0] / l.ohms);
                push(l.b, e[1] / l.ohms);
            }
            for (l, i) in self.inductors.iter().zip(&s.amps) {
                push(l.a, -i);
                push(l.b, *i);
            }
            if let Some((h, _)) = step {
                for (c, x) in self.capacitors.iter().zip(&s.volts) {
                    push(c.a, 2.0 * c.size / h * x);
                    push(c.b, -2.0 * c.size / h * x);
                }
            } else {
                for (k, (c, x)) in self.capacitors.iter().zip(&s.volts).enumerate() {
                    let r = free + k;
                    let mut other = *x;
                    for (n, sign) in [(c.a, 1.0), (c.b, -1.0)] {
                        if row[n] != usize::MAX {
                            m[row[n] * size + r] += sign;
                            m[r * size + row[n]] += sign;
                        } else {
                            other -= sign * v[n];
                        }
                    }
                    rhs[r] = other;
                    // Both ends known: the capacitor's current is whatever it is, so give the row a harmless answer.
                    if row[c.a] == usize::MAX && row[c.b] == usize::MAX {
                        (m[r * size + r], rhs[r]) = (1.0, 0.0);
                    }
                }
            }
            for q in &self.mosfets {
                let (i, by) = transistor(q, &v, value(q.gate, &v), thermal, kelvin);
                let gate = if let Drive::Node(g) = q.gate { g } else { usize::MAX };
                // Current i runs from drain to source. Linearise around the present guess.
                let at = [q.drain, gate, q.source, q.bulk];
                let flat: f64 = at
                    .iter()
                    .zip(&by)
                    .filter(|(n, _)| **n != usize::MAX && row[**n] != usize::MAX)
                    .map(|(n, d)| v[*n] * d)
                    .sum();
                for (n, sign) in [(q.drain, 1.0), (q.source, -1.0)] {
                    if row[n] == usize::MAX {
                        continue;
                    }
                    for (o, d) in at.iter().zip(&by) {
                        if *o != usize::MAX && row[*o] != usize::MAX {
                            m[row[n] * size + row[*o]] += sign * d;
                        }
                    }
                    rhs[row[n]] -= sign * (i - flat);
                }
            }
            eliminate(&mut m, &mut rhs, size)?;
            let mut change = 0.0f64;
            for n in 0..nodes {
                if row[n] != usize::MAX {
                    let d = rhs[row[n]] - v[n];
                    change = change.max(d.abs());
                    v[n] += if linear { d } else { d.clamp(-0.2, 0.2) };
                }
            }
            if !change.is_finite() {
                return Err(Fault::Diverged("circuit equations have no finite solution".into()));
            }
            if linear || change < 1e-12 {
                return Ok(self.finish(s, step, v, &rhs[free..], &arriving, thermal, kelvin, &value));
            }
            if round == 59 {
                return Err(Fault::Diverged(format!(
                    "Newton's method still moves by {change:.2e} V after 60 rounds"
                )));
            }
        }
        unreachable!()
    }

    #[allow(clippy::too_many_arguments)]
    fn finish(
        &self,
        s: &State,
        step: Option<(f64, Tick)>,
        v: Vec<f64>,
        held: &[f64],
        arriving: &[[f64; 2]],
        thermal: f64,
        kelvin: f64,
        value: &dyn Fn(Drive, &[f64]) -> f64,
    ) -> Step {
        let h = step.map_or(0.0, |s| s.0);
        let mut out = Step { losses: vec![0.0; self.losses.len()], ..Step::default() };
        // Current leaving each node through the elements.
        let mut leaving = vec![0.0; v.len()];
        let mut flow = |a: Node, b: Node, i: f64| {
            leaving[a] += i;
            leaving[b] -= i;
        };
        for r in &self.resistors {
            let across = v[r.a] - v[r.b];
            let i = across / r.at(kelvin);
            flow(r.a, r.b, i);
            out.losses[r.loss] += across * i * h;
        }
        for (k, (c, x)) in self.capacitors.iter().zip(&s.volts).enumerate() {
            let i = if step.is_some() { 2.0 * c.size / h * (v[c.a] - v[c.b] - x) } else { held[k] };
            flow(c.a, c.b, i);
            out.cap_amps.push(i);
        }
        for (l, i0) in self.inductors.iter().zip(&s.amps) {
            let i = i0 + h / (2.0 * l.size) * (v[l.a] - v[l.b]);
            flow(l.a, l.b, i);
            out.ind_amps.push(i);
        }
        for (l, e) in self.lines.iter().zip(arriving) {
            flow(l.a, GROUND, (v[l.a] - e[0]) / l.ohms);
            flow(l.b, GROUND, (v[l.b] - e[1]) / l.ohms);
        }
        for q in &self.mosfets {
            let (i, _) = transistor(q, &v, value(q.gate, &v), thermal, kelvin);
            flow(q.drain, q.source, i);
            out.losses[q.loss] += (v[q.drain] - v[q.source]) * i * h;
        }
        out.drawn = self.forced.iter().map(|(n, _)| leaving[*n]).collect();
        for (n, d) in &self.injected {
            // A source pushing into a forced node relieves whatever holds that node.
            if let Some(k) = self.forced.iter().position(|(f, _)| f == n) {
                out.drawn[k] -= value(*d, &v);
            }
        }
        out.nodes = v;
        out
    }

    /// Next instant at which something is commanded or a ramp has a corner.
    pub fn next_corner(&self, s: &State) -> Option<Tick> {
        let ramps = s.controls.iter().flat_map(|c| [c.start, c.end]).filter(|t| *t > s.tick);
        let commands = self.triggers.iter().filter_map(|t| match &t.when {
            When::At(p) => p.next(s.tick),
            When::Reaches { .. } => None,
        });
        ramps.chain(commands).min()
    }
    /// How far an armed trigger is past its level. `None` when it is not armed.
    pub fn past(&self, s: &State, k: usize) -> Option<f64> {
        let When::Reaches { a, b, level } = self.triggers[k].when else { return None };
        s.armed[k].then(|| (s.volts[a] - b.map_or(0.0, |b| s.volts[b])).abs() - level)
    }
    /// Carry out whatever is due at this very instant. Returns the names of level triggers that fired.
    pub fn fire(&self, s: &mut State, reached: &[usize]) -> Vec<String> {
        let mut names = vec![];
        for (k, t) in self.triggers.iter().enumerate() {
            let due = match &t.when {
                When::At(p) => p.next(s.tick - 1) == Some(s.tick),
                When::Reaches { .. } => reached.contains(&k),
            };
            if !due {
                continue;
            }
            if reached.contains(&k) {
                s.armed[k] = false;
                names.push(t.name.clone());
            }
            for a in &t.actions {
                match *a {
                    Action::Arm(k) => s.armed[k] = true,
                    Action::Disarm(k) => s.armed[k] = false,
                    Action::Ramp { control, delay, ramp, to } => {
                        let from = s.controls[control].at(s.tick);
                        let start = s.tick + delay;
                        s.controls[control] = Segment { start, from, end: start + ramp.max(1), to };
                    }
                }
            }
        }
        names
    }
}

/// Mean of a stored wave between two past ticks.
fn delayed(w: &Wave, a: Tick, b: Tick) -> f64 {
    let sum: f64 = w.windows(2).map(|p| ((p[1].0.min(b) - p[0].0.max(a)).max(0)) as f64 * p[1].1).sum();
    sum / (b - a) as f64
}

/// The wave's value at one past tick. Neighbouring steps blend in a straight line around the tick they share,
/// over a distance no wider than the shorter of the two, so a front stays where it is.
fn delayed_now(w: &Wave, t: Tick) -> f64 {
    let k = (1..w.len()).find(|&k| w[k].0 >= t).unwrap_or(w.len() - 1);
    let half = |k: usize| 0.5 * (w[k].0 - w[k - 1].0) as f64;
    let blend = |k: usize| {
        let reach = half(k).min(half(k + 1));
        let s = (t - w[k].0) as f64 / (2.0 * reach) + 0.5;
        (0.0..=1.0).contains(&s).then(|| w[k].1 + (w[k + 1].1 - w[k].1) * s)
    };
    let before = if k > 1 { blend(k - 1) } else { None };
    before.or_else(|| if k + 1 < w.len() { blend(k) } else { None }).unwrap_or(w[k].1)
}

/// Drain-to-source current and its slope against drain, gate, source and bulk voltage.
fn transistor(q: &Mos, v: &[f64], gate: f64, thermal: f64, kelvin: f64) -> (f64, [f64; 4]) {
    let sign = if q.n_type { 1.0 } else { -1.0 };
    let bulk = v[q.bulk];
    // Threshold falls by 1 mV per kelvin and mobility as T^-1.5.
    let threshold = q.threshold - 1e-3 * (kelvin - 300.0);
    let beta = q.beta * (300.0 / kelvin).powf(1.5);
    let rel = |x: f64| sign * (x - bulk);
    let pinch = (rel(gate) - threshold) / q.slope;
    let branch = |x: f64| {
        let u = (pinch - rel(x)) / (2.0 * thermal);
        // ln(1 + e^u) without overflow.
        let l = if u > 40.0 { u } else { u.exp().ln_1p() };
        (l * l, l / (1.0 + (-u).exp()))
    };
    let ((fs, ds), (fd, dd)) = (branch(v[q.source]), branch(v[q.drain]));
    let k = 2.0 * q.slope * beta * thermal * thermal;
    let i = sign * k * (fs - fd);
    // d(l^2)/dx = 2 l sigmoid(u) du/dx, with du/dx = -1 / (2 thermal) for the terminal and +1 / (2 n thermal) for the gate.
    let (gs, gd) = (k * ds / thermal, k * dd / thermal);
    let by_gate = (gs - gd) / q.slope;
    (i, [gd, by_gate, -gs, gs - gd - by_gate])
}

/// Drain-to-source current at given terminal voltages, for models that only need the device by itself.
pub fn channel_current(q: &Mos, drain: f64, gate: f64, source: f64, bulk: f64, kelvin: f64) -> f64 {
    let alone = Mos { drain: 0, source: 1, bulk: 2, ..*q };
    transistor(&alone, &[drain, source, bulk], gate, BOLTZMANN_OVER_CHARGE * kelvin, kelvin).0
}

/// Solves m x = b for an n by n matrix stored row by row, with row pivoting. The answer replaces `b`.
pub fn eliminate(m: &mut [f64], b: &mut [f64], n: usize) -> Result<(), Fault> {
    for k in 0..n {
        let best = (k..n).max_by(|&i, &j| m[i * n + k].abs().total_cmp(&m[j * n + k].abs())).unwrap();
        let pivot = m[best * n + k];
        if pivot == 0.0 || !pivot.is_finite() {
            return Err(Fault::Diverged("a node has no path to anything that sets its voltage".into()));
        }
        if best != k {
            for c in k..n {
                m.swap(k * n + c, best * n + c);
            }
            b.swap(k, best);
        }
        for r in k + 1..n {
            let f = m[r * n + k] / pivot;
            if f != 0.0 {
                for c in k..n {
                    m[r * n + c] -= f * m[k * n + c];
                }
                b[r] -= f * b[k];
            }
        }
    }
    for k in (0..n).rev() {
        let sum: f64 = (k + 1..n).map(|c| m[k * n + c] * b[c]).sum();
        b[k] = (b[k] - sum) / m[k * n + k];
    }
    Ok(())
}

#[cfg(test)]
pub(crate) fn transistor_for_tests(q: &Mos, v: &[f64], gate: f64) -> (f64, [f64; 4]) {
    transistor(q, v, gate, BOLTZMANN_OVER_CHARGE * 300.0, 300.0)
}
