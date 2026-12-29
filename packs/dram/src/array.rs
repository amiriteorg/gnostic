//! The columns of one open row as a circuit: cells, bit lines, equalisers, sense amplifiers and their switches.
use crate::design::{Design, PS, TICK_S, Timing};
use gnostic_circuit::{Action, Block, Drive, Mos, Netlist, Node, Port, Program, Sense as Read, Trace, When};
use gnostic_coupler::{Gives, Recording, Runner, Settings, Stop, Tick};
use serde::{Deserialize, Serialize};

/// Identical columns that hold the same bit, solved as one column `count` times the size.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Columns {
    pub count: f64,
    /// Cell voltage when the row opens.
    pub cell_v: f64,
    /// Mismatch of the sense amplifier. Positive works against reading a one.
    pub offset_v: f64,
}
impl Columns {
    pub fn one(cell_v: f64) -> Self {
        Self { count: 1.0, cell_v, offset_v: 0.0 }
    }
}

/// What feeds the die.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Feed {
    /// An ideal source at the design voltage behind this resistance.
    Ohms(f64),
    /// A package outside this circuit, joined at port `vdd`, with the voltages the die's capacitance starts from:
    /// behind its spreading resistance, and at the port.
    Package([f64; 2]),
}

/// Which parts of the read take place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steps {
    pub amplify: bool,
    /// Row cycles, one after another without a pause.
    pub cycles: u32,
    /// Tick at which the first one starts.
    pub from: Tick,
}
impl Default for Steps {
    fn default() -> Self {
        Self { amplify: true, cycles: 1, from: 0 }
    }
}

/// The columns, added to a circuit at its node `die`. Returns the curves worth recording and the half-supply's place.
/// Curves are named `BL0`, `BLB0`, `cell0` and so on by group.
pub fn columns(
    n: &mut Netlist,
    die: Node,
    d: &Design,
    t: &Timing,
    groups: &[Columns],
    steps: Steps,
) -> (Vec<(String, Trace)>, usize) {
    let (pre, san, sap) = (n.node("rest"), n.node("SAN"), n.node("SAP"));
    let half = n.force(pre, Drive::Fixed(d.rest_v));
    if let Some(r) = d.periphery_ohm {
        let loss = n.loss("periphery");
        n.resistor(die, 0, r, d.periphery_tcr, loss);
    }
    let (word, equal) = (n.control(0.0), n.control(d.word_line_v));
    let (pull_down, pull_up) = (n.control(0.0), n.control(d.supply_v));
    let (access, equaliser, sense) = (n.loss("access"), n.loss("equalisers"), n.loss("sense amplifiers"));
    let total: f64 = groups.iter().map(|g| g.count).sum();
    let mos = |drain: Node, gate, source: Node, bulk: Node, n_type, beta, threshold, loss| Mos {
        drain,
        gate,
        source,
        bulk,
        n_type,
        beta,
        threshold,
        slope: d.slope,
        loss,
    };
    let low = d.logic_threshold_v;
    let mut traces = vec![];
    for (name, rail) in [("SAN", san), ("SAP", sap)] {
        let c = n.capacitor(rail, 0, d.rail_f * total, d.rest_v);
        traces.push((name.into(), Trace::Volts(c)));
        n.mos(mos(rail, Drive::Control(equal), pre, 0, true, d.equaliser_beta * total, low, equaliser));
    }
    n.mos(mos(san, Drive::Control(pull_down), 0, 0, true, d.switch_beta * total, low, sense));
    n.mos(mos(sap, Drive::Control(pull_up), die, die, false, d.switch_beta * total, low, sense));
    let mut arm = vec![];
    for (k, g) in groups.iter().enumerate() {
        let (bl, blb, cell) =
            (n.node(&format!("BL{k}")), n.node(&format!("BLB{k}")), n.node(&format!("cell{k}")));
        let (m, l) = (g.count, d.bit_line_f * g.count);
        let caps = [
            n.capacitor(bl, 0, l, d.rest_v),
            n.capacitor(blb, 0, l, d.rest_v),
            n.capacitor(cell, 0, d.cell_f * m, g.cell_v),
        ];
        for (name, c) in ["BL", "BLB", "cell"].iter().zip(caps) {
            traces.push((format!("{name}{k}"), Trace::Volts(c)));
        }
        n.mos(mos(bl, Drive::Control(word), cell, 0, true, d.access_beta * m, d.access_threshold_v, access));
        for (a, b) in [(bl, pre), (blb, pre), (bl, blb)] {
            n.mos(mos(a, Drive::Control(equal), b, 0, true, d.equaliser_beta * m, low, equaliser));
        }
        for (out, by, extra) in [(bl, blb, 0.0), (blb, bl, g.offset_v)] {
            n.mos(mos(out, Drive::Node(by), san, 0, true, d.sense_n_beta * m, low + extra, sense));
            n.mos(mos(out, Drive::Node(by), sap, die, false, d.sense_p_beta * m, low, sense));
        }
        if g.cell_v > d.rest_v {
            let level = (1.0 - d.restored) * d.supply_v;
            let k =
                n.trigger(&format!("cell{k} restored"), When::Reaches { a: caps[2], b: None, level }, vec![]);
            arm.push(Action::Arm(k));
        }
    }
    let program =
        |at: Tick| When::At(Program { first: steps.from + at, period: t.cycle(), count: steps.cycles });
    let ramp = |control, ramp: Tick, to| Action::Ramp { control, delay: 0, ramp, to };
    let mut at = |name: &str, tick, actions| {
        n.trigger(name, program(tick), actions);
    };
    at("bit lines released", 0, vec![ramp(equal, 100 * PS, 0.0)]);
    at("word line rises", t.word_line, vec![ramp(word, 500 * PS, d.word_line_v)]);
    if steps.amplify {
        let mut on = vec![ramp(pull_down, 200 * PS, d.supply_v), ramp(pull_up, 200 * PS, 0.0)];
        on.extend(arm);
        at("amplifiers on", t.sense, on);
    }
    at("word line falls", t.ras, vec![ramp(word, 500 * PS, 0.0)]);
    at(
        "amplifiers off",
        t.ras + 1_000 * PS,
        vec![ramp(pull_down, 200 * PS, 0.0), ramp(pull_up, 200 * PS, d.supply_v)],
    );
    at("bit lines equalised", t.ras + 1_500 * PS, vec![ramp(equal, 200 * PS, d.word_line_v)]);
    traces.push(("word line".into(), Trace::Control(word)));
    (traces, half)
}

