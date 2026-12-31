//! gnostic without a window. Exits 0 only when every named gate passed.
mod audit;
mod curves;
mod landmarks;
mod look;
mod micro;
mod outline;
mod picture;
mod speed;
mod verify;
mod zip;

use gnostic_experiments::runs;
use gnostic_world::Digest;
use std::{path::PathBuf, process::ExitCode};

const HELP: &str = "\
gnostic-cli audit fixtures/browser --expect-stops 52   check the received baseline and the licences
gnostic-cli audit fixtures/browser --write             record the baseline again from the archive
gnostic-cli verify <case> [--refine 2] [--report DIR]  run a case's gates; cases: line, dram, r01, board, board-read-01,
                                                       optics, look, outline, all
gnostic-cli run board-read-01 --out DIR                 900 s of repeated reads, five of them in full
             [--refine 2] [--until SECONDS] [--no-feedback]
gnostic-cli branch <run> --set NAME=VALUE --out DIR    the same workload with something changed; --set may repeat
gnostic-cli compare <run> <run> --align physical-time  side by side at the same instants [--out FILE.json]
gnostic-cli curves <name> --out FILE.csv [--refine 2]  write raw curves; names: line-matched, line-open, line-short, bit-one, bit-zero
gnostic-cli read <run> [--moment 0] --out FILE.csv       every recorded curve of one full read of a run
gnostic-cli picture <view> --out FILE.png                draw one view, or a scene of R02 [--size 1280x800]
                                                       [--samples 256] [--cpu] [--plain] [--across METRES]
                                                       [--from X,Y,TURN,TILT: another place on the board, in
                                                       metres and radians] [--lamp TURN,HEIGHT,HALF,SHARE: one
                                                       white lamp in degrees and the share of light from all
                                                       around; a white, level face then has a radiance of 0.7];
                                                       FILE.f32 keeps linear radiance; --plain leaves out what
                                                       is for the eye only
gnostic-cli speed [--only NAME] [--plain | --moving]   milliseconds per sample, or per frame in motion, for every view
                 [--save DIR]                          keep every view as the card gets it
                 [--against DIR]                       this version and the kept one, a frame of each in turn;
                                                       samples only, see gnostic beside for whole frames
                 [--same --against DIR]                whether both draw the same picture
                 [--count [--against DIR]]             what a ray looks at: boxes, solids, openings, steps; of this
                                                       version or the kept one
gnostic-cli derive --write                             solve the board and package fields again after a drawing changed
gnostic-cli landmarks --out FILE.json                    where every part of the assembly lies, in the board's frame
gnostic-cli surfaces                                     where the look of every surface comes from, as a table
gnostic-cli source                                     digest of the source tree that every report names
gnostic-cli licences --write                           rebuild the crate list from cargo
";

struct Args(Vec<String>);
impl Args {
    fn flag(&mut self, name: &str) -> bool {
        let n = self.0.len();
        self.0.retain(|a| a != name);
        n != self.0.len()
    }
    fn value(&mut self, name: &str) -> Result<Option<String>, String> {
        let Some(i) = self.0.iter().position(|a| a == name) else { return Ok(None) };
        if i + 1 >= self.0.len() {
            return Err(format!("{name} needs a value"));
        }
        self.0.remove(i);
        Ok(Some(self.0.remove(i)))
    }
    fn next(&mut self, what: &str) -> Result<String, String> {
        if self.0.is_empty() || self.0[0].starts_with("--") {
            Err(format!("missing {what}"))
        } else {
            Ok(self.0.remove(0))
        }
    }
    fn done(&self) -> Result<(), String> {
        if self.0.is_empty() { Ok(()) } else { Err(format!("did not understand: {}", self.0.join(" "))) }
    }
}

/// The nearest folder above that holds the workspace, so commands work from anywhere inside it.
fn root() -> PathBuf {
    let here = std::env::current_dir().unwrap_or_default();
    here.ancestors().find(|p| p.join("Cargo.lock").exists()).unwrap_or(&here).into()
}

fn origin() -> Result<runs::Origin, String> {
    runs::Origin::here(&root())
}
fn told(s: &gnostic_experiments::timeline::Summary, out: &std::path::Path) {
    println!(
        "{:.2} J supplied, {:.2} J to the air, out of balance by {:.1e} of what was exchanged; {} windows, {} cycle models\n{}",
        s.supplied_j,
        s.to_air_j,
        s.imbalance_j.abs() / s.gross_j,
        s.windows,
        s.models.len(),
        out.display()
    );
}

