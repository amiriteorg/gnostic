//! The published fixture and the checks of the CPU model against independent oracles.
use crate::{Action, Film, Observable, Rings, RingsState, model::PLATE};
use gnostic_oracles as oracle;
use gnostic_store::{Check, Diagnostic, History, Model};
use gnostic_world::{FramePoint, Kind, Probe, Quantity, Support};

/// Dark order, gap in nm and radius in mm, as printed in docket 01.
pub const RADII: [(u32, f64, f64); 5] = [
    (1, 275.0, 0.524404),
    (4, 1100.0, 1.048808),
    (9, 2475.0, 1.573211),
    (16, 4400.0, 2.097613),
    (25, 6875.0, 2.622013),
];
/// Lift in nm and reflected fraction at the centre.
pub const CENTRE: [(f64, f64); 3] = [(0.0, 0.0), (137.5, 0.147929), (275.0, 0.0)];
pub const SEED: u64 = 20_260_101;

pub fn on_plate(x: f64, y: f64) -> FramePoint {
    FramePoint { frame: PLATE, at: [x, y, 0.0] }
}

/// Points spread evenly over the aperture's area.
pub fn seeded_points(seed: u64, clear: f64, n: usize) -> Vec<[f64; 2]> {
    let mut rng = oracle::Seeded(seed);
    let mut point = || {
        let (r, a) = (clear * rng.unit().sqrt(), std::f64::consts::TAU * rng.unit());
        [r * a.cos(), r * a.sin()]
    };
    (0..n).map(|_| point()).collect()
}

/// The oracle's reflected and transmitted fractions, sharing nothing with `Film` but its inputs.
pub fn oracle_film(f: &Film, r: f64) -> oracle::Film {
    let gap = oracle::gap(r, f.sphere, f.lift);
    oracle::film_by_round_trips(f.n_glass, f.n_gap, f.n_glass, gap, f.wavelength)
}

pub struct Verified {
    pub history: History<Rings>,
    pub probes: Vec<Probe<Observable>>,
    pub checks: Vec<Check>,
    pub log: Vec<String>,
}

