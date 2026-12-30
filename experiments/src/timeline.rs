//! A whole run of board-read-01: full reads at fixed instants, and the hours of repeated reads in between.
use crate::board_read::{Cycle, Kelvin, Levels, Response, Setup, fast};
use crate::{
    heat::{FAR, GIVES, TAKES},
    out::{Sent, out, wave},
    r01::take,
};
use gnostic_coupler::*;
use gnostic_dram::{array::Status, design::*};
use gnostic_electricity::pulse::Wave;
use gnostic_store::RunLog;
use gnostic_world::{Digest, PortKind};
use serde::{Deserialize, Serialize};
use std::{array::from_fn, collections::BTreeMap};

/// Seconds at which one read is solved in full. The same in every run, so that runs can be compared there.
pub const MOMENTS_S: [f64; 5] = [0.0, 10.0, 60.0, 240.0, 900.0];
/// How far from its centre the cycle model may be used.
pub const REACH_K: f64 = 10.0;

pub fn ticks(seconds: f64) -> Tick {
    (seconds * 1e15).round() as Tick
}
/// Where to centre a model for a circuit at `k`: a little above, since what happens here warms, and on round
/// numbers, so that every run with the same cycle asks for the same model.
pub fn centre(k: Kelvin) -> Kelvin {
    k.map(|t| ((t + 0.5 * REACH_K) / 5.0).round() * 5.0)
}

/// Joules of one steady cycle as a function of the three temperatures: a parabola along each, fitted through
/// seven solved cycles and tried on three others.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CycleModel {
    pub workload: Digest,
    pub centre: Kelvin,
    pub reach: f64,
    /// Board, package, die, supply, then what the 1 V source and the half-supply gave.
    pub at_centre: [f64; 6],
    pub slope: [[f64; 6]; 3],
    pub bend: [[f64; 6]; 3],
    /// Largest error on the cycles that were not used in the fit, as a share of the energy of a cycle.
    pub held_out: f64,
    pub held_out_points: Vec<Kelvin>,
}
impl CycleModel {
    pub fn train(s: &Setup, centre: Kelvin, r: &Response) -> Result<Self, String> {
        let half = 0.7 * REACH_K;
        let moved = |k: usize, by: f64| {
            let mut t = centre;
            t[k] += by;
            t
        };
        let mut points = vec![centre];
        (0..3).for_each(|k| points.extend([moved(k, -half), moved(k, half)]));
        let shift = |a: f64, b: f64, c: f64| {
            [centre[0] + a * REACH_K, centre[1] + b * REACH_K, centre[2] + c * REACH_K]
        };
        let held = vec![shift(-0.9, -0.5, -0.4), shift(0.3, 0.6, 0.9), shift(0.8, -0.2, 0.5)];
        points.extend(&held);
        let solved: Vec<Result<(Levels, Cycle), String>> = std::thread::scope(|scope| {
            let jobs: Vec<_> = points.iter().map(|k| scope.spawn(|| s.steady(*k, r))).collect();
            jobs.into_iter().map(|j| j.join().unwrap_or_else(|_| Err("the solver panicked".into()))).collect()
        });
        let q: Vec<[f64; 6]> = solved.into_iter().map(|r| r.map(|c| c.1.joules)).collect::<Result<_, _>>()?;
        let mut m = Self {
            workload: s.workload(),
            centre,
            reach: REACH_K,
            at_centre: q[0],
            slope: [[0.0; 6]; 3],
            bend: [[0.0; 6]; 3],
            held_out: 0.0,
            held_out_points: held.clone(),
        };
        for (k, ends) in q[1..7].as_chunks::<2>().0.iter().enumerate() {
            let [low, high] = ends;
            m.slope[k] = from_fn(|j| (high[j] - low[j]) / (2.0 * half));
            m.bend[k] = from_fn(|j| (high[j] + low[j] - 2.0 * q[0][j]) / (2.0 * half * half));
        }
        for (t, want) in held.iter().zip(&q[7..]) {
            let got = m.joules(*t).ok_or("a test point lies outside the model")?;
            for j in 0..6 {
                m.held_out = m.held_out.max((got[j] - want[j]).abs() / want[4]);
            }
        }
        Ok(m)
    }
    /// `None` outside the range the model was made for.
    pub fn joules(&self, t: Kelvin) -> Option<[f64; 6]> {
        let d = [0, 1, 2].map(|k| t[k] - self.centre[k]);
        d.iter().all(|x| x.abs() <= self.reach).then(|| {
            from_fn(|j| {
                let turn = |k: usize| d[k] * (self.slope[k][j] + d[k] * self.bend[k][j]);
                self.at_centre[j] + turn(0) + turn(1) + turn(2)
            })
        })
    }
}

