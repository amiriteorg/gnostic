//! What board-read-01 has to prove before anyone may believe it.
use crate::board_read::{Derived, EXPERIMENT, Kelvin, Setup, fast};
use crate::heat::{FAR, GIVES, PLACE, leaks};
use crate::out::{out, wave};
use crate::timeline::*;
use gnostic_circuit::eliminate;
use gnostic_coupler::*;
use gnostic_dram::{
    array::{Columns, Steps, bit, read},
    design::*,
};
use gnostic_store::Fixtures;
use gnostic_world::{Experiment, Gate};

const CASE: &str = "board-read-01";
/// One bit on DQ0 as bench/E03/bit/send.py finds it in the frequency domain, from the board file alone: picoseconds on
/// the way at half its height, millivolts in its middle, and millivolts at instants after it left.
const WAY_PS: f64 = 373.02;
const MIDDLE_MV: f64 = 293.39;
const AFTER_PS: [(f64, f64); 6] =
    [(300.0, 0.0), (480.0, 291.27), (540.0, 293.70), (750.0, 9.71), (900.0, 2.32), (1200.0, 0.74)];

fn quiet(s: &Setup, o: &Options) -> Result<Summary, String> {
    run(s, o, None, |_| {})
}
fn spread(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max)
}
/// What the cycle model puts into each body, in watts.
fn watts(s: &Setup, m: &CycleModel, t: &[f64]) -> Result<Vec<f64>, String> {
    let q = m.joules(PLACE.map(|k| t[k])).ok_or("the check left the model's range")?;
    let mut w = vec![0.0; t.len()];
    PLACE.iter().zip(q).for_each(|(k, q)| w[*k] = q / (s.cycle() as f64 * TICK_S));
    Ok(w)
}
/// The bodies marched by the classical Runge-Kutta rule, sharing only the table of leaks with the run.
/// `models` are used one after another, each until its range ends.
fn by_runge_kutta(s: &Setup, models: &[CycleModel], seconds: f64) -> Result<Vec<f64>, String> {
    let (leak, c) = (leaks(&s.derived.bodies, s.h), &s.derived.bodies.capacity_j_k);
    let slope = |m: &CycleModel, t: &[f64]| -> Result<Vec<f64>, String> {
        let w = watts(s, m, t)?;
        let lost = |k: usize| leak[k].iter().zip(t).map(|(g, t)| g * (t - s.ambient)).sum::<f64>();
        Ok((0..t.len()).map(|k| (w[k] - lost(k)) / c[k]).collect())
    };
    let count = (seconds / 5e-3).ceil();
    let h = seconds / count;
    let (mut t, mut at) = (vec![s.start; c.len()], 0);
    let go = |t: &[f64], d: &[f64], h: f64| -> Vec<f64> { t.iter().zip(d).map(|(t, d)| t + h * d).collect() };
    for _ in 0..count as u64 {
        while models[at].joules(PLACE.map(|k| t[k] + 0.01)).is_none() && at + 1 < models.len() {
            at += 1;
        }
        let m = &models[at];
        let a = slope(m, &t)?;
        let b = slope(m, &go(&t, &a, h / 2.0))?;
        let c = slope(m, &go(&t, &b, h / 2.0))?;
        let d = slope(m, &go(&t, &c, h))?;
        for k in 0..t.len() {
            t[k] += h / 6.0 * (a[k] + 2.0 * b[k] + 2.0 * c[k] + d[k]);
        }
    }
    Ok(t)
}
/// Where heat put in equals heat given to the air, by solving the balance equations again and again.
fn resting(s: &Setup, m: &CycleModel) -> Result<Vec<f64>, String> {
    let leak = leaks(&s.derived.bodies, s.h);
    let mut t = vec![m.centre[0]; leak.len()];
    PLACE.iter().zip(m.centre).for_each(|(k, c)| t[*k] = c);
    for _ in 0..50 {
        let mut b = watts(s, m, &t)?;
        eliminate(&mut leak.concat(), &mut b, leak.len()).map_err(|e| e.to_string())?;
        t = b.iter().map(|rise| s.ambient + rise).collect();
    }
    Ok(t)
}
/// Only the slow part, from the start.
fn only_slow(s: &Setup, m: &CycleModel, seconds: f64) -> Result<Vec<f64>, String> {
    let mut r = slow_runner(s, m, &vec![s.start; s.derived.bodies.capacity_j_k.len()], 0, None, slow())?;
    r.run(ticks(seconds), |_, _| {}).map_err(|e| e.to_string())?;
    let read = |n: &str| r.observe(&format!("heat.{n}")).map(|s| s.value).map_err(|e| e.to_string());
    [GIVES[2], GIVES[1], GIVES[0], FAR[0], FAR[1], FAR[2]].into_iter().map(read).collect()
}
fn temperatures(r: &Runner) -> Result<Kelvin, String> {
    let read = |n: &str| r.observe(&format!("heat.{n}")).map(|s| s.value).map_err(|e| e.to_string());
    Ok([read(GIVES[0])?, read(GIVES[1])?, read(GIVES[2])?])
}