/// Emit the fixture and hold the CPU model to its limits. Uses no GPU.
pub fn verify() -> Result<Verified, Diagnostic> {
    let mut history = History::<Rings>::new(RingsState::default())?;
    let root = history.first().run;
    let nm = |v: f64, kind| Quantity::declared(v / 1e9, kind);
    let mut child = |a| -> Result<_, Diagnostic> {
        let next = Rings::intervene(&history.first().state, a)?;
        history.fork(root, next)
    };
    let quarter = child(Action::Lift(nm(137.5, Kind::Length)))?;
    let half = child(Action::Lift(nm(275.0, Kind::Length)))?;
    let blue = child(Action::Wavelength(nm(450.0, Kind::VacuumWavelength)))?;

    let film = history.first().state.film();
    let mut probes = vec![];
    let mut read = |run, support, observable| -> Result<f64, Diagnostic> {
        let p = Rings::sample(history.get(run).expect("made above"), support, &observable)?;
        let v = p.value.map_or(f64::NAN, |q| q.si);
        probes.push(p);
        Ok(v)
    };

    let mut radii = vec![];
    for (order, _, mm) in RADII {
        radii.push(read(root, Support::Specimen, Observable::DarkRadius { order })? - mm / 1e3);
    }
    let mut centre = vec![];
    for (run, (_, expected)) in [root, quarter, half].into_iter().zip(CENTRE) {
        let at = Support::Point(on_plate(0.0, 0.0));
        centre.push(read(run, at, Observable::ReflectedFraction)? - expected);
    }
    // One bookmark on the plate under ring 4, read in every run, beside the minimum it started on.
    let mark = film.dark_radius(4).expect("inside the aperture");
    for run in [root, quarter, half, blue] {
        let at = Support::Point(on_plate(mark, 0.0));
        read(run, at, Observable::Gap)?;
        read(run, at, Observable::ReflectedFraction)?;
        read(run, Support::Specimen, Observable::DarkRadius { order: 4 })?;
    }

    let points = seeded_points(SEED, film.clear, 1000);
    let radius = |p: &[f64; 2]| p[0].hypot(p[1]);
    let mut rng = oracle::Seeded(SEED + 1);
    let varied: Vec<(Film, f64)> = points
        .iter()
        .map(|p| {
            let (lift, wavelength) = (rng.unit() * 1e-6, 400e-9 + rng.unit() * 300e-9);
            (Film { lift, wavelength, ..film }, radius(p))
        })
        .collect();
    let balance = varied.iter().map(|(f, r)| {
        let o = oracle_film(f, *r);
        (o.reflected + o.transmitted - 1.0).abs().max((f.reflected(*r) + o.transmitted - 1.0).abs())
    });
    let depth = |i: usize, f: &Film, r: f64| (i as f64 / 1000.0 * 3.0 - 1.0) * f.gap(r).min(2e-6);
    let standing = varied.iter().enumerate().map(|(i, (f, r))| {
        let (gap, z) = (oracle::gap(*r, f.sphere, f.lift), depth(i, f, *r));
        f.intensity(*r, z) - oracle::energy_by_matching(f.n_glass, f.n_gap, f.n_glass, gap, f.wavelength, z)
    });
    let averaged = |width: f64, n: usize| {
        let f = film;
        points.iter().filter(move |p| radius(p) + width < f.clear).take(n).map(move |[x, y]| {
            f.reflected_over(*x, *y, width)
                - oracle::mean_over_square(*x, *y, width, 1e-7, |r| oracle_film(&f, r).reflected)
        })
    };
    let nested = gnostic_navigation::stress::Scene::new().measure();
    let checks = vec![
        Check::new("dark ring radii against the printed table, m", 1e-9, radii),
        Check::new("centre reflectance at three lifts against the printed values", 1e-6, centre),
        Check::new(
            "gap against a trigonometric sphere, m",
            1e-18,
            varied.iter().map(|(f, r)| f.gap(*r) - oracle::gap(*r, f.sphere, f.lift)),
        ),
        Check::new(
            "reflectance against summed complex amplitudes, reference case",
            1e-10,
            points.iter().map(|p| film.reflected(radius(p)) - oracle_film(&film, radius(p)).reflected),
        ),
        Check::new(
            "reflectance against summed complex amplitudes, varied lift and wavelength",
            1e-10,
            varied.iter().map(|(f, r)| f.reflected(*r) - oracle_film(f, *r).reflected),
        ),
        Check::new("reflected plus transmitted minus one", 1e-10, balance),
        Check::new("standing wave against matched boundary conditions", 1e-10, standing),
        Check::new("average over a 10 \u{b5}m pixel against supersampling", 1e-6, averaged(10e-6, 60)),
        Check::new(
            "average over a 125 \u{b5}m pixel against supersampling",
            film.over_error(125e-6),
            averaged(125e-6, 25),
        ),
        Check::new(
            "0.182 nm separation under a 1e11 m displacement, relative",
            1e-6,
            [nested.local_error, nested.screen_error],
        ),
    ];
    let log = vec![
        "Closed form evaluated directly. No iteration and no random numbers in the model.".into(),
        format!(
            "Pixel averages keep {} harmonics. Terms left out are below {:.1e}.",
            crate::film::HARMONICS,
            film.tail()
        ),
        format!(
            "Absolute coordinates would misstate the nested separation by a factor of {:.1e}.",
            nested.absolute_error
        ),
    ];
    Ok(Verified { history, probes, checks, log })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_check_passes() {
        let v = verify().unwrap();
        for p in &v.probes {
            println!("{:?} {:?}", p.observable, p.value.map(|q| q.si));
        }
        for c in &v.checks {
            println!("{:<82} worst {:.2e} limit {:.0e} n {}", c.name, c.worst, c.limit, c.samples);
        }
        assert!(v.checks.iter().all(Check::passed));
    }
}