/// Supply, board, package and memory together, repeating one cycle. It stores nothing from window to window.
pub struct Repeated {
    model: CycleModel,
    cycle_s: f64,
    /// A temperature to use instead of the one that arrives: the negative control.
    frozen: Option<Kelvin>,
    tick: Tick,
    pending: Option<(TrialId, StateRef)>,
}
impl Repeated {
    pub fn new(model: CycleModel, cycle_s: f64, frozen: Option<Kelvin>, tick: Tick) -> Self {
        Self { model, cycle_s, frozen, tick, pending: None }
    }
}
impl Participant for Repeated {
    fn describe(&self) -> ModelSpec {
        let port = |name: &str, gives, reference: &str| PortSpec {
            name: name.into(),
            gives,
            reference: reference.into(),
            support: "one body".into(),
        };
        let mut ports: Vec<_> =
            GIVES.iter().map(|n| port(n, Gives::TakesTemperature, "absolute zero")).collect();
        ports.extend(TAKES.iter().map(|n| port(n, Gives::Heat, "positive out")));
        ModelSpec {
            name: "reads".into(),
            revision: 1,
            equations: vec!["joules of one steady cycle, times cycles in the window".into()],
            regime: format!("reduced model, {:?} K within {} K", self.model.centre, self.model.reach),
            spatial_support: "supply, board, package and memory".into(),
            state: vec!["time".into()],
            ports,
            losses: vec!["whole electrical cycle".into()],
            omitted: vec!["where in a cycle a window ends".into(), "the first cycles after a pause".into()],
            deterministic: true,
            max_step_ticks: Tick::MAX / 4,
            local_tolerance: self.model.held_out,
            invalidated_by: ["supply.*", "pcb.*", "package.*", "dram.*"].map(String::from).to_vec(),
        }
    }
    fn checkpoint(&self) -> Result<StateRef, Fault> {
        Ok(StateRef::of("reads", self.tick, &self.tick))
    }
    fn restore(&mut self, s: &StateRef) -> Result<(), Fault> {
        (self.tick, self.pending) = (s.open("reads")?, None);
        Ok(())
    }
    fn propose_step(&self, _: Tick) -> StepLimit {
        StepLimit { until: Tick::MAX }
    }
    fn trial(&mut self, w: Window, input: &Waveforms) -> Result<Trial, Fault> {
        let warm = [&input[GIVES[0]], &input[GIVES[1]], &input[GIVES[2]]];
        let watts = |t: f64| -> Result<[f64; 6], Fault> {
            let k = self.frozen.unwrap_or(warm.map(|s| s.at(t)));
            let q = self.model.joules(k).ok_or_else(|| {
                let c = self.model.centre;
                Fault::OutOfRange(format!("{k:.1?} K is more than {} K from {c:.1?} K", self.model.reach))
            })?;
            Ok(q.map(|j| j / self.cycle_s))
        };
        let grid = &warm[0].ticks;
        let mut total = [0.0; 6];
        let mut values = vec![[0.0; 6]];
        let mut means = vec![];
        for g in grid.windows(2) {
            let (a, h) = (warm[0].since(g[0]), (g[1] - g[0]) as f64);
            let q =
                [watts(a)?, watts(a + 0.25 * h)?, watts(a + 0.5 * h)?, watts(a + 0.75 * h)?, watts(a + h)?];
            let h = h * w.tick_s;
            let mut mean = [0.0; 6];
            for j in 0..6 {
                let half = h / 12.0 * (q[0][j] + 4.0 * q[1][j] + q[2][j]);
                let whole = half + h / 12.0 * (q[2][j] + 4.0 * q[3][j] + q[4][j]);
                mean[j] = total[j] + (4.0 * half + whole) / 6.0;
                total[j] += whole;
            }
            means.push(mean);
            values.push(total);
        }
        let curve = |j: usize| Signal {
            ticks: grid.clone(),
            values: values.iter().map(|v| v[j]).collect(),
            means: means.iter().map(|m| m[j]).collect(),
        };
        let candidate = StateRef::of("reads", w.end, &w.end);
        self.pending = Some((TrialId(w.attempt), candidate.clone()));
        Ok(Trial {
            id: TrialId(w.attempt),
            attempt: w.attempt,
            reached: w.end,
            candidate,
            sent: (0..3).map(|j| (TAKES[j].to_string(), curve(j))).collect(),
            traces: BTreeMap::new(),
            ledger: Ledger {
                ports: (0..3).map(|j| (TAKES[j].to_string(), -total[j])).collect(),
                sources: BTreeMap::from([("vdd".into(), total[4]), ("half supply".into(), total[5])]),
                losses: BTreeMap::from([("whole electrical cycle".into(), total[..4].iter().sum())]),
                kept: total[3],
                stored: 0.0,
            },
            steps: means.len() as u32,
            local_error: 0.0,
            event: None,
        })
    }
    fn commit(&mut self, id: TrialId) -> Result<StateRef, Fault> {
        take(&mut self.pending, id).inspect(|s| self.tick = s.tick)
    }
    fn observe(&self, _: &StateRef, p: &Probe) -> Result<Sample, Fault> {
        Err(Fault::Unsupported(format!("no probe '{}'", p.name)))
    }
}

