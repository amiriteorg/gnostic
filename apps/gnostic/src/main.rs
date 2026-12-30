//! gnostic in a window.
#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    native::main()
}
#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use gnostic::desk::{
        BUDGET, Desk, Pick, beside,
        film::Film,
        hands::Hands,
        journey, measure, motion,
        shell::{Live, Shell},
        trips,
        ui::LOOKS,
    };
    use gnostic_experiments::report;
    use gnostic_world::Gate;
    use std::{
        path::{Path, PathBuf},
        process::ExitCode,
    };
    use winit::dpi::{LogicalSize, PhysicalSize};

    const HELP: &str = "\
gnostic open <run> [<other run>] [--offline] [--cache MIB]   look at a finished run; make one with gnostic-cli run
gnostic open rings [RECEIPT.json]                            Newton's rings, the calibration case
gnostic shots <run> <folder> [--stop K] [--look NAME] [--zoom F] [--part NAME]
                                                             draw every stop into a file, without a window;
                                                             --zoom 2 stands at half the distance, --part selects
                                                             another part, as \"legend F.SilkS\"
gnostic motion <run> --out DIR [--stop K]                    E05: pictures in motion against pictures at rest
gnostic beside <run> <other program> <its run> [--stop K]    whole frames against another build, one from each in
                                                             turn; without a window
gnostic trips <run> --out DIR                                E06: a hundred trips there and back, with gates
gnostic journey <run> --out DIR [--window]                   E09: the whole journey, with gates and pictures
gnostic measure <run> [--stop K] [--size 1440x900] [--free] [--report FILE]
                                                             frame times in a real window, about 3 minutes;
                                                             --size is in pixels of the screen, whatever its scale;
                                                             --free does not wait for the screen
