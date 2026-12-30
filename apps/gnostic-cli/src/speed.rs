//! How long the graphics card needs for one sample per pixel of every view.
use gnostic_experiments::stage::{Stage, Studio, camera, photograph};
use gnostic_render::{Canvas, Gpu, Shot, Tape, Tracer, View, Work};
use std::{path::Path, time::Instant};

/// As in the window; see apps/gnostic/src/desk/paint.rs.
const BOUNCES: u32 = 8;

/// `only`: a part of the names of the views to measure. `plain`: the exact solids that the gates use, without a lens.
pub fn measure(root: &Path, size: [u32; 2], only: &str, plain: bool) -> Result<(), String> {
    let stage = Stage::read(&gnostic_store::Fixtures::open(&root.join("fixtures"))?)?;
    let gpu = pollster::block_on(Gpu::headless_full())?;
    println!(
        "{} x {}, milliseconds for one sample per pixel, 10th, 50th and 95th percentile of 60",
        size[0], size[1]
    );
    let aspect = size[0] as f64 / size[1] as f64;
    for a in stage.anchors.iter().filter(|a| a.name.to_lowercase().contains(&only.to_lowercase())) {
        let set = if plain { Studio::even } else { Studio::around };
        let studio = set(&a.orbit, a.cut);
        let (scene, camera) = if plain {
            (stage.scene(&studio, a.cut), camera(&a.orbit, aspect))
        } else {
            (stage.looks(&a.orbit, &studio, a.cut), photograph(&a.orbit, a.cut, None, aspect))
        };
        let mut line = format!("{:<26}", a.name);
        for bounces in [1, 3, 8] {
            let mut t = Tracer::new(&gpu);
            t.load(&gpu, &scene, camera.eye);
            t.finish();
            let mut canvas = Canvas::new(&gpu, size);
            let shot = Shot { camera, size, seed: 1, bounces, ceiling: 0.0 };
            let mut all: Vec<f64> = (0..64)
                .map(|k| {
                    let clock = Instant::now();
                    let mut e = gpu.device.create_command_encoder(&Default::default());
                    t.add(&gpu, &mut e, &scene, camera.eye, &shot, &mut canvas, 1, size[1], None);
                    gpu.queue.submit([e.finish()]);
                    _ = gpu.device.poll(gnostic_render::wait());
                    if k < 4 { f64::NAN } else { clock.elapsed().as_secs_f64() * 1e3 }
                })
                .filter(|x| x.is_finite())
                .collect();
            all.sort_by(f64::total_cmp);
            line += &format!("  {bounces:>2} bounces {:6.2} {:6.2} {:6.2}", all[6], all[30], all[57]);
        }
        println!("{line}");
    }
    Ok(())
}

/// Milliseconds for a frame of the picture in motion, one right after the other, at the sizes the window may choose:
/// the samples alone, and with the filter. `size`: the window's.
pub fn moving(root: &Path, size: [u32; 2], only: &str) -> Result<(), String> {
    let stage = Stage::read(&gnostic_store::Fixtures::open(&root.join("fixtures"))?)?;
    let gpu = pollster::block_on(Gpu::headless_full())?;
    println!("samples and whole frame, median ms, at each size in motion");
    let aspect = size[0] as f64 / size[1] as f64;
    for a in stage.anchors.iter().filter(|a| a.name.to_lowercase().contains(&only.to_lowercase())) {
        let studio = Studio::around(&a.orbit, a.cut);
        let scene = stage.looks(&a.orbit, &studio, a.cut);
        let mut view = View::new(&gpu, gnostic_render::TextureFormat::Rgba8Unorm);
        view.tracer.load(&gpu, &scene, a.orbit.focus);
        view.tracer.finish();
        let mut line = format!("{:<26}", a.name);
        for eighths in [2, 4, 6, 8] {
            let small = size.map(|n| (n * eighths / 8).next_multiple_of(8));
            let (mut all, mut samples) = (vec![], vec![]);
            for k in 0..48 {
                let mut orbit = a.orbit;
                orbit.turn += 0.005 * f64::from((k + 12) / 24 % 2 * 2 - 1) * f64::from(k % 24);
                let shot = Shot {
                    camera: photograph(&orbit, a.cut, None, aspect),
                    size: small,
                    seed: 1,
                    bounces: BOUNCES,
                    ceiling: 12.0,
                };
                let work = Work { size: small, budget: 9.0, most: f32::INFINITY, whole: true, exact: false };
                let clock = Instant::now();
                let mut e = gpu.device.create_command_encoder(&Default::default());
                let taken = view.trace(&gpu, &mut e, &scene, a.orbit.focus, &shot, work, None);
                let (ready, begun) = (e.finish(), Instant::now());
                gpu.queue.submit([ready]);
                view.time(&gpu, begun, taken, true);
                _ = gpu.device.poll(gnostic_render::wait());
                let gone = clock.elapsed().as_secs_f64() * 1e3;
                if k >= 8 {
                    all.push(gone);
                    samples.push(f64::from(view.cost()[0] * taken));
                }
            }
            all.sort_by(f64::total_cmp);
            samples.sort_by(f64::total_cmp);
            line += &format!("  {}x{} {:5.1} {:5.1}", small[0], small[1], samples[20], all[20]);
        }
        println!("{line}");
    }
    Ok(())
}

