//! E05: does the picture on screen show the solids, and the light, that the double-precision tracer finds?
use gnostic_experiments::stage::{Stage, Studio, camera};
use gnostic_reference::{Kind, Rgb};
use gnostic_render::{Gpu, Shot, Tracer};
use gnostic_store::Fixtures;
use gnostic_world::Gate;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub view: String,
    pub samples: [u32; 2],
    pub rms: f64,
    pub mean: f64,
    pub noise: [f64; 2],
    pub highlights: usize,
}
/// Few pixels with many samples for light, many pixels for shapes.
const SIZE: [usize; 2] = [40, 25];
const FINE: [usize; 2] = [480, 300];
const LIMIT: f64 = 0.02;
/// Pixels by which a face may be out of place.
const PLACE: f64 = 0.02;

pub fn verify(f: &Fixtures, refine: u32) -> Result<(Vec<Row>, Vec<Gate>), String> {
    let stage = Stage::read(f)?;
    let gpu = pollster::block_on(Gpu::headless_full())?;
    let mut tracer = Tracer::new(&gpu);
    let (mut rows, mut gates) = (vec![], vec![]);
    let copper = |k: &dyn Fn(&gnostic_reference::Solid) -> bool| {
        stage.model.solids.iter().filter(|s| k(s)).map(|s| s.volume()).sum::<f64>()
    };
    let round = copper(&|s| s.kind == Kind::Ball);
    // Sixteen balls of radius r cut flat at h above and below: 2 pi (r^2 h - h^3 / 3) each.
    let want = 16.0 * 2.0 * std::f64::consts::PI * (0.225f64.powi(2) * 0.125 - 0.125f64.powi(3) / 3.0);
    gates.push(Gate::within("E05 solids", "volume of the balls", "mm3", want, round * 1e9, 1e-9, "by hand"));
    gates.push(Gate::at_most(
        "E05 solids",
        "light in a closed hole under a sky of 1, on the graphics card",
        "",
        1e-4,
        closed_hole(&gpu, &mut tracer)?,
        "0 in double precision; single precision may lose a ray at a corner, far below the 2 % of docket 5",
    ));
    // The stops, and one place that no stop shows: inside a plated hole, looking at its wall.
    let mut views = stage.anchors.clone();
    let mut inside = stage.anchors[1].clone();
    (inside.name, inside.orbit.focus[2], inside.orbit.distance) = ("Inside the supply pad", -0.6e-3, 0.45e-3);
    inside.orbit.tilt = 0.9;
    views.push(inside);
    for a in &views {
        let scene = stage.scene(&Studio::around(&a.orbit, a.cut), a.cut);
        let camera = camera(&a.orbit, SIZE[0] as f64 / SIZE[1] as f64);
        let shot = Shot {
            camera,
            size: SIZE.map(|x| x as u32),
            seed: 3,
            bounces: gnostic_reference::BOUNCES,
            ceiling: 0.0,
        };
        let case = format!("E05 {}", a.name);
        // What stands behind the middle of every pixel.
        tracer.picture(&gpu, &scene, &Shot { size: FINE.map(|x| x as u32), ..shot }, 1)?;
        let seen = tracer.seen(&gpu)?;
        let (mut wrong, mut far, mut edges) = (0, 0f64, 0);
        for (k, s) in seen.iter().enumerate() {
            // What double precision finds `dx` and `dy` pixels beside the middle: distance, part, cell, and how far
            // apart two faces a metre from each other along the ray are across the surface, in pixels.
            let own = |dx: f64, dy: f64| {
                let x = 2.0 * ((k % FINE[0]) as f64 + 0.5 + dx) / FINE[0] as f64 - 1.0;
                let y = 1.0 - 2.0 * ((k / FINE[0]) as f64 + 0.5 + dy) / FINE[1] as f64;
                let ray = camera.ray(x, y);
                let pixel = 2.0 * (a.orbit.wide / 2.0).tan() / FINE[0] as f64;
                scene.hit(&ray, 0.0, f64::INFINITY).map(|h| {
                    let facing = gnostic_frames::dot(ray.along, h.normal).abs();
                    (h.t, scene.solids[h.solid as usize].id, h.cell, facing / (h.t * pixel))
                })
            };
            // Pixels between the two faces, if they belong to the same part.
            let apart = |own: Option<(f64, u32, Option<[u32; 2]>, f64)>| match (own, s) {
                (None, None) => Some(0.0),
                (Some((t, id, cell, k)), Some(s)) if id == s.id && cell == s.cell => {
                    Some((s.distance as f64 - t).abs() * k)
                }
                _ => None,
            };
            let Some(mut off) = apart(own(0.0, 0.0)) else {
                wrong += 1;
                continue;
            };
            if off > PLACE {
                // The ray grazes an edge of the part and the two precisions fall on different sides of it. How far must
                // the exact ray move until it meets the face that the screen shows?
                let near = [0.001, 0.002, 0.005, 0.01, 0.02].into_iter().find_map(|r: f64| {
                    let around = (0..8).map(|n| (n as f64 * std::f64::consts::FRAC_PI_4).sin_cos());
                    let best = around.filter_map(|(y, x)| apart(own(r * x, r * y))).fold(f64::MAX, f64::min);
                    (r + best <= PLACE).then_some(r + best)
                });
                edges += near.is_some() as u32;
                off = near.unwrap_or(off);
            }
            far = far.max(off);
        }
        let share = wrong as f64 / seen.len() as f64;
        gates.push(Gate::at_most(
            &case,
            "pixels where screen and reference name different things",
            "",
            0.001,
            share,
            &format!("{wrong} of {} pixels, all on edges", seen.len()),
        ));
        gates.push(Gate::at_most(
            &case,
            "largest error in the place of a face",
            "px",
            PLACE,
            far,
            &format!("single against double precision; {edges} pixels graze an edge of the part itself"),
        ));
        // Enough samples that the noise of each picture is well below the limit.
        let need = |noise: f64, n: u32| {
            ((n as f64 * (noise / (0.4 * LIMIT)).powi(2)) as u32).clamp(n, 32768 * refine)
        };
        let mean = |p: &[Rgb], over: &[usize]| {
            over.iter().map(|k| p[*k].iter().sum::<f64>()).sum::<f64>() / (3 * over.len().max(1)) as f64
        };
        let all: Vec<usize> = (0..SIZE[0] * SIZE[1]).collect();
        // Over the same colours as the RMS difference. The card keeps the variance of green only, so its noise is taken
        // from the reference's, which has all three.
        let noise = |i: &gnostic_reference::Image, over: &[usize]| {
            let all: f64 = over.iter().map(|k| i.variance[*k].iter().sum::<f64>() / 3.0).sum();
            (all / over.len().max(1) as f64).sqrt() / mean(&i.mean, over)
        };
        let trial = scene.picture(&camera, SIZE[0], SIZE[1], 64, 5);
        // Highlights carry most of the noise and are compared by their mean alone.
        let (plain, bright): (Vec<usize>, Vec<usize>) =
            all.iter().partition(|k| trial.mean[**k].iter().all(|c| *c < 1.0));
        let n = need(noise(&trial, &plain), 64).next_multiple_of(16);
        let (cpu, screen) = std::thread::scope(|t| {
            let cpu = t.spawn(|| scene.picture(&camera, SIZE[0], SIZE[1], n, 6));
            let screen = tracer.picture(&gpu, &scene, &shot, 2 * n);
            (cpu.join(), screen)
        });
        let (cpu, screen) = (cpu.map_err(|_| "the reference stopped")?, screen?);
        let square: f64 = plain
            .iter()
            .map(|k| (0..3).map(|c| (screen.mean[*k][c] - cpu.mean[*k][c]).powi(2)).sum::<f64>() / 3.0)
            .sum();
        let row = Row {
            view: a.name.into(),
            samples: [2 * n, n],
            rms: (square / plain.len().max(1) as f64).sqrt() / mean(&cpu.mean, &plain),
            mean: mean(&screen.mean, &plain) / mean(&cpu.mean, &plain),
            noise: [noise(&cpu, &plain) / 2f64.sqrt(), noise(&cpu, &plain)],
            highlights: bright.len(),
        };
        let basis = format!(
            "docket 5; {} and {n} samples, own noise {:.1e} and {:.1e}, no denoising",
            2 * n,
            row.noise[0],
            row.noise[1]
        );
        gates.push(Gate::at_most(
            &case,
            "screen against the double-precision path reference, RMS radiance",
            "",
            LIMIT,
            row.rms,
            &basis,
        ));
        gates.push(Gate::within(
            &case,
            "mean radiance, screen over reference",
            "",
            1.0,
            row.mean,
            0.005,
            &basis,
        ));
        rows.push(row);
    }
    Ok((rows, gates))
}
/// The mean light inside a hole with lids on both ends and white walls: how often a ray slips through a corner.
fn closed_hole(gpu: &Gpu, tracer: &mut Tracer) -> Result<f64, String> {
    use gnostic_reference::{Camera, Hole, Matter, Scene, Sky, Solid};
    let slab = |z: f64, half: f64, holes: [u32; 2]| Solid {
        kind: Kind::Box,
        centre: [0.0, 0.0, z],
        half: [2.0, 2.0, half],
        turn: 0.0,
        holes,
        matter: 0,
        id: 1,
    };
    let solids = vec![slab(0.0, 0.5, [0, 1]), slab(-0.6, 0.1, [0, 0]), slab(0.6, 0.1, [0, 0])];
    let holes = vec![Hole { at: [0.5, 0.0], half: [0.25; 2], round: true }];
    let s = Scene::new(solids, holes, vec![Matter::Diffuse { colour: [1.0; 3] }], vec![], Sky::even(1.0));
    let camera = Camera::look([0.4, 0.05, 0.1], [0.6, 0.0, -0.1], [0.0, 0.0, 1.0], 1.2, 1.0);
    let shot = Shot { camera, size: [64, 64], seed: 3, bounces: 16, ceiling: 0.0 };
    let p = tracer.picture(gpu, &s, &shot, 256)?;
    Ok(p.mean.iter().map(|c| c[0]).sum::<f64>() / p.mean.len() as f64)
}
