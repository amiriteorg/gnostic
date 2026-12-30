//! board-read-01: a supply, a board, a package, a memory that is read over and over, and the heat all of it makes.
//!
//! Reads are solved in full, with five participants and femtosecond ticks. Between them the same circuit is solved
//! once per point as one steady cycle, and a fit through those points gives the joules for each window of seconds.
use crate::{heat::Warm, out::Output};
use gnostic_board::{
    heat::{self, Bodies},
    power::{GRID, Path},
    signal::Signals,
};
use gnostic_circuit::{Block, Drive, Netlist, Node, Port, Sense, Trace, eliminate};
use gnostic_coupler::*;
use gnostic_dram::{array::*, design::*};
use gnostic_electricity::pulse::Pulse;
use gnostic_store::Fixtures;
use gnostic_world::{Digest, Experiment};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const EXPERIMENT: &str = include_str!("../board-read-01/experiment.json");
const FILES: [&str; 2] = ["board-read-01/board.kicad_pcb", "board-read-01/memory-36.json"];
const DERIVED: &str = "board-read-01/derived.json";

/// What the drawn board and package come to as numbers. Solving the two fields takes seconds, so the answer is stored
/// beside the drawings with their digests, and the gates solve it again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Derived {
    pub files: BTreeMap<String, Digest>,
    pub path: Path,
    pub bodies: Bodies,
    pub signals: Signals,
}
/// Cells in the gap below a trace when its cross-section is solved.
const CELLS: u32 = 16;
impl Derived {
    fn inputs(f: &Fixtures) -> Result<BTreeMap<String, Digest>, String> {
        let digest =
            |n: &str| f.entry(n).map(|e| (n.to_string(), e.sha256)).ok_or(format!("{n} is not listed"));
        FILES.into_iter().map(digest).collect()
    }
    /// The stored numbers. Refused if a drawing has changed since.
    pub fn of(f: &Fixtures) -> Result<Self, String> {
        let again = "run gnostic-cli derive --write";
        let text = f.text(DERIVED).map_err(|e| format!("{e}; {again}"))?;
        let d: Self = serde_json::from_str(&text).map_err(|e| format!("{DERIVED}: {e}; {again}"))?;
        if d.files != Self::inputs(f)? {
            return Err(format!("{DERIVED} was worked out from other drawings; {again}"));
        }
        Ok(d)
    }
    pub fn solve(f: &Fixtures) -> Result<Self, String> {
        let board = gnostic_board::kicad::Board::read(&f.text(FILES[0])?)?;
        let package = gnostic_board::package::Package::read(&f.text(FILES[1])?)?;
        let (path, field, signals) = std::thread::scope(|s| {
            let field = s.spawn(|| heat::field(&board, &package, "U1", heat::FILM, 1.0, heat::GRID));
            let signals = s.spawn(|| Signals::of(&board, CELLS));
            let path = Path::of(&board, &package, GRID);
            (path, field.join(), signals.join())
        });
        let died = "the solver panicked";
        Ok(Self {
            files: Self::inputs(f)?,
            path: path?.0,
            bodies: field.map_err(|_| died)??.bodies,
            signals: signals.map_err(|_| died)??,
        })
    }
    pub fn store(&self, f: &mut Fixtures) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())? + "\n";
        f.put(DERIVED, &text, "gnostic-cli derive --write")
    }
}

/// Parameters that only matter once the bit has been found.
const OUTPUT: [&str; 6] = [
    "dram.read_delay_s",
    "dram.output_V",
    "dram.output_ohm",
    "dram.output_rise_s",
    "dram.bit_s",
    "pcb.end_ohm",
];

/// Voltages of the slow capacitors and currents of the inductors when a cycle starts, in this order.
pub const LEVELS: [&str; 11] = [
    "pcb in V",
    "bulk V",
    "pad V",
    "near V",
    "die inside V",
    "die V",
    "supply A",
    "bulk A",
    "board A",
    "near A",
    "package A",
];
pub type Levels = [f64; 11];
pub type Kelvin = [f64; 3];

