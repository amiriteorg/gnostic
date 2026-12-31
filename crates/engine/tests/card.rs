//! The graphics card against the same law in double precision.
use gnostic_engine::{
    gpu::*,
    heat::{FLAME, Heat, Torch},
    world::World,
};

#[test]
fn the_card_computes_the_same_heat() {
    let gpu = pollster::block_on(Gpu::alone()).expect("a graphics card");
    let w = World::read(
        "ball 20 mm iron 1250 C skin magnetite\nrod 6 x 60 mm copper hold left 100 C hold right 0 C\n\
         block 10 x 12 x 14 mm aluminium 640 C feed top 400 W\nrod 1 x 40 mm tungsten current 30 A\nnut 13 x 6.8 x 6.5 mm titanium 900 C\n\
         cube 8 mm silica 900 C",
    )
    .unwrap();
    let mut heater = Heater::new(&gpu, &w, 4000);
    let mut slow: Vec<Heat> = w.bodies.iter().map(|b| Heat::new(b, &w, 4000)).collect();
    // And a torch on one flank of the nut.
    let torch = Torch { body: 4, at: [0.0055, 0.001, 0.002], wide: 0.002, watts: 60.0, flame: FLAME };
    heater.point(Some(torch));
    slow[4].point(Some(torch));
    for step in 0..20 {
        let mut e = gpu.device.create_command_encoder(&Default::default());
        heater.run(&gpu, &mut e, 0.1);
        gpu.queue.submit([e.finish()]);
        std::thread::scope(|s| {
            for h in &mut slow {
                s.spawn(|| h.step(0.1));
            }
        });
        if step % 10 != 9 {
            continue;
        }
        let state: Vec<[f32; 2]> = wait_for(&gpu, &heater.state).unwrap();
        let joules: Vec<f32> = wait_for(&gpu, heater.content()).unwrap();
        for ((h, f), b) in slow.iter().zip(&heater.fields).zip(&w.bodies) {
            let f = f.as_ref().unwrap();
            let (mut worst, mut mean, mut content, mut n) = (0.0f64, 0.0, 0.0, 0.0);
            let m = b.part.material;
            for (c, x) in f.grid.boxes.iter().enumerate().filter(|x| x.1.fill > 0.0) {
                let (a, k) = (state[f.first as usize + c][0] as f64, h.kelvin(c));
                worst = worst.max((a - k).abs());
                mean += x.fill * k;
                content += x.fill * (joules[f.first as usize + c] as f64 - h.content[c]);
                n += x.fill;
            }
            // In kelvin, as if nothing melted.
            let off = content / n / m.heat_capacity(500.0).unwrap();
            println!(
                "{:>4.1} s {:<16} {:7.1} K on average; the card has {off:+.4} K more, and {worst:.3} K at most in one box",
                0.1 * (step + 1) as f64,
                b.name,
                mean / n
            );
            // Where metal melts, boxes finish melting a moment earlier or later.
            let melting = m.melts().is_some_and(|t| mean / n > t - 5.0);
            assert!(off.abs() < 0.05 && worst < if melting { 4.0 } else { 0.3 }, "{}", b.name);
        }
    }
}
