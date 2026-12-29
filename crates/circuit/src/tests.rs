use crate::net::*;
use crate::*;
use gnostic_coupler::*;
use gnostic_world::PortKind;

const FS: f64 = 1e-15;
const NONE: &dyn Fn(usize) -> f64 = &|_| 0.0;

fn march(net: &Netlist, s: &mut State, until: Tick, step: Tick) -> f64 {
    let mut lost = 0.0;
    while s.tick < until {
        let to = (s.tick + step).min(until);
        lost += net.step(s, to, FS, 300.0, NONE).unwrap().losses.iter().sum::<f64>();
    }
    lost
}

#[test]
fn a_charging_capacitor_converges_at_second_order() {
    let error = |step: Tick| {
        let mut n = Netlist::new();
        let (a, b, l) = (n.node("source"), n.node("top"), n.loss("resistor"));
        n.force(a, Drive::Fixed(1.0));
        n.resistor(a, b, 1000.0, 0.0, l);
        n.capacitor(b, 0, 1e-12, 0.0);
        let mut s = n.start(0);
        march(&n, &mut s, 1_000_000, step);
        (s.volts[0] - (1.0 - (-1.0f64).exp())).abs()
    };
    let (coarse, fine) = (error(100_000), error(50_000));
    assert!(fine < 1e-4 && (coarse / fine - 4.0).abs() < 0.1, "{coarse:e} {fine:e}");
}
#[test]
fn a_lossless_resonator_keeps_its_energy() {
    let mut n = Netlist::new();
    let a = n.node("top");
    n.capacitor(a, 0, 1e-12, 1.0);
    n.inductor(a, 0, 1e-9, 0.0);
    let mut s = n.start(0);
    let before = n.stored(&s, FS);
    march(&n, &mut s, 1_000_000_000, 1_000_000);
    assert!((n.stored(&s, FS) / before - 1.0).abs() < 1e-11);
}
/// A step sent down 100 mm of 50 ohm line behind 50 ohms, seen at the far end and back at the start.
fn line(load: Option<f64>) -> [f64; 4] {
    const DELAY: Tick = 577_735;
    let mut n = Netlist::new();
    let (src, near, far, l) = (n.node("source"), n.node("near"), n.node("far"), n.loss("resistors"));
    n.force(src, Drive::Fixed(1.0));
    n.resistor(src, near, 50.0, 0.0, l);
    n.line(near, far, 50.0, DELAY);
    if let Some(r) = load {
        n.resistor(far, 0, r, 0.0, l);
    }
    let mut s = n.start(0);
    let mut seen = |t: Tick| {
        march(&n, &mut s, t, 5_000);
        let v = n.instant(&s, 300.0, NONE).unwrap().nodes;
        (v[near], v[far])
    };
    let before = seen(DELAY - 10_000).1;
    let after = seen(DELAY + 10_000);
    let late = seen(2 * DELAY + 10_000);
    [before, after.0, after.1, late.0]
}
#[test]
fn reflections_have_the_right_sign() {
    // Before arrival, at the start; then the start, the end, and the start again after one round trip.
    for (load, want, what) in [
        (Some(50.0), [0.0, 0.5, 0.5, 0.5], "matched: nothing comes back"),
        (None, [0.0, 0.5, 1.0, 1.0], "open: the step comes back upright"),
        (Some(1e-9), [0.0, 0.5, 0.0, 0.0], "short: it comes back upside down"),
    ] {
        let got = line(load);
        assert!(got.iter().zip(want).all(|(x, y)| (x - y).abs() < 1e-9), "{what}: {got:?}");
    }
}
#[test]
fn transistor_slopes_match_differences_and_ends_can_be_swapped() {
    for n_type in [true, false] {
        let q = Mos {
            drain: 1,
            gate: Drive::Node(2),
            source: 3,
            bulk: 4,
            n_type,
            beta: 1e-3,
            threshold: 0.4,
            slope: 1.3,
            loss: 0,
        };
        for v in [[0.0, 0.9, 1.2, 0.1, 0.0], [0.0, 0.2, 0.3, 0.8, 1.0], [0.0, 0.5, 0.45, 0.5, 0.2]] {
            let current = |v: &[f64; 5]| super::net::transistor_for_tests(&q, v, v[2]);
            let (i, by) = current(&v);
            for (k, n) in [1, 2, 3, 4].into_iter().enumerate() {
                let (mut up, mut down) = (v, v);
                (up[n], down[n]) = (v[n] + 1e-6, v[n] - 1e-6);
                let slope = (current(&up).0 - current(&down).0) / 2e-6;
                assert!(
                    (slope - by[k]).abs() < 1e-7 * (1e-3 + by[k].abs() / 1e-3),
                    "{n_type} {v:?} {n}: {slope:e} {:e}",
                    by[k]
                );
            }
            let mut swapped = v;
            swapped.swap(1, 3);
            assert!((current(&swapped).0 + i).abs() < 1e-15);
        }
    }
}
#[test]
fn a_floating_node_is_reported() {
    let mut n = Netlist::new();
    let (a, b, l) = (n.node("a"), n.node("b"), n.loss("r"));
    n.resistor(a, b, 1.0, 0.0, l);
    let e = n.step(&mut n.start(0), 1000, FS, 300.0, NONE).unwrap_err();
    assert!(matches!(e, Fault::Diverged(_)), "{e}");
}