/// Every cycle solved in full, against the cycle model, in a world whose bodies are so small that `cycles` cycles
/// warm them by some kelvin. Returns the largest difference and the rise it is compared with.
fn averaging(s: &Setup, m: &CycleModel, cycles: u32) -> Result<(f64, f64), String> {
    let begin = [s.start; 3];
    let q = m.joules(begin).ok_or("out of range")?;
    let mut fast_world = s.clone();
    // All alike, and none so small that its temperature follows the power inside a cycle: in the real parts
    // the quickest needs half a million cycles to settle.
    let each = cycles as f64 * q[2] / 18.0;
    let settle = 0.25 * cycles as f64 * s.cycle() as f64 * TICK_S;
    let b = &mut fast_world.derived.bodies;
    b.capacity_j_k.iter_mut().for_each(|c| *c = each);
    b.links_w_k.iter_mut().for_each(|g| *g = each / settle);
    let s = &fast_world;
    let (levels, _) = s.steady(begin, &s.response(m.centre)?)?;
    let end = cycles as i64 * s.cycle();
    let mut full = s.runner(0, cycles, &levels, s.warm(begin, 0), fast())?;
    full.run(end, |_, _| {}).map_err(|e| e.to_string())?;
    let full = temperatures(&full)?;
    let short = Settings { max_window: 2 * s.cycle(), ledger_floor: 1e-15, joules: 1e-15, ..slow() };
    let mut mean = slow_runner(s, m, &vec![s.start; s.derived.bodies.capacity_j_k.len()], 0, None, short)?;
    mean.run(end, |_, _| {}).map_err(|e| e.to_string())?;
    let mean = temperatures(&mean)?;
    Ok((spread(&full, &mean), spread(&full, &begin)))
}

/// Joules of one cycle in a chain of six against the steady cycle, as a share of it.
fn chained(s: &Setup) -> Result<f64, String> {
    let k = [s.start; 3];
    let (levels, steady) = s.steady(k, &s.response(centre(k))?)?;
    let mut r = s.runner(0, 6, &levels, s.warm(k, 0), fast())?;
    let mut before = 0.0;
    let mut worst = 0.0f64;
    let want: f64 = steady.joules[..3].iter().sum();
    for n in 1..=6 {
        r.run(n * s.cycle(), |_, _| {}).map_err(|e| e.to_string())?;
        let lost = |n: &str| r.totals[n].losses.values().sum::<f64>();
        let now = lost("pcb") + lost("package") + lost("dram");
        worst = worst.max((now - before - want).abs() / want);
        before = now;
    }
    Ok(worst)
}

