//! Whole frames of two builds of this program side by side, one from each in turn, so that whatever else the card does
//! meets both alike: samples, filter, overlays, the line around the selected part and the panels.
use super::{
    Desk,
    film::Film,
    hands::{Done, Hands},
};
use std::{
    io::{BufRead, BufReader, Lines, Write},
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    time::Instant,
};

/// Radians from frame to frame, about as fast as a hand turns the board.
const TURN: f64 = 0.006;
/// What the window gives new samples in a frame at rest, in milliseconds.
const AT_REST_MS: f32 = 12.8;
/// Rounds that count, and rounds before them. On a card that is busy otherwise, 64 still scattered by a sixth.
const ROUNDS: usize = 225;
const WAKING: usize = 6;
/// The most frames for one pass over a picture at rest.
const STRIPS: u32 = 15;
/// Window, and eighths of it that a picture in motion has, 0 for an eye at rest.
const VIEWS: [([u32; 2], u32); 4] =
    [([1920, 1080], 6), ([1920, 1080], 4), ([2880, 1800], 3), ([2880, 1800], 0)];

/// Draws what the lines on standard input ask for and answers each with one line: `stops`; `view STOP WIDTH HEIGHT
/// EIGHTHS`, answered with the rows that a frame at rest has time for; `clear` to select nothing; `rows N`; `frame`,
/// answered with its milliseconds.
pub fn serve(desk: Desk) -> Done {
    let mut f = Film::new(desk, [1920, 1080], 1.0)?;
    let mut n = 0u32;
    let mut turns = false;
    for line in std::io::stdin().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let words: Vec<&str> = line.split(' ').collect();
        let number = |k: usize| -> Done<u32> {
            words.get(k).and_then(|w| w.parse().ok()).ok_or(format!("no number {k} in '{line}'"))
        };
        let answer = match words[0] {
            "stops" => f.desk.stops().iter().map(|a| a.name).collect::<Vec<_>>().join("|"),
            "view" => {
                let (stop, size, eighths) = (number(1)? as usize, [number(2)?, number(3)?], number(4)?);
                f.painter.view.held = None;
                f.resize(size)?;
                f.desk.go(stop);
                f.desk.pick_stop(stop);
                f.desk.land();
                f.painter.held = (eighths > 0).then_some(eighths);
                (n, turns) = (0, eighths > 0);
                f.settle(1)?;
                let area = size[0] as f32 * size[1] as f32 * 1e-6;
                let blocks = AT_REST_MS / (f.painter.view.cost()[1] * area) * size[1] as f32 / 8.0;
                // A share without a rest, so that every frame gets as much to do.
                let all = size[1].div_ceil(8);
                let shares = || (all.div_ceil(STRIPS)..=all).filter(|n| all.is_multiple_of(*n));
                let even = shares().rfind(|n| *n as f32 <= blocks).or(shares().next());
                (8 * even.unwrap_or(all)).to_string()
            }
            "rows" => {
                f.painter.view.held = Some([1, number(1)?]);
                "ok".into()
            }
            "clear" => {
                f.desk.picked = None;
                f.settle(1)?;
                "ok".into()
            }
            "frame" => {
                if turns {
                    f.desk.orbit.turn += if n % 16 < 8 { TURN } else { -TURN };
                    n += 1;
                }
                let begun = Instant::now();
                f.step(vec![])?;
                (begun.elapsed().as_secs_f64() * 1e3).to_string()
            }
            other => return Err(format!("did not understand '{other}'")),
        };
        println!("{answer}");
    }
    Ok(())
}