#[derive(Clone, Debug)]
pub struct Setup {
    pub experiment: Experiment,
    pub derived: Derived,
    pub design: Design,
    pub timing: Timing,
    /// How the bit that was found leaves the memory.
    pub output: Output,
    pub groups: Vec<Columns>,
    pub step: Tick,
    pub refine: u32,
    volts: f64,
    source: (f64, f64),
    tcr: [f64; 2],
    pub h: f64,
    pub ambient: f64,
    pub start: f64,
}

/// A circuit, two groups of its parts and nodes, and the traces to keep.
type Whole = (Netlist, [usize; 6], [usize; 5], Vec<(String, Trace)>);

impl Setup {
    pub fn new(e: &Experiment, derived: &Derived, refine: u32) -> Result<Self, String> {
        let known = Experiment::from_json(EXPERIMENT).map_err(|e| e.to_string())?;
        if (&e.id, &e.participants, &e.ports, &e.clock)
            != (&known.id, &known.participants, &known.ports, &known.clock)
        {
            return Err(format!("'{}' is not wired like board-read-01", e.id));
        }
        if e.parameters.keys().ne(known.parameters.keys()) {
            return Err("the parameters are not those of board-read-01".into());
        }
        let p = |k: &str| e.parameters[k];
        for (k, low, high) in [
            ("supply.voltage_V", 0.8, 1.2),
            ("supply.resistance_ohm", 1e-4, 0.1),
            ("supply.inductance_H", 1e-9, 1e-6),
            ("dram.columns_n", 1.0, 65536.0),
            ("dram.capacitance_F", 1e-10, 1e-6),
            ("dram.ones_ratio", 0.0, 1.0),
            ("dram.periphery_ohm", 5.0, 1e6),
            ("dram.read_delay_s", 0.0, 3e-8),
            ("dram.output_V", 0.1, 1.2),
            ("dram.output_ohm", 10.0, 500.0),
            ("dram.output_rise_s", 1e-11, 1e-9),
            ("dram.bit_s", 1e-10, 1e-8),
            ("pcb.end_ohm", 10.0, 1e6),
            ("heat.h_W_m2K", 0.0, 500.0),
            ("heat.ambient_K", 250.0, 350.0),
            ("heat.start_K", 250.0, 350.0),
        ] {
            if !(low..=high).contains(&p(k)) {
                return Err(format!("{k} = {} is outside {low} to {high}", p(k)));
            }
        }
        let volts = p("supply.voltage_V");
        let design = Design {
            supply_v: volts,
            rest_v: volts / 2.0,
            die_f: p("dram.capacitance_F"),
            periphery_ohm: Some(p("dram.periphery_ohm")),
            periphery_tcr: p("dram.periphery_tcr_per_K"),
            ..Design::default()
        };
        let total = p("dram.columns_n");
        let ones = total * p("dram.ones_ratio");
        let groups = [(ones, volts), (total - ones, 0.0)];
        Ok(Self {
            design,
            timing: Timing::default(),
            output: Output {
                delay_s: p("dram.read_delay_s"),
                pulse: Pulse {
                    volts: p("dram.output_V"),
                    driver_ohms: p("dram.output_ohm"),
                    end_ohms: p("pcb.end_ohm"),
                    rise_s: p("dram.output_rise_s"),
                    length_s: p("dram.bit_s"),
                },
            },
            groups: groups
                .into_iter()
                .filter(|g| g.0 > 0.0)
                .map(|(count, cell_v)| Columns { count, cell_v, offset_v: 0.0 })
                .collect(),
            step: 10 * PS / refine.max(1) as i64,
            refine: refine.max(1),
            volts,
            source: (p("supply.resistance_ohm"), p("supply.inductance_H")),
            tcr: [p("pcb.copper_tcr_per_K"), p("package.copper_tcr_per_K")],
            h: p("heat.h_W_m2K"),
            ambient: p("heat.ambient_K"),
            start: p("heat.start_K"),
            experiment: e.clone(),
            derived: derived.clone(),
        })
    }
    /// Everything that changes the electrical cycle. Runs with the same digest may share a cycle model. How the bit
    /// is sent on changes nothing there: what the output draws from the supply is not solved.
    pub fn workload(&self) -> Digest {
        let apart = |k: &str| k.starts_with("heat.") || OUTPUT.contains(&k);
        let electrical: BTreeMap<_, _> =
            self.experiment.parameters.iter().filter(|(k, _)| !apart(k)).collect();
        Digest::of(&(electrical, &self.derived, &self.design, &self.timing, self.step))
    }
    pub fn cycle(&self) -> Tick {
        self.timing.cycle()
    }