fn run(mut a: Args) -> Result<bool, String> {
    let command = a.next("command")?;
    match command.as_str() {
        "audit" => {
            let (write, stops) = (a.flag("--write"), a.value("--expect-stops")?);
            let dir = PathBuf::from(a.next("folder")?);
            a.done()?;
            let dir = if dir.exists() { dir } else { root().join(dir) };
            if write {
                audit::write(&dir)?;
            }
            let stops = stops.map_or(Ok(52), |s| s.parse().map_err(|_| "--expect-stops needs a number"))?;
            let gates = audit::audit(&dir, &root(), stops)?;
            println!("The three built HTML files were waived by the user on 2026-12-29 and are not checked.");
            let source = std::fs::read(dir.join("manifest.json")).map_err(|e| e.to_string())?;
            Ok(gnostic_experiments::report::tell(&gates, Digest::of_bytes(&source)))
        }
        "landmarks" => {
            let out = PathBuf::from(a.value("--out")?.ok_or("--out is missing")?);
            a.done()?;
            landmarks::write(&gnostic_store::Fixtures::open(&root().join("fixtures"))?, &out)?;
            Ok(true)
        }
        "surfaces" => {
            a.done()?;
            println!("| Surface | Property | Value | Level | Source |\n|---|---|---|---|---|");
            for c in gnostic_board::look::CARDS {
                let source =
                    if c.link.is_empty() { c.source.into() } else { format!("[{}]({})", c.source, c.link) };
                println!("| {} | {} | {} | {} | {source} |", c.surface, c.what, c.value, c.level.words());
            }
            Ok(true)
        }
        "source" => {
            a.done()?;
            println!("{}", runs::source(&root())?);
            Ok(true)
        }
        "verify" => {
            let options = verify::Options {
                refine: a
                    .value("--refine")?
                    .map_or(Ok(1), |s| s.parse().map_err(|_| "--refine needs a whole number"))?,
                report: a.value("--report")?.map(PathBuf::from),
                ledgers: a.flag("--require-ledgers"),
            };
            if a.value("--backend")?.is_some_and(|b| b != "cpu") {
                return Err("the only backend here is cpu".into());
            }
            let case = a.next("case")?;
            a.done()?;
            verify::verify(&case, &options, &root())
        }
        "run" => {
            let refine = a
                .value("--refine")?
                .map_or(Ok(1), |s| s.parse().map_err(|_| "--refine needs a whole number"))?;
            let until_s =
                a.value("--until")?.map_or(Ok(900.0), |s| s.parse().map_err(|_| "--until needs seconds"))?;
            let ask = runs::Ask { refine, feedback: !a.flag("--no-feedback"), until_s };
            let out = PathBuf::from(a.value("--out")?.ok_or("--out is missing")?);
            let name = a.next("experiment")?;
            a.done()?;
            if name != "board-read-01" {
                return Err(format!("no experiment '{name}'; there is board-read-01"));
            }
            let fixtures = gnostic_store::Fixtures::open(&root().join("fixtures"))?;
            told(&runs::fresh(&fixtures, &ask, &origin()?, &out, |t| println!("{t}"))?, &out);
            Ok(true)
        }
        "branch" => {
            let mut set = vec![];
            while let Some(s) = a.value("--set")? {
                let (k, v) = s.split_once('=').ok_or("--set needs NAME=VALUE")?;
                set.push((k.to_string(), v.parse().map_err(|_| format!("'{v}' is not a number"))?));
            }
            let out = PathBuf::from(a.value("--out")?.ok_or("--out is missing")?);
            let parent = PathBuf::from(a.next("run to branch from")?);
            a.done()?;
            told(&runs::branch(&parent, &set, &origin()?, &out, |t| println!("{t}"))?, &out);
            Ok(true)
        }
        "compare" => {
            if a.value("--align")?.is_some_and(|w| w != "physical-time") {
                return Err("runs can only be aligned by physical-time".into());
            }
            let out = a.value("--out")?;
            let (x, y) = (a.next("first run")?, a.next("second run")?);
            a.done()?;
            let open = |p: &str| runs::Finished::open(std::path::Path::new(p));
            let c = runs::compare(&open(&x)?, &open(&y)?)?;
            println!("{x} against {y}, the same cycle repeated ({})\n{c}", c.workload.short());
            if let Some(out) = out {
                let text = serde_json::to_string_pretty(&c).map_err(|e| e.to_string())? + "\n";
                std::fs::write(&out, text).map_err(|e| format!("{out}: {e}"))?;
            }
            Ok(true)
        }
        "curves" => {
            let refine = a
                .value("--refine")?
                .map_or(Ok(1), |s| s.parse().map_err(|_| "--refine needs a whole number"))?;
            let out = PathBuf::from(a.value("--out")?.ok_or("--out is missing")?);
            let name = a.next("name")?;
            a.done()?;
            curves::write(&name, refine, &out)?;
            Ok(true)
        }
        "read" => {
            let moment = a
                .value("--moment")?
                .map_or(Ok(0), |s| s.parse().map_err(|_| "--moment needs a whole number"))?;
            let out = PathBuf::from(a.value("--out")?.ok_or("--out is missing")?);
            let run = a.next("run")?;
            a.done()?;
            curves::of_run(std::path::Path::new(&run), moment, &out)?;
            Ok(true)
        }
        // Not for people: another program speaks to it in lines of JSON.
        "worker" => {
            let name = a.next("participant")?;
            a.done()?;
            if name != "r01-mass" {
                return Err(format!("no worker '{name}'"));
            }
            let e = gnostic_world::Experiment::from_json(gnostic_experiments::r01::EXPERIMENT)
                .map_err(|e| e.to_string())?;
            let mass = gnostic_experiments::r01::mass(gnostic_experiments::r01::Physics::of(&e, false)?);
            gnostic_workers::serve(mass, std::io::stdin().lock(), std::io::stdout().lock())
                .map_err(|e| e.to_string())?;
            Ok(true)
        }
        "picture" => {
            let size = a.value("--size")?.unwrap_or("1280x800".into());
            let size = size.split_once('x').and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]));
            let ask = picture::Ask {
                size: size
                    .filter(|s: &[usize; 2]| s.iter().all(|n| (8..=8192).contains(n)))
                    .ok_or("--size needs WIDTHxHEIGHT")?,
                samples: a
                    .value("--samples")?
                    .map_or(Ok(256), |s| s.parse().map_err(|_| "--samples needs a whole number"))?,
                cpu: a.flag("--cpu"),
                plain: a.flag("--plain"),
                across: a
                    .value("--across")?
                    .map(|s| s.parse().map_err(|_| "--across needs a number of metres"))
                    .transpose()?,
                from: a
                    .value("--from")?
                    .map(|s| {
                        let all: Result<Vec<f64>, _> = s.split(',').map(str::parse).collect();
                        all.ok().and_then(|v| v.try_into().ok()).ok_or("--from needs four numbers")
                    })
                    .transpose()?,
                lamp: a
                    .value("--lamp")?
                    .map(|s| {
                        let all: Result<Vec<f64>, _> = s.split(',').map(str::parse).collect();
                        all.ok()
                            .and_then(|v| v.try_into().ok())
                            .filter(|[_, _, half, share]: &[f64; 4]| {
                                *half > 0.0 && *half < 45.0 && (0.0..=1.0).contains(share)
                            })
                            .map(picture::Lamp)
                            .ok_or("--lamp needs turn, height, half width and share, four numbers")
                    })
                    .transpose()?,
                view: String::new(),
            };
            let out = PathBuf::from(a.value("--out")?.ok_or("--out is missing")?);
            let view = a.next("view")?;
            a.done()?;
            picture::draw(&root(), &picture::Ask { view, ..ask }, &out)?;
            Ok(true)
        }
        "speed" => {
            let (only, plain) = (a.value("--only")?.unwrap_or_default(), a.flag("--plain"));
            let moving = a.flag("--moving");
            let [save, other] = ["--save", "--against"].map(|n| a.value(n));
            let (save, other) = (save?.map(PathBuf::from), other?.map(PathBuf::from));
            let (count, same) = (a.flag("--count"), a.flag("--same"));
            a.done()?;
            // The window's size as measured in bench/E05/window.
            let size = [1920, 1018];
            match (save, other) {
                (None, other) if count => speed::count(&root(), other.as_deref(), size)?,
                (None, Some(other)) if same => speed::same(&root(), &other, size)?,
                (Some(to), None) => speed::save(&root(), &to, size)?,
                (None, Some(other)) => speed::against(&root(), &other, size, &only)?,
                (None, None) if moving => speed::moving(&root(), size, &only)?,
                (None, None) if !same => speed::measure(&root(), [1920, 1080], &only, plain)?,
                _ => return Err("--same needs --against DIR, and --save goes alone".into()),
            }
            Ok(true)
        }
        "derive" if a.flag("--write") => {
            a.done()?;
            let mut f = gnostic_store::Fixtures::open(&root().join("fixtures"))?;
            gnostic_experiments::board_read::Derived::solve(&f)?.store(&mut f)?;
            println!("fixtures/board-read-01/derived.json written");
            Ok(true)
        }
        "licences" if a.flag("--write") => {
            a.done()?;
            println!("{} crates recorded", audit::write_licences(&root())?);
            Ok(true)
        }
        "help" | "--help" => {
            print!("{HELP}");
            Ok(true)
        }
        other => Err(format!("no command '{other}'\n{HELP}")),
    }
}

fn main() -> ExitCode {
    match run(Args(std::env::args().skip(1).collect())) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
