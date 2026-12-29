//! Holds the shader to the f64 model on whatever GPU is present, natively or in the browser.
//! Results are read back later, so navigation never waits.
use gnostic_navigation::{View, Viewport};
use gnostic_render::{Entry, Gpu, Pending, Scene};
use gnostic_rings::{
    RingsState, fixtures,
    model::PLATE,
    scene::{Request, Uniforms},
};
use gnostic_store::Check;
use gnostic_world::{FramePoint, Kind, Quantity};
use std::f64::consts::FRAC_PI_2;

/// Largest allowed difference in reflected fraction, from docket 01.
pub const LIMIT: f64 = 5e-5;

type Compare = Box<dyn Fn(&[[f32; 4]]) -> Vec<f64>>;
struct Job {
    name: &'static str,
    limit: f64,
    pending: Pending,
    compare: Compare,
}
pub struct GpuCheck {
    jobs: Vec<Job>,
    done: Vec<Check>,
}

fn overhead(at: [f64; 3], field: f64) -> View {
    View { target: FramePoint { frame: PLATE, at }, field, tilt: 0.0, azimuth: 0.0 }
}

impl GpuCheck {
    pub fn start(gpu: &Gpu, scene: &Scene) -> Result<Self, String> {
        if !gpu.report().float_targets {
            return Err("This GPU cannot return 32-bit float results, so it was not compared.".into());
        }
        let reference = RingsState::default();
        let lifted = RingsState { lift: Quantity::declared(137.5e-9, Kind::Length), ..reference };
        let blue = RingsState { wavelength: Quantity::declared(450e-9, Kind::VacuumWavelength), ..lifted };
        let ring = reference.film().dark_radius(4).expect("inside the aperture");
        let mut jobs = vec![];

        // Point samples: the whole aperture, then a one-micrometre patch far off axis.
        let wide = fixtures::seeded_points(fixtures::SEED, reference.film().clear, 1000);
        let tight: Vec<_> = wide.iter().map(|p| [ring + p[0] * 1e-4, p[1] * 1e-4]).collect();
        for (name, state, points, at, field) in [
            ("GPU reflectance at 1,000 points, reference case", reference, &wide, [0.0; 3], 0.012),
            ("GPU reflectance at 1,000 points, lifted and 450 nm", blue, &wide, [0.0; 3], 0.012),
            (
                "GPU reflectance at 1,000 points, 1 \u{b5}m field at ring 4",
                lifted,
                &tight,
                [ring, 0.0, 0.0],
                1e-6,
            ),
        ] {
            let view = overhead(at, field);
            let sent: Vec<[f32; 2]> =
                points.iter().map(|p| [0, 1].map(|i| ((p[i] - at[i]) / field) as f32)).collect();
            let vp = Viewport { width: 1000.0, height: 1.0, ratio: 1.0 };
            let film = state.film();
            // The CPU evaluates the very positions the GPU received, after their rounding to f32.
            let radii: Vec<f64> = sent
                .iter()
                .map(|p| (at[0] + p[0] as f64 * field).hypot(at[1] + p[1] as f64 * field))
                .collect();
            jobs.push(Job {
                name,
                limit: LIMIT,
                pending: scene.measure(
                    gpu,
                    Entry::Points,
                    frame(&view, vp, &state, false).bytes(),
                    [1000, 1],
                    &sent,
                ),
                compare: Box::new(move |got| {
                    radii.iter().zip(got).map(|(r, g)| g[0] as f64 - film.reflected(*r)).collect()
                }),
            });
        }

        // Whole images with pixel averaging: the opening view and a coarse one where fringes outrun the pixels.
        for (name, field, size, limit) in [
            ("GPU image averaged over pixels, 12 mm field", 0.012, [240u32, 160], LIMIT),
            ("GPU image averaged over pixels, 40 mm field at 320 px", 0.040, [320, 200], LIMIT),
        ] {
            let view = overhead([0.0; 3], field);
            let film = lifted.film();
            jobs.push(image(gpu, scene, name, limit, view, &lifted, size, true, move |p, width, got| {
                (got[1] == 1.0 && p[0].hypot(p[1]) < film.clear)
                    .then(|| got[0] as f64 - film.reflected_over(p[0], p[1], width))
            }));
        }

        // The standing wave in a true-scale section through ring 4.
        let section = View { tilt: FRAC_PI_2, ..overhead([ring, 0.0, 550e-9], 6e-6) };
        let film = lifted.film();
        let name = "GPU field in section, 6 \u{b5}m field at ring 4";
        jobs.push(image(gpu, scene, name, LIMIT, section, &lifted, [240, 160], false, move |p, _, got| {
            Some(got[2] as f64 - film.intensity(p[0].hypot(p[1]), p[2]))
        }));
        Ok(Self { jobs, done: vec![] })
    }

    /// Collect whatever has arrived. Returns the results once all are in.
    pub fn poll(&mut self, gpu: &Gpu) -> Option<Result<Vec<Check>, String>> {
        while let Some(job) = self.jobs.first() {
            match job.pending.take(gpu)? {
                Ok(bytes) => {
                    let errors = (job.compare)(&Pending::floats(&bytes));
                    self.done.push(Check::new(job.name, job.limit, errors));
                }
                Err(e) => return Some(Err(e)),
            }
            self.jobs.remove(0);
        }
        Some(Ok(std::mem::take(&mut self.done)))
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn wait(mut self, gpu: &Gpu) -> Result<Vec<Check>, String> {
        for job in &self.jobs {
            job.pending.wait(gpu)?;
        }
        self.poll(gpu).ok_or("the GPU returned nothing")?
    }
}

fn frame(view: &View, viewport: Viewport, state: &RingsState, average: bool) -> Uniforms {
    Uniforms::new(Request { view, viewport, state, before: None, paint_field: false, average })
}

/// Compare every pixel of a raw image. `error` gets the pixel's position on the reference plane, the pixel
/// width and what the GPU wrote, and returns `None` for pixels that cannot be compared.
#[allow(clippy::too_many_arguments)]
fn image(
    gpu: &Gpu,
    scene: &Scene,
    name: &'static str,
    limit: f64,
    view: View,
    state: &RingsState,
    size: [u32; 2],
    average: bool,
    error: impl Fn([f64; 3], f64, &[f32; 4]) -> Option<f64> + 'static,
) -> Job {
    let vp = Viewport { width: size[0] as f64, height: size[1] as f64, ratio: 1.0 };
    let pending = scene.measure(gpu, Entry::Raw, frame(&view, vp, state, average).bytes(), size, &[]);
    let compare: Compare = Box::new(move |got| {
        let place = |i: usize| {
            let (x, y) = (i % size[0] as usize, i / size[0] as usize);
            view.ray(vp, [x as f64 + 0.5, y as f64 + 0.5]).origin
        };
        got.iter().enumerate().filter_map(|(i, g)| error(place(i), view.per_pixel(vp), g)).collect()
    });
    Job { name, limit, pending, compare }
}