struct Read {
    seen: Recording,
    joules: [f64; 6],
    after: Kelvin,
    imbalance: f64,
    gross: f64,
    residual: f64,
}
fn one_read(s: &Setup, k: Kelvin, at: Tick, o: Settings) -> Result<Read, String> {
    let (levels, _) = s.steady(k, &s.response(centre(k))?)?;
    let mut r = s.runner(at, 1, &levels, s.warm(k, at), o)?;
    let (mut seen, mut residual) = (Recording::default(), 0.0f64);
    r.run(at + s.cycle(), |_, g| {
        residual = residual.max(g.residual);
        seen.add(&g);
    })
    .map_err(|e| e.to_string())?;
    let lost = |n: &str| r.totals[n].losses.values().sum::<f64>();
    let given = |n: &str, source: &str| r.totals[n].sources[source];
    let joules = [
        lost("pcb"),
        lost("package"),
        lost("dram"),
        lost("supply"),
        given("supply", "vdd"),
        given("dram", "half supply"),
    ];
    let a = r.audit();
    Ok(Read { seen, joules, after: temperatures(&r)?, imbalance: a.imbalance, gross: a.gross, residual })
}

pub fn verify(f: &Fixtures, refine: u32) -> Result<(Vec<Summary>, Vec<Gate>), String> {
    let e = Experiment::from_json(EXPERIMENT).map_err(|e| e.to_string())?;
    let derived = Derived::of(f)?;
    let with = |set: &[(&str, f64)], refine: u32| -> Result<Setup, String> {
        let mut e = e.clone();
        for (k, v) in set {
            e = e.with(k, *v).map_err(|e| e.to_string())?;
        }
        Setup::new(&e, &derived, refine)
    };
    let s = with(&[], refine)?;
    let start = [s.start; 3];
    let base = quiet(&s, &Options::default())?;
    let model = &base.models[0];
    let known = || Options { known: base.models.clone(), ..Options::default() };

    let fine = with(&[], 2 * refine)?;
    let cooler = with(&[("heat.h_W_m2K", 25.0)], refine)?;
    let closed = with(&[("heat.h_W_m2K", 0.0)], refine)?;
    let hot = with(&[("heat.ambient_K", 340.0)], refine)?;
    let other = with(&[("dram.ones_ratio", 0.25)], refine)?;
    let late = 899_999_999_999_999_872;
    macro_rules! at_once {
        ($($name:ident = $work:expr;)*) => {
            std::thread::scope(|scope| {
                $(let $name = scope.spawn(|| $work);)*
                Ok::<_, String>(($($name.join().map_err(|_| concat!(stringify!($name), " panicked"))??,)*))
            })?
        };
    }
    let (cooled, back, frozen, insulated, warmed) = at_once! {
        cooled = quiet(&cooler, &known());
        back = quiet(&s, &Options::default());
        frozen = quiet(&s, &Options { feedback: false, ..known() });
        insulated = quiet(&closed, &known());
        warmed = quiet(&hot, &known());
    };
    let (parted, moved, finer, doubled, averaged, longer, chain) = at_once! {
        parted = one_read(&s, start, 0, fast());
        moved = one_read(&s, start, late, fast());
        finer = one_read(&fine, start, 0, fast());
        doubled = one_read(&s, start, 0, Settings { double_check: true, ..fast() });
        averaged = averaging(&s, model, 40);
        longer = averaging(&s, model, 80);
        chain = chained(&s);
    };
    let (marched, marched_closed, rest, long, coarse, solved) = at_once! {
        marched = by_runge_kutta(&s, &base.models, 900.0);
        marched_closed = by_runge_kutta(&closed, &insulated.models, 900.0);
        rest = resting(&s, model);
        long = only_slow(&s, model, 3000.0);
        coarse = only_slow(&s, model, 900.0);
        solved = Derived::solve(f);
    };

    // The same cycle as one circuit, from the same start.
    let (levels, _) = s.steady(start, &s.response(centre(start))?)?;
    let mut alone = Recording::default();
    let single = s.watched_cycle(start, &levels, Some(&mut alone))?;
    let apart = |a: &Recording, b: &Recording, name: &str| {
        a.curves[name].iter().map(|c| (c.1 - b.at(name, c.0)).abs()).fold(0.0, f64::max) * 1e3
    };
    let times = |r: &Recording, from: Tick| {
        let ones = s.groups.iter().position(|g| g.cell_v > s.design.rest_v).unwrap_or(0);
        let b = bit(r, &s.design, &s.timing, ones, from);
        [b.sensed_s, b.restored_s].map(|x| x.unwrap_or(f64::NAN) * 1e12)
    };
    let (t_alone, t_parted, t_moved, t_fine) =
        (times(&alone, 0), times(&parted.seen, 0), times(&moved.seen, late), times(&finer.seen, 0));
    let late_by = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs().max((a[1] - b[1]).abs());
    let worst = |a: &[f64; 6], b: &[f64; 6]| (0..6).map(|k| (a[k] - b[k]).abs()).fold(0.0, f64::max) / b[4];
    let same_bits = parted.joules == moved.joules
        && parted.after == moved.after
        && ["pcb.pad.V", "dram.vdd", "dram.BL.V"].iter().all(|n| {
            let (a, b) = (&parted.seen.curves[*n], &moved.seen.curves[*n]);
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.0 + late == b.0 && a.1 == b.1)
        });

    let (first, last) = (&base.moments[0], base.last());
    let (cool, cold) = (cooled.last(), frozen.last());
    let capacity = &derived.bodies.capacity_j_k;
    let warmth = |m: &[f64; 7]| capacity.iter().zip(&m[1..]).map(|(c, t)| c * (t - s.start)).sum::<f64>();
    let hold = insulated.warming.last().map_or(f64::NAN, warmth);
    let put_in = insulated.supplied_j - insulated.models[0].at_centre[3] / s.cycle() as f64 / TICK_S * 900.0;
    fn end(r: &Summary) -> &[f64] {
        &r.warming[r.warming.len() - 1][1..]
    }
    let shift = |a: Option<f64>, b: Option<f64>| a.unwrap_or(f64::NAN) - b.unwrap_or(f64::NAN);
    let runs = [&base, &cooled, &frozen, &insulated, &warmed];
    let most = |get: &dyn Fn(&Summary) -> f64| runs.iter().map(|r| get(r)).fold(0.0, f64::max);
    let outside = [model.centre[0], model.centre[1], model.centre[2] + REACH_K + 0.01];
    let at_most = |n: &str, u: &str, l: f64, a: f64, b: &str| Gate::at_most(CASE, n, u, l, a, b);
    let at_least = |n: &str, u: &str, l: f64, a: f64, b: &str| Gate::at_least(CASE, n, u, l, a, b);
    let holds = |n: &str, y: bool, b: &str| Gate::holds(CASE, n, y, b);

    // The bit on its way off the board, and two reads that must not send it: an amplifier that is off balance finds
    // the wrong bit, and one that is asked too early has found none.
    let one = wave(&s)?;
    let sent = out(&s, &one, &parted.seen, 0)?;
    let private = Design { periphery_ohm: None, ..s.design.clone() };
    let skewed = [Columns { offset_v: 0.1, ..Columns::one(s.design.supply_v) }];
    let wrong = read(&private, &s.timing, &skewed, Steps::default(), s.start, s.step);
    let wrong = out(&s, &one, &wrong.map_err(|e| e.to_string())?.seen, 0)?;
    let mut hasty = s.clone();
    hasty.timing.rcd = s.timing.sense + 200 * PS;
    let hasty = out(&hasty, &one, &parted.seen, 0)?;
    let far = |ps: f64| one.far_at(ps * 1e-12) * 1e3;
    let odd = AFTER_PS.iter().map(|(t, v)| (far(*t) - v).abs()).fold(0.0, f64::max);
    let decided = runs.iter().flat_map(|r| &r.moments).map(|m| m.sensed_ps.unwrap_or(f64::NAN));
    let decided = decided.fold(0.0, |a: f64, b| if b.is_nan() { b } else { a.max(b) });
    let reads = || runs.iter().flat_map(|r| &r.moments);
    let other_way = "bench/E03/bit, the same line in the frequency domain";

    let whole = "the same netlist solved as one circuit";
    let stale = solved
        .bodies
        .numbers()
        .zip(derived.bodies.numbers())
        .chain([(solved.path.ohms, derived.path.ohms), (solved.path.henries, derived.path.henries)])
        .chain(solved.signals.numbers().zip(derived.signals.numbers()))
        .map(|(a, b)| (a - b).abs() / a.abs().max(1e-30))
        .fold(0.0, f64::max);
    let gates = vec![
        at_most("stored board numbers against fresh fields", "1", 1e-9, stale, "both fields solved again"),
        at_most("five parts: pad voltage off by", "mV", 1.0, apart(&parted.seen, &alone, "pcb.pad.V"), whole),
        at_most("five parts: die supply off by", "mV", 1.0, apart(&parted.seen, &alone, "dram.vdd"), whole),
        at_most(
            "five parts: cell voltage off by",
            "mV",
            1.0,
            apart(&parted.seen, &alone, "dram.cell0"),
            whole,
        ),
        at_most("five parts: sensed or restored late by", "ps", 5.0, late_by(t_parted, t_alone), whole),
        at_most(
            "five parts: joules off by, of one cycle",
            "1",
            1e-4,
            worst(&parted.joules, &single.joules),
            whole,
        ),
        at_most(
            "largest interface residual over its limit",
            "1",
            1.0,
            most(&|r| r.residual).max(parted.residual),
            "section 4",
        ),
        at_most("largest step error over its limit", "1", 1.0, most(&|r| r.local_error), "section 4"),
        at_most("one window against two halves, over its limit", "1", 1.0, doubled.seen.doubled, "section 4"),
        at_most(
            "one read out of balance, of joules exchanged",
            "1",
            1e-3,
            parted.imbalance.abs() / parted.gross,
            "energy is conserved",
        ),
        at_most(
            "900 s out of balance, of joules exchanged",
            "1",
            1e-3,
            most(&|r| r.imbalance_j.abs() / r.gross_j),
            "energy is conserved",
        ),
        at_most(
            "half the step moves the pad voltage by",
            "mV",
            1.0,
            apart(&parted.seen, &finer.seen, "pcb.pad.V"),
            "step halved",
        ),
        at_most(
            "half the step moves sensing or restoring by",
            "ps",
            5.0,
            late_by(t_parted, t_fine),
            "step halved",
        ),
        at_most(
            "half the step moves the joules by",
            "1",
            1e-3,
            worst(&parted.joules, &finer.joules),
            "step halved",
        ),
        holds(
            "the same bits at 900 s as at 0 s",
            same_bits && t_parted == t_moved,
            "nothing depends on the date",
        ),
        at_most(
            "cycle model on cycles it never saw, of one cycle",
            "1",
            1e-4,
            most(&|r| r.models.iter().map(|m| m.held_out).fold(0.0, f64::max)),
            "three solved cycles per model",
        ),
        holds(
            "no answer outside the model's range",
            model.joules(outside).is_none(),
            "no silent extrapolation",
        ),
        at_least(
            "hot air: cycle models solved on the way",
            "1",
            2.0,
            warmed.models.len() as f64,
            "340 K is beyond the first model",
        ),
        at_most(
            "six cycles in a row against the steady one",
            "1",
            1e-3,
            chain,
            "a real cell starts from what was written back",
        ),
        at_most(
            "cycle model against 80 solved cycles, of the rise",
            "1",
            0.01,
            longer.0 / longer.1,
            "every cycle in full, small heat capacities",
        ),
        at_least("which warmed the die by", "K", 5.0, longer.1, "so that the comparison means something"),
        Gate::within(
            CASE,
            "40 cycles against 80: error larger by",
            "1",
            2.0,
            averaged.0 / averaged.1 / (longer.0 / longer.1),
            0.4,
            "what averaging leaves out falls with the number of cycles",
        ),
        at_most(
            "temperatures after 900 s off by",
            "K",
            2e-3,
            spread(&coarse, &marched),
            "Runge-Kutta, 5 ms steps",
        ),
        at_most(
            "temperatures after 3000 s off by",
            "K",
            2e-3,
            spread(&long, &rest),
            "six heat balance equations",
        ),
        at_most(
            "insulated: temperatures off by",
            "K",
            2e-3,
            spread(end(&insulated), &marched_closed),
            "Runge-Kutta, 5 ms steps",
        ),
        at_most(
            "insulated: warmth gained against heat put in",
            "1",
            1e-3,
            (hold / put_in - 1.0).abs(),
            "nothing leaves",
        ),
        at_most("insulated: heat given to the air", "J", 0.0, insulated.to_air_j.abs(), "h = 0"),
        holds(
            "every read returned what was stored",
            runs.iter().all(|r| r.moments.iter().all(|m| m.read_ok)),
            "ones and zeros",
        ),
        at_least("more cooling: die cooler by", "K", 1.0, last.die_k - cool.die_k, "h = 25 against 10 W/m2K"),
        at_least(
            "more cooling: margin after 64 ms higher by",
            "mV",
            0.01,
            cool.margin_after_refresh_mv - last.margin_after_refresh_mv,
            "leakage falls with temperature",
        ),
        at_least(
            "more cooling: a one holds longer by",
            "s",
            0.1,
            cool.holds_s - last.holds_s,
            "leakage falls with temperature",
        ),
        holds(
            "cooling set back gives the base run again",
            back.observables() == base.observables(),
            "same digest",
        ),
        at_least(
            "with feedback the energy per read changes by",
            "1",
            0.01,
            (last.cycle_j / first.cycle_j - 1.0).abs(),
            "warm periphery draws more",
        ),
        at_least(
            "with feedback sensing moves by",
            "ps",
            5.0,
            shift(last.sensed_ps, first.sensed_ps).abs(),
            "warm transistors are slower",
        ),
        holds(
            "without feedback the circuit never changes",
            frozen.moments.iter().all(|m| {
                (m.sensed_ps, m.pad_least_v, m.cycle_j) == (cold.sensed_ps, cold.pad_least_v, cold.cycle_j)
            }),
            "negative control",
        ),
        at_least(
            "without feedback the die ends cooler by",
            "K",
            0.02,
            last.die_k - cold.die_k,
            "negative control: loses the extra heat",
        ),
        holds(
            "DQ0 carries the bit that the amplifiers found, and it is received",
            reads().all(|m| m.sent.bit == Some(true) && m.sent.received == Some(true)),
            "a column that holds a one, every read of every run",
        ),
        holds(
            "an amplifier that finds the wrong bit sends the wrong bit",
            wrong.bit == Some(false) && wrong.received == Some(false),
            "negative test: a stored one, 0.1 V off balance",
        ),
        holds(
            "a column read too early sends nothing",
            hasty.bit.is_none() && hasty.received.is_none(),
            "negative test: 200 ps after the amplifiers start",
        ),
        at_most(
            "amplifiers have decided after",
            "ps",
            s.timing.rcd as f64 / PS as f64,
            decided,
            "the column is read then",
        ),
        Gate::within(
            CASE,
            "DQ0: the bit is on its way for",
            "ps",
            WAY_PS,
            sent.arrives_ps - sent.leaves_ps,
            0.01 * WAY_PS,
            &format!("1%, {other_way}"),
        ),
        Gate::within(
            CASE,
            "DQ0: the bit arrives after the read began by",
            "ps",
            14_000.0 + 17_500.0 + WAY_PS,
            sent.arrives_ps,
            0.01 * WAY_PS,
            "column read at 14 ns, 17.5 ns read delay (assumed), and the way",
        ),
        Gate::within(
            CASE,
            "DQ0: level in the middle of the bit",
            "mV",
            MIDDLE_MV,
            sent.level_v * 1e3,
            0.01 * MIDDLE_MV,
            &format!("1%, {other_way}"),
        ),
        at_most(
            "DQ0: before, on and after the bit off by",
            "mV",
            3.0,
            odd,
            &format!("1% of 300 mV, {other_way}"),
        ),
        holds(
            "runs with another workload are told apart",
            other.workload() != s.workload() && cooler.workload() == s.workload(),
            "only equal cycles may be compared",
        ),
    ];
    Ok((vec![base, cooled, frozen, insulated, warmed], gates))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_gates_pass() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures");
        let (_, gates) = verify(&Fixtures::open(&root).unwrap(), 1).unwrap();
        gates.iter().for_each(|g| println!("{g}"));
        assert!(gates.iter().all(Gate::passed));
    }
}
