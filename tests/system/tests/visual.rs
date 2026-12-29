//! The shader against the f64 model on a real GPU.
use gnostic::gpu_check::GpuCheck;
use gnostic_render::{Gpu, Scene};
use gnostic_rings::scene::{SHADER, Uniforms};

#[test]
fn shader_matches_model() {
    let gpu = pollster::block_on(Gpu::headless()).unwrap();
    println!("{:?}", gpu.report());
    let scene = Scene::new(&gpu, SHADER, size_of::<Uniforms>(), wgpu::TextureFormat::Rgba8Unorm);
    let checks = GpuCheck::start(&gpu, &scene).unwrap().wait(&gpu).unwrap();
    for c in &checks {
        println!("{:<62} worst {:.2e} limit {:.0e} n {}", c.name, c.worst, c.limit, c.samples);
    }
    assert!(checks.iter().all(|c| c.passed()));
}

/// Without averaging, a coarse view shows rings that are not there. With it, they fade to the mean.
#[test]
fn averaging_removes_false_rings() {
    use gnostic_navigation::{View, Viewport};
    use gnostic_render::{Entry, Pending};
    use gnostic_rings::{RingsState, scene::Request};
    let gpu = pollster::block_on(Gpu::headless()).unwrap();
    let scene = Scene::new(&gpu, SHADER, size_of::<Uniforms>(), wgpu::TextureFormat::Rgba8Unorm);
    let state = RingsState::default();
    let view = View { field: 0.040, ..gnostic::session::opening_view() };
    let viewport = Viewport { width: 320.0, height: 200.0, ratio: 1.0 };
    let contrast = |average| {
        let q = Request { view: &view, viewport, state: &state, before: None, paint_field: false, average };
        let image = scene.measure(&gpu, Entry::Raw, Uniforms::new(q).bytes(), [320, 200], &[]);
        let px = Pending::floats(&image.wait(&gpu).unwrap());
        // The outer half of the aperture, where a pixel spans two to four fringes.
        let outer: Vec<f64> = (0..64_000usize)
            .filter(|i| {
                let p = view.ray(viewport, [(i % 320) as f64 + 0.5, (i / 320) as f64 + 0.5]).origin;
                (2.5e-3..4.8e-3).contains(&p[0].hypot(p[1]))
            })
            .map(|i| px[i][0] as f64)
            .collect();
        let mean = outer.iter().sum::<f64>() / outer.len() as f64;
        (mean, (outer.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / outer.len() as f64).sqrt())
    };
    let ((mean, faded), (_, false_rings)) = (contrast(true), contrast(false));
    println!("mean {mean:.5}, spread averaged {faded:.5}, spread point sampled {false_rings:.5}");
    assert!(false_rings > 0.04, "this scene should alias");
    assert!(faded < 0.2 * false_rings, "averaging left {faded} of {false_rings}");
    // The mean reflected fraction over whole fringes is 2 rho / (1 + rho).
    assert!((mean - 0.08 / 1.04).abs() < 2e-3, "{mean}");
}
