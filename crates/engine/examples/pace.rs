//! What motion costs without any picture: `pace WORLD SECONDS`
use gnostic_engine::{World, motion::Motion};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let w = World::read(&std::fs::read_to_string(&a[1]).unwrap()).unwrap();
    let began = std::time::Instant::now();
    let mut m = Motion::new(&w);
    println!("set up in {:.1} ms", began.elapsed().as_secs_f64() * 1e3);
    let all: f64 = a[2].parse().unwrap();
    let n = 12;
    let field = |m: &Motion| {
        let poses: Vec<_> = (0..w.bodies.len()).map(|i| m.pose(i)).collect();
        m.field.as_ref().map_or((0.0, 0.0), |f| (f.stored(&poses), f.heat.iter().sum::<f64>()))
    };
    for _ in 0..n {
        let (t, s) = (std::time::Instant::now(), m.steps);
        m.go(all / n as f64, 10_000_000);
        let took = t.elapsed().as_secs_f64();
        let v = (0..w.bodies.len()).map(|i| gnostic_engine::vec::len(m.speed(i).0)).fold(0.0, f64::max);
        println!(
            "{:.3} s: {:.2} s of work per second, {} steps, {:.0} us each, fastest {v:.3} m/s, {:.3} mJ, {:.3} mJ of heat; {}",
            m.time,
            took / (all / n as f64),
            m.steps - s,
            took * 1e6 / (m.steps - s).max(1) as f64,
            1e3 * (m.energy() + field(&m).0),
            1e3 * field(&m).1,
            (0..w.bodies.len())
                .map(|i| format!("{:.1}", m.pose(i).at[2] * 1e3))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
}
