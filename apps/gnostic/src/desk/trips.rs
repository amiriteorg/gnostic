//! E06: there and back a hundred times, from a pad on the board to one memory cell, and what must not change.
use super::{
    Desk, Look, Pick,
    hands::{Done, Hands, seen},
    ui::{readings, status},
};
use egui::PointerButton;
use gnostic_experiments::stage::stops::{ARRAY, BOARD, CELL, CONTACT, SUPPLY};
use gnostic_frames::{Vec3, dot, sub};
use gnostic_navigation::Orbit;
use gnostic_workers::Stop;
use gnostic_world::Gate;
use serde::Serialize;
use std::time::Instant;

const CASE: &str = "E06 traversal";
/// Docket 5: less than half a physical pixel.
const DRIFT: f64 = 0.5;
pub const TRIPS: usize = 100;

#[derive(Clone, Debug, Serialize)]
pub struct Trip {
    pub trip: usize,
    pub kind: &'static str,
    /// How much closer the eye went by hand before it flew on to the cell.
    pub zoom: f64,
    pub seconds: f64,
    pub frames: usize,
    /// Mean of a frame during the slowest turn of the wheel.
    pub wheel_frame_ms: f64,
    /// Pixels between where the picked point was and where it is: at the nearest place, and back outside.
    pub drift_in_px: f64,
    pub drift_out_px: f64,
    pub entity: String,
    pub cell: Option<[u32; 2]>,
    /// Bricks of cell states during this trip.
    pub made: u64,
    pub evicted: u64,
    pub cancelled: u64,
    pub held_bytes: usize,
    pub process_mb: f64,
}

