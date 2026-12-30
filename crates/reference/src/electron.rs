//! What a scanning electron microscope would show of the same solids: how many slow electrons a fine beam knocks out of
//! the place it meets, and how many of them reach a detector that stands to one side.
//!
//! The model, in the order in which things happen:
//!
//! 1. The beam goes straight into the solid for `straight` metres and knocks electrons loose evenly on its way.
//! 2. There it is scattered. Its electrons go on in all directions, as if from one point, and reach `reach` metres on
//!    average. Where they come out they knock loose more.
//! 3. An electron from the first group gets out from a depth of `escape` metres on average, straight on.
//! 4. Whatever meets another solid on its way is lost.
//! 5. The detector pulls in electrons from all sides, but more of those that start towards it.
//!
//! On a flat face that looks at the beam the sum is the measured yield of the material. Everything else follows from the
//! shapes: tilted faces and edges are brighter, gaps are dark.
use crate::{Scene, path::Dice, relief::noise, surface::left};
use gnostic_frames::{Vec3, add, dot, scale, sub};
use std::f64::consts::PI;

/// A material under the beam.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    /// Slow electrons for each one of the beam, from a flat face that looks at it.
    pub yielded: f64,
    /// Mean depth in metres from which a slow electron still gets out.
    pub escape: f64,
    /// Metres that the beam goes straight on, and how far its electrons get after that, on average.
    pub straight: f64,
    pub reach: f64,
    /// Share of the yield that the scattered electrons of the beam knock out, on a flat face that looks at it.
    pub share: f64,
    /// For the eye only: how much brighter and darker its crystals are.
    pub grain: f64,
}
/// One chemical element of a material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Element {
    pub number: f64,
    /// Grams per mole, and atoms in the formula.
    pub mass: f64,
    pub count: f64,
}
/// Slow electrons that one scattered electron knocks out on its way through a surface, for each that the beam does on
/// its way in: 2 to 3 (Reimer).
const STRONGER: f64 = 2.5;
impl Target {
    /// From what was measured, yield, escape depth and the share of the beam that comes back out, and from what can be
    /// worked out: the straight way is the transport mean free path of screened Rutherford scattering, and the
    /// scattered electrons reach a third of the range of Kanaya and Okayama, so that few get as far as the range.
    pub fn of(made: &[Element], gram_per_cm3: f64, kev: f64, measured: [f64; 3]) -> Self {
        let [yielded, escape, returned] = measured;
        let all: f64 = made.iter().map(|e| e.mass * e.count).sum();
        let per_cm3 = |e: &Element| gram_per_cm3 / all * e.count * 6.022e23;
        let turned: f64 = made.iter().map(|e| per_cm3(e) * turning(e.number, kev)).sum();
        // Each element slows the beam by its share of the weight.
        let slowed: f64 = made
            .iter()
            .map(|e| e.mass * e.count / all * e.number.powf(0.889) / (0.0276 * e.mass * kev.powf(1.67)))
            .sum();
        let range = 1e-6 / (slowed * gram_per_cm3);
        let more = STRONGER * returned;
        Self {
            yielded,
            escape,
            straight: 1e-2 / turned,
            reach: range / 3.0,
            share: more / (1.0 + more),
            grain: 0.0,
        }
    }
    /// What gets out of a wide flat face: from the straight way, and from the scattered electrons, for each electron
    /// loosened in one escape depth, and for each electron scattered. `c` is the cosine between the beam and the
    /// face's normal, `d` the cosine between the normal and the detector.
    pub fn flat(&self, c: f64, d: f64, b: &Beam) -> [f64; 2] {
        let deep = self.straight * c / self.escape;
        let far = self.straight * c / self.reach;
        [
            0.5 / c * ((0.5 - e(3, deep)) + b.lean * d * (1.0 / 3.0 - e(4, deep))),
            0.5 * (e(2, far) + b.lean * d * e(3, far)),
        ]
    }
    /// Shares of the two groups in the signal, for each unit of `flat`.
    pub fn weights(&self, b: &Beam) -> [f64; 2] {
        let [one, two] = self.flat(1.0, b.above, b);
        [self.yielded * (1.0 - self.share) / one, self.yielded * self.share / two]
    }
    /// The signal of a wide flat face with nothing around it.
    pub fn tilted(&self, c: f64, d: f64, b: &Beam) -> f64 {
        let ([one, two], [p, q]) = (self.flat(c, d, b), self.weights(b));
        p * one + q * two
    }
}
/// Square centimetres in which one atom turns the beam round: the screened Rutherford cross-section of Joy's Monte
/// Carlo programs, times how much of the direction is lost each time.
fn turning(z: f64, kev: f64) -> f64 {
    let a = 3.4e-3 * z.powf(0.67) / kev;
    let whole =
        5.21e-21 * (z / kev).powi(2) * 4.0 * PI / (a * (1.0 + a)) * ((kev + 511.0) / (kev + 1024.0)).powi(2);
    whole * 2.0 * a * ((1.0 + a) * ((1.0 + a) / a).ln() - 1.0)
}
/// The exponential integral of order `n` from 2 on: what is left, on average over all directions of a half space, of
/// something that starts `x` decay lengths deep.
pub fn e(n: i32, x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0 / (n - 1) as f64;
    }
    if n > 1 {
        return ((-x).exp() - x * e(n - 1, x)) / (n - 1) as f64;
    }
    if x > 1.0 {
        // Lentz's continued fraction.
        let (mut b, mut c) = (x + 1.0, f64::MAX);
        let mut d = 1.0 / b;
        let mut h = d;
        for i in 1..200 {
            let a = -((i * i) as f64);
            b += 2.0;
            d = 1.0 / (a * d + b);
            c = b + a / c;
            h *= c * d;
            if (c * d - 1.0).abs() < 1e-15 {
                break;
            }
        }
        return h * (-x).exp();
    }
    let (mut sum, mut term) = (-std::f64::consts::EULER_GAMMA - x.ln(), 1.0);
    for k in 1..60 {
        term *= -x / k as f64;
        sum -= term / k as f64;
    }
    sum
}

