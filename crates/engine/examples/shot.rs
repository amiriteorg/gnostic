//! One picture of a world in a text file: `shot WORLD OUT.png [light|heat|xray|laser] [seconds] [samples] [WxH] [cut]`
//! With `laser`, `swing=BODY,TONE,MICROMETRES` keeps a tone going, both counted from 0.
//! Here every body cools for itself; what they pass on to each other is worked out in `desk.rs`.
use gnostic_engine::{
    World,
    choir::{Choir, Drive},
    gpu::*,
    motion::Motion,
    vec::*,
};

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |i: usize, d: &str| a.get(i).cloned().unwrap_or(d.into());
    let text = std::fs::read_to_string(get(0, "")).map_err(|e| e.to_string())?;
    let w = World::read(&text)?;
    let gpu = pollster::block_on(Gpu::alone())?;
    let began = std::time::Instant::now();
    let heater = Heater::new(&gpu, &w, 60_000);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut eye = Eye::new(&gpu, &w, &heater, format);
    eprintln!("ready after {:.2} s", began.elapsed().as_secs_f64());
    let size: Vec<u32> = get(5, "1280x800").split('x').map(|v| v.parse().unwrap_or(800)).collect();
    let (seconds, samples) =
        (get(3, "0").parse::<f64>().unwrap_or(0.0), get(4, "256").parse::<u32>().unwrap_or(256));
    let mut left = seconds;
    while left > 1e-9 {
        let dt = left.min(heater.reach(31)).min(0.25);
        let mut e = gpu.device.create_command_encoder(&Default::default());
        heater.run(&gpu, &mut e, dt);
        gpu.queue.submit([e.finish()]);
        left -= dt;
    }
    _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
    eprintln!("heat after {:.2} s", began.elapsed().as_secs_f64());
    let state: Vec<[f32; 4]> = wait_for(&gpu, &heater.state)?;
    for (i, f) in heater.fields.iter().enumerate() {
        if let Some(f) = f {
            let a = f.first as usize;
            let all = state[a..a + f.grid.boxes.len()].iter().map(|s| s[0]).filter(|t| *t > 0.0);
            let (lo, hi, sum, n) =
                all.fold((f32::MAX, 0.0f32, 0.0, 0.0), |q, t| (q.0.min(t), q.1.max(t), q.2 + t, q.3 + 1.0));
            // The bench comes last.
            let name = w.bodies.get(i).map_or("Bench", |b| &b.name);
            eprintln!("{name:<20} {lo:.0} to {hi:.0} K, {:.0} on average", sum / n);
            if let Some(most) = eye.hottest.get_mut(i) {
                *most = hi as f64;
            }
        }
    }
    let still = Motion::new(&w);
    while eye.films.develop(&gpu, &w, still.field.as_ref()) || !eye.films.sharp() {}
    let mut camera = Camera::of(&w);
    for k in a.iter().skip(6) {
        if k == "cut" {
            let (mid, _) = w.extent();
            let n = unit([camera.eye[0] - mid[0], camera.eye[1] - mid[1], 0.0]);
            eye.place(&gpu, &w, &heater, Some(Section { share: 0.0, normal: n }), 80.0);
        }
        if let Some(v) = k.strip_prefix("eye=") {
            let v: Vec<f64> = v.split(',').filter_map(|v| v.parse().ok()).collect();
            let (mid, r) = w.extent();
            camera.eye = mad(mid, unit([v[0], v[1], v[2]]), v.get(3).copied().unwrap_or(5.2) * r);
        }
        if let Some(v) = k.strip_prefix("swing=") {
            let v: Vec<f64> = v.split(',').filter_map(|v| v.parse().ok()).collect();
            let (body, tone) = (v[0] as usize, v[1] as usize);
            let mut choir = Choir::new(&w, 48e3);
            while choir.tones(body).is_empty() && choir.work() {}
            for (i, t) in choir.tones(body).iter().enumerate() {
                eprintln!("tone {i}: {:.0} Hz, {} waves", t.0, t.1);
            }
            choir.drive(Some(Drive { body, tone, far: v[2] * 1e-6 }));
            eye.swings.now = choir.swings(TONES);
            eye.swings.shapes.extend(choir.pattern(body, tone).map(|p| ((body, tone), p)));
            eprintln!("shape after {:.2} s", began.elapsed().as_secs_f64());
        }
        if let Some(v) = k.strip_prefix("lens=") {
            camera.lens = v.parse::<f64>().unwrap_or(0.0) * 1e-3;
        }
    }
    let band = match get(2, "light").as_str() {
        "heat" => Band::Heat,
        "xray" => Band::Xray(80.0),
        "laser" => Band::Laser,
        _ => Band::Light,
    };
    let f = Frame {
        size: [size[0], size[1]],
        samples: 4,
        bounces: 10,
        band,
        memory: 1e6,
        smooth: if samples < 200 { 5 } else { 0 },
        moves: false,
        stirs: [0.0; 4],
        brief: f32::MAX,
        parts: 1,
    };
    for _ in 0..samples.div_ceil(4) {
        let mut e = gpu.device.create_command_encoder(&Default::default());
        eye.frame(&gpu, &mut e, &heater, &camera, &f, false);
        gpu.queue.submit([e.finish()]);
        eye.meter(1.0);
        _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
    }
    eprintln!("picture after {:.2} s, exposure {:.3e}", began.elapsed().as_secs_f64(), eye.exposure);
    let scale = if band == Band::Heat {
        [w.room - 5.0, w.bodies.iter().map(|b| b.kelvin).fold(w.room + 20.0, f64::max)]
    } else {
        [0.0, 1.0]
    };
    let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let mut e = gpu.device.create_command_encoder(&Default::default());
    eye.paint(
        &gpu,
        &mut e,
        &t.create_view(&Default::default()),
        f.size,
        &Develop { scale, ..Default::default() },
    );
    let line = (4 * size[0]).next_multiple_of(256);
    let b = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (line * size[1]) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    e.copy_texture_to_buffer(
        t.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &b,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(line),
                rows_per_image: None,
            },
        },
        t.size(),
    );
    gpu.queue.submit([e.finish()]);
    let bytes: Vec<u8> = wait_for(&gpu, &b)?;
    let mut out = format!("P6\n{} {}\n255\n", size[0], size[1]).into_bytes();
    for row in bytes.chunks(line as usize).take(size[1] as usize) {
        for p in row[..4 * size[0] as usize].chunks(4) {
            out.extend(&p[..3]);
        }
    }
    let name = get(1, "out.ppm");
    let ppm = name.replace(".png", ".ppm");
    std::fs::write(&ppm, out).map_err(|e| e.to_string())
}
