//! E05: does the picture on screen show the solids, and the light, that the double-precision tracer finds?
use gnostic_experiments::stage::{Anchor, Stage, Studio, camera, photograph, stops};
use gnostic_reference::{Kind, Rgb, Scene};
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

/// What is drawn: the solids as they are, or as they look in light or under electrons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drawn {
    Plain,
    Light,
    Electrons,
}
/// The array from so close that electrons show it, as where the eye goes in from the stop: 6 micrometres of it.
fn close(stage: &Stage) -> Anchor {
    let mut a = stage.anchors[stops::ARRAY].clone();
    a.name = "Memory array, 6 um of it";
    a.orbit.distance = 3e-6 / (0.5 * a.orbit.wide).tan();
    a
}
/// Places where shapes and surfaces are drawn that hardly show from the stops: the rough wall of a hole and the teeth of a foil
/// on a cut, laminate between contacts, and the bowed rim of a capacitor's end.
fn details(stage: &Stage) -> Result<Vec<Anchor>, String> {
    let nearer = |stop: usize, name: &'static str, across: f64| {
        let mut a = stage.anchors[stop].clone();
        a.name = name;
        a.orbit.distance = 0.5 * across / (0.5 * a.orbit.wide).tan();
        a
    };
    let chip = &stage.anchors[stops::CHIP].orbit;
    let mut rim = nearer(stops::CHIP, "Rim of a capacitor's end", 1.6e-3);
    let ends = stage.dressed(chip, &Studio::around(chip, None), None).solids;
    let far = |s: &gnostic_reference::Solid| gnostic_frames::norm(gnostic_frames::sub(s.centre, chip.focus));
    let end = ends
        .iter()
        .filter(|s| s.kind == Kind::Cushion && s.seam > 0.0)
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .ok_or("no capacitor")?;
    (rim.orbit.focus, rim.orbit.tilt) = (end.centre, 0.35);
    rim.orbit.focus[2] += end.half[2];
    Ok(vec![
        nearer(stops::VIA, "Wall of the via", 0.45e-3),
        nearer(stops::EDGE, "Laminate between contacts", 2.4e-3),
        rim,
    ])
}

