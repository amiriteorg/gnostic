//! Independent oracles. Nothing here is shared with the production model or its shaders: the gap comes from a
//! trigonometric form of the sphere, and reflectance from summing complex waves rather than a closed formula.
use std::ops::{Add, Div, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct C(pub f64, pub f64);
impl C {
    pub fn cis(t: f64) -> Self {
        Self(t.cos(), t.sin())
    }
    pub fn abs2(self) -> f64 {
        self.0 * self.0 + self.1 * self.1
    }
}
impl Add for C {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self(self.0 + b.0, self.1 + b.1)
    }
}
impl Sub for C {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        Self(self.0 - b.0, self.1 - b.1)
    }
}
impl Neg for C {
    type Output = Self;
    fn neg(self) -> Self {
        Self(-self.0, -self.1)
    }
}
impl Mul for C {
    type Output = Self;
    fn mul(self, b: Self) -> Self {
        Self(self.0 * b.0 - self.1 * b.1, self.0 * b.1 + self.1 * b.0)
    }
}
impl Mul<f64> for C {
    type Output = Self;
    fn mul(self, b: f64) -> Self {
        Self(self.0 * b, self.1 * b)
    }
}
impl Div for C {
    type Output = Self;
    fn div(self, b: Self) -> Self {
        let d = b.abs2();
        Self((self.0 * b.0 + self.1 * b.1) / d, (self.1 * b.0 - self.0 * b.1) / d)
    }
}

/// Gap under a sphere of radius `big_r` resting `lift` above a plane, through the half-angle form.
pub fn gap(r: f64, big_r: f64, lift: f64) -> f64 {
    let half = 0.5 * (r / big_r).asin();
    lift + 2.0 * big_r * half.sin().powi(2)
}

pub struct Film {
    pub reflected: f64,
    pub transmitted: f64,
}

/// Normal incidence, lossless: add up every internal round trip until the next one no longer changes the sum.
pub fn film_by_round_trips(n0: f64, n1: f64, n2: f64, h: f64, lambda_vac: f64) -> Film {
    let phase = std::f64::consts::TAU * n1 * h / lambda_vac;
    let (r01, r12) = ((n0 - n1) / (n0 + n1), (n1 - n2) / (n1 + n2));
    let (t01, t10, t12) = (2.0 * n0 / (n0 + n1), 2.0 * n1 / (n0 + n1), 2.0 * n1 / (n1 + n2));
    let (once, trip) = (C::cis(phase), C::cis(2.0 * phase));
    let mut r = C(r01, 0.0);
    let mut t = C(0.0, 0.0);
    let mut wave = C(t01, 0.0); // amplitude in the film, just below the first interface, before this trip
    for _ in 0..400 {
        t = t + wave * once * t12;
        let back = wave * trip * r12;
        r = r + back * t10;
        wave = back * -r01;
        if wave.abs2() < 1e-40 {
            break;
        }
    }
    Film { reflected: r.abs2(), transmitted: n2 / n0 * t.abs2() }
}

/// |E|^2 along depth from solving the boundary conditions as a linear system, incident amplitude 1.
/// z = 0 is the lower interface, z = h the upper one; light arrives from above.
pub fn energy_by_matching(n0: f64, n1: f64, n2: f64, h: f64, lambda_vac: f64, z: f64) -> f64 {
    let k = |n: f64| std::f64::consts::TAU * n / lambda_vac;
    // Region 2 holds one downward wave of unit amplitude; climb upward keeping E and dE/dz continuous.
    let step = |down: C, up: C, na: f64, nb: f64, at: f64| {
        let (ea, eb) = (down * C::cis(-k(na) * at), up * C::cis(k(na) * at));
        let (e, d) = (ea + eb, (eb - ea) * na); // dE/dz over i k0
        let (dn, uq) = ((e - d * (1.0 / nb)) * 0.5, (e + d * (1.0 / nb)) * 0.5);
        (dn * C::cis(k(nb) * at), uq * C::cis(-k(nb) * at))
    };
    let (d1, u1) = step(C(1.0, 0.0), C(0.0, 0.0), n2, n1, 0.0);
    let (d0, u0) = step(d1, u1, n1, n0, h);
    let (d, u, n) = if z >= h {
        (d0, u0, n0)
    } else if z >= 0.0 {
        (d1, u1, n1)
    } else {
        (C(1.0, 0.0), C(0.0, 0.0), n2)
    };
    ((d * C::cis(-k(n) * z) + u * C::cis(k(n) * z)) / d0).abs2()
}

/// Mean of `f` over a square, by midpoint grids that double until the answer settles.
pub fn mean_over_square(x: f64, y: f64, width: f64, settle: f64, f: impl Fn(f64) -> f64) -> f64 {
    let grid = |n: usize| {
        let at = |i: usize| ((i as f64 + 0.5) / n as f64 - 0.5) * width;
        (0..n * n).map(|i| f((x + at(i % n)).hypot(y + at(i / n)))).sum::<f64>() / (n * n) as f64
    };
    let (mut n, mut last) = (16, grid(8));
    loop {
        let now = grid(n);
        // The midpoint rule's error falls fourfold per doubling, so the remaining error is a third of the step.
        if (now - last).abs() < 3.0 * settle || n >= 1024 {
            return now + (now - last) / 3.0;
        }
        (n, last) = (2 * n, now);
    }
}

/// Small deterministic generator for seeded sampling.
pub struct Seeded(pub u64);
impl Seeded {
    pub fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_oracles_agree_and_conserve_energy() {
        let mut rng = Seeded(1);
        for _ in 0..200 {
            let (h, wave) = (rng.unit() * 30e-6, 400e-9 + rng.unit() * 300e-9);
            let film = film_by_round_trips(1.5, 1.0, 1.5, h, wave);
            assert!((film.reflected + film.transmitted - 1.0).abs() < 1e-13);
            // Below the plate only transmitted light remains, and both sides are the same glass.
            let below = energy_by_matching(1.5, 1.0, 1.5, h, wave, -1e-6);
            assert!((below - film.transmitted).abs() < 1e-11, "{below} against {}", film.transmitted);
        }
    }
    #[test]
    fn one_bare_surface_reflects_four_percent() {
        let f = film_by_round_trips(1.5, 1.0, 1.0, 0.0, 550e-9);
        assert!((f.reflected - 0.04).abs() < 1e-15 && (f.transmitted - 0.96).abs() < 1e-15);
    }
    #[test]
    fn the_square_average_converges() {
        let mean = mean_over_square(0.0, 0.0, 2.0, 1e-9, |r| r * r);
        assert!((mean - 2.0 / 3.0).abs() < 1e-9);
    }
}
