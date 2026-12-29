//! Warm bodies in a row, each facing the air, solved exactly for power that is steady over each interval.
use crate::r01::take;
use gnostic_board::heat::Bodies;
use gnostic_coupler::*;
use std::collections::BTreeMap;

/// Ports that take heat, the ports that give the temperature of the same three bodies, and which bodies those are.
pub const TAKES: [&str; 3] = ["board", "package", "die"];
pub const GIVES: [&str; 3] = ["local_T", "package_T", "die_T"];
pub const PLACE: [usize; 3] = [gnostic_board::heat::NEAR, 1, 0];
/// Traces of the bodies that nothing is connected to.
pub const FAR: [&str; 3] = ["board_12mm_T", "board_30mm_T", "board_far_T"];

/// Temperature as a round part and a small part, so that the picojoules of one window are not lost in 300 K.
type State = (Tick, Vec<f64>, Vec<f64>);

pub struct Warm {
    capacity: Vec<f64>,
    /// Watts per kelvin to the air.
    air: Vec<f64>,
    ambient: f64,
    /// Decay rates, and the bodies' share in each mode, weighted by the root of their capacity.
    rates: Vec<f64>,
    modes: Vec<Vec<f64>>,
    state: State,
    pending: Option<(TrialId, StateRef)>,
}

/// Eigenvalues and eigenvectors (as columns) of a symmetric matrix, by Jacobi rotations.
fn eigen(mut a: Vec<Vec<f64>>) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    let mut v: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| (i == j) as u8 as f64).collect()).collect();
    for _ in 0..60 {
        for p in 0..n {
            for q in p + 1..n {
                if a[p][q] == 0.0 {
                    continue;
                }
                let t = 0.5 * (2.0 * a[p][q]).atan2(a[q][q] - a[p][p]);
                let (s, c) = t.sin_cos();
                for row in &mut a {
                    (row[p], row[q]) = (c * row[p] - s * row[q], s * row[p] + c * row[q]);
                }
                let (above, below) = a.split_at_mut(q);
                for (x, y) in above[p].iter_mut().zip(&mut below[0]) {
                    (*x, *y) = (c * *x - s * *y, s * *x + c * *y);
                }
                for row in &mut v {
                    (row[p], row[q]) = (c * row[p] - s * row[q], s * row[p] + c * row[q]);
                }
            }
        }
    }
    ((0..n).map(|k| a[k][k]).collect(), v)
}
/// (1 - exp(-z)) / z, and (z - 1 + exp(-z)) / z^2, both good near zero.
fn shares(z: f64) -> (f64, f64) {
    if z < 1e-4 {
        (1.0 - z / 2.0 + z * z / 6.0, 0.5 - z / 6.0 + z * z / 24.0)
    } else {
        let f = -(-z).exp_m1();
        (f / z, (z - f) / (z * z))
    }
}
/// How fast each body warms by itself: watts out per kelvin, body by body.
pub fn leaks(b: &Bodies, h: f64) -> Vec<Vec<f64>> {
    let n = b.capacity_j_k.len();
    let mut m = vec![vec![0.0; n]; n];
    for (k, g) in b.links_w_k.iter().enumerate() {
        m[k][k] += g;
        m[k + 1][k + 1] += g;
        (m[k][k + 1], m[k + 1][k]) = (-g, -g);
    }
    (0..n).for_each(|k| m[k][k] += h * b.air_m2[k]);
    m
}