pub fn verify(f: &Fixtures, refine: u32) -> Result<(Vec<Row>, Vec<Gate>), String> {
    let stage = Stage::read(f)?;
    let gpu = pollster::block_on(Gpu::headless_full())?;
    let mut tracer = Tracer::new(&gpu);
    let (mut rows, mut gates) = (vec![], vec![]);
    let copper = |k: &dyn Fn(&gnostic_reference::Solid) -> bool| {
        stage.model.solids.iter().filter(|s| k(s)).map(|s| s.volume()).sum::<f64>()
    };
    let round = copper(&|s| s.kind == Kind::Ball);
    // 36 balls of radius r cut flat at h above and below: 2 pi (r^2 h - h^3 / 3) each.
    let want = 36.0 * 2.0 * std::f64::consts::PI * (0.225f64.powi(2) * 0.125 - 0.125f64.powi(3) / 3.0);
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
    let mut inside = stage.anchors[stops::SUPPLY].clone();
    (inside.name, inside.orbit.focus[2], inside.orbit.distance) = ("Inside the supply pad", -0.6e-3, 0.45e-3);
    inside.orbit.tilt = 0.9;
    views.push(inside);
    gates.extend(crate::micro::verify(&gpu, &mut tracer)?);
    // The plain solids everywhere, and what is drawn for the eye, with its lens, at every stop.
    let close = close(&stage);
    let mut looks: Vec<_> = stage.anchors[..stops::CELL].iter().map(|a| (a, Drawn::Light)).collect();
    let details = details(&stage)?;
    looks.extend(details.iter().map(|a| (a, Drawn::Light)));
    looks.extend([(&close, Drawn::Electrons), (&stage.anchors[stops::CELL], Drawn::Electrons)]);
    for (a, drawn) in views.iter().map(|a| (a, Drawn::Plain)).chain(looks) {
        let dressed = drawn != Drawn::Plain;
        // The plain solids keep the even light in which they were first measured. The dark room of the looks leaves only
        // noise in a hole.
        let set = if dressed { Studio::around } else { Studio::even };
        let studio = set(&a.orbit, a.cut);
        let plain = stage.scene(&studio, a.cut);
        let aspect = SIZE[0] as f64 / SIZE[1] as f64;
        let camera = camera(&a.orbit, aspect);
        let (scene, taken) = match drawn {
            Drawn::Plain => (plain.clone(), camera),
            Drawn::Light => {
                (stage.dressed(&a.orbit, &studio, a.cut), photograph(&a.orbit, a.cut, None, aspect))
            }
            Drawn::Electrons => {
                (stage.electrons(&a.orbit, &studio, a.cut), photograph(&a.orbit, a.cut, None, aspect))
            }
        };
        let shot = Shot {
            camera: taken,
            size: SIZE.map(|x| x as u32),
            seed: 3,
            bounces: gnostic_reference::BOUNCES,
            ceiling: 0.0,
        };
        let case = format!("E05 {}{}", a.name, if dressed { ", as it looks" } else { "" });
        // What stands behind the middle of every pixel.
        tracer.picture(&gpu, &scene, &Shot { size: FINE.map(|x| x as u32), ..shot }, 1)?;
        let seen = tracer.seen(&gpu)?;
        if dressed {
            gates.push(same_parts(&stage, &plain, &scene, &camera, &seen, &case));
        }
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
            ((n as f64 * (noise / (0.4 * LIMIT)).powi(2)) as u32).clamp(n, 131072 * refine)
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
        let trial = scene.picture(&taken, SIZE[0], SIZE[1], 64, 5);
        // Highlights carry most of the noise and are compared by their mean alone.
        let (plain, bright): (Vec<usize>, Vec<usize>) =
            all.iter().partition(|k| trial.mean[**k].iter().all(|c| *c < 1.0));
        let n = need(noise(&trial, &plain), 64).next_multiple_of(16);
        let (cpu, screen) = std::thread::scope(|t| {
            let cpu = t.spawn(|| scene.picture(&taken, SIZE[0], SIZE[1], n, 6));
            let screen = tracer.picture(&gpu, &scene, &shot, 2 * n);
            (cpu.join(), screen)
        });
        let (cpu, screen) = (cpu.map_err(|_| "the reference stopped")?, screen?);
        let square: f64 = plain
            .iter()
            .map(|k| (0..3).map(|c| (screen.mean[*k][c] - cpu.mean[*k][c]).powi(2)).sum::<f64>() / 3.0)
            .sum();
        let row = Row {
            view: case.trim_start_matches("E05 ").into(),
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
/// What is drawn for the eye must stay where the solvers' parts are. Where the two pictures show another part or
/// another place, the part that is seen must lie within `rounding` of the solvers' part of that name, and the part that
/// should be there within the same distance of its drawn shape. Ink, solder and the ends of the capacitors are left
/// out: only the eye has them in that shape. Light shows the cells as one face, which here goes by one name; electrons
/// show each of them, and only the oxide around them, which is etched back, is left out.
fn same_parts(
    stage: &Stage,
    plain: &Scene,
    drawn: &Scene,
    camera: &gnostic_reference::Camera,
    seen: &[Option<gnostic_render::Seen>],
    case: &str,
) -> Gate {
    use gnostic_frames::{scale, sub};
    let electrons = drawn.beam.is_some();
    // In light: rounded edges, slopes and the sinking of the film between two tracks, at most the copper and its film.
    // Under electrons nothing is rounded.
    let rounding = if electrons { 1e-9 } else { 45e-6 };
    let kind = |id: u32| stage.entity(id).map_or("", |e| e.kind);
    let own: &[&str] =
        if electrons { &["insulator"] } else { &["legend", "solder", "terminal", "capacitor"] };
    let rod = stage.model.find("storage rod").unwrap_or(0);
    let named = |id: u32| if !electrons && kind(id) == "cell" { rod } else { id };
    let near = |scene: &Scene, at: [f64; 3], id: u32| {
        (0..27).filter(|n| *n != 13).any(|n| {
            let d = [n % 3, n / 3 % 3, n / 9].map(|x| x as f64 - 1.0);
            let d = scale(d, 1.0 / gnostic_frames::norm(d));
            let ray = gnostic_reference::Ray { from: sub(at, scale(d, rounding)), along: d };
            let mut t = 0.0;
            while let Some(h) = scene.hit(&ray, t, 2.0 * rounding) {
                if named(scene.solids[h.solid as usize].id) == id {
                    return true;
                }
                t = h.t + 1e-4 * rounding;
            }
            false
        })
    };
    // A part may end just where the cut runs, as a post does at the die's face. It is there all the same.
    let whole = [plain, drawn].map(|s| Scene { clips: vec![], ..s.clone() });
    // Where a track runs into a pad both have one face, and only one of the two is met. So a part that is missing is asked
    // for once more by itself.
    let mut alone = std::collections::BTreeMap::new();
    let mut by_itself = |k: usize, at: [f64; 3], id: u32| {
        let part = alone.entry((k, id)).or_insert_with(|| {
            let mut solids: Vec<_> = whole[k].solids.iter().filter(|s| s.id == id).copied().collect();
            let bvh = gnostic_reference::Bvh::build(&mut solids);
            Scene { solids, bvh, lattices: vec![], ..whole[k].clone() }
        });
        !part.solids.is_empty() && near(part, at, id)
    };
    let mut wrong = 0;
    let mut asked = 0;
    let mut among = std::collections::BTreeMap::new();
    for (k, s) in seen.iter().enumerate() {
        let x = 2.0 * ((k % FINE[0]) as f64 + 0.5) / FINE[0] as f64 - 1.0;
        let y = 1.0 - 2.0 * ((k / FINE[0]) as f64 + 0.5) / FINE[1] as f64;
        let ray = camera.ray(x, y);
        let here = plain
            .hit(&ray, 0.0, f64::INFINITY)
            .map(|h| (named(plain.solids[h.solid as usize].id), ray.at(h.t)));
        let there = s.as_ref().map(|s| (named(s.id), ray.at(s.distance as f64)));
        let (a, b) = (here.map_or(0, |h| h.0), there.map_or(0, |t| t.0));
        let apart = match (here, there) {
            (Some(h), Some(t)) => gnostic_frames::norm(sub(h.1, t.1)),
            _ => 0.0,
        };
        if own.contains(&kind(a)) || own.contains(&kind(b)) || a == b && apart <= rounding {
            continue;
        }
        asked += 1;
        let fits = here
            .is_none_or(|(id, at)| near(drawn, at, id) || near(&whole[1], at, id) || by_itself(1, at, id))
            && there.is_none_or(|(id, at)| {
                near(plain, at, id) || near(&whole[0], at, id) || by_itself(0, at, id)
            });
        if !fits {
            wrong += 1;
            *among.entry((kind(a), kind(b))).or_insert(0) += 1;
        }
    }
    let (name, out) = if electrons {
        (
            "pixels with a part farther than 1 nm from its place in the plain solids",
            "the etched oxide is left out",
        )
    } else {
        (
            "pixels with a part farther than 45 um from its place in the plain solids",
            "ink, solder and capacitors are left out",
        )
    };
    Gate::at_most(
        case,
        name,
        "",
        0.001,
        wrong as f64 / seen.len() as f64,
        &format!("{wrong} of {} pixels, {among:?}; {asked} show another part or place; {out}", seen.len()),
    )
}
/// The mean light inside a hole with lids on both ends and white walls: how often a ray slips through a corner.
fn closed_hole(gpu: &Gpu, tracer: &mut Tracer) -> Result<f64, String> {
    use gnostic_reference::{Camera, Hole, Matter, Scene, Sky, Solid};
    let slab = |z: f64, half: f64, holes: [u32; 2]| Solid {
        kind: Kind::Box,
        centre: [0.0, 0.0, z],
        half: [2.0, 2.0, half],
        holes,
        id: 1,
        ..Default::default()
    };
    let solids = vec![slab(0.0, 0.5, [0, 1]), slab(-0.6, 0.1, [0, 0]), slab(0.6, 0.1, [0, 0])];
    let holes = vec![Hole { at: [0.5, 0.0], half: [0.25; 2], round: true }];
    let s = Scene::new(solids, holes, vec![Matter::Diffuse { colour: [1.0; 3] }], vec![], Sky::even(1.0));
    let camera = Camera::look([0.4, 0.05, 0.1], [0.6, 0.0, -0.1], [0.0, 0.0, 1.0], 1.2, 1.0);
    let shot = Shot { camera, size: [64, 64], seed: 3, bounces: 16, ceiling: 0.0 };
    let p = tracer.picture(gpu, &s, &shot, 256)?;
    Ok(p.mean.iter().map(|c| c[0]).sum::<f64>() / p.mean.len() as f64)
}