/// The die's own capacitance: half of it directly at the node, half behind its spreading resistance.
pub fn die_capacitance(n: &mut Netlist, die: Node, d: &Design, volts: [f64; 2]) -> [usize; 2] {
    let (inner, loss) = (n.node("die, inside"), n.loss("die wiring"));
    n.resistor(die, inner, d.die_esr_ohm, 0.0, loss);
    [n.capacitor(inner, 0, 0.5 * d.die_f, volts[0]), n.capacitor(die, 0, 0.5 * d.die_f, volts[1])]
}

/// The memory as a participant.
pub fn array(d: &Design, t: &Timing, groups: &[Columns], feed: Feed, steps: Steps, step: Tick) -> Block {
    let mut n = Netlist::new();
    let die = n.node("die");
    let (mut supplies, mut ports) = (vec![], vec![]);
    let mut traces = vec![];
    match feed {
        Feed::Ohms(r) => {
            traces.push(("vdd".to_string(), Trace::Volts(n.capacitor(die, 0, d.die_f, d.supply_v))));
            let (source, loss) = (n.node("source"), n.loss("feed"));
            supplies.push(("vdd", n.force(source, Drive::Fixed(d.supply_v))));
            n.resistor(source, die, r, 0.0, loss);
        }
        Feed::Package(volts) => {
            let [_, c] = die_capacitance(&mut n, die, d, volts);
            traces.push(("vdd".to_string(), Trace::Volts(c)));
            ports.push(Port {
                name: "vdd".into(),
                node: die,
                gives: Gives::Voltage,
                sense: Read::Capacitor(c),
            });
        }
    }
    let (more, half) = columns(&mut n, die, d, t, groups, steps);
    traces.extend(more);
    supplies.push(("half supply", half));
    let mut b = Block::new("dram", n, ports, &supplies, step).from_tick(steps.from);
    b.spec.regime = "lumped columns, transistors by the EKV interpolation, no gate capacitance".into();
    b.spec.omitted = [
        "energy to charge word lines and gates",
        "bit line resistance and coupling between bit lines",
        "pump and half-supply generator losses",
        "disturbance of neighbouring rows",
    ]
    .map(String::from)
    .to_vec();
    b.traces = traces;
    b
}

