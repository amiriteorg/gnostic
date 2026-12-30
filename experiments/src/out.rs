//! How the bit that a read finds leaves the board: as one pulse over one signal trace. The read decides which bit it
//! is. When it starts, how high it is and what receives it are assumptions of the experiment.
use crate::{
    board_read::{Derived, Setup},
    stage::READ,
};
use gnostic_coupler::{Recording, Tick};
use gnostic_dram::{
    array::{Status, bit},
    design::TICK_S,
};
use gnostic_electricity::pulse::{Pulse, Stretch, Wave, send};
use serde::{Deserialize, Serialize};

/// Seconds that one step of the pulse takes, and how long it is followed.
const STEP_S: f64 = 5e-13;
const UNTIL_S: f64 = 1.5e-9;
/// Names of the two curves: at the ball and at the finger.
pub const CURVES: [&str; 2] = ["out.ball.V", "out.finger.V"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Output {
    /// From the command that reads a column to the front of its first bit.
    pub delay_s: f64,
    pub pulse: Pulse,
}
/// What left the memory and what arrived.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sent {
    /// What the sense amplifiers held when the column was read. `None` if they had not decided yet: nothing is sent.
    pub bit: Option<bool>,
    /// What the far end makes of it in the middle of the bit.
    pub received: Option<bool>,
    /// From the start of the read, each at half its height. A zero moves nothing, so for a zero they are the times at
    /// which a one would have left and arrived.
    pub leaves_ps: f64,
    pub arrives_ps: f64,
    /// Volts at the far end in the middle of the bit.
    pub level_v: f64,
}

/// The trace of the bit as stretches of line, from the ball to the finger.
pub fn line(d: &Derived) -> Result<Vec<Stretch>, String> {
    let s = &d.signals;
    let w = s.way(READ).ok_or(format!("the board has no trace {READ}"))?;
    Ok(w.parts
        .iter()
        .map(|(k, metres)| {
            let t = &s.strips[*k];
            Stretch {
                metres: *metres,
                henries: t.henries,
                farads: t.farads,
                rest: t.rest,
                skin: t.skin,
                angle: t.filled * s.tangent,
            }
        })
        .collect())
}
/// A one on its way: volts at both ends. The front leaves at time 0.
pub fn wave(s: &Setup) -> Result<Wave, String> {
    Ok(send(&line(&s.derived)?, &s.output.pulse, UNTIL_S, STEP_S))
}
/// The bit that the read recorded in `seen` found, which started at `from`. The column read is one that holds a one.
pub fn out(s: &Setup, one: &Wave, seen: &Recording, from: Tick) -> Result<Sent, String> {
    let ones = s.groups.iter().position(|g| g.cell_v > s.design.rest_v).ok_or("no column holds a one")?;
    let found = bit(seen, &s.design, &s.timing, ones, from);
    let bit = (found.status != Status::TooEarly).then_some(found.value);
    let p = &s.output.pulse;
    let way = one.arrival(p.half()).ok_or("the bit does not reach the end of its trace")?;
    let leaves = s.timing.rcd as f64 * TICK_S + s.output.delay_s;
    let level_v = if bit == Some(true) { one.far_at(way + 0.5 * p.length_s) } else { 0.0 };
    Ok(Sent {
        bit,
        received: bit.map(|_| level_v > p.half()),
        leaves_ps: leaves * 1e12,
        arrives_ps: (leaves + way) * 1e12,
        level_v,
    })
}
/// The two curves over the whole read, in the read's own ticks.
pub fn curves(s: &Setup, one: &Wave, sent: &Sent, from: Tick) -> [Vec<(Tick, f64)>; 2] {
    let end = from + s.cycle();
    let high = if sent.bit == Some(true) { 1.0 } else { 0.0 };
    [&one.near, &one.far].map(|v| {
        let at = |k: usize| {
            let t = sent.leaves_ps * 1e-12 + one.from + k as f64 * one.step;
            from + (t / TICK_S).round() as Tick
        };
        let mut c = vec![(from, 0.0)];
        c.extend(v.iter().enumerate().map(|(k, v)| (at(k), high * v)).filter(|p| p.0 > from && p.0 < end));
        c.push((end, 0.0));
        c
    })
}
