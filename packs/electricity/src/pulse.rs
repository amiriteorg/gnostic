//! A pulse on a line made of several stretches, marched in time: driver, copper with skin effect, a dielectric that
//! loses the same share at every frequency, and a resistor at the end.
use crate::lossy::branches;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// The frequency at which a dielectric has the permittivity its data sheet gives.
const NAMED_AT: f64 = 1e9;
/// Slowest and fastest process that a loss is made of, in radians per second.
const SPAN: [f64; 2] = [1e7, 1e14];
const TERMS: usize = 24;

/// One stretch of a line, per metre.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stretch {
    pub metres: f64,
    pub henries: f64,
    pub farads: f64,
    /// Series resistance at rest, and what skin effect adds: `skin * sqrt(f)`.
    pub rest: f64,
    pub skin: f64,
    /// Tangent of the loss angle of the whole cross-section.
    pub angle: f64,
}
impl Stretch {
    pub fn delay(&self) -> f64 {
        self.metres * (self.henries * self.farads).sqrt()
    }
}
/// What is sent, by what, and into what. The front passes half its height at time 0.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pulse {
    /// With nothing connected.
    pub volts: f64,
    pub driver_ohms: f64,
    pub end_ohms: f64,
    pub rise_s: f64,
    pub length_s: f64,
}
impl Pulse {
    fn at(&self, t: f64) -> f64 {
        let ramp = |t: f64| (t / self.rise_s + 0.5).clamp(0.0, 1.0);
        self.volts * (ramp(t) - ramp(t - self.length_s))
    }
    /// Half of what the end settles at on a line without resistance.
    pub fn half(&self) -> f64 {
        0.5 * self.volts * self.end_ohms / (self.driver_ohms + self.end_ohms)
    }
}
/// Volts at both ends of the line. The first value is that of time `from`.
#[derive(Clone, Debug, PartialEq)]
pub struct Wave {
    pub from: f64,
    pub step: f64,
    pub near: Vec<f64>,
    pub far: Vec<f64>,
}
impl Wave {
    pub fn far_at(&self, t: f64) -> f64 {
        let x = ((t - self.from) / self.step).clamp(0.0, (self.far.len() - 1) as f64);
        let k = (x as usize).min(self.far.len() - 2);
        self.far[k] + (self.far[k + 1] - self.far[k]) * (x - k as f64)
    }
    /// When the far end first passes this level.
    pub fn arrival(&self, level: f64) -> Option<f64> {
        let k = self.far.array_windows().position(|[a, b]| *a < level && *b >= level)?;
        let part = (level - self.far[k]) / (self.far[k + 1] - self.far[k]);
        Some(self.from + (k as f64 + part) * self.step)
    }
}

