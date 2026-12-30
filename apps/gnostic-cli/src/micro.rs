//! E05: the electron microscope on shapes so simple that its brightness can be worked out by hand.
use gnostic_board::scan;
use gnostic_reference::electron::by_hand;
use gnostic_reference::{Beam, Camera, Kind, Matter, Scene, Sky, Solid, Target, matter::unit};
use gnostic_render::{Gpu, Shot, Tracer};
use gnostic_world::Gate;

const CASE: &str = "E05 electron microscope, simple shapes";
const LIMIT: f64 = 0.02;
const WIDE: f64 = 5e-6;

fn block(low: [f64; 3], high: [f64; 3]) -> Solid {
    let centre = [0, 1, 2].map(|k| 0.5 * (low[k] + high[k]));
    let half = [0, 1, 2].map(|k| 0.5 * (high[k] - low[k]));
    Solid { kind: Kind::Box, centre, half, id: 1, ..Default::default() }
}
/// Brightness along a line of `n` places, each a pixel of its own: `x` runs from `from` to `to` across the picture.
struct Line {
    eye: [f64; 3],
    at: [f64; 3],
    /// Half the width of the picture at the place looked at.
    half: f64,
    n: u32,
}
fn along(
    gpu: &Gpu,
    tracer: &mut Tracer,
    solids: Vec<Solid>,
    m: Target,
    beam: Beam,
    line: &Line,
) -> Result<Vec<f64>, String> {
    let grey = vec![Matter::Diffuse { colour: [1.0; 3] }];
    let mut s = Scene::new(solids, vec![], grey, vec![], Sky::even(0.0));
    (s.targets, s.beam) = (vec![m], Some(beam));
    let far = gnostic_frames::norm(gnostic_frames::sub(line.at, line.eye));
    let up = if line.eye[1] == line.at[1] { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] };
    let camera = Camera::look(line.eye, line.at, up, 2.0 * (line.half / far).atan(), line.n as f64 / 8.0);
    let shot = Shot { camera, size: [line.n, 8], seed: 5, bounces: 1, ceiling: 0.0 };
    let p = tracer.picture(gpu, &s, &shot, 65536)?;
    let n = line.n as usize;
    Ok((0..n).map(|x| (0..8).map(|y| p.mean[y * n + x][1]).sum::<f64>() / 8.0).collect())
}
/// The place of the middle of pixel `k` of a line.
fn place(l: &Line, k: usize) -> f64 {
    l.at[0] + l.half * (2.0 * (k as f64 + 0.5) / l.n as f64 - 1.0)
}

pub fn verify(gpu: &Gpu, tracer: &mut Tracer) -> Result<Vec<Gate>, String> {
    let plain = by_hand::plain();
    let mut gates = vec![];
    // A flat face at eight tilts. Seen from so far away that all pixels see it at one angle.
    let d = unit([0.3, 0.6, 0.7]);
    let mut worst = 0f64;
    for tilt in [0.0f64, 15.0, 30.0, 45.0, 60.0, 70.0, 75.0, 80.0] {
        let (s, c) = tilt.to_radians().sin_cos();
        let line = Line { eye: [0.0, -4e-5 * s, 4e-5 * c], at: [0.0; 3], half: 2e-8, n: 8 };
        let beam = Beam { detector: d, above: d[2] * c - d[1] * s, lean: 0.6, ..plain };
        let floor = vec![block([-WIDE, -WIDE, -WIDE], [WIDE, WIDE, 0.0])];
        let got = along(gpu, tracer, floor, scan::silicon(), beam, &line)?;
        let want = scan::silicon().tilted(c, d[2], &beam);
        worst = got.iter().map(|g| (g / want - 1.0).abs()).fold(worst, f64::max);
    }
    gates.push(Gate::at_most(
        CASE,
        "brightness of a flat face at 0 to 80 degrees, against its formula",
        "",
        LIMIT,
        worst,
        "silicon, detector to one side; largest of 8 tilts",
    ));
    // The upper edge of a high step, from 1 to 63 nanometres away.
    let step = vec![block([-WIDE, -WIDE, -WIDE], [0.0, WIDE, 0.0])];
    let line = Line { eye: [-32e-9, 0.0, 2e-5], at: [-32e-9, 0.0, 0.0], half: 32e-9, n: 32 };
    let m = scan::silicon();
    let got = along(gpu, tracer, step, m, plain, &line)?;
    let flat = m.tilted(1.0, 1.0, &plain);
    // Each pixel is 2 nm wide: the mean of three places in it, after Simpson.
    let want = |k: usize| {
        let x = -place(&line, k);
        let at = |o: f64| by_hand::edge(&m, x + o);
        flat * (at(-0.98e-9) + 4.0 * at(0.0) + at(0.98e-9)) / 6.0
    };
    let off: f64 = (0..got.len()).map(|k| (got[k] / want(k) - 1.0).powi(2)).sum();
    gates.push(Gate::at_most(
        CASE,
        "glow of an edge, against the sum over a quarter space",
        "",
        LIMIT,
        (off / got.len() as f64).sqrt(),
        &format!(
            "silicon, 32 places 1 to 63 nm from the edge, RMS; {:.2} times as bright as the flat beside the edge",
            got[got.len() - 1] / flat
        ),
    ));
    // The floor in front of a long wall 0.4 micrometres high.
    let high = 0.4e-6;
    let wall =
        vec![block([-9e-5, -9e-5, -1e-6], [9e-5, 9e-5, 0.0]), block([1e-6, -9e-5, 0.0], [2e-6, 9e-5, high])];
    let line = Line { eye: [0.5e-6, 0.0, 2e-5], at: [0.5e-6, 0.0, 0.0], half: 0.4e-6, n: 32 };
    let m = scan::tungsten();
    let got = along(gpu, tracer, wall, Target { grain: 0.0, ..m }, plain, &line)?;
    let flat = m.tilted(1.0, 1.0, &plain);
    let off: f64 = (0..got.len())
        .map(|k| (got[k] / flat - by_hand::beside_wall(high, 1e-6 - place(&line, k))).powi(2))
        .sum();
    gates.push(Gate::at_most(
        CASE,
        "shadow beside a wall, against the view factor of a strip",
        "",
        LIMIT,
        (off / got.len() as f64).sqrt(),
        &format!(
            "tungsten, 32 places 0.1 to 0.9 um from a wall 0.4 um high, RMS; {:.2} of the open floor at the nearest",
            got[got.len() - 1] / flat
        ),
    ));
    Ok(gates)
}
