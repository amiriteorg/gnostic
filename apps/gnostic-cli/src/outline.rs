//! E05: does the line around the selected part run where that part ends, and nowhere else? What is right is worked out
//! in double precision from the part standing alone, not from what the screen's shader makes of it.
use gnostic_experiments::stage::{Stage, Studio, camera, photograph, stops};
use gnostic_frames::{dot, sub};
use gnostic_navigation::Orbit;
use gnostic_reference::{Hit, Kind, Matter, Ray, Scene, Sight, Solid};
use gnostic_render::{Gpu, Overlay, Shot, States, View, Work};
use gnostic_store::Fixtures;
use gnostic_world::Gate;

const SIZE: [usize; 2] = [800, 500];
/// The line's colour, as the screen gets it.
const ORANGE: [f64; 3] = [255.0, 178.0, 36.0];
/// Pixels beside a part that its line may reach.
const REACH: isize = 2;
/// A face goes on where its depth strays from a plane by less than this many pixels.
const SMOOTH: f64 = 0.25;
/// Besides every stop and what it selects: a trace, a via and the printed letters.
const OTHERS: [(usize, &str); 5] = [
    (stops::CHIP, "track558 F.Cu"),
    (stops::EDGE, "track640 F.Cu"),
    (stops::CHIP, "via21 F.Cu"),
    (stops::CHIP, "legend F.SilkS"),
    (stops::BOARD, "legend F.SilkS"),
];

/// The selected part by itself, cut as the scene is.
fn alone(s: &Scene, part: u32, copy: Option<[u32; 2]>) -> Scene {
    let own: Vec<Solid> = match copy {
        // The whole array is one dark block to light.
        _ if part == u32::MAX => {
            let block = |s: &Solid| Solid { kind: Kind::Box, holes: [0; 2], ..*s };
            s.solids.iter().filter(|s| s.kind == Kind::Lattice).map(block).collect()
        }
        Some(copy) => {
            let of = |l: &gnostic_reference::Lattice| {
                let [first, n] = l.parts.map(|n| n as usize);
                let at = [0, 1].map(|k| l.low[k] + copy[k] as f64 * l.pitch[k]);
                let there = move |s: &Solid| Solid {
                    centre: [s.centre[0] + at[0], s.centre[1] + at[1], s.centre[2]],
                    ..*s
                };
                s.solids[first..first + n].iter().filter(|s| s.id == part).map(there).collect::<Vec<_>>()
            };
            s.lattices.iter().flat_map(of).collect()
        }
        None => s.solids.iter().filter(|s| s.id == part && s.sight != Sight::Bounced).copied().collect(),
    };
    let new = Scene::new(own, s.holes.clone(), s.matters.clone(), vec![], s.sky);
    Scene { clips: s.clips.clone(), relief: s.relief.clone(), ..new }
}
/// The scene without the films that one sees through, unless the part is one of them.
fn bare(s: &Scene, part: u32) -> Scene {
    let film = |x: &Solid| matches!(s.matters[x.matter as usize], Matter::Film { .. });
    // Electrons see no film.
    if s.beam.is_some() {
        return s.clone();
    }
    // To light the array is one block, so no lattice has parts whose place in the list would change.
    let rest = s.solids.iter().filter(|x| x.id == part || !film(x)).copied().collect();
    let new = Scene::new(rest, s.holes.clone(), s.matters.clone(), vec![], s.sky);
    Scene { lattices: s.lattices.clone(), clips: s.clips.clone(), relief: s.relief.clone(), ..new }
}
/// What the ray of one pixel meets of the part alone: one over its depth, by which a plane looks plane in a picture,
/// whether nothing stands before it, and whether only more of the same metal does, closer than that is thick. Where
/// a trace runs on into its next stretch there is no end to be seen, so there the line may run on either side.
#[derive(Clone, Copy)]
struct Here {
    inverse: f64,
    open: bool,
    joined: bool,
}
/// The part alone, and whether the picture shows it there by name.
type Pixel = (Option<Here>, bool);
/// How far the depth strays from the best plane over a block of pixels, in pixels.
fn strays(block: &[(f64, f64, f64)], pixel: f64) -> f64 {
    let n = block.len() as f64;
    let mean = |f: &dyn Fn(&(f64, f64, f64)) -> f64| block.iter().map(f).sum::<f64>() / n;
    let (x, y, z) = (mean(&|p| p.0), mean(&|p| p.1), mean(&|p| p.2));
    let (xx, yy) = (mean(&|p| (p.0 - x).powi(2)), mean(&|p| (p.1 - y).powi(2)));
    let (a, b) = (mean(&|p| (p.0 - x) * (p.2 - z)) / xx, mean(&|p| (p.1 - y) * (p.2 - z)) / yy);
    // A change d of 1/z moves a place along its ray by z^2 d, and a pixel is z times its angle wide.
    let off = |p: &(f64, f64, f64)| (p.2 - z - a * (p.0 - x) - b * (p.1 - y)).abs() / (z * pixel);
    block.iter().map(off).fold(0.0, f64::max)
}