/// The beam and its detector.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    /// Direction towards the detector, and its cosine to a face that looks at the beam.
    pub detector: Vec3,
    pub above: f64,
    /// How much more the detector gets of what starts straight towards it: 1 + lean, against 1 - lean straight away.
    pub lean: f64,
    /// How far away something may stand and still be in an electron's way.
    pub far: f64,
    /// Radiance on the screen for each electron that comes out for one that goes in.
    pub gain: f64,
    /// For the eye only: edges that are not perfectly straight, as after any etch. The beam strays by up to `stray`,
    /// always the same way at the same place of the plane, over a length of `size`, which is also that of the crystals.
    pub stray: f64,
    pub size: f64,
    pub plane: [Vec3; 2],
}

impl Scene {
    /// One electron of the beam: what it knocks out, as radiance. No short cuts; the graphics card has some.
    pub(crate) fn signal(&self, mut ray: crate::Ray, dice: &mut Dice, b: &Beam, pixel: f64) -> f64 {
        let [on, normal] = b.plane;
        let slant = dot(ray.along, normal);
        if b.stray > 0.0 && slant.abs() > 0.05 {
            let t = dot(sub(on, ray.from), normal) / slant;
            let w = b.stray * left(b.size, t * pixel);
            let q = scale(ray.at(t), 1.0 / b.size);
            ray.from = add(ray.from, [94, 95, 96].map(|k| w * noise(q, k).0));
        }
        let Some(h) = self.hit(&ray, 0.0, f64::INFINITY) else { return 0.0 };
        let s = &self.solids[h.solid as usize];
        let k = if h.cut { s.matter } else { s.skin.unwrap_or(s.matter) };
        let m = &self.targets[k as usize];
        let at = ray.at(h.t);
        let c = -dot(ray.along, h.normal);
        if c <= 0.0 {
            return 0.0;
        }
        let spread = h.t * pixel;
        let crystals =
            |fine: f64, salt: u32| left(b.size / fine, spread) * noise(scale(at, fine / b.size), salt).0;
        let grain =
            if m.grain > 0.0 { 1.0 + m.grain * (crystals(1.0, 97) + 0.6 * crystals(2.0, 98)) } else { 1.0 };
        let gain = b.gain * grain;
        let taken = |out: Vec3| 1.0 + b.lean * dot(out, b.detector);
        if s.kind.walked() {
            // Such a face is smooth over far more than an escape depth. What stands around it is left out.
            return gain * m.tilted(c, dot(h.normal, b.detector), b);
        }
        let [p, q] = m.weights(b);
        // The straight way. Two ways to choose a place on it and a direction, both weighed with both chances: as if
        // the face went on for ever, and evenly.
        let even = 1.0 / (4.0 * PI * m.straight);
        let flat = |s: f64, up: f64| {
            if up <= 0.0 { 0.0 } else { c / (PI * m.escape) * (-s * c / (m.escape * up)).exp() }
        };
        let mut one = 0.0;
        for k in 0..2 {
            let u = [dice.roll(), dice.roll(), dice.roll()];
            let (s, out) = if k == 0 {
                let out = around(h.normal, [u[0], u[1]]);
                (-m.escape * dot(out, h.normal) / c * (1.0 - u[2]).ln(), out)
            } else {
                (m.straight * u[2], anywhere([u[0], u[1]]))
            };
            if s >= m.straight {
                continue;
            }
            let chance = flat(s, dot(out, h.normal)) + even;
            if let Some(l) = self.way_out(add(at, scale(ray.along, s)), out, b.far) {
                one += (-l / m.escape).exp() / (4.0 * PI * m.escape) * taken(out) / chance;
            }
        }
        // The scattered electrons.
        let out = anywhere([dice.roll(), dice.roll()]);
        let l = self.way_out(add(at, scale(ray.along, m.straight)), out, b.far);
        let two = l.map_or(0.0, |l| (-l / m.reach).exp() * taken(out));
        gain * (p * one + q * two)
    }
}
/// Evenly over all directions.
fn anywhere(u: [f64; 2]) -> Vec3 {
    let z = 1.0 - 2.0 * u[0];
    let (r, (s, c)) = ((1.0 - z * z).max(0.0).sqrt(), (2.0 * PI * u[1]).sin_cos());
    [r * c, r * s, z]
}
/// By the cosine to `n`.
fn around(n: Vec3, u: [f64; 2]) -> Vec3 {
    let d = add(n, anywhere(u));
    let l = dot(d, d).sqrt();
    if l > 1e-9 { scale(d, 1.0 / l) } else { n }
}

