//! One named acceptance test with everything needed to argue about it.
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Level {
    /// Illustration.
    L0,
    /// Dimensioned geometry or static state.
    L1,
    /// A verified isolated solver.
    L2,
    /// A converged coupled scenario. Needs a reproducible report and an independent reviewer.
    L3,
    /// Independently validated against experiment.
    L4,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Rule {
    /// |actual - expected| <= limit
    Within(f64),
    /// actual <= expected
    AtMost,
    /// actual >= expected
    AtLeast,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gate {
    pub case: String,
    pub name: String,
    pub unit: String,
    pub expected: f64,
    pub actual: f64,
    pub rule: Rule,
    /// What the expected value rests on.
    pub basis: String,
}

impl Gate {
    pub fn within(
        case: &str,
        name: &str,
        unit: &str,
        expected: f64,
        actual: f64,
        limit: f64,
        basis: &str,
    ) -> Self {
        Self::make(case, name, unit, expected, actual, Rule::Within(limit), basis)
    }
    pub fn at_most(case: &str, name: &str, unit: &str, limit: f64, actual: f64, basis: &str) -> Self {
        Self::make(case, name, unit, limit, actual, Rule::AtMost, basis)
    }
    pub fn at_least(case: &str, name: &str, unit: &str, limit: f64, actual: f64, basis: &str) -> Self {
        Self::make(case, name, unit, limit, actual, Rule::AtLeast, basis)
    }
    /// A yes or no question, written as 1 or 0.
    pub fn holds(case: &str, name: &str, yes: bool, basis: &str) -> Self {
        Self::make(case, name, "yes", 1.0, yes as u8 as f64, Rule::Within(0.0), basis)
    }
    fn make(case: &str, name: &str, unit: &str, expected: f64, actual: f64, rule: Rule, basis: &str) -> Self {
        Self {
            case: case.into(),
            name: name.into(),
            unit: unit.into(),
            expected,
            actual,
            rule,
            basis: basis.into(),
        }
    }
    /// NaN never passes.
    pub fn passed(&self) -> bool {
        match self.rule {
            Rule::Within(limit) => (self.actual - self.expected).abs() <= limit,
            Rule::AtMost => self.actual <= self.expected,
            Rule::AtLeast => self.actual >= self.expected,
        }
    }
}
impl fmt::Display for Gate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let word = if self.passed() { "pass" } else { "FAIL" };
        let (u, e, a) = (if self.unit == "1" { "" } else { &self.unit }, self.expected, self.actual);
        write!(f, "{word}  {:<14} {:<58} ", self.case, self.name)?;
        let n = |v: f64| {
            if v != 0.0 && !(1e-3..1e5).contains(&v.abs()) { format!("{v:.4e}") } else { format!("{v:.6}") }
        };
        match self.rule {
            _ if a.is_nan() => write!(f, "not measured"),
            _ if self.unit == "yes" => write!(f, "{}", if a == 1.0 { "yes" } else { "no" }),
            Rule::Within(0.0) => write!(f, "{a} {u}, expected {e}"),
            Rule::Within(l) => write!(f, "{} {u}, expected {} within {}", n(a), n(e), n(l)),
            Rule::AtMost => write!(f, "{} {u}, limit {}", n(a), n(e)),
            Rule::AtLeast => write!(f, "{} {u}, at least {}", n(a), n(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn not_a_number_never_passes() {
        for g in [
            Gate::within("c", "n", "V", 1.0, f64::NAN, 1.0, ""),
            Gate::at_most("c", "n", "V", 1.0, f64::NAN, ""),
            Gate::at_least("c", "n", "V", 1.0, f64::NAN, ""),
            Gate::within("c", "n", "V", 0.5, 0.6, 0.05, ""),
            Gate::holds("c", "n", false, ""),
        ] {
            assert!(!g.passed(), "{g}");
        }
        assert!(Gate::within("c", "n", "V", 0.5, 0.52, 0.05, "").passed());
    }
}