// One power path, solved whole and cut in three. Supply (R, L), board (C, R, L, C), and a load with its own
// capacitor that starts to conduct at 2 ns and stops when its voltage has sagged by 30 mV.
struct Path {
    supply: Option<Netlist>,
    ends: [Node; 4],
}
fn supply(n: &mut Netlist, out: Node) -> (usize, usize) {
    let (a, l) = (n.node("source"), n.loss("supply"));
    let f = n.force(a, Drive::Fixed(1.0));
    let mid = n.node("inside");
    n.resistor(a, mid, 0.01, 0.0, l);
    // From the port inwards, so that its current counts as entering the supply.
    (f, n.inductor(out, mid, 100e-12, 0.0))
}
fn board(n: &mut Netlist, input: Node, out: Node) -> (usize, usize) {
    let (mid, l) = (n.node("trace"), n.loss("board"));
    let a = n.capacitor(input, 0, 20e-9, 1.0);
    n.resistor(input, mid, 0.005, 0.0, l);
    n.inductor(mid, out, 60e-12, 0.0);
    (a, n.capacitor(out, 0, 5e-9, 1.0))
}
fn load(n: &mut Netlist, input: Node) -> (usize, usize) {
    let (die, l) = (n.node("die"), n.loss("load"));
    let bump = n.inductor(input, die, 20e-12, 0.0);
    let c = n.capacitor(die, 0, 1e-9, 1.0);
    let level = n.control(0.0);
    n.mos(Mos {
        drain: die,
        gate: Drive::Control(level),
        source: 0,
        bulk: 0,
        n_type: true,
        beta: 6.0,
        threshold: 0.3,
        slope: 1.2,
        loss: l,
    });
    let reference = n.node("reference");
    let r = n.capacitor(reference, 0, 1e-15, 1.0);
    n.resistor(reference, 0, 1e18, 0.0, l);
    let sag = n.trigger(
        "sagged",
        When::Reaches { a: r, b: Some(c), level: 0.03 },
        vec![Action::Ramp { control: level, delay: 0, ramp: 200_000, to: 0.0 }],
    );
    n.trigger(
        "on",
        When::At(Program::once(2_000_000)),
        vec![Action::Ramp { control: level, delay: 0, ramp: 100_000, to: 1.0 }, Action::Arm(sag)],
    );
    (bump, c)
}
fn port(name: &str, node: Node, gives: Gives, sense: Sense) -> Port {
    Port { name: name.into(), node, gives, sense }
}
const STEP: Tick = 5_000;
fn whole() -> Block {
    let mut p = Path { supply: Some(Netlist::new()), ends: [0; 4] };
    let mut n = p.supply.take().unwrap();
    p.ends = [0, n.node("pcb in"), n.node("pcb out"), 0];
    let (f, _) = supply(&mut n, p.ends[1]);
    let (_, pad) = board(&mut n, p.ends[1], p.ends[2]);
    let (_, die) = load(&mut n, p.ends[2]);
    Block::new("whole", n, vec![], &[("vdd", f)], STEP)
        .trace("pad", Trace::Volts(pad))
        .trace("die", Trace::Volts(die))
}
fn cut() -> (Vec<Box<dyn Participant>>, Vec<Link>) {
    let (mut a, mut b, mut c) = (Netlist::new(), Netlist::new(), Netlist::new());
    let (a_out, b_in, b_out, c_in) = (a.node("out"), b.node("in"), b.node("out"), c.node("in"));
    let (f, li) = supply(&mut a, a_out);
    let (ci, co) = board(&mut b, b_in, b_out);
    let (bump, die) = load(&mut c, c_in);
    let parts: Vec<Box<dyn Participant>> = vec![
        Box::new(Block::new(
            "supply",
            a,
            vec![port("out", a_out, Gives::Current, Sense::Inductor(li))],
            &[("vdd", f)],
            STEP,
        )),
        Box::new(
            Block::new(
                "board",
                b,
                vec![
                    port("in", b_in, Gives::Voltage, Sense::Capacitor(ci)),
                    port("out", b_out, Gives::Voltage, Sense::Capacitor(co)),
                ],
                &[],
                STEP,
            )
            .trace("pad", Trace::Volts(co)),
        ),
        Box::new(
            Block::new("load", c, vec![port("vdd", c_in, Gives::Current, Sense::Inductor(bump))], &[], STEP)
                .trace("die", Trace::Volts(die)),
        ),
    ];
    let link = |a: &str, b: &str| Link { from: a.into(), to: b.into(), kind: PortKind::ElectricalPair };
    (parts, vec![link("supply.out", "board.in"), link("board.out", "load.vdd")])
}
const END: Tick = 8_000_000;
type Curve = Vec<(Tick, f64)>;
fn record(mut r: Runner, pad: &str, die: &str) -> (Curve, Curve, Vec<Tick>, Runner, f64) {
    let (mut a, mut b, mut events, mut worst) = (vec![], vec![], vec![], 0.0f64);
    r.run(END, |_, g| {
        for (name, out) in [(pad, &mut a), (die, &mut b)] {
            let t = &g.traces[name];
            out.extend(t.ticks.iter().copied().zip(t.values.iter().copied()).skip(1));
        }
        events.extend(g.events.iter().map(|e| e.tick));
        worst = worst.max(g.doubled.unwrap_or(0.0));
    })
    .unwrap_or_else(|s| panic!("{s} {:?}", s.tried));
    (a, b, events, r, worst)
}
fn at(c: &Curve, t: Tick) -> f64 {
    let k = c.partition_point(|p| p.0 < t).clamp(1, c.len() - 1);
    let (p, q) = (c[k - 1], c[k]);
    p.1 + (q.1 - p.1) * (t - p.0) as f64 / (q.0 - p.0) as f64
}

