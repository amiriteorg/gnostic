//! P00. Guided waves: the line's constants from its geometry, the ideal line, the lossy one, and a pulse on it.
pub mod lossy;
pub mod pulse;

use gnostic_circuit::{Drive, Netlist};
use gnostic_coupler::Tick;
use gnostic_world::Gate;
use std::f64::consts::PI;

pub const LIGHT: f64 = 299_792_458.0;
pub const MU0: f64 = 1.256_637_062_12e-6;
pub const EPS0: f64 = 1.0 / (MU0 * LIGHT * LIGHT);
/// Annealed copper at 300 K, as the docket gives it.
pub const COPPER: f64 = 58e6;
pub const FS: f64 = 1e-15;

/// Depth at which a high-frequency current has fallen to 1/e.
pub fn skin_depth(hertz: f64, siemens: f64) -> f64 {
    (1.0 / (PI * hertz * MU0 * siemens)).sqrt()
}

/// Constants per metre of a line whose field stays between two conductors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Constants {
    pub henries: f64,
    pub farads: f64,
    /// Series resistance is `skin * sqrt(f)`.
    pub skin: f64,
    pub siemens: f64,
}
impl Constants {
    pub fn impedance(&self) -> f64 {
        (self.henries / self.farads).sqrt()
    }
    pub fn delay(&self) -> f64 {
        (self.henries * self.farads).sqrt()
    }
}

/// A coaxial cable. Radii in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coax {
    pub core: f64,
    pub shield: f64,
    pub permittivity: f64,
    pub conductivity: f64,
    /// Dielectric conductance per metre.
    pub leak: f64,
}
impl Coax {
    /// The shield radius that gives this impedance.
    pub fn matched(core: f64, ohms: f64, permittivity: f64) -> Self {
        let ratio = (2.0 * PI * ohms * (EPS0 * permittivity / MU0).sqrt()).exp();
        Self { core, shield: core * ratio, permittivity, conductivity: COPPER, leak: 0.0 }
    }
    pub fn constants(&self) -> Constants {
        let l = (self.shield / self.core).ln();
        // Surface resistance is sqrt(pi f mu / sigma), carried by both circumferences.
        let surface = (PI * MU0 / self.conductivity).sqrt();
        Constants {
            henries: MU0 * l / (2.0 * PI),
            farads: 2.0 * PI * EPS0 * self.permittivity / l,
            skin: surface / (2.0 * PI) * (1.0 / self.core + 1.0 / self.shield),
            siemens: self.leak,
        }
    }
    /// Power through the dielectric, by adding up E times H over rings of the cross-section.
    pub fn poynting(&self, volts: f64, amps: f64, rings: usize) -> f64 {
        let l = (self.shield / self.core).ln();
        let h = (self.shield - self.core) / rings as f64;
        (0..rings)
            .map(|k| {
                let r = self.core + (k as f64 + 0.5) * h;
                let (e, m) = (volts / (r * l), amps / (2.0 * PI * r));
                e * m * 2.0 * PI * r * h
            })
            .sum()
    }
}