";

    /// The nearest folder above that holds the workspace.
    fn root() -> PathBuf {
        let here = std::env::current_dir().unwrap_or_default();
        here.ancestors().find(|p| p.join("fixtures/index.json").exists()).unwrap_or(&here).into()
    }
    fn rings(receipt: Option<&Path>) -> Result<(), String> {
        let text = receipt.map(std::fs::read_to_string).transpose().map_err(|e| e.to_string())?;
        let events = winit::event_loop::EventLoop::with_user_event().build().map_err(|e| e.to_string())?;
        let mut app = gnostic::app::App::new(&events, text);
        events.run_app(&mut app).map_err(|e| e.to_string())
    }
    fn run(mut args: Vec<String>) -> Result<(), String> {
        let mut value = |name: &str| -> Result<Option<String>, String> {
            let Some(i) = args.iter().position(|a| a == name) else { return Ok(None) };
            if i + 1 >= args.len() {
                return Err(format!("{name} needs a value"));
            }
            args.remove(i);
            Ok(Some(args.remove(i)))
        };
        let cache = value("--cache")?.map_or(Ok(BUDGET), |s| {
            s.parse::<usize>().map(|m| m << 20).map_err(|_| "--cache needs whole mebibytes".to_string())
        })?;
        let only = value("--stop")?
            .map(|s| s.parse::<usize>().map_err(|_| "--stop needs a number from 0 to 8".to_string()))
            .transpose()?;
        let size = value("--size")?.map_or(Ok([1440, 900]), |s| {
            let two = s.split_once('x').and_then(|(a, b)| Some([a.parse().ok()?, b.parse().ok()?]));
            two.ok_or_else(|| "--size needs something like 1440x900".to_string())
        })?;
        let look = value("--look")?
            .map(|n| {
                let of = LOOKS.iter().find(|l| l.1.eq_ignore_ascii_case(&n)).map(|l| l.0);
                of.ok_or_else(|| format!("--look: {n} is not one of the looks"))
            })
            .transpose()?;
        let zoom = value("--zoom")?.map_or(Ok(1.0), |s| match s.parse::<f64>() {
            Ok(f) if f > 0.0 && f.is_finite() => Ok(f),
            _ => Err("--zoom needs a number above zero".to_string()),
        })?;
        let part = value("--part")?;
        let report = value("--report")?;
        let out = value("--out")?;
        let in_window = args.iter().any(|a| a == "--window");
        let free = args.iter().any(|a| a == "--free");
        // Nothing here ever uses a network. The flag is accepted so that commands can say so.
        args.retain(|a| !["--offline", "--free", "--window"].contains(&a.as_str()));
        if let Some(a) = args.iter().find(|a| a.starts_with("--")) {
            return Err(format!("did not understand {a}"));
        }
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        match words[..] {
            ["open", "rings"] => rings(None),
            ["open", "rings", receipt] => rings(Some(Path::new(receipt))),
            ["shots", a, out] => {
                let desk = Desk::open(&root(), &[a.into()], cache)?;
                std::fs::create_dir_all(out).map_err(|e| format!("{out}: {e}"))?;
                let mut f = Film::new(desk, [1600, 1000], 1.0)?;
                for k in (0..f.desk.stops().len()).filter(|k| only.is_none_or(|o| o == *k)) {
                    f.desk.go(k);
                    f.desk.pick_stop(k);
                    if let Some(name) = &part {
                        let entity =
                            f.desk.stage.model.find(name).ok_or_else(|| format!("no part {name}"))?;
                        f.desk.picked = f.desk.picked.map(|p| Pick { entity, copy: None, ..p });
                    }
                    if zoom != 1.0 {
                        // The flight there ends first.
                        f.settle(1)?;
                        f.desk.orbit.distance /= zoom;
                    }
                    f.desk.look = look.unwrap_or(f.desk.look);
                    let clock = std::time::Instant::now();
                    f.settle(64)?;
                    println!(
                        "{} {:.1} s, cost {:?}",
                        f.desk.stops()[k].name,
                        clock.elapsed().as_secs_f64(),
                        f.painter.view.cost()
                    );
                    f.save(&Path::new(out).join(format!("stop-{k}.png")))?;
                }
                Ok(())
            }
            ["measure", a] => measure(Desk::open(&root(), &[a.into()], cache)?, (size, free), only, report),
            ["frames", a] => beside::serve(Desk::open(&root(), &[a.into()], cache)?),
            ["beside", a, program, b] => {
                let own = std::env::current_exe().map_err(|e| e.to_string())?;
                beside::compare((&own, Path::new(a)), (Path::new(program), Path::new(b)), only)
            }
            ["motion", a] => {
                let out = PathBuf::from(out.ok_or("--out is missing")?);
                std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
                let clock = std::time::Instant::now();
                let mut h = Film::new(Desk::open(&root(), &[a.into()], cache)?, size, 1.0)?;
                let (rows, gates) = motion::verify(&mut h, &out, only)?;
                let rows = serde_json::to_string_pretty(&rows).map_err(|e| e.to_string())?;
                finish(&out, "motion", clock, &gates, rows)
            }
            ["trips", a] => {
                let out = out.ok_or("--out is missing")?;
                let clock = std::time::Instant::now();
                let mut h = Film::new(Desk::open(&root(), &[a.into()], cache)?, size, 1.0)?;
                let (rows, gates) = trips::verify(&mut h)?;
                let rows = serde_json::to_string_pretty(&rows).map_err(|e| e.to_string())?;
                finish(Path::new(&out), "trips", clock, &gates, rows)
            }
            ["journey", a] => {
                let out = PathBuf::from(out.ok_or("--out is missing")?);
                let clock = std::time::Instant::now();
                let desk = journey::open(&root(), Path::new(a), &out)?;
                let mut head: Box<dyn Hands>;
                let mut window;
                let h: &mut dyn Hands = if in_window {
                    window = Live::new(desk, LogicalSize::new(size[0], size[1]).into(), false)?;
                    &mut window
                } else {
                    head = Box::new(Film::new(desk, size, 1.0)?);
                    &mut *head
                };
                println!("first picture after {:.2} s", clock.elapsed().as_secs_f64());
                let (rows, gates) = journey::verify(h, &out)?;
                let rows = serde_json::to_string_pretty(&rows).map_err(|e| e.to_string())?;
                finish(&out, "journey", clock, &gates, rows)
            }
            ["open", a] => desk(&[a.into()], cache),
            ["open", a, b] => desk(&[a.into(), b.into()], cache),
            _ => Err(format!("usage:\n{HELP}")),
        }
    }
    fn finish(
        dir: &Path,
        case: &str,
        clock: std::time::Instant,
        gates: &[Gate],
        rows: String,
    ) -> Result<(), String> {
        let source = gnostic_experiments::runs::source(&root())?;
        report::write(dir, case, 1, clock.elapsed().as_secs_f64(), source, gates, Some(rows))?;
        if report::tell(gates, source) { Ok(()) } else { Err("not every gate passed".into()) }
    }
    fn measure(
        desk: Desk,
        (size, free): ([u32; 2], bool),
        only: Option<usize>,
        report: Option<String>,
    ) -> Result<(), String> {
        let mut h = Live::new(desk, PhysicalSize::new(size[0], size[1]).into(), free)?;
        let got = h.size().0;
        let refresh = h.shell.refresh().ok_or("the screen does not say how often it refreshes")?;
        let rows = measure::stops(&mut h, only, 6.0, 10.1, refresh)?;
        let card = h.painter().gpu.report();
        let pace = if free { "not waiting for the screen" } else { "with the screen" };
        let head = format!("{} through {}, screen every {refresh:.2} ms, {pace}", card.name, card.api);
        let smaller = measure::smaller(size, got);
        println!(
            "{head}\n{}\n{}",
            smaller.as_ref().map_or(String::new(), |s| format!("{s}\n")),
            measure::table(&rows)
        );
        let Some(path) = report else { return Ok(()) };
        let all = serde_json::json!({
            "schema": "gnostic.frames.v1", "source": gnostic_experiments::runs::source(&root())?,
            "machine": gnostic_experiments::runs::machine(), "drawn_on": head, "asked": size,
            "smaller": smaller, "rows": rows,
        });
        let text = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())? + "\n";
        std::fs::write(&path, text).map_err(|e| format!("{path}: {e}"))
    }
    fn desk(dirs: &[PathBuf], cache: usize) -> Result<(), String> {
        // Said before a window opens.
        if let Some(d) = dirs.iter().find(|d| !d.is_dir()) {
            return Err(format!("{}: there is no such folder", d.display()));
        }
        let dirs = dirs.to_vec();
        Shell::run(
            move || Desk::open(&root(), &dirs, cache),
            LogicalSize::new(1440, 900).into(),
            Default::default(),
        )
    }
    pub fn main() -> ExitCode {
        env_logger::init();
        match run(std::env::args().skip(1).collect()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        }
    }
}