/// Independent sums for the simplest shapes, to check the dice against.
pub mod by_hand {
    use super::{Beam, Target};
    use std::f64::consts::PI;

    /// Share of what starts at depth `x` and at `y` from a side, in decay lengths, that gets out of a quarter space
    /// through its top or its side, whichever is nearer along the way. A detector that takes all.
    fn corner(x: f64, y: f64) -> f64 {
        // Directions by their height z and turn p about the normal of the top; the side's normal is at turn 0.
        let (nz, np) = (160, 160);
        let mut sum = 0.0;
        for i in 0..nz {
            // Closer together near the horizon and the poles.
            let a = PI * (i as f64 + 0.5) / nz as f64;
            let (z, r) = (a.cos(), a.sin());
            for j in 0..np {
                let p = PI * (j as f64 + 0.5) / np as f64;
                let top = if z > 0.0 { x / z } else { f64::INFINITY };
                let across = r * p.cos();
                let side = if across > 0.0 { y / across } else { f64::INFINITY };
                sum += (-top.min(side)).exp() * r;
            }
        }
        // Half the turns, counted twice, over the full sphere.
        sum * (PI / nz as f64) * (PI / np as f64) * 2.0 / (4.0 * PI)
    }
    /// A detector that takes all, and no roughness.
    pub fn plain() -> Beam {
        let up = [0.0, 0.0, 1.0];
        Beam {
            detector: up,
            above: 1.0,
            lean: 0.0,
            far: 1e-5,
            gain: 1.0,
            stray: 0.0,
            size: 1.0,
            plane: [[0.0; 3], up],
        }
    }
    /// Signal at `away` metres from the edge of a high step, on top of it, over the signal far from any edge.
    pub fn edge(m: &Target, away: f64) -> f64 {
        let n = 400;
        let deep = m.straight / m.escape;
        let one: f64 = (0..n)
            .map(|k| corner((k as f64 + 0.5) / n as f64 * deep, away / m.escape) * deep / n as f64)
            .sum();
        let two = corner(m.straight / m.reach, away / m.reach);
        let [f, g] = m.flat(1.0, 1.0, &plain());
        (1.0 - m.share) * one / f + m.share * two / g
    }
    /// Share of the signal that a very long wall of height `high` leaves of a flat floor beside it, `away` from it: the
    /// view factor of a strip. Holds where both are far larger than the depths that electrons come from.
    pub fn beside_wall(high: f64, away: f64) -> f64 {
        1.0 - 0.5 * (1.0 - away / high.hypot(away))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Camera, Kind, Matter, Sky, Solid};