pub fn verify(f: &Fixtures) -> Result<Vec<Gate>, String> {
    let (stage, gpu) = (&Stage::read(f)?, &pollster::block_on(Gpu::headless_full())?);
    let mut view = View::new(gpu, gnostic_render::TextureFormat::Rgba8Unorm);
    let states = States::new(gpu, stage.model.entities.len(), 1, 1);
    states.mark(gpu, &vec![0; stage.model.entities.len() + 1]);
    let mut gates = vec![];
    let own = (0..stage.anchors.len()).map(|k| (k, None));
    for (stop, other) in own.chain(OTHERS.map(|(k, n)| (k, Some(n)))) {
        let a = &stage.anchors[stop];
        let name = other.unwrap_or(&a.entity);
        let entity = stage.model.find(name).ok_or_else(|| format!("no part {name}"))?;
        let studio = Studio::around(&a.orbit, a.cut);
        let scene = stage.looks(&a.orbit, &studio, a.cut);
        let copy = a.cell.filter(|_| other.is_none()).map(|c| stage.array.address(c));
        let array = copy.is_none() && stage.entity(entity).is_some_and(|e| e.kind == "cell");
        let part = if array { u32::MAX } else { entity };
        let aspect = SIZE[0] as f64 / SIZE[1] as f64;
        let size = SIZE.map(|n| n as u32);

        // The screen: one sample a pixel is enough for a line.
        view.forget();
        view.tracer.load(gpu, &scene, a.orbit.focus);
        view.held = Some([1, size[1]]);
        let frame = |view: &mut View, orbit: &Orbit, whole| {
            let camera = photograph(orbit, a.cut, None, aspect);
            let shot = Shot { camera, size, seed: 3, bounces: 4, ceiling: 0.0 };
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            let work = Work { size, budget: 0.0, most: f32::INFINITY, whole, exact: false };
            view.trace(gpu, &mut encoder, &scene, a.orbit.focus, &shot, work, None);
            gpu.queue.submit([encoder.finish()]);
        };
        let screen = |view: &View, selected| {
            let o = Overlay {
                exposure: 1.0,
                selected,
                copy,
                heat: None,
                cells: None,
                dose: 0.0,
                gain: 0.0,
                corner: [0.0; 2],
                out: size.map(|n| n as f32),
            };
            view.screen(gpu, &states, &o)
        };
        let lines = |with: &[u8], without: &[u8]| -> Vec<bool> {
            let line = |(p, q): (&[u8], &[u8])| {
                let (p, q) = ([0, 1, 2].map(|k| p[k] as f64), [0, 1, 2].map(|k| q[k] as f64));
                let to = sub(ORANGE, q);
                dot(sub(p, q), to) > 0.5 * dot(to, to)
            };
            with.chunks(3).zip(without.chunks(3)).map(line).collect()
        };
        frame(&mut view, &a.orbit, false);
        let without = screen(&view, 0)?;
        let line = lines(&screen(&view, part)?, &without);
        // In motion the line is found along with the samples, from what the frame knows. So come here from beside it.
        let beside = Orbit { turn: a.orbit.turn + 0.02, tilt: a.orbit.tilt + 0.01, ..a.orbit };
        frame(&mut view, &beside, true);
        screen(&view, part)?;
        frame(&mut view, &a.orbit, true);
        let with = screen(&view, part)?;
        let moving = lines(&with, &screen(&view, 0)?);

        // The same in double precision.
        let (alone, bare) = (alone(&scene, part, copy), bare(&scene, part));
        let eye = camera(&a.orbit, aspect);
        let named =
            |h: &Hit, s: &Scene| if array { h.cell.is_some() } else { s.solids[h.solid as usize].id == part };
        let one = |k: usize| {
            let x = 2.0 * ((k % SIZE[0]) as f64 + 0.5) / SIZE[0] as f64 - 1.0;
            let y = 1.0 - 2.0 * ((k / SIZE[0]) as f64 + 0.5) / SIZE[1] as f64;
            let ray: Ray = eye.ray(x, y);
            let lone = alone.hit(&ray, 0.0, f64::INFINITY);
            let first = bare.hit(&ray, 0.0, f64::INFINITY);
            let joined = |h: &Hit, f: &Hit| {
                let (own, other) = (&alone.solids[h.solid as usize], &bare.solids[f.solid as usize]);
                own.matter == other.matter
                    && (h.t - f.t) * ray.along[2].abs() <= 2.0 * own.half[2].min(other.half[2])
            };
            let here = lone.map(|h| Here {
                inverse: 1.0 / (h.t * dot(ray.along, eye.into)),
                open: first.is_none_or(|f| f.t >= h.t * (1.0 - 1e-6)),
                joined: first.is_some_and(|f| joined(&h, &f)),
            });
            // By name alone, as the line went before: is this the part?
            (here, scene.hit(&ray, 0.0, f64::INFINITY).is_some_and(|h| named(&h, &scene)))
        };
        let n = SIZE[0] * SIZE[1];
        let mut here: Vec<Pixel> = vec![(None, false); n];
        std::thread::scope(|t| {
            for (part, out) in here.chunks_mut(n.div_ceil(6)).enumerate() {
                let one = &one;
                t.spawn(move || {
                    let from = part * n.div_ceil(6);
                    out.iter_mut().enumerate().for_each(|(k, o)| *o = one(from + k));
                });
            }
        });
        let at = |x: isize, y: isize| {
            let inside = (0..SIZE[0] as isize).contains(&x) && (0..SIZE[1] as isize).contains(&y);
            inside.then(|| here[y as usize * SIZE[0] + x as usize])
        };
        let pixel = 2.0 * (a.orbit.wide / 2.0).tan() / SIZE[0] as f64;
        let around = |x: isize, y: isize, r: isize| {
            (-r..=r)
                .flat_map(move |j| (-r..=r).map(move |i| (i, j)))
                .filter_map(move |(i, j)| Some((i, j, at(x + i, y + j)?)))
        };
        // Whether the part ends near a pixel: something of it is seen there, and it does not simply go on below.
        let ends = |x: isize, y: isize| {
            let block: Vec<_> = around(x, y, REACH).collect();
            let seen = block.iter().any(|(_, _, h)| h.0.is_some_and(|h| h.open || h.joined));
            let there: Vec<_> =
                block.iter().filter_map(|(i, j, h)| Some((*i as f64, *j as f64, h.0?.inverse))).collect();
            seen && (there.len() < block.len() || strays(&there, pixel) > SMOOTH)
        };
        let (mut drawn, mut wrong, mut edge, mut gaps, mut before, mut wrong_before) = (0, 0, 0, 0, 0, 0);
        let elsewhere = line.iter().zip(&moving).filter(|(a, b)| a != b).count();
        for (k, line) in line.iter().enumerate() {
            let (x, y) = ((k % SIZE[0]) as isize, (k / SIZE[0]) as isize);
            if *line {
                drawn += 1;
                wrong += !ends(x, y) as u32;
            }
            let beside = [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(i, j)| at(x + i, y + j));
            let next = |f: &dyn Fn(&Pixel) -> bool| beside.iter().flatten().any(f);
            if here[k].0.is_none() && next(&|h| h.0.is_some_and(|h| h.open)) {
                edge += 1;
                gaps += !line as u32;
            }
            if !here[k].1 && next(&|h| h.1) {
                before += 1;
                wrong_before += !ends(x, y) as u32;
            }
        }
        if drawn < 100 {
            return Err(format!("{}: only {drawn} pixels of line around {name}", a.name));
        }
        let case = format!("E05 outline, {}: {name}", a.name);
        gates.push(Gate::at_most(
            &case,
            "share of the line where the part does not end",
            "",
            0.01,
            wrong as f64 / drawn as f64,
            &format!(
                "{wrong} of {drawn} pixels, by the part alone in double precision; around all that has another name \
                 it would be {wrong_before} of {before}"
            ),
        ));
        gates.push(Gate::at_most(
            &case,
            "share of the part's visible end without the line",
            "",
            0.01,
            gaps as f64 / edge.max(1) as f64,
            &format!("{gaps} of {edge} pixels beside a pixel that shows the part, by the part alone in double precision"),
        ));
        gates.push(Gate::at_most(
            &case,
            "share of the line that is elsewhere when the eye arrives in motion",
            "",
            0.01,
            elsewhere as f64 / drawn as f64,
            &format!(
                "{elsewhere} pixels with a line in one of the two pictures only, beside {drawn} at rest"
            ),
        ));
    }
    Ok(gates)
}
