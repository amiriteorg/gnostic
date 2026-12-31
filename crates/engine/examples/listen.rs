//! `listen WORLD SECONDS OUT.wav [EYE-X Y Z in m] [SPEED]`: what a world sounds like, without a card. Prints the tones of every body and
//! what was loud. One is a pressure of 4 Pa.
use gnostic_engine::{World, choir::*, motion::Motion};
use std::{error::Error, fs, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let a: Vec<String> = std::env::args().collect();
    let w = World::read(&fs::read_to_string(&a[1])?)?;
    let (seconds, rate): (f64, f64) = (a[2].parse()?, 48e3);
    let num = |i: usize, or: f64| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(or);
    let (eye, speed) = ([num(4, 0.0), num(5, -0.4), num(6, 0.25)], num(7, 1.0));
    let mut m = Motion::new(&w);
    let mut c = Choir::new(&w, rate);
    let t = Instant::now();
    let mut pieces = vec![];
    while {
        let one = Instant::now();
        let more = c.work();
        pieces.push(one.elapsed().as_secs_f64() * 1e3);
        more
    } {}
    let all = t.elapsed().as_secs_f64() * 1e3;
    pieces.sort_by(|a, b| b.total_cmp(a));
    pieces.truncate(5);
    println!("tones worked out in {all:.0} ms, the longest pieces {pieces:.0?}");
    for (i, b) in w.bodies.iter().enumerate() {
        let all = c.tones(i);
        let few: Vec<_> =
            all.iter().take(9).map(|(f, w, l)| format!("{f:.0} ({w}, {:.3})", l.unwrap_or(0.0))).collect();
        println!("{} of {}: {} tones: {}", b.name, b.part.material.id, all.len(), few.join(", "));
    }
    let mut out: Vec<[f32; 2]> = vec![];
    let (beat, mut spent, mut shown, mut n_out, mut most) = (0.01, 0.0, 0, 0, 0.0f64);
    let mut rap: Option<Vec<f64>> =
        std::env::var("RAP").ok().map(|r| r.split(' ').filter_map(|x| x.parse().ok()).collect());
    let mut one = vec![[0.0f32; 2]; (rate * beat) as usize];
    for _ in 0..(seconds / beat) as usize {
        // RAP="BODY X Y Z": the hammer after 0.1 s, at a place in mm in the body's own directions.
        if let Some(r) = rap.as_ref().filter(|_| m.time >= 0.1) {
            m.rap(r[0] as usize, [r[1] * 1e-3, r[2] * 1e-3, r[3] * 1e-3]);
            rap = None;
        }
        if m.moving() {
            m.go(beat * speed, 100_000);
        } else {
            m.time += beat * speed;
        }
        for k in &m.knocks {
            if k.speed > 0.02 && shown < 40 {
                shown += 1;
                let name = |i: usize| w.bodies.get(i).map_or("bench", |b| &b.name);
                println!(
                    "{:.4} s: {} on {}, {:.2} m/s, {:.1} g, radius {:.2} mm",
                    k.time,
                    name(k.bodies[0]),
                    name(k.bodies[1]),
                    k.speed,
                    k.mass * 1e3,
                    k.radius * 1e3
                );
            }
        }
        c.hear(News::of(&w, &mut m, eye, [1.0, 0.0, 0.0], speed, |i| [w.bodies[i].kelvin, 0.0]));
        let t = Instant::now();
        c.play(&mut one);
        spent += t.elapsed().as_secs_f64();
        out.extend(&one);
        let all: f64 = (0..w.bodies.len()).map(|i| c.stored(i)).sum();
        most = most.max(all);
        if n_out < 6 && all > 0.0 {
            n_out += 1;
            println!(
                "  {:.2} s: {:.4} mJ in the tones, {:.3} mJ moving",
                m.time,
                1e3 * all,
                1e3 * m.energy()
            );
        }
    }
    let top = out.iter().flatten().fold(0.0f32, |a, x| a.max(x.abs()));
    println!(
        "up to {top:.3} Pa, {:.0} dB; {:.2} % of the time for the sound",
        20.0 * (top / 2e-5).log10(),
        100.0 * spent / seconds
    );
    let mut f: Vec<u8> = vec![];
    let bytes = (out.len() * 4) as u32;
    f.extend(b"RIFF");
    f.extend((36 + bytes).to_le_bytes());
    f.extend(b"WAVEfmt ");
    f.extend(16u32.to_le_bytes());
    f.extend([1u16, 2].iter().flat_map(|x| x.to_le_bytes()));
    f.extend([rate as u32, rate as u32 * 4].iter().flat_map(|x| x.to_le_bytes()));
    f.extend([4u16, 16].iter().flat_map(|x| x.to_le_bytes()));
    f.extend(b"data");
    f.extend(bytes.to_le_bytes());
    f.extend(
        out.iter().flatten().flat_map(|x| ((x / 4.0).clamp(-1.0, 1.0) * 32767.0).round().to_le_bytes_i16()),
    );
    fs::write(&a[3], f)?;
    Ok(())
}
trait Short {
    fn to_le_bytes_i16(self) -> [u8; 2];
}
impl Short for f32 {
    fn to_le_bytes_i16(self) -> [u8; 2] {
        (self as i16).to_le_bytes()
    }
}
