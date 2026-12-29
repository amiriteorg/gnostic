//! Small participants with known answers, most of them built to fail in one particular way.
use crate::*;
use gnostic_world::PortKind;
use std::collections::BTreeMap;

const TICK: f64 = 1e-15;

/// A 1 V source behind 50 ohms, or a 50 ohm load. One gives the voltage and the other the current, and neither
/// has any storage, so plain iteration swings between two wrong answers for ever.
#[derive(Clone)]
struct Resistive {
    name: &'static str,
    source: f64,
    ohms: f64,
    gives: Gives,
    fault: Trouble,
    tick: Tick,
    pending: Option<(TrialId, StateRef)>,
    calls: u64,
}
#[derive(Clone, Copy, PartialEq)]
enum Trouble {
    None,
    /// Reports current out instead of current in.
    ReversedNormal,
    /// Sends work from the attempt before.
    LateReply,
    PanicsAfter(u64),
    NotANumberAfter(u64),
    /// Commits something other than what was checked.
    CommitsAnother,
}
impl Resistive {
    fn new(name: &'static str, source: f64, gives: Gives, fault: Trouble) -> Box<Self> {
        Box::new(Self { name, source, ohms: 50.0, gives, fault, tick: 0, pending: None, calls: 0 })
    }
}
fn spec(name: &str, ports: &[(&str, Gives)], losses: &[&str]) -> ModelSpec {
    ModelSpec {
        name: name.into(),
        revision: 1,
        equations: vec![],
        regime: "test".into(),
        spatial_support: "lumped".into(),
        state: vec![],
        ports: ports
            .iter()
            .map(|(n, g)| PortSpec {
                name: n.to_string(),
                gives: *g,
                reference: "".into(),
                support: "".into(),
            })
            .collect(),
        losses: losses.iter().map(|s| s.to_string()).collect(),
        omitted: vec![],
        deterministic: true,
        max_step_ticks: 1000,
        local_tolerance: 1.0,
        invalidated_by: vec![],
    }
}
impl Participant for Resistive {
    fn describe(&self) -> ModelSpec {
        spec(self.name, &[("p", self.gives)], &[if self.source > 0.0 { "source ohms" } else { "load ohms" }])
    }
    fn checkpoint(&self) -> Result<StateRef, Fault> {
        Ok(StateRef::of(self.name, self.tick, &self.tick))
    }
    fn restore(&mut self, s: &StateRef) -> Result<(), Fault> {
        self.tick = s.open(self.name)?;
        Ok(())
    }
    fn propose_step(&self, now: Tick) -> StepLimit {
        StepLimit { until: now + 1000 }
    }
    fn trial(&mut self, w: Window, input: &Waveforms) -> Result<Trial, Fault> {
        self.calls += 1;
        let x = &input["p"];
        if self.fault == Trouble::PanicsAfter(self.calls) {
            panic!("simulated crash");
        }
        // i into this side = (v - source) / ohms
        let law = |x: f64| match self.gives {
            Gives::Voltage => self.source + self.ohms * x,
            _ => (x - self.source) / self.ohms,
        };
        let mut out = x.clone();
        out.numbers_mut().for_each(|v| *v = law(*v));
        if self.fault == Trouble::NotANumberAfter(self.calls) {
            out.values[1] = f64::NAN;
        }
        let (mut into, mut heat, mut given) = (0.0, 0.0, 0.0);
        for (k, t) in x.ticks.windows(2).enumerate() {
            let h = (t[1] - t[0]) as f64 * w.tick_s;
            let (v, i) = if self.gives == Gives::Voltage {
                (out.means[k], x.means[k])
            } else {
                (x.means[k], out.means[k])
            };
            into += v * i * h;
            heat += self.ohms * i * i * h;
            given -= self.source * i * h;
        }
        if self.fault == Trouble::ReversedNormal {
            into = -into;
            heat = into + given;
        }
        let candidate = StateRef::of(self.name, w.end, &w.end);
        let id = TrialId(w.attempt);
        self.pending = Some((id, candidate.clone()));
        Ok(Trial {
            id,
            attempt: if self.fault == Trouble::LateReply && self.calls > 1 {
                w.attempt - 1
            } else {
                w.attempt
            },
            reached: w.end,
            candidate,
            sent: BTreeMap::from([("p".into(), out)]),
            traces: BTreeMap::new(),
            ledger: Ledger {
                ports: BTreeMap::from([("p".into(), into)]),
                sources: BTreeMap::from([("supply".into(), given)]),
                losses: BTreeMap::new(),
                kept: heat,
                stored: 0.0,
            },
            steps: 1,
            local_error: 0.0,
            event: None,
        })
    }
    fn commit(&mut self, id: TrialId) -> Result<StateRef, Fault> {
        let (mine, s) = self.pending.take().ok_or(Fault::Stale("nothing to commit".into()))?;
        if mine != id {
            return Err(Fault::Stale("another trial is pending".into()));
        }
        self.tick = s.tick;
        if self.fault == Trouble::CommitsAnother {
            Ok(StateRef::of(self.name, s.tick, &-1i64))
        } else {
            Ok(s)
        }
    }
    fn observe(&self, _: &StateRef, _: &Probe) -> Result<Sample, Fault> {
        Ok(Sample { tick: self.tick, value: 0.0, unit: "V".into() })
    }
}