    // Each part of the circuit once, whether it stands alone or in the whole.
    fn supply(&self, n: &mut Netlist, out: Node, l: &Levels) -> (usize, usize) {
        let (source, inside, loss) = (n.node("source"), n.node("cable"), n.loss("supply"));
        let v = n.force(source, Drive::Fixed(self.volts));
        n.resistor(source, inside, self.source.0, 0.0, loss);
        // From the port inwards, so that a current counts as entering the supply.
        (v, n.inductor(out, inside, self.source.1, -l[6]))
    }
    /// Returns the capacitors at the two ends, those of the two parts, and the three inductors.
    fn board(&self, n: &mut Netlist, a: Node, b: Node, l: &Levels) -> ([usize; 4], [usize; 3]) {
        let p = &self.derived.path;
        let (copper, parts) = (n.loss("board copper"), n.loss("capacitor parts"));
        let ends = [n.capacitor(a, 0, 0.5 * p.plane_f, l[0]), n.capacitor(b, 0, 0.5 * p.plane_f, l[2])];
        let mid = n.node("board copper");
        n.resistor(a, mid, p.ohms, self.tcr[0], copper);
        let main = n.inductor(mid, b, p.henries, l[8]);
        let mut branch = |at: Node, r: &gnostic_board::power::Reservoir, volts, amps| {
            let (x, y) = (n.node("part, outer"), n.node("part, inner"));
            n.resistor(at, x, r.ohms, 0.0, parts);
            let i = n.inductor(x, y, r.henries, amps);
            (n.capacitor(y, 0, r.farads, volts), i)
        };
        let ((bulk, ib), (near, ic)) = (branch(a, &p.bulk, l[1], l[7]), branch(b, &p.near, l[3], l[9]));
        ([ends[0], bulk, ends[1], near], [ib, main, ic])
    }
    fn package(&self, n: &mut Netlist, x: Node, y: Node, l: &Levels) -> [usize; 2] {
        let p = &self.derived.path;
        let (a, b, loss) = (n.node("ball side"), n.node("die side"), n.loss("package copper"));
        n.resistor(a, b, p.package_ohms, self.tcr[1], loss);
        // Both from their port inwards.
        [n.inductor(x, a, 0.5 * p.package_henries, l[10]), n.inductor(y, b, 0.5 * p.package_henries, -l[10])]
    }