struct Cell {
    /// Inductance over the step, half the first-order answer of the losses, and the drop per branch.
    a: f64,
    b: f64,
    drop: Vec<f64>,
}
/// March a pulse over the line until `until`, in steps of `step` seconds.
pub fn send(line: &[Stretch], p: &Pulse, until: f64, step: f64) -> Wave {
    // Poles of the skin effect and of the dielectric, and how far each relaxes in one step.
    let skin = branches(SPAN[0].sqrt(), SPAN[1].sqrt(), TERMS);
    let slow = (SPAN[1] / SPAN[0]).ln() / TERMS as f64;
    let poles: Vec<f64> = (0..TERMS).map(|k| SPAN[0] * ((k as f64 + 0.5) * slow).exp()).collect();
    let ease = |poles: &mut dyn Iterator<Item = f64>| poles.map(|x| (-x * step).exp()).collect::<Vec<_>>();
    let (keep_i, keep_v) = (ease(&mut skin.iter().map(|s| s.0)), ease(&mut poles.iter().copied()));
    let named = 2.0 * PI * NAMED_AT;
    let (mut cells, mut node) = (vec![], vec![(0.0, 0.0)]);
    for s in line {
        // One step has to be shorter than the way through a cell, also at the highest frequency, where a lossy
        // dielectric lets the wave run a little faster.
        let n = ((s.delay() / (1.06 * step)) as usize).max(1);
        let h = s.metres / n as f64;
        let scale = s.skin / PI.sqrt();
        let drop: Vec<f64> =
            skin.iter().zip(&keep_i).map(|((x, r), e)| r * scale * h * (1.0 - e) / (x * step)).collect();
        // What the branches leave out below and above their span is a resistance and an inductance.
        let rest = s.rest + 2.0 / PI * scale * SPAN[0].sqrt();
        let henries = s.henries + 2.0 / PI * scale / SPAN[1].sqrt();
        let share = 2.0 / PI * s.angle.atan() * slow;
        let fast = 1.0 - poles.iter().map(|x| share / (1.0 + (named / x).powi(2))).sum::<f64>();
        for _ in 0..n {
            let b = 0.5 * (drop.iter().sum::<f64>() + rest * h);
            cells.push(Cell { a: henries * h / step, b, drop: drop.clone() });
            // Half of the cell's capacitance goes to each of its ends.
            let half = (0.5 * s.farads * h * fast, 0.5 * s.farads * h * share);
            for at in [node.len() - 1, node.len()] {
                if at == node.len() {
                    node.push((0.0, 0.0));
                }
                node[at].0 += half.0;
                node[at].1 += half.1;
            }
        }
    }
    let (n, last) = (cells.len(), cells.len());
    let (mut v, mut i) = (vec![0.0; n + 1], vec![0.0; n]);
    let (mut lag_i, mut lag_v) = (vec![0.0; n * TERMS], vec![0.0; (n + 1) * TERMS]);
    let turned: f64 = keep_v.iter().map(|e| 1.0 - e).sum();
    let from = -p.rise_s;
    let steps = ((until - from) / step).ceil() as usize;
    let mut out = Wave { from, step, near: vec![0.0], far: vec![0.0] };
    for k in 0..steps {
        for (x, c) in cells.iter().enumerate() {
            let mine = &mut lag_i[x * TERMS..(x + 1) * TERMS];
            // The drop over the branches, less what their inductors already carry.
            let carried: f64 = mine.iter().zip(&c.drop).map(|(l, r)| r * l).sum();
            let old = i[x];
            i[x] = ((c.a - c.b) * old + carried + v[x] - v[x + 1]) / (c.a + c.b);
            let mean = 0.5 * (old + i[x]);
            mine.iter_mut().zip(&keep_i).for_each(|(l, e)| *l = mean + (*l - mean) * e);
        }
        let source = p.at(from + (k as f64 + 0.5) * step);
        for x in 0..=last {
            let (fast, each) = node[x];
            let mine = &mut lag_v[x * TERMS..(x + 1) * TERMS];
            let carried: f64 = mine.iter().zip(&keep_v).map(|(u, e)| (1.0 - e) * u).sum();
            let mut into = if x > 0 { i[x - 1] } else { source / p.driver_ohms };
            into -= if x < last { i[x] } else { 0.0 };
            let mut leak = 0.5 * each * turned / step;
            leak += if x == 0 { 0.5 / p.driver_ohms } else { 0.0 };
            leak += if x == last { 0.5 / p.end_ohms } else { 0.0 };
            let (old, c) = (v[x], fast / step);
            v[x] = ((c - leak) * old + each * carried / step + into) / (c + leak);
            let mean = 0.5 * (old + v[x]);
            mine.iter_mut().zip(&keep_v).for_each(|(u, e)| *u = mean + (*u - mean) * e);
        }
        out.near.push(v[0]);
        out.far.push(v[last]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    const PS: f64 = 1e-12;
    fn line(ohms: f64, skin: f64, angle: f64, metres: f64) -> Stretch {
        let slow = 3f64.sqrt() / crate::LIGHT;
        Stretch { metres, henries: ohms * slow, farads: slow / ohms, rest: 0.0, skin, angle }
    }
    const PULSE: Pulse =
        Pulse { volts: 0.6, driver_ohms: 50.0, end_ohms: 50.0, rise_s: 60.0 * PS, length_s: 312.5 * PS };
    #[test]
    fn without_loss_it_only_comes_later() {
        let l = line(50.0, 0.0, 0.0, 0.06);
        let w = send(&[l], &PULSE, 1500.0 * PS, PS);
        let t = w.arrival(PULSE.half()).unwrap();
        assert!((t - l.delay()).abs() < 0.2 * PS, "{t:e} against {:e}", l.delay());
        assert!((w.far_at(t + 156.0 * PS) - 0.3).abs() < 1e-4);
        assert!(w.far.last().unwrap().abs() < 1e-4);
    }
    #[test]
    fn what_rings_at_the_corners_comes_from_the_grid() {
        // Behind a corner of the ramp the marched pulse swings past its level. The line has no reason to, so this has to
        // go away with the step: over 0.3 V by 2.2 mV, then by less than two thirds each time the step is halved.
        let past = |step: f64| {
            let w = send(&[line(50.0, 0.0, 0.0, 0.06)], &PULSE, 700.0 * PS, step);
            w.far.iter().fold(0.0f64, |a, b| a.max(*b)) - 0.3
        };
        let ring = [PS, 0.5 * PS, 0.25 * PS, 0.125 * PS].map(past);
        println!("{ring:?}");
        assert!(ring.array_windows().all(|[a, b]| *b < 0.67 * a && *b > 0.0), "{ring:?}");
    }
    #[test]
    fn an_open_end_doubles_it_and_sends_it_back() {
        let l = line(50.0, 0.0, 0.0, 0.06);
        let w = send(&[l], &Pulse { end_ohms: 1e9, ..PULSE }, 900.0 * PS, PS);
        assert!((w.far_at(l.delay() + 150.0 * PS) - 0.6).abs() < 1e-3);
        let back = ((2.0 * l.delay() + 150.0 * PS - w.from) / w.step) as usize;
        assert!((w.near[back] - 0.3).abs() < 2e-3, "{}", w.near[back]);
    }
    #[test]
    fn a_long_pulse_loses_what_the_resistance_takes() {
        let l = Stretch { rest: 100.0, ..line(50.0, 0.0, 0.0, 0.06) };
        let p = Pulse { length_s: 1.0, ..PULSE };
        let w = send(&[l], &p, 5000.0 * PS, PS);
        assert!((w.far.last().unwrap() - 0.6 * 50.0 / 106.0).abs() < 1e-5);
    }
    #[test]
    fn a_shorter_step_changes_little() {
        let l = [line(81.0, 1.3e-3, 0.012, 0.0024), line(50.0, 6.6e-4, 0.013, 0.062)];
        let at = |step| {
            let w = send(&l, &PULSE, 900.0 * PS, step);
            [w.arrival(PULSE.half()).unwrap() / PS, w.far_at(540.0 * PS) * 1e3]
        };
        let (a, b) = (at(PS), at(0.5 * PS));
        assert!((a[0] - b[0]).abs() < 0.3 && (a[1] - b[1]).abs() < 0.3, "{a:?} {b:?}");
    }
}