/// The fixture line: 100 mm, 50 ohms, effective permittivity 3, no loss.
#[derive(Clone, Copy, Debug)]
pub struct Matched {
    pub metres: f64,
    pub ohms: f64,
    pub permittivity: f64,
}
impl Default for Matched {
    fn default() -> Self {
        Self { metres: 0.1, ohms: 50.0, permittivity: 3.0 }
    }
}
impl Matched {
    pub fn seconds(&self) -> f64 {
        self.metres * self.permittivity.sqrt() / LIGHT
    }
    pub fn ticks(&self) -> Tick {
        (self.seconds() / FS).round() as Tick
    }
    /// 1 V behind 50 ohms, switched on at t = 0 over `rise` ticks, into the line and a load. `None` is an open end.
    pub fn netlist(&self, load: Option<f64>, rise: Tick) -> (Netlist, [usize; 2]) {
        use gnostic_circuit::{Action, Program, When};
        let mut n = Netlist::new();
        let (src, near, far, l) = (n.node("source"), n.node("near"), n.node("far"), n.loss("resistors"));
        let level = n.control(0.0);
        n.trigger(
            "on",
            When::At(Program::once(0)),
            vec![Action::Ramp { control: level, delay: 0, ramp: rise, to: 1.0 }],
        );
        n.force(src, Drive::Control(level));
        n.resistor(src, near, self.ohms, 0.0, l);
        n.line(near, far, self.ohms, self.ticks());
        if let Some(r) = load {
            n.resistor(far, 0, r, 0.0, l);
        }
        (n, [near, far])
    }
    /// (tick, near volts, far volts), sampled at every step.
    pub fn trace(&self, load: Option<f64>, rise: Tick, until: Tick, step: Tick) -> Vec<(Tick, f64, f64)> {
        let (n, [near, far]) = self.netlist(load, rise);
        let mut s = n.start(0);
        n.fire(&mut s, &[]);
        let mut out = vec![];
        let mut see = |s: &gnostic_circuit::State| {
            let v = n.instant(s, 300.0, &|_| 0.0).expect("the fixture is solvable").nodes;
            out.push((s.tick, v[near], v[far]));
        };
        see(&s);
        while s.tick < until {
            let to = (s.tick + step).min(until).min(n.next_corner(&s).unwrap_or(Tick::MAX));
            n.step(&mut s, to, FS, 300.0, &|_| 0.0).expect("the fixture is solvable");
            see(&s);
        }
        out
    }
}
/// First time a rising curve passes `level`, by straight lines between samples.
pub fn crossing(curve: impl Iterator<Item = (Tick, f64)>, level: f64) -> Option<f64> {
    let mut last: Option<(Tick, f64)> = None;
    for (t, v) in curve {
        if v >= level {
            return Some(match last {
                Some((a, x)) => a as f64 + (t - a) as f64 * (level - x) / (v - x),
                None => t as f64,
            });
        }
        last = Some((t, v));
    }
    None
}

