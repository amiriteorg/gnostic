//! E09: the journey of docket 03, section 1, made with the pointer and the keys, and what must be true on the way.
use super::{
    BUDGET, Desk, Look, Run, Span,
    hands::{Done, Hands},
    ui::{TOOLS, readings, status},
};
use egui::{Key, PointerButton};
use gnostic_dram::design::TICK_S;
use gnostic_experiments::{
    out::CURVES,
    stage::{
        READ,
        stops::{CELL, CONTACT, EDGE, SUPPLY, VIA},
    },
};
use gnostic_reference::Kind;
use gnostic_world::Gate;
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    time::Instant,
};

const CASE: &str = "E09 journey";
/// Film coefficient of the branch, W/m2K.
const FILM: f64 = 25.0;

#[derive(Clone, Debug, Serialize)]
pub struct Step {
    pub step: String,
    pub seconds: f64,
    pub picture: Option<String>,
    /// What the card says at the end of the step.
    pub readings: Vec<(String, String, String)>,
    pub instant: String,
    pub observation: String,
}
struct Log<'a> {
    out: &'a Path,
    clock: Instant,
    steps: Vec<Step>,
    gates: Vec<Gate>,
}
impl Log<'_> {
    fn step(&mut self, h: &mut dyn Hands, step: &str, picture: Option<&str>) -> Done {
        let picture = picture.map(|p| format!("{p}.png"));
        if let Some(p) = &picture {
            h.settle(if h.live() { 24 } else { 128 })?;
            h.save(&self.out.join(p))?;
        }
        let d = h.desk();
        self.steps.push(Step {
            step: step.into(),
            seconds: self.clock.elapsed().as_secs_f64(),
            picture,
            readings: readings(d).into_iter().map(|(a, b, c)| (a.into(), b, c)).collect(),
            instant: d.instant(),
            observation: status(d).observation,
        });
        Ok(())
    }
    fn yes(&mut self, name: &str, yes: bool, basis: &str) {
        self.gates.push(Gate::holds(CASE, name, yes, basis));
    }
}
fn picked(d: &Desk) -> (String, String) {
    let e = d.picked.and_then(|p| d.stage.entity(p.entity));
    e.map_or_else(Default::default, |e| (e.name.clone(), e.net.clone()))
}
/// The number in front of a unit in a reading.
fn number(d: &Desk, name: &str) -> f64 {
    let all = readings(d);
    let r = all.iter().find(|r| r.0 == name).and_then(|r| r.1.split(' ').next()?.parse().ok());
    r.unwrap_or(f64::NAN)
}
/// Share of pixels that differ by more than a few steps.
fn differs(a: &[u8], b: &[u8]) -> f64 {
    let n = a.as_chunks::<3>().0.iter().zip(b.as_chunks::<3>().0);
    let far = n.filter(|(p, q)| (0..3).any(|k| p[k].abs_diff(q[k]) > 6)).count();
    far as f64 / (a.len() / 3).max(1) as f64
}
/// Every value of the run at the playhead, as bits.
fn values(d: &Desk) -> Vec<u64> {
    let read = &d.run().reads[d.clock.moment];
    let all = read.curves.keys().map(|n| d.read(d.shown, n).to_bits());
    all.chain(d.kelvin(d.shown).map(f64::to_bits)).collect()
}

/// Copies the run into `out`, so that the branch is solved afresh and nothing older is touched.
pub fn open(root: &Path, run: &Path, out: &Path) -> Done<Desk> {
    let to = out.join("runs/base");
    let old = out.join("runs");
    if old.exists() {
        std::fs::remove_dir_all(&old).map_err(|e| e.to_string())?;
    }
    fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            let to = to.join(e.file_name());
            if e.file_type()?.is_dir() {
                copy(&e.path(), &to)?
            } else {
                std::fs::copy(e.path(), to).map(|_| ())?
            }
        }
        Ok(())
    }
    copy(run, &to).map_err(|e| format!("{}: {e}", run.display()))?;
    Desk::open(root, &[to], BUDGET)
}

pub fn verify(h: &mut dyn Hands, out: &Path) -> Done<(Vec<Step>, Vec<Gate>)> {
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut log = Log { out, clock: Instant::now(), steps: vec![], gates: vec![] };
    let l = &mut log;
    light(h, l)?;
    descend(h, l)?;
    follow(h, l)?;
    access(h, l)?;
    time(h, l)?;
    heat(h, l)?;
    branch(h, l)?;
    export(h, l)?;
    panels(h, l)?;
    bit(h, l)?;
    Ok((log.steps, log.gates))
}