fn link(from: &str, to: &str, kind: PortKind) -> Link {
    Link { from: from.into(), to: to.into(), kind }
}
fn pair(a: Trouble, b: Trouble, relaxation: Relaxation) -> Runner {
    let parts: Vec<Box<dyn Participant>> = vec![
        Resistive::new("source", 1.0, Gives::Voltage, a),
        Resistive::new("load", 0.0, Gives::Current, b),
    ];
    let settings = Settings { relaxation, min_window: 1, ..Settings::default() };
    Runner::new(parts, vec![link("source.p", "load.p", PortKind::ElectricalPair)], TICK, 0, 1000, settings)
        .unwrap()
}
const HALF: Relaxation = Relaxation::Fixed(0.5);

#[test]
fn undamped_iteration_swings_and_stops_without_publishing() {
    let mut r = pair(Trouble::None, Trouble::None, Relaxation::Fixed(1.0));
    let start = r.states().to_vec();
    let stop = r.step(10_000).unwrap_err();
    assert!(
        matches!(&stop.why, Failure::Residual { history, .. } if history.len() == 12 && history[11] > 1e3),
        "{stop}"
    );
    assert_eq!(stop.tried.len(), 9, "the first try and eight halvings");
    assert_eq!((r.now(), r.states(), stop.last), (0, &start[..], 0));
}
#[test]
fn bounded_relaxation_settles_the_same_loop() {
    for relaxation in [HALF, Relaxation::Aitken { first: 0.2, least: 0.05, most: 1.0 }] {
        let mut r = pair(Trouble::None, Trouble::None, relaxation);
        let mut worst = 0.0f64;
        r.run(10_000, |_, g| worst = worst.max(g.residual)).unwrap();
        assert_eq!(r.now(), 10_000);
        assert!(worst <= 1.0);
        // 1 V across 100 ohms: 10 mW from the source for 10 ps.
        let a = r.audit();
        assert!(
            (a.entered / (0.01 * 1e4 * TICK) - 1.0).abs() < 2e-4 && a.imbalance.abs() < 1e-3 * a.gross,
            "{a:?}"
        );
    }
}
#[test]
fn a_reversed_normal_fails_the_ledger() {
    let stop = pair(Trouble::None, Trouble::ReversedNormal, HALF).step(10_000).unwrap_err();
    assert!(
        matches!(stop.why, Failure::Ledger { ref at, .. } if at.contains("source.p to load.p")),
        "{stop}"
    );
}
#[test]
fn late_and_switched_results_are_refused() {
    let stop = pair(Trouble::LateReply, Trouble::None, HALF).step(10_000).unwrap_err();
    assert!(matches!(stop.why, Failure::Fault { fault: Fault::Stale(_), .. }), "{stop}");
    let mut r = pair(Trouble::None, Trouble::CommitsAnother, HALF);
    let stop = r.step(10_000).unwrap_err();
    assert!(matches!(stop.why, Failure::Fault { fault: Fault::Stale(_), .. }), "{stop}");
    // The source had already committed when the load failed. Both are back at the start.
    assert_eq!(r.now(), 0);
    assert!(r.states().iter().all(|s| s.tick == 0));
    assert!(r.parts_agree_with_states());
}
#[test]
fn a_crash_keeps_the_last_generation() {
    let quiet = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let mut r = pair(Trouble::None, Trouble::PanicsAfter(20), HALF);
    let mut done = vec![];
    let stop = r.run(100_000, |_, g| done.push(g)).unwrap_err();
    std::panic::set_hook(quiet);
    assert!(
        matches!(&stop.why, Failure::Fault { participant, fault: Fault::Crashed(_) } if participant == "load"),
        "{stop}"
    );
    let last = done.last().expect("some windows were accepted first");
    assert_eq!((stop.last, r.now(), r.states()), (last.number, last.end, &last.states[..]));
}
#[test]
fn a_bad_number_never_reaches_a_neighbour() {
    let mut r = pair(Trouble::NotANumberAfter(9), Trouble::None, HALF);
    let mut published = vec![];
    r.run(20_000, |_, g| published.push(g)).unwrap();
    // One attempt failed, was halved and then went through.
    assert_eq!(published.iter().map(|g| g.rejected).sum::<u32>(), 1);
    assert_eq!(r.now(), 20_000);
}
#[test]
fn wrong_wiring_is_refused_before_anything_runs() {
    let make = |g: Gives, l: Vec<Link>| {
        let parts: Vec<Box<dyn Participant>> = vec![
            Resistive::new("a", 1.0, Gives::Voltage, Trouble::None),
            Resistive::new("b", 0.0, g, Trouble::None),
        ];
        Runner::new(parts, l, TICK, 0, 10, Settings::default()).err().unwrap_or_default()
    };
    let e = PortKind::ElectricalPair;
    assert!(make(Gives::Voltage, vec![link("a.p", "b.p", e)]).contains("both give the voltage"));
    assert!(make(Gives::Current, vec![]).contains("not joined"));
    assert!(make(Gives::Current, vec![link("a.p", "c.p", e)]).contains("no participant 'c'"));
    assert!(make(Gives::Current, vec![link("a.p", "b.q", e)]).contains("no port 'q'"));
    assert!(make(Gives::Current, vec![link("a.p", "b.p", PortKind::Energy)]).contains("cannot carry"));
    assert_eq!(make(Gives::Current, vec![link("a.p", "b.p", e)]), "");
    let twice: Vec<Box<dyn Participant>> = vec![
        Resistive::new("a", 1.0, Gives::Voltage, Trouble::None),
        Resistive::new("b", 1.0, Gives::Current, Trouble::None),
    ];
    let e = Runner::new(twice, vec![link("a.p", "b.p", e)], TICK, 0, 10, Settings::default()).err().unwrap();
    assert!(e.contains("both a and b charge the loss 'source ohms'"), "{e}");
}
#[test]
fn a_forced_rejection_replays_to_the_same_history() {
    let run = |reject| {
        let mut r = pair(Trouble::None, Trouble::None, HALF);
        r.reject_at = reject;
        let mut all = vec![];
        r.run(30_000, |_, g| all.push(Generation { rejected: 0, ..g })).unwrap();
        (r.rejected, all)
    };
    let ((none, plain), (one, redone)) = (run(None), run(Some(5_500)));
    assert_eq!((none, one), (0, 1));
    assert_eq!(plain, redone, "the accepted history must not show that a window was tried twice");
}