pub fn verify(refine: u32) -> Vec<Gate> {
    let line = Matched::default();
    let step = 4_000 / refine as Tick;
    let (rise, d) = (10_000, line.ticks());
    let mut g = vec![];
    let c = "P00 line";
    let matched = line.trace(Some(50.0), rise, 3 * d, step);
    // Half of the final level, less half the rise time, is when the front started to arrive.
    let t = crossing(matched.iter().map(|p| (p.0, p.2)), 0.25).unwrap_or(f64::NAN) - 0.5 * rise as f64;
    let exact = line.seconds() * 1e12;
    g.push(Gate::within(
        c,
        "matched: first arrival at the far end",
        "ps",
        exact,
        t * 1e-3,
        0.01 * exact,
        "l sqrt(eps) / c",
    ));
    g.push(Gate::within(
        c,
        "matched: arrival against the docket's 578 ps",
        "ps",
        578.0,
        t * 1e-3,
        1.0,
        "docket 03 section 3",
    ));
    let last = matched.last().unwrap();
    g.push(Gate::within(c, "matched: far end level", "V", 0.5, last.2, 1e-6, "voltage divider"));
    let echo = |load| {
        let p = line.trace(load, rise, 3 * d, step);
        // The wave that comes back, over the wave that went out.
        (p.last().unwrap().1 - 0.5) / 0.5
    };
    g.push(Gate::within(c, "matched: reflection", "1", 0.0, echo(Some(50.0)), 1e-9, "(Z - Z0) / (Z + Z0)"));
    g.push(Gate::within(c, "open end: reflection", "1", 1.0, echo(None), 1e-9, "(Z - Z0) / (Z + Z0)"));
    g.push(Gate::within(
        c,
        "shorted end: reflection",
        "1",
        -1.0,
        echo(Some(1e-9)),
        1e-9,
        "(Z - Z0) / (Z + Z0)",
    ));
    g.push(Gate::within(
        c,
        "100 ohm end: reflection",
        "1",
        1.0 / 3.0,
        echo(Some(100.0)),
        1e-9,
        "(Z - Z0) / (Z + Z0)",
    ));

    // The same line in the coupled runner, where every joule has to be accounted for, also those under way in the line.
    let block =
        gnostic_circuit::Block::new("line", line.netlist(None, rise).0, vec![], &[("source", 0)], step);
    let settings = gnostic_coupler::Settings { max_window: 50_000, ..Default::default() };
    let run = gnostic_coupler::Runner::new(vec![Box::new(block)], vec![], FS, 0, 10_000, settings)
        .map_err(|e| e.to_string())
        .and_then(|mut r| r.run(3 * d, |_, _| {}).map(|_| r).map_err(|e| e.to_string()));
    let (off, gross) = run.map_or((f64::NAN, f64::NAN), |r| (r.audit().imbalance, r.audit().gross));
    g.push(Gate::at_most(
        c,
        "open end: energy out of balance",
        "pJ",
        1e-3 * gross * 1e12,
        off.abs() * 1e12,
        "0.1% of the source energy",
    ));

    let c = "P00 cable";
    let coax = Coax { leak: 1.45e-3, ..Coax::matched(0.25e-3, 50.0, 3.0) };
    let k = coax.constants();
    g.push(Gate::within(c, "impedance from the radii", "ohm", 50.0, k.impedance(), 1e-9, "Coax::matched"));
    g.push(Gate::within(
        c,
        "delay of 100 mm from the radii",
        "ps",
        exact,
        k.delay() * 1e11,
        1e-6,
        "sqrt(L C)",
    ));
    let power = coax.poynting(0.5, 0.01, 2000 * refine as usize);
    g.push(Gate::within(
        c,
        "power through the cross-section",
        "W",
        0.005,
        power,
        5e-9,
        "terminal volts x amperes",
    ));
    g.push(Gate::within(
        c,
        "copper skin depth at 1 GHz",
        "um",
        2.09,
        skin_depth(1e9, COPPER) * 1e6,
        0.005,
        "docket 03, P00",
    ));
    let found = lossy::skin_depth_by_diffusion(1e9, COPPER, 200 * refine as usize) * 1e6;
    g.push(Gate::within(
        c,
        "skin depth from the diffusion equation",
        "um",
        skin_depth(1e9, COPPER) * 1e6,
        found,
        0.0209,
        "1%, sqrt(1 / (pi f mu s))",
    ));
    // About 80 cells to a wavelength at every frequency.
    let cells = |f: f64| (460.0 * refine as f64 * f / 1e9) as usize;
    let fall = |k: &Constants| {
        let error = |n: usize| (lossy::measure(k, 2e9, 1.0, n).0 / lossy::exact(k, 2e9).0 - 1.0).abs();
        error(cells(1e9)) / error(cells(2e9))
    };
    g.push(Gate::at_least(
        c,
        "leak only: error falls when the cells are halved",
        "1",
        3.0,
        fall(&Constants { skin: 0.0, ..k }),
        "second order gives 4",
    ));
    // The skin effect is a half derivative in time. Straight-line steps resolve it to order 3/2, not 2.
    g.push(Gate::within(
        c,
        "with skin effect: error falls when the cells are halved",
        "1",
        2f64.powf(1.5),
        fall(&k),
        0.3,
        "order 2 - 1/2 for a half derivative",
    ));
    for f in [0.5e9, 1e9, 2e9] {
        let (exact, got) = (lossy::exact(&k, f), lossy::measure(&k, f, 1.0, cells(f)));
        let tag = |what: &str| format!("lossy line at {} GHz: {what}", f / 1e9);
        g.push(Gate::within(
            c,
            &tag("attenuation"),
            "Np/m",
            exact.0,
            got.0,
            0.01 * exact.0,
            "1%, telegrapher closed form",
        ));
        g.push(Gate::within(
            c,
            &tag("delay"),
            "ns/m",
            exact.1 * 1e9,
            got.1 * 1e9,
            0.01 * exact.1 * 1e9,
            "1%, telegrapher closed form",
        ));
    }
    g
}

#[cfg(test)]
mod tests {
    #[test]
    fn gates() {
        let g = super::verify(1);
        g.iter().for_each(|g| println!("{g}"));
        assert!(g.iter().all(|g| g.passed()));
    }
}