/// The exposed board under a light that can be moved.
fn light(h: &mut dyn Hands, l: &mut Log) -> Done {
    h.press("Board")?;
    l.step(h, "The board", Some("1-board"))?;
    let (before, run) = (h.picture()?, h.desk().run().done.digest);
    let known = values(h.desk());
    let turn = h.desk().studio.key.turn;
    h.press("Panel Light")?;
    let bar = h.place("Key lamp Around")?;
    // The slider takes the first 200 points of the control.
    h.click([bar.left() + if turn > 0.0 { 40.0 } else { 160.0 }, bar.center().y])?;
    l.step(h, "The key lamp moved", Some("2-light"))?;
    let round = 2.0 * std::f64::consts::PI;
    let moved = (h.desk().studio.key.turn - turn).rem_euclid(round);
    let moved = moved.min(round - moved);
    h.press("Panel Light")?;
    h.settle(24)?;
    let share = differs(&before, &h.picture()?);
    l.gates.push(Gate::at_least(CASE, "turn of the key lamp by its slider", "rad", 0.5, moved, "one click"));
    l.gates.push(Gate::at_least(
        CASE,
        "share of the picture that the lamp changed",
        "",
        0.02,
        share,
        "pixels off by more than 6 of 255",
    ));
    let same = values(h.desk()) == known && h.desk().run().done.digest == run;
    l.yes(
        "the lamp changed no value of the run",
        same,
        "every curve at the playhead and six temperatures, bit by bit",
    );
    Ok(())
}
/// Pick the pad that supplies the memory and go into its plated hole.
fn descend(h: &mut dyn Hands, l: &mut Log) -> Done {
    h.press("Board")?;
    while h.desk().flying() {
        h.step(vec![])?;
    }
    let axis = h.desk().stops()[SUPPLY].orbit.focus;
    // On the ring of copper, half way between the hole and its edge.
    let at = h.spot([axis[0] + 0.7e-3, axis[1], axis[2]]);
    h.click(at)?;
    let (name, net) = picked(h.desk());
    l.yes(
        "a click on the board picks the supply pad",
        name.starts_with("J1.1") && net == "VDD",
        &format!("{name}, net {net}"),
    );
    let shown = number(h.desk(), "Supply here");
    let d = h.desk();
    let recorded = d.read(d.shown, "pcb.in.V") * 1e3;
    l.gates.push(Gate::within(
        CASE,
        "supply on the card against the record",
        "mV",
        recorded,
        shown,
        0.05,
        "pcb.in.V at the playhead; the card has one decimal",
    ));
    l.step(h, "The supply pad picked", None)?;
    h.key(Key::F)?;
    while h.desk().flying() {
        h.step(vec![])?;
    }
    // The far wall of the hole, near its lower end, until the eye is well below the pad.
    for _ in 0..40 {
        if h.desk().orbit.eye()[2] < -0.1e-3 {
            break;
        }
        let at = h.spot([axis[0], axis[1] + 0.6e-3, -1.2e-3]);
        h.scroll(at, 100.0)?;
    }
    let eye = h.desk().orbit.eye();
    let inside = (eye[0] - axis[0]).hypot(eye[1] - axis[1]) < 0.65e-3 && eye[2] < 0.0;
    l.yes(
        "the wheel takes the eye into the plated hole",
        inside,
        &format!("{:.0} um below the pad", -eye[2] * 1e6),
    );
    l.step(h, "Inside the plated hole", Some("3-barrel"))?;
    Ok(())
}
/// Under the return plane, and along the net to the chip.
fn follow(h: &mut dyn Hands, l: &mut Log) -> Done {
    let mut parts = vec![];
    for (stop, to) in [(SUPPLY, "supply pad"), (VIA, "via"), (CONTACT, "package contact")] {
        h.press(&format!("Follow VDD to the {to}"))?;
        while h.desk().flying() {
            h.step(vec![])?;
        }
        let (name, net) = picked(h.desk());
        parts.push((h.desk().stop == Some(stop) && net == "VDD", name));
        if stop == VIA {
            l.step(h, "The via that feeds the chip", Some("4-via"))?;
        }
    }
    let names: Vec<&str> = parts.iter().map(|p| p.1.as_str()).collect();
    l.yes("the net leads from the pad to the package contact", parts.iter().all(|p| p.0), &names.join(", "));
    l.step(h, "The package contact", Some("5-contact"))?;
    h.press("Via")?;
    while h.desk().flying() {
        h.step(vec![])?;
    }
    // Round to below by hand.
    let ([w, high], ratio) = h.size();
    let middle = [0.6 * w as f32 / ratio, 0.6 * high as f32 / ratio];
    h.drag(middle, [0.0, -160.0], PointerButton::Primary)?;
    let tilt = h.desk().orbit.tilt;
    l.gates.push(Gate::at_least(
        CASE,
        "tilt of the eye after a drag to below",
        "rad",
        1.75,
        tilt,
        "level is 1.571",
    ));
    h.press("Return plane from below")?;
    while h.desk().flying() {
        h.step(vec![])?;
    }
    let (name, net) = picked(h.desk());
    let under = h.desk().orbit.eye()[2] < -1.57e-3;
    l.yes(
        "the return plane is seen from under the board",
        under && net == "GND",
        &format!("{name}, net {net}"),
    );
    l.step(h, "Under the return plane", Some("6-plane"))
}
/// One memory cell during an access: pause, and compare what the card says with the record.
fn access(h: &mut dyn Hands, l: &mut Log) -> Done {
    h.press("Memory array")?;
    l.step(h, "The memory array", Some("7-array"))?;
    h.press("Memory cell")?;
    h.press("Volts")?;
    while h.desk().flying() {
        h.step(vec![])?;
    }
    let (spot, cell) = (h.desk().cell_spot(CELL).ok_or("no storage rod")?, h.desk().stops()[CELL].cell);
    let at = h.spot(spot);
    h.click(at)?;
    l.yes(
        "a click picks the registered cell",
        h.desk().picked.and_then(|p| p.cell) == cell,
        &format!("{cell:?}"),
    );
    // Let the read play into the sharing of charge, then stop it.
    let from = h.desk().clock.inside;
    h.press("Play")?;
    let reached = h.until(8.0, &mut |d| d.clock.inside > 8.0e6)?;
    h.press("Play")?;
    let paused = h.desk().clock.inside;
    for _ in 0..20 {
        h.step(vec![])?;
    }
    let d = h.desk();
    l.yes(
        "play and pause",
        reached && from == 0.0 && d.clock.inside == paused && !d.clock.playing,
        &format!("stopped at {:.2} ns and stays there", paused * 1e-6),
    );
    h.press("Step on")?;
    let d = h.desk();
    let start = d.moment().tick;
    let ticks: Vec<i64> =
        d.run().reads[d.clock.moment].curves["dram.vdd"].iter().map(|p| p.0 - start).collect();
    let on = ticks.contains(&(d.clock.inside as i64)) && d.clock.inside > paused;
    let here = d.clock.inside;
    h.press("Step back")?;
    h.press("Step back")?;
    let d = h.desk();
    let back = ticks.contains(&(d.clock.inside as i64)) && d.clock.inside < here;
    l.yes(
        "single steps land on accepted steps of the solver",
        on && back,
        &format!("{:.4} ns and back to {:.4} ns", here * 1e-6, d.clock.inside * 1e-6),
    );
    let (cell_mv, line_mv) = (number(d, "Cell"), number(d, "Its bit line"));
    let own = [d.read(d.shown, "dram.cell0"), d.read(d.shown, "dram.BL0")].map(|v| v * 1e3);
    l.gates.push(Gate::within(
        CASE,
        "cell voltage on the card against the record",
        "mV",
        own[0],
        cell_mv,
        0.05,
        "dram.cell0 at the playhead",
    ));
    l.gates.push(Gate::within(
        CASE,
        "bit line voltage on the card against the record",
        "mV",
        own[1],
        line_mv,
        0.05,
        "dram.BL0 at the playhead",
    ));
    l.step(h, "A memory access, paused", Some("8-access"))?;
    h.press("Panel Read")?;
    let chart = h.place("Supply chart")?;
    // The 10th of 46 ns: the plot starts 46 points in and ends where the names of the lines begin.
    h.click([chart.left() + 46.0 + 0.18 * (chart.width() - 110.0), chart.center().y])?;
    let d = h.desk();
    let ns = d.clock.inside * 1e-6;
    l.yes(
        "a click on the waveform moves the playhead",
        (4.0..14.0).contains(&ns) && d.clock.span == Span::Read,
        &format!("{ns:.2} ns"),
    );
    l.step(h, "The supply waveform beside the charge", Some("9-waveform"))?;
    h.desk().mark();
    h.press("Panel Read")
}
/// Slow motion, repeat and seeking backwards.
fn time(h: &mut dyn Hands, l: &mut Log) -> Done {
    let mut worst = 0f64;
    let mut say = vec![];
    for (rate, wait) in [(0.01, 0.8), (1.0, 0.8), (2.0, 0.8)] {
        h.desk().seek(1e6);
        h.desk().clock.rate = rate;
        h.key(Key::Space)?;
        let (from, clock) = (h.desk().clock.inside, Instant::now());
        let mut gone = 0.0;
        while gone < wait {
            h.step(vec![])?;
            gone = if h.live() { clock.elapsed().as_secs_f64() } else { gone + 1.0 / 60.0 };
        }
        let ratio = (h.desk().clock.inside - from) * TICK_S / gone;
        h.key(Key::Space)?;
        worst = worst.max((ratio / (rate * 2e-9) - 1.0).abs());
        say.push(format!("{:.3} ns", ratio * 1e9));
    }
    h.desk().clock.rate = 1.0;
    // A window rounds to its frames, so it may be off by two of the 48.
    let limit = if h.live() { 0.05 } else { 1e-6 };
    l.gates.push(Gate::at_most(
        CASE,
        "slow motion against what the time bar says",
        "",
        limit,
        worst,
        &format!("a hundredth, once and twice; per second: {}", say.join(", ")),
    ));
    // Backwards is a lookup of what was recorded.
    h.desk().seek(10e6);
    let there = values(h.desk());
    h.desk().seek(30e6);
    h.desk().seek(10e6);
    l.yes(
        "seeking back shows the recorded state again",
        values(h.desk()) == there,
        "10 ns, 30 ns, 10 ns, bit by bit",
    );
    h.desk().clock.repeat = Some([9e6, 10e6]);
    h.desk().clock.rate = 2.0;
    h.key(Key::Space)?;
    let (mut turns, mut out, mut last) = (0, 0, 0.0);
    let clock = Instant::now();
    for _ in 0..120 {
        h.step(vec![])?;
        let now = h.desk().clock.inside;
        (turns, out) = (turns + (now < last) as usize, out + !(9e6..=10e6).contains(&now) as usize);
        last = now;
    }
    h.key(Key::Space)?;
    h.desk().clock.repeat = None;
    h.desk().clock.rate = 1.0;
    // The first step may still be outside: play started where the playhead stood.
    l.yes(
        "a part of the read repeats",
        turns >= 2 && out <= 1,
        &format!("9 to 10 ns, {turns} times round in {:.1} s", clock.elapsed().as_secs_f64()),
    );
    Ok(())
}
/// Out again, to see the heat of a quarter of an hour.
fn heat(h: &mut dyn Hands, l: &mut Log) -> Done {
    h.press("Board")?;
    h.press("Heat")?;
    h.press("15 minutes")?;
    h.desk().seek_warming(0.0);
    h.desk().clock.rate = 2.0;
    h.press("Play")?;
    let ended = h.until(20.0, &mut |d| !d.clock.playing)?;
    h.desk().clock.rate = 1.0;
    let d = h.desk();
    let last = d.run().done.summary.warming.last().map_or(f64::NAN, |w| w[1]);
    l.yes(
        "the quarter of an hour plays to its end",
        ended && d.clock.seconds == d.run().done.receipt.until_s,
        &format!("{:.0} s", d.clock.seconds),
    );
    l.gates.push(Gate::within(
        CASE,
        "die at the end against the record",
        "K",
        last,
        d.kelvin(0)[0],
        1e-9,
        "last committed row",
    ));
    l.yes(
        "the picture says that temperature is painted on",
        d.look == Look::Heat && status(d).observation.contains("painted on"),
        &status(d).source,
    );
    h.press("Panel Heat")?;
    l.step(h, "Heat after 15 minutes", Some("10-heat"))?;
    h.press("Panel Heat")
}
/// Another cooling, the same reads, side by side.
fn branch(h: &mut dyn Hands, l: &mut Log) -> Done {
    h.press("Panel Cooling")?;
    let clock = Instant::now();
    h.press("Repeat the same reads")?;
    let started = h.desk().job.is_some();
    // The interface goes on while it solves.
    let mut frames = 0;
    let ended = h.until(120.0, &mut |d| {
        frames += 1;
        d.job.is_none()
    })?;
    let took = clock.elapsed().as_secs_f64();
    l.yes(
        "a branch is solved beside the interface",
        started && ended && h.desk().runs.len() == 2,
        &format!("{took:.1} s, {frames} frames drawn meanwhile"),
    );
    let d = h.desk();
    let c = d.comparison.clone().ok_or_else(|| d.notice.clone().unwrap_or("no comparison".into()))?;
    let (a, b): (&Run, &Run) = (&d.runs[0], &d.runs[1]);
    let only = c.differs.len() == 1 && c.differs.get("heat.h_W_m2K") == Some(&[a.film(), FILM]);
    l.yes(
        "only the cooling differs",
        only && b.done.receipt.parent == Some(a.done.digest),
        &format!("{:?}", c.differs),
    );
    l.yes(
        "both runs repeat the same reads",
        a.done.receipt.workload == b.done.receipt.workload && c.rows.iter().all(|r| r.a.tick == r.b.tick),
        &format!("workload {}, equal ticks", c.workload.short()),
    );
    let (film, set) = (d.runs[1].film(), FILM);
    l.gates.push(Gate::within(
        CASE,
        "cooling of the branch",
        "W/m2K",
        set,
        film,
        0.0,
        "as set by the slider",
    ));
    h.press("900 s")?;
    l.step(h, "Two coolings compared", Some("11-comparison"))?;
    h.press("Panel Cooling")?;
    // The place that was kept during the first run, once for each run.
    let kept = h.desk().bookmarks.last().map(|b| b.name.clone()).ok_or("no bookmark")?;
    let mut seen = vec![];
    for run in [0, 1] {
        h.press(&kept)?;
        while h.desk().flying() {
            h.step(vec![])?;
        }
        h.desk().shown = run;
        h.press("900 s")?;
        h.desk().seek(10e6);
        let d = h.desk();
        let m = d.moment();
        seen.push((d.orbit, d.clock.inside, m.pad_least_v, m.margin_after_refresh_mv, d.kelvin(run)[0]));
        l.step(
            h,
            if run == 0 { "The kept place, first run" } else { "The kept place, second run" },
            Some(["12-kept-base", "13-kept-cooled"][run]),
        )?;
    }
    let (p, q) = (seen[0], seen[1]);
    l.yes(
        "both are seen from the same place at the same instant",
        (p.0, p.1) == (q.0, q.1),
        "the bookmark, exactly",
    );
    let r = c.rows.last().ok_or("no rows")?;
    let same = (p.2, p.3, q.2, q.3)
        == (r.a.pad_least_v, r.a.margin_after_refresh_mv, r.b.pad_least_v, r.b.margin_after_refresh_mv);
    l.yes(
        "the table and the two places give the same numbers",
        same,
        &format!(
            "voltage drop {:.2} and {:.2} mV, margin after 64 ms {:.3} and {:.3} mV",
            1e3 - 1e3 * p.2,
            1e3 - 1e3 * q.2,
            p.3,
            q.3
        ),
    );
    l.gates.push(Gate::at_least(
        CASE,
        "die cooler in the branch",
        "K",
        1.0,
        p.4 - q.4,
        &format!("{:.2} and {:.2} K at 900 s", p.4, q.4),
    ));
    l.gates.push(Gate::at_least(
        CASE,
        "margin after 64 ms, larger in the branch",
        "mV",
        0.01,
        q.3 - p.3,
        "less leakage in a cooler die",
    ));
    Ok(())
}
/// A picture that carries what is needed to read it.
fn export(h: &mut dyn Hands, l: &mut Log) -> Done {
    h.press("Panel Export")?;
    h.press("Export frame")?;
    h.step(vec![])?;
    let path = match h.controls().said.clone() {
        Some(Ok(p)) => PathBuf::from(p),
        other => return Err(format!("no export: {other:?}")),
    };
    let text = std::fs::read_to_string(path.with_extension("json")).map_err(|e| e.to_string())?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let png = std::fs::read(&path).map_err(|e| e.to_string())?;
    let side = |at: usize| png.get(at..at + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let d = h.desk();
    let s = status(d);
    let right = [
        v["status"]["run_digest"] == s.run_digest.as_str(),
        v["status"]["observation"] == s.observation.as_str(),
        v["status"]["evidence"] == s.evidence.as_str(),
        v["frame_time_s"].as_f64() == Some(d.now()),
        v["status"]["playback_ratio"].as_f64() == Some(0.0),
        v["scale"]["metres_per_pixel_at_focus"].as_f64().is_some_and(|x| x > 0.0),
        v["scale"]["exaggeration"].as_f64() == Some(1.0),
    ];
    let what =
        "run, observation mode, evidence level, frame time, playback ratio, absolute scale, no exaggeration";
    l.yes("the export says what its picture shows", right.iter().all(|x| *x), what);
    let size = h.size().0;
    l.yes(
        "the exported picture is whole",
        [side(16), side(20)] == size && png.starts_with(b"\x89PNG"),
        &format!("{}x{} pixels", side(16), side(20)),
    );
    std::fs::copy(&path, l.out.join("14-export.png")).map_err(|e| e.to_string())?;
    std::fs::copy(path.with_extension("json"), l.out.join("14-export.json")).map_err(|e| e.to_string())?;
    l.step(h, "Exported", None)
}
/// Pixels of a window that is as large as this for someone who looks at it, whatever the scale of the screen.
fn points(h: &dyn Hands, size: [u32; 2]) -> [u32; 2] {
    let ratio = h.size().1;
    size.map(|n| (n as f32 * ratio).round() as u32)
}
/// A section by hand, then every panel in a window of three sizes.
fn panels(h: &mut dyn Hands, l: &mut Log) -> Done {
    h.press("As it looks")?;
    h.press("Supply pad")?;
    h.settle(24)?;
    let (known, whole) = (values(h.desk()), h.picture()?);
    h.press("Panel Section")?;
    h.press("Upright")?;
    let first = h.desk().cut;
    h.press("Deeper")?;
    let second = h.desk().cut;
    h.settle(24)?;
    let share = differs(&whole, &h.picture()?);
    l.step(h, "Cut open by hand", Some("15-section"))?;
    h.press("Close")?;
    let shut = h.desk().cut.is_none();
    h.press("Panel Section")?;
    let good = first.is_some() && second.is_some() && first != second && share > 0.02 && shut;
    l.yes(
        "a section opens, moves and closes",
        good && values(h.desk()) == known,
        &format!("{:.0} % of the picture changed, no value of the run did", 100.0 * share),
    );
    let home = h.size().0;
    let (mut outside, mut seen) = (vec![], vec![]);
    for (k, size) in [points(h, [1000, 640]), points(h, [1600, 860]), home].into_iter().enumerate() {
        h.resize(size)?;
        h.settle(4)?;
        let (now, ratio) = h.size();
        let (w, high) = (now[0] as f32 / ratio, now[1] as f32 / ratio);
        for (_, name) in TOOLS {
            h.press(&format!("Panel {name}"))?;
            h.step(vec![])?;
            h.step(vec![])?;
            let (panel, bar, head) = (h.place("Open panel")?, h.place("Toolbar")?, h.place("Header")?);
            let inside =
                panel.left() >= 0.0 && panel.top() >= 0.0 && panel.right() <= w && bar.bottom() <= high;
            if !inside || panel.bottom() > bar.top() || panel.top() < head.bottom() {
                outside.push(format!("{name} at {}x{}", now[0], now[1]));
            }
            if k == 0 {
                l.step(
                    h,
                    &format!("{name} in a small window"),
                    Some(&format!("16-small-{}", name.to_lowercase())),
                )?;
            }
            h.press(&format!("Panel {name}"))?;
        }
        let picture = h.picture()?;
        let whole = picture.len() == 3 * (now[0] * now[1]) as usize && picture.iter().any(|b| *b > 60);
        if !whole {
            outside.push(format!("the picture at {}x{}", now[0], now[1]));
        }
        seen.push(format!("{}x{}", now[0], now[1]));
    }
    l.yes(
        "every panel fits the window and leaves the header free, at three sizes",
        outside.is_empty(),
        &format!(
            "7 panels at {}; {}",
            seen.join(", "),
            if outside.is_empty() { "all fit".into() } else { outside.join(", ") }
        ),
    );
    Ok(())
}
/// From a trace on the board to the finger on which the bit leaves, at the instant it is there.
fn bit(h: &mut dyn Hands, l: &mut Log) -> Done {
    h.press("Board")?;
    while h.desk().flying() {
        h.step(vec![])?;
    }
    // The middle of the longest straight piece of the trace that lies clear of the panels.
    let own = |d: &Desk, s: &gnostic_reference::Solid| {
        s.kind == Kind::Track && d.stage.entity(s.id).is_some_and(|e| e.net == READ)
    };
    let d = h.desk();
    let mut legs: Vec<_> = d.stage.model.solids.iter().filter(|s| own(d, s)).copied().collect();
    legs.sort_by(|a, b| b.half[0].total_cmp(&a.half[0]));
    let ([w, high], ratio) = h.size();
    let (w, high) = (w as f32 / ratio, high as f32 / ratio);
    let free = |at: &[f32; 2]| (320.0..w - 20.0).contains(&at[0]) && (170.0..high - 120.0).contains(&at[1]);
    let at = legs.iter().map(|s| h.spot([s.centre[0], s.centre[1], s.centre[2] + s.half[2]])).find(free);
    let at = at.ok_or("no trace for the bit in the picture")?;
    h.click(at)?;
    let (name, net) = picked(h.desk());
    l.yes("a click on the board picks the trace of the bit", net == READ, &format!("{name}, net {net}"));
    h.press(&format!("Follow {READ} to the edge connector"))?;
    while h.desk().flying() {
        h.step(vec![])?;
    }
    let (name, net) = picked(h.desk());
    let there = h.desk().stop == Some(EDGE) && net == READ && name.starts_with("J2.");
    l.yes("the net leads from there to the connector", there, &format!("{name}, net {net}"));
    h.press("Go to the middle of the bit")?;
    let d = h.desk();
    let all = readings(d);
    let says = |name: &str| all.iter().find(|r| r.0 == name).map_or("", |r| r.1.as_str());
    let cell = d.stops()[CELL].cell.ok_or("no cell")?;
    let held = if d.array().at(cell).one { "one" } else { "zero" };
    l.yes(
        "the bit on the card is the one in the cell at the last stop",
        says("Bit that was read") == held,
        &format!("row {}, column {}: {held}", cell[0], cell[1]),
    );
    let m = &d.moment().sent;
    let own = [
        (
            "Arrives after",
            "arrival of the bit on the card against the record",
            "ns",
            1e-3 * m.arrives_ps,
            0.005,
        ),
        (
            "Level in its middle",
            "level of the bit on the card against the record",
            "mV",
            1e3 * m.level_v,
            0.05,
        ),
        (
            "At the connector now",
            "voltage at the finger on the card against its curve",
            "mV",
            1e3 * d.read(d.shown, CURVES[1]),
            0.05,
        ),
    ];
    for (row, name, unit, want, off) in own {
        l.gates.push(Gate::within(
            CASE,
            name,
            unit,
            want,
            number(d, row),
            off,
            "one digit less than the record",
        ));
    }
    // The playhead stands where the level is taken, so both must be the same.
    let [level, now] = [m.level_v, d.read(d.shown, CURVES[1])];
    l.gates.push(Gate::within(
        CASE,
        "voltage at the finger in the middle of the bit",
        "mV",
        1e3 * level,
        1e3 * now,
        0.05,
        "the curve at the playhead against the level in the record",
    ));
    l.step(h, "The bit at the edge connector", Some("17-bit"))?;
    // What matters on this card has to be seen without scrolling, in a small window too.
    let home = h.size().0;
    let (mut hidden, mut seen) = (vec![], vec![]);
    for (k, size) in [points(h, [1000, 640]), points(h, [1600, 1000]), home].into_iter().enumerate() {
        h.resize(size)?;
        h.settle(4)?;
        let (card, scale) = (h.place("Card")?, h.place("Scale bar")?);
        let button = h.place("Go to the middle of the bit")?;
        if card.bottom() >= scale.top() || button.bottom() > card.bottom() {
            hidden.push(format!("{}x{}", size[0], size[1]));
        }
        seen.push(format!("{}x{}: {:.0} to spare", size[0], size[1], card.bottom() - button.bottom()));
        if k == 0 {
            l.step(h, "The bit's card in a small window", Some("18-small-bit"))?;
        }
    }
    l.yes(
        "the bit's card shows its values and button above the scale bar",
        hidden.is_empty(),
        &seen.join(", "),
    );
    Ok(())
}