/// Every value a reader could take from the desk, as bits.
fn values(d: &Desk) -> Vec<u64> {
    let read = &d.run().reads[d.clock.moment];
    let mut out: Vec<u64> = read.curves.keys().map(|n| d.read(d.shown, n).to_bits()).collect();
    out.extend(d.kelvin(d.shown).map(f64::to_bits));
    let a = d.array();
    out.extend((0..64).map(|k| a.at([k * 16, (k * 977) % 8192]).volts.to_bits()));
    out
}
fn megabytes() -> f64 {
    let id = std::process::id().to_string();
    let ask = |program: &str, args: &[&str]| {
        let out = std::process::Command::new(program).args(args).output();
        out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
    };
    let kib = if cfg!(windows) {
        resident(&ask("tasklist", &["/FI", &format!("PID eq {id}"), "/FO", "CSV", "/NH"]))
    } else {
        ask("ps", &["-o", "rss=", "-p", &id]).trim().parse::<f64>().ok()
    };
    kib.map_or(f64::NAN, |k| k / 1024.0)
}
/// KiB in the last column of what Windows says about a process. Its thousands sign depends on the system's language.
fn resident(line: &str) -> Option<f64> {
    let last = line.trim().strip_prefix('"')?.rsplit("\",\"").next()?;
    last.chars().filter(char::is_ascii_digit).collect::<String>().parse().ok()
}
/// Physical pixels between two places of the picture.
fn pixels(h: &dyn Hands, a: [f64; 2], b: [f64; 2]) -> f64 {
    let ([w, high], _) = h.size();
    (0.5 * (a[0] - b[0]) * w as f64).hypot(0.5 * (a[1] - b[1]) * high as f64)
}
/// From points of the window to the picture's own, -1 to 1.
fn place(h: &dyn Hands, at: [f32; 2]) -> [f64; 2] {
    let ([w, high], ratio) = h.size();
    [2.0 * (at[0] * ratio) as f64 / w as f64 - 1.0, 1.0 - 2.0 * (at[1] * ratio) as f64 / high as f64]
}
fn fly(h: &mut dyn Hands, dt: f64) -> Done<usize> {
    let mut n = 0;
    while h.desk().flying() {
        h.frame(dt, vec![])?;
        n += 1;
    }
    Ok(n)
}
/// Whether every brick on the card is what the state itself says, and how many were compared.
fn honest(d: &Desk) -> (bool, usize) {
    let a = d.array();
    let mut n = 0;
    let same = d.visible.iter().all(|k| {
        let Some(have) = d.bricks.get(k) else { return true };
        n += 1;
        a.brick(k.level, k.at, &Stop::default()).is_some_and(|want| want == **have)
    });
    (same, n)
}
/// Mean linear luminance of blocks of `n` by `n` pixels in a picture of three bytes a pixel.
pub fn luminance(rgb: &[u8], w: usize, n: usize, blocks: &[[usize; 2]]) -> Vec<f64> {
    let linear = |b: u8| {
        let v = b as f64 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    let block = |b: &[usize; 2]| {
        let all = (0..n * n).map(|k| {
            let p = &rgb[3 * ((b[1] * n + k / n) * w + b[0] * n + k % n)..][..3];
            0.2126 * linear(p[0]) + 0.7152 * linear(p[1]) + 0.0722 * linear(p[2])
        });
        all.sum::<f64>() / (n * n) as f64
    };
    blocks.iter().map(block).collect()
}

pub fn verify(h: &mut dyn Hands) -> Done<(Vec<Trip>, Vec<Gate>)> {
    let (mut rows, mut gates) = (vec![], vec![]);
    // Half the usual time for light: only the way is of interest.
    h.painter().refresh = 6.0;
    let d = h.desk();
    d.look = Look::Cells;
    d.clock.inside = 20e6;
    let before = values(d);
    let digest = d.run().done.digest;
    let pad = d.stage.model.find("J1.1 barrel").ok_or("no J1.1")?;
    let axis = d.stops()[SUPPLY].orbit.focus;
    let barrel = d.stage.model.solids.iter().find(|s| s.id == pad).ok_or("no barrel")?;
    let (hole, low) =
        (d.stage.model.holes[barrel.holes[0] as usize].half[0], barrel.centre[2] - barrel.half[2]);
    let cell = d.stops()[CELL].cell.ok_or("no cell")?;
    let cell_spot = d.cell_spot(CELL).ok_or("no storage rod")?;
    d.go(SUPPLY);
    d.land();
    h.settle(2)?;

    // Two ways in: on the copper around the hole, and down into the hole to its plated wall.
    let find = |h: &mut dyn Hands, inside: bool, turn: f64| -> Option<([f32; 2], Pick)> {
        let middle = h.spot(axis);
        (4..400).find_map(|r| {
            let (s, c) = turn.sin_cos();
            let at = [middle[0] + r as f32 * c as f32, middle[1] + r as f32 * s as f32];
            let [x, y] = place(h, at);
            let p = h.desk().see(x, y).filter(|p| p.entity == pad)?;
            // Well below the rim it is the wall.
            (if inside { p.at[2] < -0.5e-3 } else { p.at[2] > -1e-6 }).then_some((at, p))
        })
    };
    let home = h.desk().orbit;
    h.desk().mark();
    let kept = h.desk().bookmarks.len() - 1;
    let (mut far, mut deep) = (0f64, 0f64);
    let (mut lost, mut strays, mut wrong_cell, mut changed, mut bad_bricks) = (0, 0, 0, 0, 0);
    let (mut compared, mut home_off, mut inside_hole) = (0, 0f64, 0);
    let first_mb = megabytes();
    let mut after_ten = 0.0;
    for trip in 0..TRIPS {
        let clock = Instant::now();
        let (mut frames, mut slowest) = (0, 0f64);
        let counts = h.desk().bricks.counts;
        let inside = trip % 2 == 1;
        // The way differs from trip to trip: another place on the ring and another depth.
        let turn = trip as f64 * 2.399_963;
        let turn = if inside { -std::f64::consts::FRAC_PI_2 + 0.5 * turn.sin() } else { turn };
        let (at, p) = find(h, inside, turn).ok_or(format!("trip {trip}: no copper there"))?;
        h.click(at)?;
        let picked = h.desk().picked.ok_or("nothing picked")?;
        let to = place(h, at);
        // As close as 8.5 mm are after 32 to 1000 times, however far away the stop stands.
        let zoom = home.distance / 8.5e-3 * 10f64.powf(1.5 + 1.5 * ((trip * 37) % 100) as f64 / 99.0);
        let wheel = |h: &mut dyn Hands, sign: f64, frames: &mut usize, slowest: &mut f64| -> Done {
            let points = sign * zoom.ln() / 0.0028;
            let clock = Instant::now();
            h.scroll(at, points as f32)?;
            let n = (points.abs() / 60.0).ceil() as usize + 21;
            *frames += n;
            *slowest = slowest.max(clock.elapsed().as_secs_f64() * 1e3 / n as f64);
            Ok(())
        };
        wheel(h, 1.0, &mut frames, &mut slowest)?;
        let d = h.desk();
        let drift_in = {
            let now = seen(&d.camera(), picked.at);
            strays += d.see(to[0], to[1]).is_none_or(|q| q.entity != p.entity) as usize;
            pixels(h, now, to)
        };
        let eye = h.desk().orbit.eye();
        inside_hole += (inside
            && (eye[0] - axis[0]).hypot(eye[1] - axis[1]) < hole
            && (low..0.0).contains(&eye[2])) as usize;
        // On to the cell, sometimes caught on the way by the hand and sent off again.
        h.desk().go(CELL);
        if trip % 5 == 4 {
            for _ in 0..6 {
                h.frame(0.1, vec![])?;
            }
            h.drag([400.0, 500.0], [30.0, 12.0], PointerButton::Primary)?;
            h.desk().go(CELL);
            frames += 22;
        }
        frames += fly(h, 0.12)?;
        let spot = h.spot(cell_spot);
        h.click(spot)?;
        let there = h.desk().picked;
        wrong_cell += there.is_none_or(|q| q.cell != Some(cell)) as usize;
        h.settle(1)?;
        changed += (values(h.desk()) != before) as usize;
        let (same, n) = honest(h.desk());
        bad_bricks += !same as usize;
        compared += n;
        // Home by the bookmark, and out again by hand from the depth the hand had reached.
        h.desk().recall(kept);
        frames += fly(h, 0.12)?;
        home_off = home_off.max(off(&h.desk().orbit, &home));
        wheel(h, 1.0, &mut frames, &mut slowest)?;
        wheel(h, -1.0, &mut frames, &mut slowest)?;
        let drift_out = {
            let now = seen(&h.desk().camera(), picked.at);
            pixels(h, now, to)
        };
        h.click(at)?;
        let again = h.desk().picked;
        lost += again.is_none_or(|q| q.entity != p.entity) as usize;
        let moved = again.map_or(f64::MAX, |q| {
            let c = h.desk().camera();
            let (a, b) = (seen(&c, q.at), seen(&c, p.at));
            pixels(h, a, b)
        });
        (deep, far) = (deep.max(drift_in), far.max(drift_out).max(moved));
        changed += (values(h.desk()) != before) as usize;
        h.desk().recall(kept);
        frames += fly(h, 0.5)?;
        let d = h.desk();
        let now = d.bricks.counts;
        if trip == 9 {
            after_ten = megabytes();
        }
        rows.push(Trip {
            trip,
            kind: if inside { "wall of the hole" } else { "ring of the pad" },
            zoom,
            seconds: clock.elapsed().as_secs_f64(),
            frames,
            wheel_frame_ms: slowest,
            drift_in_px: drift_in,
            drift_out_px: drift_out,
            entity: d.name(p.entity).into(),
            cell: there.and_then(|q| q.cell),
            made: now.made - counts.made,
            evicted: now.evicted - counts.evicted,
            cancelled: now.cancelled - counts.cancelled,
            held_bytes: now.bytes,
            process_mb: megabytes(),
        });
    }
    let closer = home.distance / h.desk().stops()[CELL].orbit.distance;
    let whole = format!("{TRIPS} trips from the pad to a cell and back, {closer:.1e} times closer");
    gates.push(Gate::at_most(CASE, "drift of the picked point, back outside", "px", DRIFT, far, &whole));
    gates.push(Gate::at_most(
        CASE,
        "drift of the picked point, at the nearest place",
        "px",
        DRIFT,
        deep,
        "docket 5",
    ));
    gates.push(Gate::at_most(
        CASE,
        "bookmark against the view it was made from",
        "px",
        0.0,
        home_off,
        "exact",
    ));
    let none = |name: &str, n: usize, basis: &str| Gate::within(CASE, name, "", 0.0, n as f64, 0.0, basis);
    gates.push(none("trips that ended on another part", lost, "original entity recovered"));
    gates.push(none("trips where the part under the pointer changed on the way in", strays, "picking"));
    gates.push(none(
        "trips that did not reach the registered cell",
        wrong_cell,
        &format!("row {}, column {}", cell[0], cell[1]),
    ));
    gates.push(none(
        "times a value of the run changed",
        changed,
        "every curve at the playhead, six temperatures, 64 cells; compared bit by bit",
    ));
    gates.push(none(
        "trips with a brick that is not the state's own",
        bad_bricks,
        &format!("{compared} bricks worked out again"),
    ));
    gates.push(Gate::at_least(
        CASE,
        "trips on which the eye went inside the plated hole",
        "",
        50.0,
        inside_hole as f64,
        "every trip into the hole; the other 50 went to the pad around it",
    ));
    let last_mb = rows.last().map_or(f64::NAN, |r| r.process_mb);
    gates.push(Gate::at_most(
        CASE,
        "growth of the process from trip 10 to trip 100",
        "MB",
        64.0,
        last_mb - after_ten,
        &format!("{first_mb:.0} MB at the start, {last_mb:.0} MB at the end; limit chosen here"),
    ));
    let same = h.desk().run().done.digest == digest
        && gnostic_experiments::runs::Finished::open(&h.desk().run().dir)?.digest == digest;
    gates.push(Gate::holds(CASE, "the run on disk is still the same", same, "digest of its manifest"));

    cancel(h, &mut gates)?;
    evict(h, &before, &mut gates)?;
    keep(h, &mut gates)?;
    resize(h, cell, cell_spot, &mut gates)?;
    levels(h, &mut gates)?;
    Ok((rows, gates))
}
/// Largest difference of two views in physical pixels at the nearer of the two.
fn off(a: &Orbit, b: &Orbit) -> f64 {
    let d = sub(a.focus, b.focus);
    let pixel = a.pixel(1440.0).min(b.pixel(1440.0));
    let turned = (a.turn - b.turn).abs().max((a.tilt - b.tilt).abs()) * a.distance / pixel;
    (dot(d, d).sqrt() / pixel).max(turned).max((a.distance - b.distance).abs() / pixel)
}
/// Leave before the bricks have come.
fn cancel(h: &mut dyn Hands, gates: &mut Vec<Gate>) -> Done {
    let d = h.desk();
    d.go(CELL);
    d.land();
    d.look = Look::Cells;
    d.bricks.forget(|_| true);
    let before = d.bricks.counts;
    d.stream();
    let (asked, wanted) = (d.bricks.pending(), d.visible.clone());
    d.go(BOARD);
    d.land();
    d.stream();
    let given_up = d.bricks.counts.cancelled - before.cancelled;
    // Whatever was half finished must not turn up later.
    std::thread::sleep(std::time::Duration::from_millis(60));
    d.stream();
    let near = |k: &&gnostic_workers::Key| k.level < d.level;
    let ghosts = wanted.iter().filter(near).filter(|k| d.bricks.get(k).is_some()).count();
    gates.push(Gate::at_least(
        CASE,
        "requests given up when the eye left",
        "",
        1.0,
        given_up as f64,
        &format!("{asked} were under way"),
    ));
    gates.push(Gate::within(
        CASE,
        "given up bricks that were kept",
        "",
        0.0,
        ghosts as f64,
        0.0,
        "asked for at the cell, looked for at the board",
    ));
    d.go(CELL);
    d.land();
    h.settle(1)?;
    let d = h.desk();
    let there = d.visible.iter().all(|k| d.bricks.get(k).is_some());
    let (same, n) = honest(d);
    gates.push(Gate::holds(
        CASE,
        "the same bricks come when the eye returns",
        there && same,
        &format!("{n} bricks worked out again"),
    ));
    Ok(())
}
/// Less memory than the way needs.
fn evict(h: &mut dyn Hands, before: &[u64], gates: &mut Vec<Gate>) -> Done {
    const SMALL: usize = 512 << 10;
    let d = h.desk();
    d.go(CELL);
    d.land();
    d.orbit = Orbit { distance: 30e-6, ..d.orbit };
    let start = d.orbit;
    d.bricks.forget(|_| true);
    d.bricks.set_budget(SMALL);
    d.bricks.counts.most_bytes = 0;
    h.settle(1)?;
    let first: Vec<_> = {
        let d = h.desk();
        d.visible.iter().filter_map(|k| d.bricks.get(k).map(|v| (*k, v.clone()))).collect()
    };
    let counts = h.desk().bricks.counts;
    let (mut ok, mut empty) = (true, 0);
    for k in 0..120 {
        // Along a word line, then back.
        let to = if k < 60 { k } else { 119 - k } as f64;
        let d = h.desk();
        d.orbit.focus = [start.focus[0], start.focus[1] + to * 6e-6, start.focus[2]];
        h.step(vec![])?;
        let d = h.desk();
        ok &= honest(d).0;
        // The coarsest brick covers everything until finer ones come.
        empty += d.visible.first().is_none_or(|k| d.bricks.get(k).is_none()) as usize;
    }
    h.desk().orbit = start;
    h.settle(1)?;
    let d = h.desk();
    let now = d.bricks.counts;
    let back = first
        .iter()
        .filter(|(k, _)| d.visible.contains(k))
        .all(|(k, v)| d.bricks.get(k).is_none_or(|w| w == v));
    let most = now.most_bytes as f64 / 1024.0;
    gates.push(Gate::at_least(
        CASE,
        "bricks evicted under a budget of 512 KiB",
        "",
        1.0,
        (now.evicted - counts.evicted) as f64,
        "a slide of 0.36 mm along the array and back",
    ));
    // One brick may arrive before the oldest leaves.
    gates.push(Gate::at_most(
        CASE,
        "most bytes held under that budget",
        "KiB",
        512.0 + 16.0,
        most,
        "the budget and one brick",
    ));
    gates.push(Gate::within(
        CASE,
        "frames without any state to show",
        "",
        0.0,
        empty as f64,
        0.0,
        "the coarsest brick is pinned",
    ));
    gates.push(Gate::holds(
        CASE,
        "evicted bricks come back the same",
        ok && back,
        "worked out again and compared, every frame",
    ));
    gates.push(Gate::holds(CASE, "values after eviction", values(d) == before, "bit by bit"));
    d.bricks.set_budget(super::BUDGET);
    Ok(())
}
/// A view kept as text and read again.
fn keep(h: &mut dyn Hands, gates: &mut Vec<Gate>) -> Done {
    let d = h.desk();
    d.go(CONTACT);
    d.land();
    d.pick_stop(CONTACT);
    d.look = Look::Net;
    d.section(false);
    d.seek(12.5e6);
    d.mark();
    let k = d.bookmarks.len() - 1;
    let text = serde_json::to_string(&d.bookmarks[k]).map_err(|e| e.to_string())?;
    let want = (d.orbit, d.cut, d.picked, d.clock, d.look, readings(d));
    d.go(BOARD);
    d.land();
    (d.picked, d.look, d.cut) = (None, Look::Plain, None);
    d.seek(0.0);
    d.bookmarks[k] = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    d.recall(k);
    d.land();
    let same = want == (d.orbit, d.cut, d.picked, d.clock, d.look, readings(d));
    gates.push(Gate::holds(
        CASE,
        "a view written down and read again",
        same,
        "eye, cut, part, instant, look and readings, exactly",
    ));
    Ok(())
}
fn resize(h: &mut dyn Hands, cell: [u32; 2], spot: Vec3, gates: &mut Vec<Gate>) -> Done {
    let (home, _) = h.size();
    let d = h.desk();
    d.look = Look::Cells;
    d.go(CELL);
    d.land();
    d.pick_stop(CELL);
    let (picked, orbit) = (d.picked, d.orbit);
    let (mut drift, mut lost, mut round) = (0f64, 0, 0f64);
    let sizes = [[900, 1200], [2200, 700], [640, 400], [1920, 1080], home];
    for size in sizes {
        h.resize(size)?;
        h.settle(2)?;
        let now = h.size().0;
        let shown = h.picture()?.len() == 3 * (now[0] * now[1]) as usize;
        let at = h.spot(orbit.focus);
        let middle = [now[0] as f64 / 2.0, now[1] as f64 / 2.0];
        let ratio = h.size().1 as f64;
        drift = drift.max((at[0] as f64 * ratio - middle[0]).hypot(at[1] as f64 * ratio - middle[1]));
        // A pixel is as wide as it is high.
        let c = h.desk().camera();
        let long = |v: Vec3| dot(v, v).sqrt();
        round = round.max((long(c.right) / now[0] as f64 / (long(c.up) / now[1] as f64) - 1.0).abs());
        let p = h.spot(spot);
        // The click goes where no panel is, or the desk is asked directly.
        let [x, y] = place(h, p);
        let q = h.desk().see(x, y);
        lost += (!shown || q.and_then(|q| q.cell) != Some(cell) || h.desk().picked != picked) as usize;
    }
    let what = "900x1200, 2200x700, 640x400, 1920x1080 and back";
    gates.push(Gate::at_most(CASE, "resize: drift of the focus from the middle", "px", DRIFT, drift, what));
    gates.push(Gate::at_most(CASE, "resize: pixels out of square", "", 1e-9, round, what));
    gates.push(Gate::within(
        CASE,
        "resize: sizes that lost the picture or the cell",
        "",
        0.0,
        lost as f64,
        0.0,
        what,
    ));
    Ok(())
}
/// The same still picture with one level of detail and with the next, at the very distance where the desk goes from the
/// one to the other.
fn levels(h: &mut dyn Hands, gates: &mut Vec<Gate>) -> Done {
    const SIZE: [u32; 2] = [640, 400];
    const BLOCK: usize = 20;
    let (home, _) = h.size();
    h.resize(SIZE)?;
    let d = h.desk();
    (d.look, d.picked, d.cut) = (Look::Cells, None, None);
    d.go(ARRAY);
    d.land();
    d.orbit.distance = 40e-6;
    d.stream();
    let (mut mean, mut worst, mut abrupt, mut blocks, mut pairs) = (0f64, 0f64, 0f64, 0, vec![]);
    h.painter().steady = true;
    h.controls().bare = true;
    while pairs.len() < 4 {
        // Outwards in small steps until the desk changes its mind.
        let d = h.desk();
        let from = d.level;
        while d.level == from && d.orbit.distance < 2.0e-3 {
            d.orbit.distance *= 1.01;
            d.stream();
        }
        if d.level == from {
            break;
        }
        let to = d.level;
        let wide = d.orbit.pixel(d.width) * d.width;
        h.settle(gnostic_render::ENOUGH)?;
        // Blocks that the array fills, away from the strip of text.
        let d = h.desk();
        let on = |x: usize, y: usize| {
            let (x, y) = (2.0 * x as f64 / SIZE[0] as f64 - 1.0, 1.0 - 2.0 * y as f64 / SIZE[1] as f64);
            y > -0.6 && d.see(x, y).is_some_and(|p| p.cell.is_some())
        };
        let count = SIZE.map(|s| s as usize / BLOCK);
        let own: Vec<[usize; 2]> = (0..count[0] * count[1])
            .map(|k| [k % count[0], k / count[0]])
            .filter(|b| (0..4).all(|c| on((b[0] + c % 2) * BLOCK, (b[1] + c / 2) * BLOCK)))
            .collect();
        // Both levels as the desk shows them, and both without the blend from one to the next.
        let mut seen = vec![];
        for (l, blend) in [(from, true), (to, true), (from, false), (to, false)] {
            h.desk().hold = Some((l, blend));
            for _ in 0..200 {
                h.step(vec![])?;
                if h.desk().bricks.pending() == 0 {
                    break;
                }
            }
            h.step(vec![])?;
            let rgb = h.picture()?;
            seen.push(luminance(&rgb, SIZE[0] as usize, BLOCK, &own));
        }
        h.desk().hold = None;
        let sum = |v: &[f64]| v.iter().sum::<f64>();
        let most =
            |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| (b / a - 1.0).abs()).fold(0f64, f64::max);
        mean = mean.max((sum(&seen[1]) / sum(&seen[0]) - 1.0).abs());
        worst = worst.max(most(&seen[0], &seen[1]));
        abrupt = abrupt.max(most(&seen[2], &seen[3]));
        blocks += seen[0].len();
        pairs.push(format!("{from} to {to} at {:.0} um across", wide * 1e6));
    }
    h.painter().steady = false;
    h.controls().bare = false;
    h.resize(home)?;
    let what = format!("array painted with volts, eye and light still; levels {}", pairs.join(", "));
    gates.push(Gate::at_least(
        CASE,
        "changes of level that were looked at",
        "",
        3.0,
        pairs.len() as f64,
        &what,
    ));
    gates.push(Gate::at_most(
        CASE,
        "jump of luminance where the level of detail changes",
        "",
        0.02,
        mean,
        &what,
    ));
    gates.push(Gate::at_most(
        CASE,
        "the same in the worst of all blocks of 20x20 pixels",
        "",
        0.02,
        worst,
        &format!("{blocks} blocks"),
    ));
    gates.push(Gate::at_least(
        CASE,
        "control: the worst block when levels do not blend",
        "",
        0.02,
        abrupt,
        "the same comparison finds the jump that the blend takes away",
    ));
    let s = status(h.desk());
    gates.push(Gate::holds(
        CASE,
        "the picture says that voltage is painted on",
        s.observation.contains("painted on"),
        &s.observation,
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_memory_is_read_in_every_language() {
        for sign in [".", ",", " ", "\u{a0}", "\u{fffd}", ""] {
            let line = format!("\"gnostic.exe\",\"10796\",\"Console\",\"1\",\"1{sign}228{sign}276 K\"\r\n");
            assert_eq!(resident(&line), Some(1_228_276.0), "{line}");
        }
        assert_eq!(resident("INFO: No tasks are running which match the specified criteria.\r\n"), None);
        assert_eq!(resident(""), None);
        let here = megabytes();
        assert!(here > 0.5 && here < 1e5, "{here}");
    }
}