impl Warm {
    pub fn new(b: &Bodies, h: f64, ambient: f64, start: &[f64], tick: Tick) -> Self {
        let capacity = b.capacity_j_k.clone();
        let mut even = leaks(b, h);
        for (i, row) in even.iter_mut().enumerate() {
            row.iter_mut().zip(&capacity).for_each(|(x, c)| *x /= (capacity[i] * c).sqrt());
        }
        let largest = (0..capacity.len()).map(|k| even[k][k]).fold(0.0, f64::max);
        let (rates, modes) = eigen(even);
        // With no air at all one mode never decays; rounding must not make it grow.
        let rates = rates.into_iter().map(|r| if r < 1e-13 * largest { 0.0 } else { r }).collect();
        let air = b.air_m2.iter().map(|a| h * a).collect();
        let state = (tick, start.to_vec(), vec![0.0; start.len()]);
        Self { capacity, air, ambient, rates, modes, state, pending: None }
    }
    /// Board near the memory, package and die.
    pub fn kelvin(&self) -> [f64; 3] {
        let all = self.all();
        PLACE.map(|k| all[k])
    }
    /// Every body, from the die outwards.
    pub fn all(&self) -> Vec<f64> {
        Self::sum(&self.state)
    }
    fn sum(s: &State) -> Vec<f64> {
        s.1.iter().zip(&s.2).map(|(a, b)| a + b).collect()
    }
    /// Change over `h` seconds and mean offset from the starting value, under steady `watts`.
    fn step(&self, above: &[f64], watts: &[f64], h: f64) -> (Vec<f64>, Vec<f64>) {
        let n = self.capacity.len();
        let root: Vec<f64> = self.capacity.iter().map(|c| c.sqrt()).collect();
        let (mut change, mut mean) = (vec![0.0; n], vec![0.0; n]);
        for m in 0..n {
            let along = |x: &dyn Fn(usize) -> f64| (0..n).map(|k| self.modes[k][m] * x(k)).sum::<f64>();
            let (x, p) = (along(&|k| root[k] * above[k]), along(&|k| watts[k] / root[k]));
            let (one, two) = shares(self.rates[m] * h);
            let slope = p - self.rates[m] * x;
            for k in 0..n {
                change[k] += self.modes[k][m] / root[k] * slope * h * one;
                mean[k] += self.modes[k][m] / root[k] * slope * h * two;
            }
        }
        (change, mean)
    }
}

