//! Exact time: an integer step count times a rational quantum. Clocks are never matched by frame number.
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Seconds as an exact fraction in lowest terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "(u64, u64)", into = "(u64, u64)")]
pub struct Rational {
    num: u64,
    den: u64,
}

impl Rational {
    pub fn new(num: u64, den: u64) -> Option<Self> {
        if den == 0 {
            return None;
        }
        let g = gcd(num, den);
        Some(Self { num: num / g, den: den / g })
    }
    /// Reads "1e-15" or "0.02" exactly, without passing through a float.
    pub fn from_decimal(text: &str) -> Option<Self> {
        let (digits, power) = match text.split_once(['e', 'E']) {
            Some((d, p)) => (d, p.parse::<i32>().ok()?),
            None => (text, 0),
        };
        let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
        let power = power.checked_sub(part.len() as i32)?;
        let value: u64 = format!("{whole}{part}").parse().ok()?;
        let ten = 10u64.checked_pow(power.unsigned_abs())?;
        if power < 0 { Self::new(value, ten) } else { Self::new(value.checked_mul(ten)?, 1) }
    }
    pub fn as_f64(self) -> f64 {
        self.num as f64 / self.den as f64
    }
    /// `None` when the exact result does not fit.
    pub fn times(self, k: u64) -> Option<Self> {
        let g = gcd(k, self.den);
        Some(Self { num: self.num.checked_mul(k / g)?, den: self.den / g })
    }
}
impl TryFrom<(u64, u64)> for Rational {
    type Error = &'static str;
    fn try_from((num, den): (u64, u64)) -> Result<Self, Self::Error> {
        Self::new(num, den).ok_or("a time quantum needs a nonzero denominator")
    }
}
impl From<Rational> for (u64, u64) {
    fn from(r: Rational) -> Self {
        (r.num, r.den)
    }
}
impl PartialOrd for Rational {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Rational {
    fn cmp(&self, o: &Self) -> Ordering {
        (self.num as u128 * o.den as u128).cmp(&(o.num as u128 * self.den as u128))
    }
}

/// One run's own clock. The epoch names what step 0 means; clocks with different epochs do not compare.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clock {
    pub epoch: String,
    pub quantum: Rational,
    pub step: u64,
}

impl Clock {
    pub fn new(epoch: &str, quantum: Rational) -> Self {
        Self { epoch: epoch.into(), quantum, step: 0 }
    }
    /// `None`, leaving the clock unchanged, if the step count would overflow.
    pub fn advance(&mut self, steps: u64) -> Option<u64> {
        self.step = self.step.checked_add(steps)?;
        Some(self.step)
    }
    pub fn elapsed(&self) -> Option<Rational> {
        self.quantum.times(self.step)
    }
    pub fn compare(&self, other: &Self) -> Option<Ordering> {
        (self.epoch == other.epoch).then_some(())?;
        Some(self.elapsed()?.cmp(&other.elapsed()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_million_thirds_of_a_millisecond_is_exact() {
        let mut c = Clock::new("start", Rational::new(1, 3000).unwrap());
        (0..1_000_000).for_each(|_| _ = c.advance(3).unwrap());
        assert_eq!(c.elapsed(), Rational::new(1000, 1));
        assert_ne!((0..3_000_000).map(|_| 1.0 / 3000.0).sum::<f64>(), 1000.0, "floating sums drift");
    }
    #[test]
    fn clocks_compare_by_time_within_one_epoch_only() {
        let (mut fast, mut slow) = (
            Clock::new("start", Rational::new(1, 1000).unwrap()),
            Clock::new("start", Rational::new(1, 60).unwrap()),
        );
        fast.advance(50).unwrap();
        slow.advance(3).unwrap();
        assert_eq!(fast.compare(&slow), Some(Ordering::Equal), "50 steps and 3 steps are the same instant");
        slow.epoch = "sampled child".into();
        assert_eq!(fast.compare(&slow), None);
    }
    #[test]
    fn decimals_are_read_exactly() {
        let r = |n, d| Rational::new(n, d);
        assert_eq!(Rational::from_decimal("1e-15"), r(1, 1_000_000_000_000_000));
        assert_eq!(Rational::from_decimal("0.02"), r(1, 50));
        assert_eq!(Rational::from_decimal("2.5E3"), r(2500, 1));
        for bad in ["", "-1", "1e-40", "x", "1e", "1.2.3"] {
            assert_eq!(Rational::from_decimal(bad), None, "{bad:?}");
        }
    }
    #[test]
    fn bad_fractions_and_overflow_are_refused() {
        assert_eq!(Rational::new(1, 0), None);
        assert!(serde_json::from_str::<Rational>("[1,0]").is_err());
        assert_eq!(serde_json::from_str::<Rational>("[2,4]").unwrap(), Rational::new(1, 2).unwrap());
        assert_eq!(Rational::new(u64::MAX, 1).unwrap().times(2), None);
        let mut c = Clock::new("start", Rational::new(1, 1).unwrap());
        c.advance(u64::MAX).unwrap();
        assert_eq!(c.advance(1), None);
        assert_eq!(c.step, u64::MAX);
    }
}
