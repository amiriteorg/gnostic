//! The synthetic part: every number the circuit uses, and what happens to a cell that is left alone.
use gnostic_circuit::{Drive, Mos, channel_current};
use serde::{Deserialize, Serialize};

/// Picoseconds in ticks of one femtosecond.
pub const PS: i64 = 1_000;
pub const TICK_S: f64 = 1e-15;

/// A made-up device with plausible values. It stands for no product.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Design {
    pub supply_v: f64,
    /// Bit lines rest here between reads. Held by an ideal half-supply generator.
    pub rest_v: f64,
    pub word_line_v: f64,
    pub cell_f: f64,
    pub bit_line_f: f64,
    /// Capacitance of the shared sense-amplifier rails, per column.
    pub rail_f: f64,
    /// On-die supply capacitance.
    pub die_f: f64,
    /// Behind a package, half of it sits behind this resistance, as spread-out capacitance does.
    pub die_esr_ohm: f64,
    /// A/V^2 for one column at 300 K.
    pub access_beta: f64,
    pub equaliser_beta: f64,
    pub sense_n_beta: f64,
    pub sense_p_beta: f64,
    pub switch_beta: f64,
    pub access_threshold_v: f64,
    pub logic_threshold_v: f64,
    pub slope: f64,
    /// Junction leakage of a full cell at 300 K, and the warming that doubles it.
    pub leak_a: f64,
    pub leak_doubles_k: f64,
    /// A cell counts as restored when it is this close to its rail, as a share of the supply.
    pub restored: f64,
    /// Everything on the die that is not this array: a constant resistance across the supply.
    pub periphery_ohm: Option<f64>,
    /// Per kelvin. Negative: leakage grows as the die warms.
    pub periphery_tcr: f64,
}
impl Default for Design {
    fn default() -> Self {
        Self {
            supply_v: 1.0,
            rest_v: 0.5,
            word_line_v: 2.5,
            cell_f: 25e-15,
            bit_line_f: 250e-15,
            rail_f: 5e-15,
            die_f: 2e-9,
            die_esr_ohm: 0.05,
            access_beta: 3e-5,
            equaliser_beta: 2e-4,
            sense_n_beta: 1e-3,
            sense_p_beta: 5e-4,
            switch_beta: 2e-3,
            access_threshold_v: 0.7,
            logic_threshold_v: 0.25,
            slope: 1.3,
            leak_a: 1.4e-15,
            leak_doubles_k: 10.0,
            restored: 0.05,
            periphery_ohm: None,
            periphery_tcr: 0.0,
        }
    }
}

/// When things happen inside one row cycle, in ticks from its start.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Timing {
    pub word_line: i64,
    pub sense: i64,
    /// Column data may be taken.
    pub rcd: i64,
    /// The row may be closed.
    pub ras: i64,
    /// Bit lines are back at rest this long after closing.
    pub rp: i64,
    /// Every row has to be refreshed within this many seconds.
    pub refresh_s: f64,
}
impl Default for Timing {
    fn default() -> Self {
        let ns = 1_000 * PS;
        Self { word_line: 300 * PS, sense: 6 * ns, rcd: 14 * ns, ras: 32 * ns, rp: 14 * ns, refresh_s: 0.064 }
    }
}
impl Timing {
    pub fn cycle(&self) -> i64 {
        self.ras + self.rp
    }
}

impl Design {
    pub fn access(&self) -> Mos {
        Mos {
            drain: 0,
            gate: Drive::Fixed(0.0),
            source: 0,
            bulk: 0,
            n_type: true,
            beta: self.access_beta,
            threshold: self.access_threshold_v,
            slope: self.slope,
            loss: 0,
        }
    }
    /// Current out of an idle cell at `v`: its junction, and the access device with its word line at zero.
    pub fn idle_current(&self, v: f64, kelvin: f64) -> f64 {
        let thermal = 8.617333262e-5 * kelvin;
        let junction = self.leak_a * 2f64.powf((kelvin - 300.0) / self.leak_doubles_k);
        junction * -(-v.max(0.0) / thermal).exp_m1()
            + channel_current(&self.access(), v, 0.0, self.rest_v, 0.0, kelvin)
    }
    /// Cell voltage after `seconds` without a refresh.
    pub fn idle(&self, v: f64, seconds: f64, kelvin: f64) -> f64 {
        let n = 400;
        let h = seconds / n as f64;
        let rate = |v: f64| -self.idle_current(v, kelvin) / self.cell_f;
        (0..n).fold(v, |v, _| {
            let a = rate(v);
            let b = rate(v + 0.5 * h * a);
            let c = rate(v + 0.5 * h * b);
            let d = rate(v + h * c);
            v + h / 6.0 * (a + 2.0 * b + 2.0 * c + d)
        })
    }
    /// Seconds until a full cell has fallen to `v`.
    pub fn holds_until(&self, v: f64, kelvin: f64) -> f64 {
        let (mut low, mut high) = (0.0, 1.0);
        while self.idle(self.supply_v, high, kelvin) > v {
            (low, high) = (high, high * 2.0);
        }
        for _ in 0..50 {
            let mid = 0.5 * (low + high);
            if self.idle(self.supply_v, mid, kelvin) > v { low = mid } else { high = mid }
        }
        0.5 * (low + high)
    }
    /// Voltage between the bit lines once a cell at `v` has shared its charge.
    pub fn margin(&self, v: f64) -> f64 {
        (v - self.rest_v) * self.cell_f / (self.cell_f + self.bit_line_f)
    }
}