/// Every view as the card gets it, with 24 eyes in turn: a sample for each pixel at the two sizes that the window mostly
/// takes, and what the window does while the eye moves, all names and one pixel in four lit.
fn tapes(root: &Path, gpu: &Gpu, size: [u32; 2], only: &str) -> Result<Vec<Tape>, String> {
    let stage = Stage::read(&gnostic_store::Fixtures::open(&root.join("fixtures"))?)?;
    let aspect = f64::from(size[0]) / f64::from(size[1]);
    let named = stage.anchors.iter().filter(|a| a.name.to_lowercase().contains(&only.to_lowercase()));
    named
        .map(|a| {
            let scene = stage.looks(&a.orbit, &Studio::around(&a.orbit, a.cut), a.cut);
            let mut t = Tracer::new(gpu);
            t.load(gpu, &scene, a.orbit.focus);
            t.finish();
            let mut tape = t.tape(gpu, a.name)?;
            for (eighths, side) in [(5, 1), (6, 1), (5, 2)] {
                let small = size.map(|n| (n * eighths / 8).next_multiple_of(8));
                let mut canvas = Canvas::new(gpu, small);
                (canvas.lattice, canvas.guess) = ((side, [0; 2]), side > 1);
                tape.begin(small, side);
                for k in 0..24 {
                    let mut orbit = a.orbit;
                    orbit.turn += 0.004 * f64::from(k);
                    let camera = photograph(&orbit, a.cut, None, aspect);
                    let shot = Shot { camera, size: small, seed: 1, bounces: BOUNCES, ceiling: 12.0 };
                    let mut e = gpu.device.create_command_encoder(&Default::default());
                    t.add(gpu, &mut e, &scene, a.orbit.focus, &shot, &mut canvas, 1, small[1], None);
                    gpu.queue.submit([e.finish()]);
                    tape.frame(gpu, &t)?;
                }
            }
            Ok(tape)
        })
        .collect()
}
fn file(name: &str) -> String {
    format!("{}.tape", name.to_lowercase().replace(' ', "-"))
}
/// Keep them in a folder, a file for each view.
pub fn save(root: &Path, to: &Path, size: [u32; 2]) -> Result<(), String> {
    let gpu = pollster::block_on(Gpu::headless_full())?;
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for t in tapes(root, &gpu, size, "")? {
        let file = to.join(file(&t.name));
        std::fs::write(&file, t.bytes()).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok(())
}
/// What a ray looks at, on average, and how many rays a pixel takes. `from`: a kept version instead of this one. Rays that
/// look for the other material beside a cut count with those below a film.
pub fn count(root: &Path, from: Option<&Path>, size: [u32; 2]) -> Result<(), String> {
    let gpu = pollster::block_on(Gpu::headless_full())?;
    println!("per ray: boxes of the tree, solids, openings, steps along walked shapes; rays for each pixel");
    let mut all = tapes(root, &gpu, size, "")?;
    if let Some(from) = from {
        let kept = |t: &Tape| std::fs::read(from.join(file(&t.name))).ok();
        all = all.iter().filter_map(kept).map(|b| Tape::read(&b)).collect::<Result<_, _>>()?;
    }
    for t in all {
        let mut line = format!("{:<24}", t.name);
        // In motion three pixels in four send no ray, so a picture with all of them.
        let run = t.runs.iter().position(|r| r.side == 1).ok_or("the recording has no whole picture")?;
        let n = t.count(&gpu, run)?;
        let pixels = f64::from(t.runs[run].size[0]) * f64::from(t.runs[run].size[1]);
        for (kind, k) in ["eye", "below film", "bounced", "to a lamp"].iter().zip(n) {
            let each = |x: f64| x / k[0].max(1.0);
            line += &format!(
                "  {kind} {:5.1} {:4.1} {:5.1} {:4.1} x{:4.2}",
                each(k[1]),
                each(k[2]),
                each(k[3]),
                each(k[4]),
                k[0] / pixels
            );
        }
        println!("{line}");
    }
    Ok(())
}
/// Whether this version draws the same as the one that wrote `other`, with the same dice: pixels of eight frames that
/// name another part or another place, and pixels with other light. The order in which a compiler multiplies and adds
/// changes the last digit of the light, so pixels where it is off by more than a thousandth are counted too.
pub fn same(root: &Path, other: &Path, size: [u32; 2]) -> Result<(), String> {
    let gpu = pollster::block_on(Gpu::headless_full())?;
    println!(
        "pixels of eight frames: other part, place more than 1e-6 off, other light, light more than 1e-3 off; light over light there"
    );
    for here in tapes(root, &gpu, size, "")? {
        let Ok(bytes) = std::fs::read(other.join(file(&here.name))) else {
            println!("{:<24}  not recorded there", here.name);
            continue;
        };
        let there = Tape::read(&bytes)?;
        let players = [here.player(&gpu), there.player(&gpu)];
        let (mut part, mut place, mut light, mut far, mut all, mut sums) = (0, 0, 0, 0, 0, [0f64; 2]);
        for frame in (0..24).step_by(3) {
            let [a, b] = [players[0].picture(&gpu, 0, frame)?, players[1].picture(&gpu, 0, frame)?];
            for (((la, sa), lb), sb) in a[0].iter().zip(&a[1]).zip(&b[0]).zip(&b[1]) {
                all += 1;
                part += u32::from([1, 3].iter().any(|k| sa[*k].to_bits() != sb[*k].to_bits()));
                place += u32::from((sa[0] - sb[0]).abs() > 1e-6 * sa[0].abs());
                light += u32::from(la[..3] != lb[..3]);
                far += u32::from((0..3).any(|k| (la[k] - lb[k]).abs() > 1e-3 * la[k].abs().max(lb[k].abs())));
                for (to, l) in sums.iter_mut().zip([la, lb]) {
                    *to += l[..3].iter().map(|x| f64::from(*x)).sum::<f64>();
                }
            }
        }
        println!(
            "{:<24}  of {all}: {part:5} {place:5} {light:7} {far:6}   {:.6}",
            here.name,
            sums[0] / sums[1]
        );
    }
    Ok(())
}
/// Pairs of frames for each size. The first few only wake the card.
const PAIRS: usize = 96;
const WAKING: usize = 6;
/// This version against the one that wrote `other`, one frame of each in turn, so that whatever else the card has to do
/// slows both alike. Other programs only ever make a frame longer, so the fastest quarter of the frames of each version
/// tells most when the card is busy.
pub fn against(root: &Path, other: &Path, size: [u32; 2], only: &str) -> Result<(), String> {
    let gpu = pollster::block_on(Gpu::headless_full())?;
    println!(
        "ms for a frame, mean of the fastest quarter, here and there; here over there, and the median pair"
    );
    for here in tapes(root, &gpu, size, only)? {
        let Ok(bytes) = std::fs::read(other.join(file(&here.name))) else {
            println!("{:<24}  not recorded there", here.name);
            continue;
        };
        let there = Tape::read(&bytes)?;
        let players = [here.player(&gpu), there.player(&gpu)];
        let mut line = format!("{:<24}", here.name);
        for (n, run) in here.runs.iter().enumerate().take(3) {
            let mut all = [vec![], vec![]];
            for k in 0..PAIRS + WAKING {
                // Who goes first changes from pair to pair.
                for w in [k % 2, 1 - k % 2] {
                    let ms = players[w].play(&gpu, n, k % run.frames());
                    if k >= WAKING {
                        all[w].push(ms);
                    }
                }
            }
            let mut ratio: Vec<f64> = all[0].iter().zip(&all[1]).map(|(a, b)| a / b).collect();
            all.iter_mut().chain([&mut ratio]).for_each(|v| v.sort_by(f64::total_cmp));
            let fast = |v: &[f64]| v[..PAIRS / 4].iter().sum::<f64>() / (PAIRS / 4) as f64;
            let [a, b] = [fast(&all[0]), fast(&all[1])];
            let moving = if run.side > 1 { " moving" } else { "" };
            line += &format!(
                "  {}x{}{moving} {a:5.1} {b:5.1}  {:.2}, {:.2}",
                run.size[0],
                run.size[1],
                a / b,
                ratio[PAIRS / 2]
            );
        }
        println!("{line}");
    }
    Ok(())
}