impl Participant for Warm {
    fn describe(&self) -> ModelSpec {
        let port = |name: &str, gives, reference: &str| PortSpec {
            name: name.into(),
            gives,
            reference: reference.into(),
            support: "one body".into(),
        };
        let mut ports: Vec<_> = TAKES.iter().map(|n| port(n, Gives::TakesHeat, "positive in")).collect();
        ports.extend(GIVES.iter().map(|n| port(n, Gives::Temperature, "absolute zero")));
        ModelSpec {
            name: "heat".into(),
            revision: 1,
            equations: vec!["C dT/dt = P - G (T - neighbour) - h A (T - Ta)".into()],
            regime: "uniform temperature in each body, constant properties".into(),
            spatial_support: "die, package and four rings of the board".into(),
            state: vec!["six temperatures".into()],
            ports,
            losses: vec![],
            omitted: vec![
                "radiation".into(),
                "gradients inside a body".into(),
                "change of h with temperature".into(),
            ],
            deterministic: true,
            max_step_ticks: Tick::MAX / 4,
            local_tolerance: 1e-9,
            invalidated_by: vec!["heat.*".into()],
        }
    }
    fn checkpoint(&self) -> Result<StateRef, Fault> {
        Ok(StateRef::of("heat", self.state.0, &self.state))
    }
    fn restore(&mut self, s: &StateRef) -> Result<(), Fault> {
        (self.state, self.pending) = (s.open("heat")?, None);
        Ok(())
    }
    fn propose_step(&self, _: Tick) -> StepLimit {
        StepLimit { until: Tick::MAX }
    }
    fn trial(&mut self, w: Window, input: &Waveforms) -> Result<Trial, Fault> {
        let get = |n: &str| input.get(n).ok_or_else(|| Fault::Corrupt(format!("no heat for {n}")));
        let heat = [get(TAKES[0])?, get(TAKES[1])?, get(TAKES[2])?];
        let grid = &heat[0].ticks;
        let n = self.capacity.len();
        let mut s = self.state.clone();
        let mut values: Vec<Vec<f64>> = Self::sum(&s).into_iter().map(|t| vec![t]).collect();
        let mut means: Vec<Vec<f64>> = vec![vec![]; n];
        let (mut stored, mut left) = (0.0, 0.0);
        for g in 1..grid.len() {
            let h = (grid[g] - grid[g - 1]) as f64 * w.tick_s;
            let above: Vec<f64> = Self::sum(&s).iter().map(|t| t - self.ambient).collect();
            let mut watts = vec![0.0; n];
            for (heat, k) in heat.iter().zip(PLACE) {
                watts[k] = (heat.values[g] - heat.values[g - 1]) / h;
            }
            let (change, mean) = self.step(&above, &watts, h);
            for k in 0..n {
                s.2[k] += change[k];
                stored += self.capacity[k] * change[k];
                left += self.air[k] * (above[k] + mean[k]) * h;
                means[k].push(above[k] + self.ambient + mean[k]);
                values[k].push(s.1[k] + s.2[k]);
            }
        }
        s.0 = w.end;
        for k in 0..n {
            if s.2[k].abs() > 1e-3 {
                (s.1[k], s.2[k]) = (s.1[k] + s.2[k], 0.0);
            }
        }
        if !values.iter().flatten().all(|t| t.is_finite() && *t > 0.0) {
            return Err(Fault::NotFinite("temperature".into()));
        }
        let candidate = StateRef::of("heat", w.end, &s);
        self.pending = Some((TrialId(w.attempt), candidate.clone()));
        let curve =
            |k: usize| Signal { ticks: grid.clone(), values: values[k].clone(), means: means[k].clone() };
        let named = |names: [&str; 3], places: [usize; 3]| -> BTreeMap<String, Signal> {
            names.iter().zip(places).map(|(n, k)| (n.to_string(), curve(k))).collect()
        };
        let sent = named(GIVES, PLACE);
        let mut traces = sent.clone();
        if n == 6 {
            traces.extend(named(FAR, [3, 4, 5]));
        }
        Ok(Trial {
            id: TrialId(w.attempt),
            attempt: w.attempt,
            reached: w.end,
            candidate,
            sent,
            traces,
            ledger: Ledger {
                ports: (0..3).map(|k| (TAKES[k].to_string(), heat[k].last())).collect(),
                sources: BTreeMap::from([("air".into(), -left)]),
                stored,
                ..Ledger::default()
            },
            steps: grid.len() as u32 - 1,
            local_error: 0.0,
            event: None,
        })
    }
    fn commit(&mut self, id: TrialId) -> Result<StateRef, Fault> {
        let s = take(&mut self.pending, id)?;
        self.state = s.open("heat")?;
        Ok(s)
    }
    fn observe(&self, s: &StateRef, p: &Probe) -> Result<Sample, Fault> {
        let state: State = s.open("heat")?;
        let name = p.name.strip_prefix("port ").unwrap_or(&p.name);
        let k = GIVES.iter().chain(&FAR).position(|n| *n == name);
        let k = k.ok_or_else(|| Fault::Unsupported(format!("heat has no probe '{}'", p.name)))?;
        Ok(Sample {
            tick: state.0,
            value: Self::sum(&state)[[PLACE[0], PLACE[1], PLACE[2], 3, 4, 5][k]],
            unit: "K".into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn bodies() -> Bodies {
        Bodies {
            capacity_j_k: vec![1.5e-3, 2e-2, 0.25, 1.2, 5.3, 8.0],
            links_w_k: vec![0.06, 0.02, 0.23, 0.25, 0.13],
            air_m2: vec![0.0, 2.5e-5, 1.4e-4, 7.4e-4, 3.5e-3, 5.2e-3],
        }
    }
    #[test]
    fn at_rest_the_bodies_form_a_chain_of_resistors() {
        let b = bodies();
        let w = Warm::new(&b, 10.0, 300.0, &[300.0; 6], 0);
        let (change, _) = w.step(&[0.0; 6], &[0.2, 0.0, 0.0, 0.0, 0.0, 0.0], 1e5);
        for (got, want) in change.iter().zip(b.rest(10.0, 0.2)) {
            assert!((got / want - 1.0).abs() < 1e-9, "{got} {want}");
        }
        // By hand: all 0.2 W reaches the air.
        let out: f64 = change.iter().zip(&b.air_m2).map(|(t, a)| 10.0 * a * t).sum();
        assert!((out / 0.2 - 1.0).abs() < 1e-9);
    }
    #[test]
    fn a_long_step_equals_many_short_ones_and_no_air_keeps_every_joule() {
        for h in [10.0, 0.0] {
            let w = Warm::new(&bodies(), h, 300.0, &[300.0; 6], 0);
            let (watts, start) = ([0.2, 0.0, 0.01, 0.0, 0.0, 0.0], [5.0, 3.0, 1.0, 0.5, 0.0, 0.0]);
            let (once, _) = w.step(&start, &watts, 7.0);
            let mut t = start;
            for _ in 0..700 {
                let (d, _) = w.step(&t, &watts, 0.01);
                (0..6).for_each(|k| t[k] += d[k]);
            }
            for k in 0..6 {
                assert!((t[k] - start[k] - once[k]).abs() < 1e-9, "{t:?} {once:?}");
            }
            if h == 0.0 {
                let kept: f64 = (0..6).map(|k| w.capacity[k] * once[k]).sum();
                assert!((kept / (0.21 * 7.0) - 1.0).abs() < 1e-10, "{kept}");
            }
        }
    }
    #[test]
    fn without_power_or_difference_nothing_moves() {
        let w = Warm::new(&bodies(), 10.0, 300.0, &[300.0; 6], 0);
        assert_eq!(w.step(&[0.0; 6], &[0.0; 6], 1e3), (vec![0.0; 6], vec![0.0; 6]));
    }
}