struct Player {
    child: Child,
    to: ChildStdin,
    from: Lines<BufReader<ChildStdout>>,
}
impl Player {
    /// `run` is looked at by `program`, which finds its own board from the folder it lies in.
    fn new(program: &Path, run: &Path) -> Done<Self> {
        let whole = |p: &Path| p.canonicalize().map_err(|e| format!("{}: {e}", p.display()));
        let (program, run) = (whole(program)?, whole(run)?);
        let mut child = Command::new(&program)
            .arg("frames")
            .arg(run)
            .current_dir(program.parent().ok_or("a program without a folder")?)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("{}: {e}", program.display()))?;
        let (to, from) = (child.stdin.take().ok_or("no way in")?, child.stdout.take().ok_or("no way out")?);
        Ok(Self { child, to, from: BufReader::new(from).lines() })
    }
    fn ask(&mut self, what: &str) -> Done<String> {
        writeln!(self.to, "{what}").map_err(|e| e.to_string())?;
        self.from.next().ok_or(format!("no answer to '{what}'"))?.map_err(|e| e.to_string())
    }
    fn frame(&mut self) -> Done<f64> {
        self.ask("frame")?.parse().map_err(|_| "no time".into())
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        _ = self.child.kill();
        _ = self.child.wait();
    }
}

/// `here` and `there`: a program and the run that it shows. Prints for every stop that both have the milliseconds of
/// whole frames there, here, and here with nothing selected, all with the panels: means over the fastest quarter; then here over there,
/// and the same for medians.
pub fn compare(here: (&Path, &Path), there: (&Path, &Path), only: Option<usize>) -> Done {
    let new = |(program, run)| Player::new(program, run);
    let mut all = [new(here)?, new(there)?, new(here)?];
    let [own, other] = [all[0].ask("stops")?, all[1].ask("stops")?];
    println!("stop\twindow\tpicture\tthere_ms\there_ms\tbare_ms\tratio\tmedian_ratio\tbare_ratio");
    for (k, name) in own.split('|').enumerate().filter(|(k, _)| only.is_none_or(|o| o == *k)) {
        let Some(j) = other.split('|').position(|n| n == name) else { continue };
        for (size, eighths) in VIEWS {
            let view = |stop: usize| format!("view {stop} {} {} {eighths}", size[0], size[1]);
            all[0].ask(&view(k))?;
            let rows = all[1].ask(&view(j))?;
            all[2].ask(&view(k))?;
            all[2].ask("clear")?;
            if eighths == 0 {
                // First a whole picture each, then as many rows as the other program has time for in one frame.
                for p in &mut all {
                    p.ask(&format!("rows {}", size[1]))?;
                    p.frame()?;
                    p.frame()?;
                    p.ask(&format!("rows {rows}"))?;
                }
            }
            let mut ms = [vec![], vec![], vec![]];
            for n in 0..ROUNDS + WAKING {
                // Who goes first changes from round to round.
                for lane in (0..3).map(|k| (n + k) % 3) {
                    let took = all[lane].frame()?;
                    if n >= WAKING {
                        ms[lane].push(took);
                    }
                }
            }
            // Each strip of a picture at rest has something else to show, so they count one by one and then alike.
            let strips = if eighths == 0 {
                size[1].div_ceil(rows.parse().map_err(|_| "no number of rows")?) as usize
            } else {
                1
            };
            let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
            let over = |v: &[f64], pick: &dyn Fn(&[f64]) -> f64| {
                let one = |k: usize| {
                    let mut own: Vec<f64> = v.iter().skip(k).step_by(strips).copied().collect();
                    own.sort_by(f64::total_cmp);
                    pick(&own)
                };
                mean(&(0..strips).map(one).collect::<Vec<_>>())
            };
            let [a, b, c] = [0, 1, 2].map(|w| over(&ms[w], &|v| mean(&v[..(v.len() / 4).max(1)])));
            let [half_a, half_b] = [0, 1].map(|w| over(&ms[w], &|v| v[v.len() / 2]));
            let picture = if eighths == 0 {
                format!("rest, {rows} rows")
            } else {
                let [w, h] = size.map(|n| (n * eighths / 8).next_multiple_of(8));
                format!("motion, {w}x{h}")
            };
            println!(
                "{name}\t{}x{}\t{picture}\t{b:.2}\t{a:.2}\t{c:.2}\t{:.2}\t{:.2}\t{:.2}",
                size[0],
                size[1],
                a / b,
                half_a / half_b,
                c / b
            );
        }
    }
    Ok(())
}