#[test]
fn a_circuit_cut_in_three_agrees_with_the_whole() {
    let settings = Settings {
        max_window: 40_000,
        parts: 4,
        double_check: true,
        ledger_floor: 1e-15,
        ..Settings::default()
    };
    let one = Runner::new(vec![Box::new(whole())], vec![], FS, 0, 10_000, settings.clone()).unwrap();
    let (parts, links) = cut();
    let three = Runner::new(parts, links, FS, 0, 10_000, settings).unwrap();
    let (pad1, die1, e1, r1, _) = record(one, "whole.pad", "whole.die");
    let (pad3, die3, e3, r3, doubled) = record(three, "board.pad", "load.die");
    assert_eq!((e1.len(), e3.len()), (1, 1), "the level is reached once in each");
    let apart = (0..800).map(|k| k * 10_000).fold(0.0f64, |m, t| {
        m.max((at(&pad1, t) - at(&pad3, t)).abs()).max((at(&die1, t) - at(&die3, t)).abs())
    });
    let sag = 1.0 - die1.iter().map(|p| p.1).fold(1.0, f64::min);
    println!(
        "largest difference {apart:.3e} V on a {sag:.4} V sag; events at {} and {}, {} fs apart",
        e1[0],
        e3[0],
        e1[0] - e3[0]
    );
    println!(
        "doubling at most {doubled:.3}; ledger {:.3e} of {:.3e} J",
        r3.audit().imbalance,
        r3.audit().gross
    );
    assert!(sag > 0.03 && apart < 1e-3 * sag);
    assert!((e1[0] - e3[0]).abs() < 1_000, "within a picosecond");
    assert!(
        r1.audit().imbalance.abs() < 1e-3 * r1.audit().gross
            && r3.audit().imbalance.abs() < 1e-3 * r3.audit().gross
    );
}
#[test]
fn every_participant_stops_at_the_same_event_tick() {
    let (parts, links) = cut();
    let mut r = Runner::new(
        parts,
        links,
        FS,
        0,
        10_000,
        Settings { max_window: 200_000, ledger_floor: 1e-15, ..Settings::default() },
    )
    .unwrap();
    let mut hit = None;
    r.run(END, |_, g| {
        if let Some(e) = g.events.first() {
            assert_eq!((e.tick, e.name.as_str()), (g.end, "load.sagged"));
            assert!(
                g.states.iter().all(|s| s.tick == e.tick),
                "{:?}",
                g.states.iter().map(|s| s.tick).collect::<Vec<_>>()
            );
            hit = Some(g.end - g.start);
        }
    })
    .unwrap();
    assert!(hit.unwrap() < 200_000, "the window was cut short");
}
#[test]
fn repeated_heat_is_caught() {
    // A participant that hands the same joules to two receivers.
    struct Twice(Block);
    impl Participant for Twice {
        fn describe(&self) -> ModelSpec {
            self.0.describe()
        }
        fn checkpoint(&self) -> Result<StateRef, Fault> {
            self.0.checkpoint()
        }
        fn restore(&mut self, s: &StateRef) -> Result<(), Fault> {
            self.0.restore(s)
        }
        fn propose_step(&self, now: Tick) -> StepLimit {
            self.0.propose_step(now)
        }
        fn trial(&mut self, w: Window, i: &Waveforms) -> Result<Trial, Fault> {
            let mut t = self.0.trial(w, i)?;
            *t.ledger.ports.get_mut("loss").unwrap() *= 2.0;
            t.sent.get_mut("loss").unwrap().numbers_mut().for_each(|v| *v *= 2.0);
            Ok(t)
        }
        fn commit(&mut self, t: TrialId) -> Result<StateRef, Fault> {
            self.0.commit(t)
        }
        fn observe(&self, s: &StateRef, p: &Probe) -> Result<Sample, Fault> {
            self.0.observe(s, p)
        }
    }
    let block = || {
        let mut n = Netlist::new();
        let (a, l) = (n.node("a"), n.loss("r"));
        let f = n.force(a, Drive::Fixed(1.0));
        n.resistor(a, 0, 1.0, 0.0, l);
        Block::new("hot", n, vec![], &[("vdd", f)], 1000).thermal("loss", "T")
    };
    // A bath that takes heat and stays at 300 K.
    struct Bath(Tick, Option<(TrialId, StateRef)>);
    impl Participant for Bath {
        fn describe(&self) -> ModelSpec {
            let p =
                |n: &str, gives| PortSpec { name: n.into(), gives, reference: "".into(), support: "".into() };
            let mut s = Block::new("bath", Netlist::new(), vec![], &[], 1000).spec;
            s.ports = vec![p("in", Gives::TakesHeat), p("T", Gives::Temperature)];
            s
        }
        fn checkpoint(&self) -> Result<StateRef, Fault> {
            Ok(StateRef::of("bath", self.0, &self.0))
        }
        fn restore(&mut self, s: &StateRef) -> Result<(), Fault> {
            s.open("bath").map(|t| self.0 = t)
        }
        fn propose_step(&self, now: Tick) -> StepLimit {
            StepLimit { until: now + 1_000_000 }
        }
        fn trial(&mut self, w: Window, i: &Waveforms) -> Result<Trial, Fault> {
            let (q, c) = (i["in"].last(), StateRef::of("bath", w.end, &w.end));
            self.1 = Some((TrialId(w.attempt), c.clone()));
            Ok(Trial {
                id: TrialId(w.attempt),
                attempt: w.attempt,
                reached: w.end,
                candidate: c,
                sent: [("T".to_string(), Signal::constant(&w.grid(), 300.0))].into(),
                traces: Default::default(),
                ledger: Ledger { ports: [("in".to_string(), q)].into(), stored: q, ..Ledger::default() },
                steps: 1,
                local_error: 0.0,
                event: None,
            })
        }
        fn commit(&mut self, _: TrialId) -> Result<StateRef, Fault> {
            self.1.take().map(|p| p.1).inspect(|s| self.0 = s.tick).ok_or(Fault::Stale("".into()))
        }
        fn observe(&self, s: &StateRef, _: &Probe) -> Result<Sample, Fault> {
            Ok(Sample { tick: s.tick, value: 300.0, unit: "K".into() })
        }
    }
    let run = |p: Box<dyn Participant>| {
        let links = vec![
            Link { from: "hot.loss".into(), to: "bath.in".into(), kind: PortKind::Energy },
            Link { from: "bath.T".into(), to: "hot.T".into(), kind: PortKind::Temperature },
        ];
        Runner::new(vec![p, Box::new(Bath(0, None))], links, FS, 0, 1000, Settings::default())
            .unwrap()
            .step(1_000_000)
    };
    let g = run(Box::new(block())).unwrap();
    assert!((g.ledgers["bath"].stored / (g.end as f64 * FS) - 1.0).abs() < 1e-12, "1 V across 1 ohm is 1 W");
    let stop = run(Box::new(Twice(block()))).unwrap_err();
    assert!(matches!(&stop.why, Failure::Ledger { at, .. } if at == "hot"), "{stop}");
}