/// One read by itself, away from any board.
pub struct Outcome {
    pub seen: Recording,
    /// Joules delivered by the 1 V supply and by the half-supply generator, and turned to heat.
    pub supply_j: f64,
    pub half_supply_j: f64,
    pub lost_j: f64,
    pub stored_j: f64,
    pub imbalance_j: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Status {
    Ok,
    /// The bit line pair was not far enough apart when the column was read.
    TooEarly,
    NotRestored,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bit {
    pub value: bool,
    /// Between the bit lines just before the amplifiers start, signed towards a one.
    pub margin_v: f64,
    /// Seconds from the start of the cycle until the pair is 80% of the supply apart, and until the cell is back.
    pub sensed_s: Option<f64>,
    pub restored_s: Option<f64>,
    pub cell_v: f64,
    pub status: Status,
}

pub fn settings() -> Settings {
    Settings { max_window: 200 * PS, ledger_floor: 1e-18, ..Settings::default() }
}
/// Run cycles of a private array at one temperature.
pub fn read(
    d: &Design,
    t: &Timing,
    groups: &[Columns],
    steps: Steps,
    kelvin: f64,
    step: Tick,
) -> Result<Outcome, Stop> {
    let mut b = array(d, t, groups, Feed::Ohms(0.05), steps, step);
    b.kelvin = kelvin;
    let mut r =
        Runner::new(vec![Box::new(b)], vec![], TICK_S, 0, 20 * PS, settings()).expect("one participant");
    let seen = Recording::of(&mut r, t.cycle() * steps.cycles as i64)?;
    let l = &r.totals["dram"];
    Ok(Outcome {
        supply_j: l.sources["vdd"],
        half_supply_j: l.sources["half supply"],
        lost_j: l.losses.values().sum(),
        stored_j: l.stored,
        imbalance_j: r.audit().imbalance,
        seen,
    })
}
impl Outcome {
    pub fn bit(&self, d: &Design, t: &Timing, k: usize, from: Tick) -> Bit {
        bit(&self.seen, d, t, k, from)
    }
}
/// What column group `k` gave in the cycle that starts at `from`.
pub fn bit(seen: &Recording, d: &Design, t: &Timing, k: usize, from: Tick) -> Bit {
    let name = |what: &str| format!("dram.{what}{k}");
    let v = |what: &str, at: Tick| seen.at(&name(what), from + at);
    let apart = |at| v("BL", at) - v("BLB", at);
    let value = apart(t.rcd) > 0.0;
    let seconds = |ticks: f64| ticks * TICK_S;
    // The curves share their ticks, so the pair can be compared point by point.
    let (a, b) = (&seen.curves[&name("BL")], &seen.curves[&name("BLB")]);
    let gap: Vec<_> = a.iter().zip(b).map(|(p, q)| (p.0, (p.1 - q.1).abs() - 0.8 * d.supply_v)).collect();
    let sensed_s = gap
        .windows(2)
        .find(|w| w[1].0 > from + t.sense && w[0].1 < 0.0 && w[1].1 >= 0.0)
        .map(|w| (w[0].0 - from) as f64 + (w[1].0 - w[0].0) as f64 * w[0].1 / (w[0].1 - w[1].1))
        .map(seconds);
    let level = if value { 1.0 - d.restored } else { d.restored } * d.supply_v;
    let cell_v = v("cell", t.cycle());
    let restored_s = seen
        .passes(&name("cell"), level, value, from + t.sense)
        .map(|x| seconds(x + t.sense as f64))
        .filter(|s| *s < t.ras as f64 * TICK_S);
    let status = if apart(t.rcd).abs() < 0.8 * d.supply_v {
        Status::TooEarly
    } else if restored_s.is_none() {
        Status::NotRestored
    } else {
        Status::Ok
    };
    Bit { value, margin_v: apart(t.sense), sensed_s, restored_s, cell_v, status }
}