    const TUNGSTEN: [Element; 1] = [Element { number: 74.0, mass: 183.84, count: 1.0 }];
    const SILICON: [Element; 1] = [Element { number: 14.0, mass: 28.085, count: 1.0 }];
    #[test]
    fn the_integrals_are_those_of_the_tables() {
        // Abramowitz and Stegun, tables 5.1 and 5.4.
        for (n, x, want) in [
            (1, 0.5, 0.559_773_595),
            (1, 1.0, 0.219_383_934),
            (1, 2.0, 0.048_900_511),
            (2, 0.5, 0.326_643_9),
            (2, 1.0, 0.148_495_5),
            (3, 1.0, 0.109_691_967),
            (4, 1.0, 0.086_062_491),
        ] {
            assert!((e(n, x) - want).abs() < 2e-7, "E{n}({x}) = {}", e(n, x));
        }
        assert_eq!(e(3, 0.0), 0.5);
    }
    #[test]
    fn heavy_metals_stop_the_beam_sooner() {
        let w = Target::of(&TUNGSTEN, 19.3, 2.0, [0.71, 0.2e-9, 0.41]);
        let si = Target::of(&SILICON, 2.33, 2.0, [0.44, 2.7e-9, 0.204]);
        // By hand: elastic paths of 0.22 and 2.5 nm, of which 0.16 and 0.073 of the direction is lost each time.
        assert!((w.straight * 1e9 - 1.38).abs() < 0.05, "{w:?}");
        assert!((si.straight * 1e9 - 34.4).abs() < 1.0, "{si:?}");
        // Kanaya and Okayama: 18 and 103 nm.
        assert!((3.0 * w.reach * 1e9 - 18.2).abs() < 0.5, "{w:?}");
        assert!((3.0 * si.reach * 1e9 - 101.0).abs() < 3.0, "{si:?}");
    }
    /// Signal of single points of simple solids. `lean` of the detector is given.
    fn point(
        solids: Vec<Solid>,
        m: Target,
        eye: Vec3,
        at: Vec3,
        detector: Vec3,
        lean: f64,
        n: usize,
    ) -> [f64; 2] {
        let mut s =
            Scene::new(solids, vec![], vec![Matter::Diffuse { colour: [1.0; 3] }], vec![], Sky::even(0.0));
        s.targets = vec![m];
        let up = if eye[0] == at[0] && eye[1] == at[1] { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] };
        let c = Camera::look(eye, at, up, 0.1, 1.0);
        let b = Beam { detector, above: -dot(c.into, detector), lean, ..by_hand::plain() };
        let mut dice = Dice::new(7);
        let (mut sum, mut square) = (0.0, 0.0);
        for _ in 0..n {
            let x = s.signal(c.ray(0.0, 0.0), &mut dice, &b, 0.0);
            sum += x;
            square += x * x;
        }
        let mean = sum / n as f64;
        [mean, ((square / n as f64 - mean * mean) / n as f64).sqrt()]
    }
    fn block(low: Vec3, high: Vec3) -> Solid {
        let centre = [0, 1, 2].map(|k| 0.5 * (low[k] + high[k]));
        let half = [0, 1, 2].map(|k| 0.5 * (high[k] - low[k]));
        Solid { kind: Kind::Box, centre, half, id: 1, ..Default::default() }
    }
    const WIDE: f64 = 5e-6;
    #[test]
    fn a_tilted_face_is_brighter_by_the_formula() {
        let m = Target::of(&SILICON, 2.33, 2.0, [0.44, 2.7e-9, 0.204]);
        let floor = || vec![block([-WIDE, -WIDE, -WIDE], [WIDE, WIDE, 0.0])];
        let d = crate::matter::unit([0.3, 0.6, 0.7]);
        for tilt in [0.0f64, 30.0, 60.0, 75.0] {
            let (s, c) = tilt.to_radians().sin_cos();
            let eye = [0.0, -2e-6 * s, 2e-6 * c];
            let [got, noise] = point(floor(), m, eye, [0.0; 3], d, 0.6, 60_000);
            let b = Beam { detector: d, above: d[2] * c - d[1] * s, lean: 0.6, ..by_hand::plain() };
            let want = m.tilted(c, d[2], &b);
            assert!((got - want).abs() < 4.0 * noise + 1e-3 * want, "{tilt}: {got} {want} {noise}");
        }
        // A flat face that looks at the beam gives what was measured.
        let b = Beam { detector: d, above: 0.4, lean: 0.6, ..by_hand::plain() };
        assert!((m.tilted(1.0, 0.4, &b) - 0.44).abs() < 1e-12);
    }
    #[test]
    fn an_edge_glows_by_the_sum_over_a_quarter_space() {
        let m = Target::of(&SILICON, 2.33, 2.0, [0.44, 2.7e-9, 0.204]);
        for away in [0.5e-9, 3e-9, 10e-9, 40e-9] {
            let step = vec![block([-WIDE, -WIDE, -WIDE], [0.0, WIDE, 0.0])];
            let at = [-away, 0.0, 0.0];
            let [got, noise] = point(step, m, [-away, 0.0, 2e-6], at, [0.0, 0.0, 1.0], 0.0, 60_000);
            let want = by_hand::edge(&m, away) * 0.44;
            assert!((got - want).abs() < 4.0 * noise + 3e-3 * want, "{away}: {got} {want} {noise}");
        }
    }
    #[test]
    fn a_wall_throws_a_shadow() {
        let m = Target::of(&TUNGSTEN, 19.3, 2.0, [0.71, 0.2e-9, 0.41]);
        for away in [0.1e-6, 0.3e-6, 1e-6] {
            let both = vec![
                block([-9e-5, -9e-5, -1e-6], [9e-5, 9e-5, 0.0]),
                block([away, -9e-5, 0.0], [away + 1e-6, 9e-5, 0.4e-6]),
            ];
            let mut s = [0.0; 2];
            for (k, solids) in [both.clone(), vec![both[0]]].into_iter().enumerate() {
                s[k] = point(solids, m, [0.0, 0.0, 2e-6], [0.0; 3], [0.0, 0.0, 1.0], 0.0, 40_000)[0];
            }
            let want = by_hand::beside_wall(0.4e-6, away);
            assert!((s[0] / s[1] - want).abs() < 0.02, "{away}: {} {want}", s[0] / s[1]);
        }
    }
}
