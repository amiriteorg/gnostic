//! What crosses an interface during one window.
use crate::Tick;
use serde::{Deserialize, Serialize};

/// Values at the window's grid points together with the exact mean over each interval. Between grid points the
/// curve is the parabola that has both ends and that mean, so charge and flux survive the crossing exactly,
/// whatever steps the receiving solver takes. A long run counts more ticks than a float can hold, so real-valued
/// times are always counted from the start of the signal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Signal {
    pub ticks: Vec<Tick>,
    pub values: Vec<f64>,
    /// One per interval, so one fewer than `values`.
    pub means: Vec<f64>,
}

impl Signal {
    pub fn constant(ticks: &[Tick], v: f64) -> Self {
        Self { ticks: ticks.into(), values: vec![v; ticks.len()], means: vec![v; ticks.len() - 1] }
    }
    /// Straight lines between samples.
    pub fn linear(ticks: Vec<Tick>, values: Vec<f64>) -> Self {
        let means = values.windows(2).map(|v| 0.5 * (v[0] + v[1])).collect();
        Self { ticks, values, means }
    }
    pub fn start(&self) -> Tick {
        self.ticks[0]
    }
    pub fn end(&self) -> Tick {
        self.ticks[self.ticks.len() - 1]
    }
    pub fn last(&self) -> f64 {
        self.values[self.values.len() - 1]
    }
    pub fn is_sound(&self) -> bool {
        self.ticks.len() >= 2
            && self.values.len() == self.ticks.len()
            && self.means.len() + 1 == self.ticks.len()
            && self.ticks.windows(2).all(|t| t[0] < t[1])
            && self.values.iter().chain(&self.means).all(|v| v.is_finite())
    }
    pub fn since(&self, t: Tick) -> f64 {
        (t - self.ticks[0]) as f64
    }
    /// Interval holding `t`, the position in it from 0 to 1, and the bend that gives the interval its mean.
    fn locate(&self, t: f64) -> (usize, f64, f64) {
        let n = self.means.len();
        let i = self.ticks[1..n].partition_point(|&g| self.since(g) <= t);
        let (a, b) = (self.since(self.ticks[i]), self.since(self.ticks[i + 1]));
        (i, ((t - a) / (b - a)).clamp(0.0, 1.0), self.means[i] - 0.5 * (self.values[i] + self.values[i + 1]))
    }
    /// The value `t` ticks after the start.
    pub fn at(&self, t: f64) -> f64 {
        let (i, s, d) = self.locate(t);
        self.values[i] + (self.values[i + 1] - self.values[i]) * s + 6.0 * d * s * (1.0 - s)
    }
    /// Integral over ticks from the start to `t`.
    fn integral(&self, t: f64) -> f64 {
        let (i, s, d) = self.locate(t);
        let width = |k: usize| (self.ticks[k + 1] - self.ticks[k]) as f64;
        let whole: f64 = (0..i).map(|k| self.means[k] * width(k)).sum();
        let part = self.values[i] * s
            + (self.values[i + 1] - self.values[i]) * s * s / 2.0
            + 6.0 * d * s * s * (0.5 - s / 3.0);
        whole + part * width(i)
    }
    /// Mean between two times inside the window. Falls back to the value where they coincide.
    pub fn mean(&self, a: Tick, b: Tick) -> f64 {
        let (from, to) = (self.since(a), self.since(b));
        if b > a { (self.integral(to) - self.integral(from)) / (to - from) } else { self.at(from) }
    }
    /// The same curve sampled on another grid inside this window.
    pub fn onto(&self, ticks: &[Tick]) -> Self {
        Self {
            ticks: ticks.into(),
            values: (0..ticks.len()).map(|i| self.at(self.since(ticks[i]))).collect(),
            means: (1..ticks.len()).map(|i| self.mean(ticks[i - 1], ticks[i])).collect(),
        }
    }
    /// A guess for a later window: carry on in a straight line from the last interval.
    pub fn extended(&self, ticks: &[Tick], straight: bool) -> Self {
        let n = self.values.len();
        let run = (self.ticks[n - 1] - self.ticks[n - 2]) as f64;
        let slope = if straight { (self.values[n - 1] - self.values[n - 2]) / run } else { 0.0 };
        let end = self.end();
        Self::linear(ticks.into(), ticks.iter().map(|&t| self.last() + slope * (t - end) as f64).collect())
    }
    /// The current a neighbour sees: equal and opposite.
    pub fn negated(&self) -> Self {
        let flip = |v: &[f64]| v.iter().map(|x| -x).collect();
        Self { ticks: self.ticks.clone(), values: flip(&self.values), means: flip(&self.means) }
    }
    pub fn numbers(&self) -> impl Iterator<Item = f64> + '_ {
        self.values.iter().chain(&self.means).copied()
    }
    pub fn numbers_mut(&mut self) -> impl Iterator<Item = &mut f64> + '_ {
        self.values.iter_mut().chain(&mut self.means)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integrals_survive_any_regridding() {
        let s = Signal { ticks: vec![0, 40, 100], values: vec![0.0, 3.0, -1.0], means: vec![2.0, 0.7] };
        assert!(s.is_sound());
        let whole = 2.0 * 40.0 + 0.7 * 60.0;
        assert!((s.mean(0, 100) * 100.0 - whole).abs() < 1e-12);
        for grid in [vec![0, 100], vec![0, 7, 40, 41, 99, 100], (0..=100).collect::<Vec<_>>()] {
            let g = s.onto(&grid);
            let sum: f64 = g.means.iter().zip(grid.windows(2)).map(|(m, t)| m * (t[1] - t[0]) as f64).sum();
            assert!((sum - whole).abs() < 1e-11, "{sum} is not {whole}");
        }
        for (i, t) in s.ticks.iter().enumerate() {
            assert!((s.at(*t as f64) - s.values[i]).abs() < 1e-15);
        }
    }
    #[test]
    fn broken_signals_are_noticed() {
        let good = Signal::constant(&[0, 5, 9], 1.0);
        let with = |f: fn(&mut Signal)| {
            let mut s = good.clone();
            f(&mut s);
            s.is_sound()
        };
        assert!(good.is_sound());
        assert!(!with(|s| s.values[1] = f64::NAN));
        assert!(!with(|s| s.means[0] = f64::INFINITY));
        assert!(!with(|s| s.ticks[1] = 9));
        assert!(!with(|s| _ = s.means.pop()));
    }
}
