//! R02: the GPU tracer, the double-precision tracer, Mitsuba and pbrt-v4 on the same scenes.
use crate::{Outside, Studies, Study};
use gnostic_reference::{Image, Matter, Rgb, Scene};
use gnostic_render::{Gpu, Shot, Tracer};
use gnostic_store::Fixtures;
use gnostic_world::{Digest, Gate};
use serde::Serialize;
use std::{collections::BTreeMap, path::Path, time::Instant};

/// Docket 03 section 5: RMS of linear radiance over the mean of the reference.
const LIMIT: f64 = 0.02;
#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub scene: String,
    /// The program that made the picture it is compared with.
    pub reference: String,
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
#[derive(serde::Deserialize)]
struct Times {
    renderer: String,
    samples_per_half: u32,
    seconds: BTreeMap<String, f64>,
}
/// Reads the folder of one outside program, and stops at any file that is not the one that was stored.
struct Stored<'a> {
    folder: &'a Path,
    sums: BTreeMap<String, String>,
}
impl<'a> Stored<'a> {
    fn open(folder: &'a Path) -> Result<Self, String> {
        let list = folder.join("SHA256SUMS");
        let text = std::fs::read_to_string(&list).map_err(|e| format!("{}: {e}", list.display()))?;
        let sums = text.lines().filter_map(|l| l.split_once("  ")).map(|(s, n)| (n.into(), s.into()));
        Ok(Self { folder, sums: sums.collect() })
    }
    fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        let path = self.folder.join(name);
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let known = self.sums.get(name).ok_or(format!("{} is not in SHA256SUMS", path.display()))?;
        if Digest::of_bytes(&bytes).to_string() != *known {
            return Err(format!("{} is not the file that was stored", path.display()));
        }
        Ok(bytes)
    }
    fn picture(&self, name: &str, pixels: usize) -> Result<Vec<Rgb>, String> {
        let bytes = self.read(name)?;
        let all: Vec<f64> = bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b) as f64).collect();
        let out = all.as_chunks::<3>().0.to_vec();
        (out.len() == pixels).then_some(out).ok_or(format!("{name} has the wrong size"))
    }
}
/// One picture of ours: the program, samples for each pixel, seconds.
type Drawn = (&'static str, u32, f64, Image);
const ON_GPU: &str = "gnostic, GPU, single precision";
const ON_CPU: &str = "gnostic, CPU, double precision";
/// Whether the way facets hide each other can be seen in it.
fn faceted(s: &Scene) -> bool {
    s.matters.iter().any(|m| {
        matches!(
            m,
            Matter::Conductor { .. } | Matter::Coated { .. } | Matter::Layered { .. } | Matter::Film { .. }
        )
    })
}

/// `outside` holds what bench/E05/r02/render.py and pbrt.py wrote.
pub fn verify(f: &Fixtures, outside: &Path, refine: u32) -> Result<(Vec<Row>, Vec<Gate>), String> {
    let studies = Studies::open(f)?;
    let gpu = pollster::block_on(Gpu::headless_full())?;
    let mut tracer = Tracer::new(&gpu);
    let (mut rows, mut gates) = (vec![], vec![]);
    for s in &studies.studies {
        let mut drawn: Vec<Drawn> = vec![];
        for by in &s.seen_by {
            let (scene, camera) = studies.scene(f, s, *by)?;
            if drawn.is_empty() || faceted(&scene) {
                let shot = Shot {
                    camera,
                    size: s.size.map(|x| x as u32),
                    seed: 7,
                    bounces: gnostic_reference::BOUNCES,
                    ceiling: 0.0,
                };
                drawn.clear();
                for n in [4, 16, 64, 256, 1024, 4096, 16384 * refine] {
                    let clock = Instant::now();
                    let p = tracer.picture(&gpu, &scene, &Shot { seed: n, ..shot }, n)?;
                    drawn.push((ON_GPU, n, clock.elapsed().as_secs_f64(), p));
                }
                // Smooth glass finds its light by chance only, and needs more.
                let samples = refine * if s.name.starts_with("glass") { 8192 } else { 4096 };
                for n in [16, 64, 256, 1024, samples] {
                    let clock = Instant::now();
                    let p = scene.picture(&camera, s.size[0], s.size[1], n, 11 + n as u64);
                    drawn.push((ON_CPU, n, clock.elapsed().as_secs_f64(), p));
                }
            }
            let (r, g) = compare(s, *by, &Stored::open(&outside.join(by.folder()))?, &drawn)?;
            rows.extend(r);
            gates.extend(g);
        }
    }
    Ok((rows, gates))
}
fn compare(
    s: &Study,
    by: Outside,
    stored: &Stored,
    drawn: &[Drawn],
) -> Result<(Vec<Row>, Vec<Gate>), String> {
    let pixels = s.size[0] * s.size[1];
    let picture = |part: &str| stored.picture(&format!("{}-{part}.f32", s.name), pixels);
    let (a, b) = (picture("a")?, picture("b")?);
    let times: Times =
        serde_json::from_slice(&stored.read(&format!("{}.json", s.name))?).map_err(|e| e.to_string())?;
    let reference: Vec<Rgb> = a.iter().zip(&b).map(|(a, b)| [0, 1, 2].map(|k| (a[k] + b[k]) / 2.0)).collect();
    let (plain, bright) = split(&reference, s.white);
    let row = |name: &str, samples: u32, seconds: f64, picture: &[Rgb]| Row {
        scene: s.name.clone(),
        reference: by.name().into(),
        renderer: name.into(),
        samples,
        seconds,
        rms: rms(picture, &reference, &plain),
        mean: mean(picture, &plain) / mean(&reference, &plain) - 1.0,
    };
    let (mut rows, mut gates) = (vec![], vec![]);
    for n in [4, 16, 64, 256] {
        let took =
            times.seconds.iter().find(|(k, _)| k.starts_with(&format!("{n} samples, seed {}", 50 + n)));
        rows.push(row(&times.renderer, n, took.map_or(0.0, |x| *x.1), &picture(&n.to_string())?));
    }
    rows.extend(drawn.iter().map(|(name, n, seconds, p)| row(name, *n, *seconds, &p.mean)));
    let last = |name| drawn.iter().rfind(|d| d.0 == name).ok_or("nothing drawn");
    let (on_gpu, on_cpu) = (last(ON_GPU)?, last(ON_CPU)?);
    // Two halves differ by twice the noise of their mean.
    let noise = rms(&a, &b, &plain) / 2.0;
    let case = match by {
        Outside::Mitsuba => format!("R02 {}", s.name),
        Outside::Pbrt => format!("R02 {}, pbrt-v4", s.name),
    };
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
    for (what, (_, samples, _, p)) in [("GPU", on_gpu), ("CPU", on_cpu)] {
        gates.push(Gate::at_most(
            &case,
            &format!("{what} tracer against {}, RMS radiance", by.name()),
            "",
            LIMIT,
            rms(&p.mean, &reference, &plain),
            &format!("docket 5; {samples} samples, own noise {:.2e}", own(p)),
        ));
    }
    gates.push(Gate::within(
        &case,
        "mean radiance, GPU over CPU",
        "",
        1.0,
        mean(&on_gpu.3.mean, &plain) / mean(&on_cpu.3.mean, &plain),
        0.002,
        "both our own",
    ));
    if !bright.is_empty() {
        gates.push(Gate::within(
            &case,
            &format!("saturated highlights, GPU over {}", by.name()),
            "",
            1.0,
            mean(&on_gpu.3.mean, &bright) / mean(&reference, &bright),
            LIMIT,
            &format!("{} of {pixels} pixels above white, compared by their mean", bright.len()),
        ));
    }
    Ok((rows, gates))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_pictures_that_were_stored_are_read() {
        let dir = std::env::temp_dir().join(format!("gnostic-stored-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let picture: Vec<u8> = [0.25f32, 0.5, 1.0].iter().flat_map(|x| x.to_le_bytes()).collect();
        std::fs::write(dir.join("a.f32"), &picture).unwrap();
        std::fs::write(dir.join("b.f32"), &picture).unwrap();
        std::fs::write(dir.join("SHA256SUMS"), format!("{}  a.f32\n", Digest::of_bytes(&picture))).unwrap();
        let s = Stored::open(&dir).unwrap();
        assert_eq!(s.picture("a.f32", 1).unwrap(), [[0.25, 0.5, 1.0]]);
        assert!(s.picture("a.f32", 2).unwrap_err().contains("wrong size"));
        assert!(s.picture("b.f32", 1).unwrap_err().contains("not in SHA256SUMS"));
        std::fs::write(dir.join("a.f32"), [&picture[..11], &[7]].concat()).unwrap();
        assert!(s.picture("a.f32", 1).unwrap_err().contains("not the file that was stored"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn a_view_names_the_scene_and_whose_rule_for_the_facets_counts() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let s = Studies::open(&Fixtures::open(&root).unwrap()).unwrap();
        let by = |view| s.find(view).map(|(s, by)| (s.name.as_str(), by));
        assert_eq!(by("copper-normal"), Some(("copper-normal", Outside::Mitsuba)));
        assert_eq!(by("copper-normal/pbrt-v4"), Some(("copper-normal", Outside::Pbrt)));
        assert_eq!(by("flat-normal"), Some(("flat-normal", Outside::Pbrt)));
        assert_eq!(by("wafer/pbrt-v4"), None);
        assert_eq!(by("board"), None);
    }
}