/// What one full read showed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Moment {
    pub tick: Tick,
    pub seconds: f64,
    pub board_k: f64,
    pub package_k: f64,
    pub die_k: f64,
    pub pad_least_v: f64,
    pub die_least_v: f64,
    pub die_mean_v: f64,
    /// From the start of the cycle, in picoseconds, for the columns that hold ones. `None` if it did not happen.
    pub sensed_ps: Option<f64>,
    pub restored_ps: Option<f64>,
    pub margin_mv: f64,
    pub cell_v: f64,
    pub read_ok: bool,
    /// The bit of one column that holds a one, on its way off the board.
    pub sent: Sent,
    /// Seconds a freshly restored one keeps half of its margin at this temperature, with a word line at rest.
    pub holds_s: f64,
    /// Margin left after the refresh interval at this temperature.
    pub margin_after_refresh_mv: f64,
    pub cycle_j: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub schema: u32,
    pub experiment: Digest,
    pub workload: Digest,
    pub refine: u32,
    pub feedback: bool,
    pub moments: Vec<Moment>,
    /// Seconds, then every body from the die outwards in kelvin, at the end of every slow window.
    pub warming: Vec<[f64; 7]>,
    pub supplied_j: f64,
    pub to_air_j: f64,
    pub stored_j: f64,
    pub imbalance_j: f64,
    pub gross_j: f64,
    /// Every cycle model the run used, in order.
    pub models: Vec<CycleModel>,
    /// Largest interface residual and step error over their limits, over every accepted window.
    pub residual: f64,
    pub local_error: f64,
    pub windows: u64,
    pub rejected: u64,
}

pub fn slow() -> Settings {
    Settings {
        kelvin: 1e-4,
        relative: 1e-6,
        joules: 1e-9,
        ledger_floor: 1e-9,
        max_window: ticks(5.0),
        parts: 4,
        ..Settings::default()
    }
}
fn slow_links() -> Vec<Link> {
    let link = |a: String, b: String, kind| Link { from: a, to: b, kind };
    let heat = TAKES.iter().map(|n| link(format!("reads.{n}"), format!("heat.{n}"), PortKind::Energy));
    let warm = GIVES.iter().map(|n| link(format!("heat.{n}"), format!("reads.{n}"), PortKind::Temperature));
    heat.chain(warm).collect()
}
pub fn slow_runner(
    s: &Setup,
    m: &CycleModel,
    all: &[f64],
    at: Tick,
    frozen: Option<Kelvin>,
    settings: Settings,
) -> Result<Runner, String> {
    let reads = Repeated::new(m.clone(), s.cycle() as f64 * TICK_S, frozen, at);
    let first = ticks(1e-3).min(settings.max_window);
    Runner::new(
        vec![Box::new(reads), Box::new(s.warm_all(all, at))],
        slow_links(),
        TICK_S,
        at,
        first,
        settings,
    )
}