    /// The five participants at tick `at`, with the heat where `kelvin` says and the circuit at `levels`.
    pub fn parts(&self, at: Tick, cycles: u32, l: &Levels, warm: Warm) -> Vec<Box<dyn Participant>> {
        let port = |name: &str, node, gives, sense| Port { name: name.into(), node, gives, sense };
        let mut s = Netlist::new();
        let out = s.node("out");
        let (v, i) = self.supply(&mut s, out, l);
        let ports = vec![port("out", out, Gives::Current, Sense::Inductor(i))];
        let supply = Block::new("supply", s, ports, &[("vdd", v)], self.step).from_tick(at);

        let mut b = Netlist::new();
        let (x, y) = (b.node("in"), b.node("out"));
        let (caps, _) = self.board(&mut b, x, y, l);
        let ports = vec![
            port("in", x, Gives::Voltage, Sense::Capacitor(caps[0])),
            port("out", y, Gives::Voltage, Sense::Capacitor(caps[2])),
        ];
        let board = Block::new("pcb", b, ports, &[], self.step)
            .thermal("loss", "temperature")
            .trace("pad.V", Trace::Volts(caps[2]))
            .trace("in.V", Trace::Volts(caps[0]))
            .from_tick(at);

        let mut p = Netlist::new();
        let (x, y) = (p.node("in"), p.node("out"));
        let [i, o] = self.package(&mut p, x, y, l);
        let ports = vec![
            port("in", x, Gives::Current, Sense::Inductor(i)),
            port("out", y, Gives::Current, Sense::Inductor(o)),
        ];
        let package = Block::new("package", p, ports, &[], self.step)
            .thermal("loss", "temperature")
            .trace("supply.A", Trace::Amps(i))
            .from_tick(at);

        let steps = Steps { cycles, from: at, ..Steps::default() };
        let mut dram =
            array(&self.design, &self.timing, &self.groups, Feed::Package([l[4], l[5]]), steps, self.step)
                .thermal("loss", "temperature");
        // The docket's probe is the bit line of the first group.
        let bl = dram.traces.iter().find(|t| t.0 == "BL0").map(|t| t.1);
        dram.traces.extend(bl.map(|t| ("BL.V".to_string(), t)));
        vec![Box::new(supply), Box::new(board), Box::new(package), Box::new(dram), Box::new(warm)]
    }
    pub fn links(&self) -> Vec<Link> {
        self.experiment
            .ports
            .iter()
            .map(|(a, b, k)| Link { from: a.clone(), to: b.clone(), kind: *k })
            .collect()
    }
    pub fn warm(&self, kelvin: Kelvin, at: Tick) -> Warm {
        let [board, package, die] = kelvin;
        self.warm_all(&[die, package, board, board, board, board], at)
    }
    /// Every body from the die outwards.
    pub fn warm_all(&self, all: &[f64], at: Tick) -> Warm {
        Warm::new(&self.derived.bodies, self.h, self.ambient, all, at)
    }
    pub fn runner(
        &self,
        at: Tick,
        cycles: u32,
        l: &Levels,
        warm: Warm,
        s: Settings,
    ) -> Result<Runner, String> {
        Runner::new(
            self.parts(at, cycles, l, warm),
            self.links(),
            TICK_S,
            at,
            self.experiment.clock.first_window_ticks,
            s,
        )
    }

