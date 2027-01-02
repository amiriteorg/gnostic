//! Pictures of a whole bench as time passes: `film WORLD OUT-FOLDER WxH FIRST:STEP:LAST [speed=2] [beat=0.0167]
//! [torch=x,y,watts] [off=20] [see=heat|air|xray] [cut=0.5] [far=0.8] [pitch=0.3] [yaw=0.2] [up=20]`, times in seconds as the
//! bodies know them; `up` is how high the camera looks, in millimetres. Everything runs as in the window, by the clock, or
//! with the same time from one picture to the next (`beat`).
use gnostic_engine::{desk::*, gpu::*, world::World};

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 4 {
        return Err("film WORLD OUT-FOLDER WxH FIRST:STEP:LAST …".into());
    }
    let text = std::fs::read_to_string(&a[0]).map_err(|e| e.to_string())?;
    World::read(&text)?;
    let size: Vec<u32> = a[2].split('x').filter_map(|v| v.parse().ok()).collect();
    let times: Vec<f64> = a[3].split(':').filter_map(|v| v.parse().ok()).collect();
    let gpu = pollster::block_on(Gpu::alone())?;
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut d = Desk::new(gpu.clone(), format, &text)?;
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
    let view = t.create_view(&Default::default());
    let window = [size[0], size[1]];
    d.frame(&view, window);
    d.fit();
    let (mut torch, mut off, mut shut) = (None, f64::MAX, f64::MAX);
    for w in &a[4..] {
        let Some((k, v)) = w.split_once('=') else { continue };
        let n: Vec<f64> = v.split(',').filter_map(|v| v.parse().ok()).collect();
        match k {
            "speed" => d.speed = n[0],
            "beat" => d.beat = Some(n[0]),
            "torch" => torch = Some(n),
            "off" => off = n[0],
            "shut" => shut = n[0],
            "see" => d.look_with(match v {
                "heat" => Band::Heat,
                "air" => Band::Air,
                "stress" => Band::Stress,
                _ => Band::Xray(80.0),
            }),
            "cut" => d.cut(Some(n[0])),
            "far" => d.far *= n[0],
            "pitch" => d.pitch = n[0],
            "yaw" => d.yaw = n[0],
            "up" => d.target[2] = 1e-3 * n[0],
            "at" => d.target = [1e-3 * n[0], 1e-3 * n[1], 1e-3 * n[2]],
            _ => return Err(format!("what is {k}?")),
        }
    }
    if let Some(n) = torch {
        let spot = d.pick(n[0], n[1]).ok_or("nothing there for the torch")?;
        d.heat(Some(spot), n[2]);
    }
    let began = std::time::Instant::now();
    let (mut next, mut k, mut frames) = (times[0], 0, 0);
    while next <= times[2] + 1e-9 && began.elapsed().as_secs_f64() < 100.0 {
        if !d.ready() {
            std::thread::sleep(std::time::Duration::from_micros(300));
            continue;
        }
        if d.time >= off {
            d.heat(None, 0.0);
            off = f64::MAX;
        }
        if d.time >= shut {
            d.shut(true);
            shut = f64::MAX;
        }
        d.frame(&view, window);
        frames += 1;
        if d.time < next {
            continue;
        }
        let out = format!("{}/{k:03}.ppm", a[1]);
        save(&gpu, &t, window, &out)?;
        let all: Vec<String> = d
            .world
            .bodies
            .iter()
            .zip(&d.now)
            .enumerate()
            .map(|(i, (b, n))| {
                let [x, y, z] = b.pose.at.map(|v| 1e3 * v);
                let left = 100.0 * d.left(i);
                let heat = format!("{:.0} to {:.0} K, {:.1} % molten", n.least, n.most, 100.0 * n.liquid);
                let sun = if d.world.sun.is_some() {
                    format!(", {:.3} W from the sun", n.basks)
                } else {
                    String::new()
                };
                format!("{} at {x:.1} {y:.1} {z:.1}, {heat}, {left:.0} % left{sun}", b.name)
            })
            .collect();
        println!(
            "{out}: {:.3} s after {:.1} s at the screen, {frames} pictures, pace {:.2}; {}",
            d.time,
            began.elapsed().as_secs_f64(),
            d.pace,
            all.join("; ")
        );
        (next, k) = (next + times[1], k + 1);
    }
    Ok(())
}
fn save(gpu: &Gpu, t: &wgpu::Texture, size: [u32; 2], out: &str) -> Result<(), String> {
    let line = (4 * size[0]).next_multiple_of(256);
    let b = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (line * size[1]) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let mut e = gpu.device.create_command_encoder(&Default::default());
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
        wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
    );
    gpu.queue.submit([e.finish()]);
    let raw: Vec<u8> = wait_for(gpu, &b)?;
    let mut all = format!("P6\n{} {}\n255\n", size[0], size[1]).into_bytes();
    for row in raw.chunks(line as usize).take(size[1] as usize) {
        all.extend(row[..4 * size[0] as usize].chunks(4).flat_map(|p| &p[..3]));
    }
    std::fs::write(out, all).map_err(|e| e.to_string())
}
