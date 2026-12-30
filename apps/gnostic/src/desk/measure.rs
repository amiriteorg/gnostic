//! How long frames take in the real window, at every stop, moving and at rest.
use super::{
    Look,
    hands::{Done, Hands},
    shell::Live,
};
use egui::{Event, PointerButton, pos2};
use gnostic_experiments::stage::stops::{ARRAY, CELL};
use serde::Serialize;
use std::{
    fmt::Write,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

/// Median, 95th and 99th percentile, by nearest rank.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Spread {
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
}
impl Spread {
    pub fn of(mut v: Vec<f64>) -> Self {
        if v.is_empty() {
            return Self::default();
        }
        v.sort_by(f64::total_cmp);
        let at = |q: f64| v[((q * v.len() as f64).ceil() as usize).clamp(1, v.len()) - 1];
        Self { p50: at(0.50), p95: at(0.95), p99: at(0.99) }
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub stop: String,
    pub moving: bool,
    pub seconds: f64,
    pub frames: usize,
    /// Milliseconds from one picture handed to the screen to the next.
    pub between: Spread,
    /// Share of the screen's refreshes that got no new picture.
    pub missed: f64,
    /// Milliseconds from handing a frame to the graphics card until it was finished. Waiting for the screen and other
    /// programs' work on the card are in it.
    pub card: Spread,
    /// Milliseconds from the card's first work on a frame to its last, by the card's own clock. All 0 if it has none.
    pub own: Spread,
    /// Milliseconds of this program before that.
    pub work: Spread,
    /// Pixels traced for the picture: least, median and most while measured, and those of the window.
    pub drawn: [[u32; 2]; 3],
    pub window: [u32; 2],
    /// Samples behind every pixel at the end, and after so many seconds at rest.
    pub samples: u32,
    pub reached: Vec<(f64, u32)>,
}

/// Seconds at rest after which the samples are counted.
const LOOKS: [f64; 3] = [1.0, 3.0, 10.0];
/// Share of the refreshes that got no new picture, from the times between the pictures. Each of them alone says little:
/// a late picture is often followed by an early one, and pictures 1.2 refreshes apart leave out every sixth refresh
/// though no gap is long.
fn missed(gaps: &[f64], refresh: f64) -> f64 {
    let all: f64 = gaps.iter().sum();
    if all > 0.0 { (1.0 - gaps.len() as f64 * refresh / all).max(0.0) } else { 0.0 }
}
/// Turn the view as a hand would, by dragging, for `seconds`.
fn turn(h: &mut Live, seconds: f64) -> Done {
    let ([w, high], ratio) = h.size();
    let mut at = pos2(0.5 * w as f32, 0.5 * high as f32) / ratio;
    h.step(vec![Event::PointerMoved(at)])?;
    h.button(at, PointerButton::Primary, true)?;
    let clock = Instant::now();
    let mut n = 0;
    while clock.elapsed().as_secs_f64() < seconds {
        // To and fro, about 7 degrees each way.
        let by = if (n / 50) % 2 == 0 { 1.0 } else { -1.0 };
        at.x += 2.0 * if n < 25 { -by } else { by };
        n += 1;
        h.step(vec![Event::PointerMoved(at)])?;
    }
    h.button(at, PointerButton::Primary, false)
}
fn row(h: &mut Live, stop: &str, moving: bool, seconds: f64, refresh: f64) -> Row {
    let card = h.painter().view.frames();
    let beats = std::mem::take(&mut h.shell.beats);
    let long = |f: &dyn Fn(&super::shell::Beat) -> f64| Spread::of(beats.iter().map(f).collect());
    let mut sizes: Vec<_> = beats.iter().map(|b| b.drawn).collect();
    sizes.sort_by_key(|d| d[0] * d[1]);
    let size = |k: usize| sizes.get(k).copied().unwrap_or_default();
    let gaps: Vec<f64> = beats.iter().map(|b| b.between).collect();
    Row {
        stop: stop.into(),
        moving,
        seconds,
        frames: beats.len(),
        between: long(&|b| b.between),
        missed: missed(&gaps, refresh),
        card: Spread::of(card.done),
        own: Spread::of(card.laps.iter().map(|l| f64::from(l.work)).collect()),
        work: long(&|b| b.work),
        drawn: [size(0), size(sizes.len() / 2), size(sizes.len().saturating_sub(1))],
        window: h.size().0,
        samples: h.painter().samples(),
        reached: vec![],
    }
}
/// Every stop: get there, turn, let go. `refresh` is the time between two refreshes of the screen in milliseconds.
pub fn stops(h: &mut Live, only: Option<usize>, moving: f64, still: f64, refresh: f64) -> Done<Vec<Row>> {
    let mut out = vec![];
    // Someone has to ask the card often whether it has finished, or it is noticed only at the next frame.
    let device = h.painter().gpu.device.clone();
    let on = Arc::new(AtomicBool::new(true));
    let watch = on.clone();
    let watcher = std::thread::spawn(move || {
        while watch.load(Relaxed) {
            _ = device.poll(wgpu::PollType::Poll);
            std::thread::sleep(Duration::from_micros(250));
        }
    });
    let forget = |h: &mut Live| {
        h.shell.beats.clear();
        h.painter().view.frames();
    };
    // The memory is measured with its voltages painted on as well, which costs more.
    let plain = (0..h.desk().stops().len()).map(|k| (k, Look::Plain));
    let all = plain.chain([(ARRAY, Look::Cells), (CELL, Look::Cells)]);
    for (k, look) in all.filter(|(k, _)| only.is_none_or(|o| o == *k)) {
        let name = h.desk().stops()[k].name;
        let name = if look == Look::Cells { format!("{name}, volts") } else { name.to_string() };
        h.desk().go(k);
        h.desk().pick_stop(k);
        h.desk().look = look;
        while h.desk().flying() {
            h.step(vec![])?;
        }
        // The size of the picture in motion finds its level.
        turn(h, 1.5)?;
        forget(h);
        turn(h, moving)?;
        out.push(row(h, &name, true, moving, refresh));
        for _ in 0..10 {
            h.step(vec![])?;
        }
        forget(h);
        let clock = Instant::now();
        let mut reached = vec![];
        while clock.elapsed().as_secs_f64() < still {
            h.step(vec![])?;
            if let Some(t) = LOOKS.get(reached.len()).filter(|t| clock.elapsed().as_secs_f64() >= **t) {
                reached.push((*t, h.painter().samples()));
            }
        }
        out.push(Row { reached, ..row(h, &name, false, still, refresh) });
    }
    on.store(false, Relaxed);
    _ = watcher.join();
    Ok(out)
}
/// What to say when the window did not get the pixels it was asked for.
pub fn smaller(asked: [u32; 2], got: [u32; 2]) -> Option<String> {
    let [[w, h], [x, y]] = [asked, got];
    (x < w || y < h).then(|| {
        format!(
            "The window is smaller than asked: {x}x{y} pixels instead of {w}x{h}. All rows are for {x}x{y}."
        )
    })
}
pub fn table(rows: &[Row]) -> String {
    let mut out = String::from(
        "| Stop | Eye | Frame, median / 95 % / 99 % ms | Refreshes missed | Until the card is done, median / 95 % ms | Card's own clock, median / 95 % ms | Own work, 95 % ms | Pixels traced | Samples at the end | After 1, 3, 10 s |\n|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for r in rows {
        let [a, m, b] = r.drawn.map(|d| format!("{}x{}", d[0], d[1]));
        let drawn = if a == b { a } else { format!("{m} ({a} to {b})") };
        _ = writeln!(
            out,
            "| {} | {} | {:.1} / {:.1} / {:.1} | {:.1} % | {:.1} / {:.1} | {:.1} / {:.1} | {:.1} | {drawn} | {} | {} |",
            r.stop,
            if r.moving { "moving" } else { "at rest" },
            r.between.p50,
            r.between.p95,
            r.between.p99,
            r.missed * 100.0,
            r.card.p50,
            r.card.p95,
            r.own.p50,
            r.own.p95,
            r.work.p95,
            r.samples,
            r.reached.iter().map(|x| x.1.to_string()).collect::<Vec<_>>().join(", ")
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn percentiles_are_nearest_rank() {
        let s = Spread::of((1..=100).rev().map(f64::from).collect());
        assert_eq!([s.p50, s.p95, s.p99], [50.0, 95.0, 99.0]);
        assert_eq!(Spread::of(vec![3.0]).p95, 3.0);
    }
    #[test]
    fn missed_refreshes_come_from_all_gaps_together() {
        let r = 1000.0 / 120.0;
        // Every picture a little late: one refresh in six stays without.
        assert!((missed(&[1.2 * r; 600], r) - 1.0 / 6.0).abs() < 1e-9);
        // On time, but noticed late and then early.
        let jitter: Vec<f64> = (0..600).map(|k| r * [1.0, 1.7, 0.3, 1.0, 0.6, 1.4][k % 6]).collect();
        assert!(missed(&jitter, r).abs() < 1e-9);
        // Every other refresh, and faster than the screen.
        assert!((missed(&[2.0 * r; 600], r) - 0.5).abs() < 1e-9);
        assert_eq!(missed(&[0.5 * r; 600], r), 0.0);
        assert_eq!(missed(&[], r), 0.0);
    }
    #[test]
    fn a_smaller_window_is_told() {
        assert_eq!(smaller([1920, 1080], [1920, 1080]), None);
        assert_eq!(smaller([1920, 1080], [2880, 1800]), None);
        let said = smaller([1920, 1080], [1920, 1018]).unwrap();
        assert!(said.contains("1920x1018") && said.contains("instead of 1920x1080"), "{said}");
    }
}
