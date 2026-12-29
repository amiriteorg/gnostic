//! R02: the GPU tracer, the double-precision tracer and Mitsuba on the same scenes.
use crate::Studies;
use gnostic_reference::{Image, Rgb};
use gnostic_render::{Gpu, Shot, Tracer};
use gnostic_store::Fixtures;
use gnostic_world::Gate;
use serde::Serialize;
use std::{path::Path, time::Instant};

/// Docket 03 section 5: RMS of linear radiance over the mean of the reference.
const LIMIT: f64 = 0.02;
#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub scene: String,
    pub renderer: String,
    pub samples: u32,
    pub seconds: f64,
    /// Root mean square difference from the reference, over the reference's mean, without saturated pixels.
    pub rms: f64,
    /// Difference of the picture's mean from the reference's.
    pub mean: f64,
}
fn grey(p: &Rgb) -> f64 {
    p.iter().sum::<f64>() / 3.0
}
/// Pixels where the reference stays below white, and those above.
fn split(reference: &[Rgb], white: f64) -> (Vec<usize>, Vec<usize>) {
    (0..reference.len()).partition(|k| reference[*k].iter().all(|c| *c < white))
}
fn mean(p: &[Rgb], over: &[usize]) -> f64 {
    over.iter().map(|k| grey(&p[*k])).sum::<f64>() / over.len().max(1) as f64
}
fn rms(a: &[Rgb], b: &[Rgb], over: &[usize]) -> f64 {
    let s: f64 = over.iter().map(|k| (0..3).map(|c| (a[*k][c] - b[*k][c]).powi(2)).sum::<f64>() / 3.0).sum();
    (s / over.len().max(1) as f64).sqrt() / mean(b, over)
}
fn load(path: &Path, pixels: usize) -> Result<Vec<Rgb>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let all: Vec<f64> = bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b) as f64).collect();
    let out = all.as_chunks::<3>().0.to_vec();
    (out.len() == pixels).then_some(out).ok_or(format!("{} has the wrong size", path.display()))
}
#[derive(serde::Deserialize)]
struct Times {
    renderer: String,
    samples_per_half: u32,
    seconds: std::collections::BTreeMap<String, f64>,
}

/// `outside` holds what bench/E05/r02/render.py wrote.
pub fn verify(f: &Fixtures, outside: &Path, refine: u32) -> Result<(Vec<Row>, Vec<Gate>), String> {
    let studies = Studies::open(f)?;
    let gpu = pollster::block_on(Gpu::headless_full())?;
    let mut tracer = Tracer::new(&gpu);
    let (mut rows, mut gates) = (vec![], vec![]);
    for s in &studies.studies {
        let (scene, camera) = studies.scene(f, s)?;
        let pixels = s.size[0] * s.size[1];
        let file = |part: &str| outside.join(format!("{}-{part}.f32", s.name));
        let (a, b) = (load(&file("a"), pixels)?, load(&file("b"), pixels)?);
        let times: Times = std::fs::read_to_string(outside.join(format!("{}.json", s.name)))
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))?;
        let reference: Vec<Rgb> =
            a.iter().zip(&b).map(|(a, b)| [0, 1, 2].map(|k| (a[k] + b[k]) / 2.0)).collect();
        let (plain, bright) = split(&reference, s.white);
        let shot = Shot {
            camera,
            size: s.size.map(|x| x as u32),
            seed: 7,
            bounces: gnostic_reference::BOUNCES,
            ceiling: 0.0,
        };
        let mut add = |name: &str, samples: u32, seconds: f64, picture: &[Rgb]| {
            rows.push(Row {
                scene: s.name.clone(),
                renderer: name.into(),
                samples,
                seconds,
                rms: rms(picture, &reference, &plain),
                mean: mean(picture, &plain) / mean(&reference, &plain) - 1.0,
            });
        };
        for n in [4, 16, 64, 256] {
            let took =
                times.seconds.iter().find(|(k, _)| k.starts_with(&format!("{n} samples, seed {}", 50 + n)));
            add(&times.renderer, n, took.map_or(0.0, |x| *x.1), &load(&file(&n.to_string()), pixels)?);
        }
        let mut last: Option<Image> = None;
        for n in [4, 16, 64, 256, 1024, 4096, 16384 * refine] {
            let clock = Instant::now();
            let p = tracer.picture(&gpu, &scene, &Shot { seed: n, ..shot }, n)?;
            add("gnostic, GPU, single precision", n, clock.elapsed().as_secs_f64(), &p.mean);
            last = Some(p);
        }
        let on_gpu = last.ok_or("nothing drawn")?;
        // Smooth glass finds its light by chance only, and needs more.
        let samples = refine * if s.name.starts_with("glass") { 8192 } else { 4096 };
        let mut on_cpu = None;
        for n in [16, 64, 256, 1024, samples] {
            let clock = Instant::now();
            let p = scene.picture(&camera, s.size[0], s.size[1], n, 11 + n as u64);
            add("gnostic, CPU, double precision", n, clock.elapsed().as_secs_f64(), &p.mean);
            on_cpu = Some(p);
        }
        let on_cpu = on_cpu.ok_or("nothing drawn")?;
        // Two halves differ by twice the noise of their mean.
        let noise = rms(&a, &b, &plain) / 2.0;
        let case = format!("R02 {}", s.name);
        let own = |p: &Image| {
            let v: f64 = plain.iter().map(|k| p.variance[*k][1]).sum::<f64>() / plain.len().max(1) as f64;
            v.sqrt() / mean(&reference, &plain)
        };
        gates.push(Gate::at_most(
            &case,
            "noise of the reference itself",
            "",
            LIMIT / 4.0,
            noise,
            &format!("{}, two halves of {} samples", times.renderer, times.samples_per_half),
        ));
        gates.push(Gate::at_most(
            &case,
            "GPU tracer against Mitsuba, RMS radiance",
            "",
            LIMIT,
            rms(&on_gpu.mean, &reference, &plain),
            &format!("docket 5; {} samples, own noise {:.2e}", 16384 * refine, own(&on_gpu)),
        ));
        gates.push(Gate::at_most(
            &case,
            "CPU tracer against Mitsuba, RMS radiance",
            "",
            LIMIT,
            rms(&on_cpu.mean, &reference, &plain),
            &format!("docket 5; {samples} samples, own noise {:.2e}", own(&on_cpu)),
        ));
        gates.push(Gate::within(
            &case,
            "mean radiance, GPU over CPU",
            "",
            1.0,
            mean(&on_gpu.mean, &plain) / mean(&on_cpu.mean, &plain),
            0.002,
            "both our own",
        ));
        if !bright.is_empty() {
            gates.push(Gate::within(
                &case,
                "saturated highlights, GPU over Mitsuba",
                "",
                1.0,
                mean(&on_gpu.mean, &bright) / mean(&reference, &bright),
                LIMIT,
                &format!("{} of {pixels} pixels above white, compared by their mean", bright.len()),
            ));
        }
    }
    Ok((rows, gates))
}