pub struct Options {
    /// False runs the negative control: the circuit never learns how warm it is.
    pub feedback: bool,
    pub until_s: f64,
    /// Models from earlier runs. One is used only where this run would have made the same.
    pub known: Vec<CycleModel>,
}
impl Default for Options {
    fn default() -> Self {
        Self { feedback: true, until_s: MOMENTS_S[4], known: vec![] }
    }
}

impl Summary {
    /// What an observer could see, without how it was worked out.
    pub fn observables(&self) -> Digest {
        Digest::of(&(&self.moments, &self.warming, self.supplied_j, self.to_air_j, self.stored_j))
    }
    pub fn last(&self) -> &Moment {
        &self.moments[self.moments.len() - 1]
    }
}

/// Everything a run shows, and the log it is written to while it goes on.
pub fn run(
    s: &Setup,
    o: &Options,
    mut log: Option<&mut RunLog>,
    mut say: impl FnMut(&str),
) -> Result<Summary, String> {
    let begin = [s.start; 3];
    let cold = |k: Kelvin| if o.feedback { k } else { begin };
    let (workload, response) = (s.workload(), s.response(centre(begin))?);
    let one = wave(s)?;
    let fetch = |k: Kelvin| {
        let same = |m: &&CycleModel| m.workload == workload && m.centre == centre(k);
        let known = o.known.iter().find(same).cloned();
        known.map_or_else(|| CycleModel::train(s, centre(k), &response), Ok)
    };
    let mut models = vec![fetch(begin)?];
    let mut out = Summary {
        schema: 1,
        experiment: s.experiment.digest(),
        workload,
        refine: s.refine,
        feedback: o.feedback,
        moments: vec![],
        warming: vec![[0.0, s.start, s.start, s.start, s.start, s.start, s.start]],
        supplied_j: 0.0,
        to_air_j: 0.0,
        stored_j: 0.0,
        imbalance_j: 0.0,
        gross_j: 0.0,
        models: vec![],
        residual: 0.0,
        local_error: 0.0,
        windows: 0,
        rejected: 0,
    };
    let (mut warm, mut number, mut now) = (s.warm(begin, 0), 0, 0);
    let mut write = |g: Generation, out: &mut Summary| -> Result<(), String> {
        out.windows += 1;
        out.residual = out.residual.max(g.residual);
        out.local_error = out.local_error.max(g.local_error);
        log.as_mut().map_or(Ok(()), |l| l.push(g))
    };
    let account = |r: &Runner, out: &mut Summary| {
        for l in r.totals.values() {
            out.supplied_j += l.sources.iter().filter(|x| x.0 != "air").map(|x| x.1).sum::<f64>();
            out.to_air_j -= l.sources.get("air").unwrap_or(&0.0);
            out.stored_j += l.stored;
        }
        let a = r.audit();
        out.imbalance_j += a.imbalance;
        out.gross_j += a.gross;
        out.rejected += r.rejected;
    };
    let moments: Vec<f64> = MOMENTS_S.into_iter().filter(|t| *t <= o.until_s).collect();
    for (k, at) in moments.iter().enumerate() {
        // The slow stretch up to this instant.
        let goal = ticks(*at);
        while now < goal {
            let t = warm.all();
            let mut r =
                slow_runner(s, &models[models.len() - 1], &t, now, (!o.feedback).then_some(begin), slow())?;
            let mut failed = Ok(());
            let end = r.run(goal, |_, mut g| {
                number += 1;
                g.number = number;
                let at = |n: &str| g.traces[&format!("heat.{n}")].last();
                let mut row = [g.end as f64 * TICK_S; 7];
                let names = [GIVES[2], GIVES[1], GIVES[0], FAR[0], FAR[1], FAR[2]];
                row[1..].iter_mut().zip(names).for_each(|(x, n)| *x = at(n));
                out.warming.push(row);
                if let Err(e) = write(g, &mut out) {
                    failed = Err(e);
                }
            });
            failed?;
            account(&r, &mut out);
            now = r.now();
            warm = s.warm_all(&t, now);
            let state = r.states().iter().find(|s| s.participant == "heat").ok_or("no heat")?;
            warm.restore(state).map_err(|e| e.to_string())?;
            match end {
                Ok(()) => {}
                // Beyond the model: solve new cycles around the present temperatures. Never carry on outside.
                Err(Stop { why: Failure::Fault { fault: Fault::OutOfRange(why), .. }, .. })
                    if models.len() < 20 =>
                {
                    say(&format!("{why}; solving new cycles there"));
                    models.push(fetch(warm.kelvin())?);
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        // One read in full. Without feedback the circuit is given the starting temperature.
        let (kelvin, all) = (warm.kelvin(), warm.all());
        let (levels, _) = s.steady(cold(kelvin), &response)?;
        let given = if o.feedback { warm } else { s.warm(begin, now) };
        let mut r = s.runner(now, 1, &levels, given, fast())?;
        let mut seen = Recording::default();
        let mut failed = Ok(());
        r.run(now + s.cycle(), |_, mut g| {
            number += 1;
            g.number = number;
            seen.add(&g);
            if let Err(e) = write(g, &mut out) {
                failed = Err(e);
            }
        })
        .map_err(|e| e.to_string())?;
        failed?;
        account(&r, &mut out);
        let m = moment(s, &one, &seen, now, kelvin)?;
        say(&format!(
            "{:>6.1} s  die {:.3} K  pad at least {:.4} V  sensed after {:.1} ps  margin after 64 ms {:.3} mV  \
             sent {} and there after {:.1} ps",
            m.seconds,
            m.die_k,
            m.pad_least_v,
            m.sensed_ps.unwrap_or(f64::NAN),
            m.margin_after_refresh_mv,
            m.sent.bit.map_or("nothing", |b| if b { "1" } else { "0" }),
            m.sent.arrives_ps
        ));
        out.moments.push(m);
        now += s.cycle();
        warm = s.warm_all(&all, now);
        if o.feedback {
            let state = r.states().iter().find(|s| s.participant == "heat").ok_or("no heat")?;
            warm.restore(state).map_err(|e| e.to_string())?;
        }
        if k + 1 == moments.len() {
            break;
        }
    }
    out.models = models;
    Ok(out)
}

fn moment(s: &Setup, one: &Wave, seen: &Recording, at: Tick, kelvin: Kelvin) -> Result<Moment, String> {
    let (d, t) = (&s.design, &s.timing);
    // Every group is read; the figures are those of the ones, which leak.
    let bits: Vec<_> = (0..s.groups.len()).map(|k| gnostic_dram::array::bit(seen, d, t, k, at)).collect();
    let ones = s.groups.iter().position(|g| g.cell_v > d.rest_v).ok_or("no column holds a one")?;
    let b = &bits[ones];
    let ps = |x: Option<f64>| x.map(|x| x * 1e12);
    let (cell, refresh) = (b.cell_v, t.refresh_s);
    let c = &seen.curves["dram.vdd"];
    let mean = c.windows(2).map(|w| 0.5 * (w[0].1 + w[1].1) * (w[1].0 - w[0].0) as f64).sum::<f64>()
        / s.cycle() as f64;
    let from = Design { supply_v: cell, ..d.clone() };
    Ok(Moment {
        tick: at,
        seconds: at as f64 * TICK_S,
        board_k: kelvin[0],
        package_k: kelvin[1],
        die_k: kelvin[2],
        pad_least_v: seen.least("pcb.pad.V"),
        die_least_v: seen.least("dram.vdd"),
        die_mean_v: mean,
        sensed_ps: ps(b.sensed_s),
        restored_ps: ps(b.restored_s),
        margin_mv: b.margin_v * 1e3,
        cell_v: cell,
        sent: out(s, one, seen, at)?,
        read_ok: bits
            .iter()
            .zip(&s.groups)
            .all(|(b, g)| b.status == Status::Ok && b.value == (g.cell_v > d.rest_v)),
        holds_s: from.holds_until(0.5 * (cell + d.rest_v), kelvin[2]),
        margin_after_refresh_mv: d.margin(d.idle(cell, refresh, kelvin[2])) * 1e3,
        cycle_j: seen.delivered("supply.vdd", at, at + s.cycle()),
    })
}