    /// The same circuit in one piece, every body at a temperature that does not change.
    fn whole(&self, k: Kelvin, l: &Levels) -> Whole {
        let mut n = Netlist::new();
        let (a, b, die) = (n.node("pcb in"), n.node("pad"), n.node("die"));
        let (_, i) = self.supply(&mut n, a, l);
        n.warmer = k[0] - k[2];
        let (caps, coils) = self.board(&mut n, a, b, l);
        n.warmer = k[1] - k[2];
        let p = self.package(&mut n, b, die, l);
        n.warmer = 0.0;
        let c = die_capacitance(&mut n, die, &self.design, [l[4], l[5]]);
        let mut traces = columns(&mut n, die, &self.design, &self.timing, &self.groups, Steps::default()).0;
        traces.iter_mut().for_each(|t| t.0 = format!("dram.{}", t.0));
        traces.push(("dram.vdd".into(), Trace::Volts(c[1])));
        traces.push(("pcb.pad.V".into(), Trace::Volts(caps[2])));
        let coils = [i, coils[0], coils[1], coils[2], p[0]];
        (n, [caps[0], caps[1], caps[2], caps[3], c[0], c[1]], coils, traces)
    }
    /// One cycle in one piece.
    pub fn one_cycle(&self, k: Kelvin, l: &Levels) -> Result<Cycle, String> {
        self.watched_cycle(k, l, None)
    }
    /// The same, with every curve that the five participants also record.
    pub fn watched_cycle(
        &self,
        k: Kelvin,
        l: &Levels,
        mut seen: Option<&mut Recording>,
    ) -> Result<Cycle, String> {
        let (n, caps, coils, traces) = self.whole(k, l);
        let mut s = n.start(0);
        let mut watch = |s: &gnostic_circuit::State| {
            let Some(r) = &mut seen else { return };
            for (name, t) in &traces {
                if let Trace::Volts(c) = t {
                    r.curves.entry(name.clone()).or_default().push((s.tick, s.volts[*c]));
                }
            }
        };
        watch(&s);
        n.fire(&mut s, &[]);
        let mut out = Cycle::default();
        let end = self.cycle();
        while s.tick < end {
            let to = (s.tick + self.step).min(n.next_corner(&s).unwrap_or(end)).min(end);
            let h = (to - s.tick) as f64 * TICK_S;
            let got = n.step(&mut s, to, TICK_S, k[2], &|_| 0.0).map_err(|e| e.to_string())?;
            for (name, j) in n.losses.iter().zip(&got.losses) {
                out.joules[match name.as_str() {
                    "board copper" | "capacitor parts" => 0,
                    "package copper" => 1,
                    "supply" => 3,
                    _ => 2,
                }] += j;
            }
            out.joules[4] += self.volts * got.drawn[0] * h;
            out.joules[5] += self.design.rest_v * got.drawn[1] * h;
            watch(&s);
            if to < end {
                n.fire(&mut s, &[]);
            }
        }
        for (k, c) in caps.iter().enumerate() {
            out.end[k] = s.volts[*c];
        }
        for (k, c) in coils.iter().enumerate() {
            out.end[6 + k] = s.amps[*c] * if k == 0 { -1.0 } else { 1.0 };
        }
        Ok(out)
    }
    /// A first guess: nothing moves, and the average current flows.
    fn rough(&self, amps: f64) -> Levels {
        let v = self.volts - amps * self.source.0;
        let pad = v - amps * self.derived.path.ohms;
        let die = pad - amps * self.derived.path.package_ohms;
        [v, v, pad, pad, die, die, amps, 0.0, amps, 0.0, amps]
    }
    /// How the levels at the end of a cycle follow those at its start. Nearly the same at every temperature.
    pub fn response(&self, k: Kelvin) -> Result<Response, String> {
        let first = self.one_cycle(k, &self.rough(0.1))?;
        let amps = first.joules[4] / self.volts / (self.cycle() as f64 * TICK_S);
        let base = self.rough(amps);
        let run = |nudge: Option<usize>| {
            let mut l = base;
            if let Some(j) = nudge {
                l[j] += NUDGE[j / 6];
            }
            self.one_cycle(k, &l)
        };
        let all: Vec<_> = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..12usize).map(|j| s.spawn(move || run(j.checked_sub(1)))).collect();
            jobs.into_iter().map(|j| j.join().unwrap_or_else(|_| Err("the solver panicked".into()))).collect()
        });
        let all: Vec<Cycle> = all.into_iter().collect::<Result<_, _>>()?;
        let mut matrix = vec![0.0; 121];
        for j in 0..11 {
            for i in 0..11 {
                let slope = (all[j + 1].end[i] - all[0].end[i]) / NUDGE[j / 6];
                matrix[i * 11 + j] = (i == j) as u8 as f64 - slope;
            }
        }
        Ok(Response { base, matrix })
    }
    /// The cycle that ends as it began.
    pub fn steady(&self, k: Kelvin, r: &Response) -> Result<(Levels, Cycle), String> {
        let mut l = r.base;
        for _ in 0..12 {
            let c = self.one_cycle(k, &l)?;
            let mut off: Vec<f64> = (0..11).map(|i| c.end[i] - l[i]).collect();
            if off[..6].iter().all(|v| v.abs() < 1e-7) && off[6..].iter().all(|a| a.abs() < 1e-6) {
                return Ok((l, c));
            }
            eliminate(&mut r.matrix.clone(), &mut off, 11).map_err(|e| e.to_string())?;
            (0..11).for_each(|i| l[i] += off[i]);
        }
        Err("the repeated cycle did not settle".into())
    }
}
/// Volts and amperes by which the levels are nudged to see what a cycle does with them.
const NUDGE: [f64; 2] = [1e-3, 1e-2];

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cycle {
    /// Heat in board, package, die and supply, then what the two sources gave.
    pub joules: [f64; 6],
    pub end: Levels,
}
#[derive(Clone, Debug)]
pub struct Response {
    base: Levels,
    /// Identity less the change of the end by the start, row by row.
    matrix: Vec<f64>,
}

pub fn fast() -> Settings {
    Settings { max_window: 100 * PS, joules: 1e-15, ledger_floor: 1e-13, ..Settings::default() }
}
