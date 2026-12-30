//! From an input to the picture it changes: how long it takes until the screen shows what a hand did.
//!
//! `cargo run --release --example input-lag -- RUN [--by hand|inside|system] [--stop 0,6,8] [--inputs 240]
//! [--size 1440x900] [--report FILE]`
//!
//! It opens the program's own window at every stop and turns the view with the button held down: once with single inputs
//! from rest, at any moment between two refreshes, and once in the middle of a movement. Then it puts together when the
//! system got each input, when the window heard of it, when its frame was drawn, and when the system showed that frame.
//!
//! - `system`: events that the system takes for a mouse's and brings to the window. They move the real pointer. macOS
//!   asks for a permission for that (Accessibility); without it this says so and sends nothing. The only way on Windows.
//! - `hand`: somebody turns the view in the window that opens. Needs no permission. Only on macOS.
//! - `inside`: the program puts the events into its own queue. The way from the mouse to there is missing, so this is
//!   less than what somebody waits. Needs no permission. Only on macOS.
//!
//! macOS tells when it showed each picture, but only on a real screen. On Windows a second program watches the desktop,
//! and a mark in the corner of the window says which frame is in it. See `docs/native.md`.
//!
//! With `system` the pointer is somebody's real one. The button comes up at once if the window ends or something else
//! lies over it, and whichever way this program ends. A key pressed in the window ends it too.
#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;

#[cfg(any(target_os = "macos", windows))]
fn main() -> Result<(), String> {
    native::main()
}
#[cfg(not(any(target_os = "macos", windows)))]
fn main() {
    println!("There is no way yet to ask this system when it showed a picture.");
}

#[cfg(any(target_os = "macos", windows))]
mod native {
    use super::system::{self, Kind, Outside};
    use gnostic::desk::{
        BUDGET, Desk,
        lag::{self, Frame, Hand, Input, Log, Moves, Tally, WARM},
        shell::{How, Moment, Shell},
    };
    use gnostic_experiments::runs;
    use gnostic_render::State;
    use serde::{Deserialize, Serialize};
    use std::{
        io::{BufRead, BufReader, Write},
        process::{Child, Command, Stdio, exit},
        sync::{
            Arc, Mutex, MutexGuard, TryLockError,
            atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
            mpsc,
        },
        thread::{JoinHandle, scope, sleep, spawn},
        time::Duration,
    };
    use winit::{
        dpi::LogicalSize,
        event::{ElementState, MouseButton, WindowEvent},
        window::Window,
    };

    struct Asked {
        run: String,
        by: String,
        stops: Vec<usize>,
        inputs: usize,
        size: [u32; 2],
        single: bool,
        report: Option<String>,
    }
    impl Asked {
        fn read(mut args: Vec<String>) -> Result<Self, String> {
            let mut value = |name: &str, or: &str| {
                let Some(i) = args.iter().position(|a| a == name) else { return Ok(or.to_string()) };
                args.remove(i);
                if i < args.len() { Ok(args.remove(i)) } else { Err(format!("{name} needs a value")) }
            };
            let number = |s: &str| s.parse::<usize>().map_err(|_| format!("{s} is not a number"));
            let by = value("--by", "system")?;
            if !["hand", "inside", "system"].contains(&by.as_str()) {
                return Err(format!("--by {by}: only hand, inside or system"));
            }
            let stops = value("--stop", "0,6,8")?.split(',').map(number).collect::<Result<Vec<_>, _>>()?;
            let inputs = number(&value("--inputs", "240")?)?;
            let size = value("--size", "1440x900")?;
            let two = size.split_once('x').and_then(|(a, b)| Some([a.parse().ok()?, b.parse().ok()?]));
            let size = two.ok_or("--size needs something like 1440x900")?;
            let single = value("--single", "false")? == "true";
            let report = Some(value("--report", "")?).filter(|r| !r.is_empty());
            let [run] = &args[..] else {
                return Err("one run, and no other options than those above".into());
            };
            let run = run.clone();
            Ok(Self { run, by, stops, inputs, size, single, report })
        }
    }

    static HAND: Mutex<Hand> = Mutex::new(Hand::new());
    /// Let go of the mouse for good.
    fn take_off(why: &str) {
        for _ in 0..20 {
            match HAND.try_lock() {
                Ok(mut hand) => return hand.stop(why, system::let_go),
                Err(TryLockError::Poisoned(hand)) => return hand.into_inner().stop(why, system::let_go),
                Err(TryLockError::WouldBlock) => sleep(Duration::from_millis(1)),
            }
        }
        // An input takes far less than that, so whoever has it does not give it back.
        system::let_go();
    }

    pub fn main() -> Result<(), String> {
        // The program may end without tidying up, so this comes first.
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |what| {
            take_off("this program broke down");
            usual(what);
            exit(101);
        }));
        let mut args: Vec<String> = std::env::args().skip(1).collect();
        if args.first().is_some_and(|a| a == "--window") {
            args.remove(0);
            env_logger::init();
            return window(Asked::read(args)?);
        }
        system::on_interrupt(|| take_off("interrupted"));
        let asked = Asked::read(args)?;
        system::may(&asked.by)?;
        let own = std::env::current_exe().map_err(|e| e.to_string())?;
        let (mut rows, mut raw, mut unsure) = (vec![], vec![], vec![]);
        for stop in &asked.stops {
            // A hand does both at once.
            let kinds = if asked.by == "hand" { vec![false] } else { vec![true, false] };
            for single in kinds {
                let mut child = Command::new(&own);
                child.args(["--window", &asked.run, "--by", &asked.by, "--stop", &stop.to_string()]);
                child.args(["--single", &single.to_string(), "--inputs", &asked.inputs.to_string()]);
                child.args(["--size", &asked.size.map(|n| n.to_string()).join("x")]);
                let child = child.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn();
                let (place, log, tally) = round(child.map_err(|e| e.to_string())?, &asked, single)?;
                let (lags, without) = log.lags();
                let firsts = if asked.by == "hand" { vec![true, false] } else { vec![single] };
                rows.extend(firsts.iter().filter_map(|f| lag::row(&place.stop, *f, log.screen(), &lags)));
                println!("{}: {} inputs, {without} of them changed nothing", place.stop, log.inputs.len());
                if log.screen() {
                    let off = log.off_beat(place.refresh);
                    println!("  the pictures were shown within {off:.2} ms of the screen's beat");
                }
                if let Some(t) = tally {
                    println!(
                        "  {} pictures of the desktop, {} marks not read, {} times more than one picture at once",
                        t.pictures, t.marks_not_read, t.more_than_one
                    );
                    if !t.valid {
                        unsure.push(format!(
                            "{} {}",
                            place.stop,
                            if single { "from rest" } else { "moving" }
                        ));
                    }
                }
                raw.push(serde_json::json!({
                    "place": place, "single": single, "changed_nothing": without, "desktop": tally,
                    "seconds_and_parts_ms": lag::plain(&lags),
                }));
            }
        }
        print!("\n{}", lag::table(&rows));
        let valid = unsure.is_empty();
        let verdict = if valid {
            Ok(())
        } else {
            let which = unsure.join(", ");
            Err(format!(
                "NOT VALID: more than 1 % of the marks could not be read, or no picture was seen: {which}"
            ))
        };
        let Some(path) = asked.report else { return verdict };
        let here = std::env::current_dir().map_err(|e| e.to_string())?;
        let all = serde_json::json!({
            "schema": "gnostic.input-lag.v1", "source": runs::source(&here)?, "machine": runs::machine(),
            "size": asked.size, "by": asked.by, "valid": valid, "parts": lag::PARTS, "rows": rows, "inputs": raw,
        });
        std::fs::write(&path, all.to_string() + "\n").map_err(|e| format!("{path}: {e}"))?;
        verdict
    }

    /// Where the window is and where the pointer goes down in it, in pixels.
    #[derive(Clone, Debug, Serialize, Deserialize)]
    struct Place {
        stop: String,
        /// The system's number for the window, where it has one.
        window: isize,
        corner: [f64; 2],
        inside: [f64; 2],
        /// Pixels in a point.
        ratio: f64,
        /// Milliseconds between two refreshes of the screen.
        refresh: f64,
    }
    impl Place {
        fn of(window: &Window, stop: &str) -> Self {
            let size = window.inner_size();
            let corner = window.inner_position().unwrap_or_default();
            let ratio = window.scale_factor();
            let rate = window.current_monitor().and_then(|m| m.refresh_rate_millihertz());
            Self {
                stop: stop.into(),
                window: 0,
                corner: [corner.x, corner.y].map(f64::from),
                // The pointer moves up to 200 points to the right from here.
                inside: [
                    (0.45 * f64::from(size.width) - 100.0 * ratio).round(),
                    (0.5 * f64::from(size.height)).round(),
                ],
                ratio,
                refresh: rate.map_or(1e3 / 60.0, |r| 1e6 / f64::from(r)),
            }
        }
        fn pointer(&self, by: f64) -> [f64; 2] {
            let at = [self.corner[0] + self.inside[0] + by * self.ratio, self.corner[1] + self.inside[1]];
            // The Mac counts the screen in points.
            if cfg!(target_os = "macos") { at.map(|v| v / self.ratio) } else { at }
        }
    }
    /// Press, move and let go. `send` gets the pointer's way in points, and for a move its number.
    fn turn(
        moves: Moves,
        mut send: impl FnMut(Kind, f64, usize) -> Result<(), String>,
    ) -> Result<(), String> {
        send(Kind::Press, 0.0, 0)?;
        let (mut last, mut all) = (0.0, Ok(()));
        for (k, (wait, by)) in moves.enumerate() {
            sleep(Duration::from_secs_f64(wait));
            last = by;
            all = send(Kind::Drag, by, k);
            if all.is_err() {
                break;
            }
        }
        sleep(Duration::from_millis(100));
        // Whatever happened, the button must not stay down.
        send(Kind::Release, last, 0).and(all)
    }
    /// When every input was given to the system that counts, and where it put the pointer, in pixels of the window.
    type Given = Result<(Outside, Vec<(f64, f64)>), String>;
    fn give(process: u32, p: &Place, moves: Moves, ended: &AtomicBool) -> Given {
        let outside = Outside::new(process, p.window, p.corner)?;
        let covered = Err("another window covers this one. Nothing was pressed.".into());
        if !outside.over(p.pointer(0.0)) {
            return covered;
        }
        *open(&HAND) = Hand::new();
        let send = |kind: Kind, by| {
            let down = matches!(kind, Kind::Press | Kind::Drag);
            open(&HAND).give(down, || outside.send(kind, p.pointer(by)))
        };
        send(Kind::Move, 0.0)?;
        let pause = || sleep(Duration::from_millis(5));
        let under = || outside.pointer().is_some_and(|at| outside.over(at));
        // The system takes a moment to bring the pointer there.
        let there = || {
            pause();
            under()
        };
        if !(0..100).any(|_| there()) {
            return covered;
        }
        let (mut sent, done) = (vec![], AtomicBool::new(false));
        let all = scope(|s| {
            // Between two inputs there may be a second, and the button must not stay down that long over something else.
            s.spawn(|| {
                while !done.load(SeqCst) {
                    pause();
                    let held = open(&HAND).held();
                    let why = lag::halt(ended.load(SeqCst), under(), outside.watched());
                    if let Some(why) = why.filter(|_| held) {
                        return take_off(why);
                    }
                }
            });
            let all = turn(moves, |kind, by, k| {
                if kind == Kind::Drag && k >= WARM {
                    sent.push((system::now(), p.inside[0] + by * p.ratio));
                }
                send(kind, by)
            });
            done.store(true, SeqCst);
            all
        });
        match all {
            Ok(()) => Ok((outside, sent)),
            Err(why) => {
                take_off(&why);
                // If the screen could not be watched, that has a reason of its own.
                Err(outside.seen().err().unwrap_or(why))
            }
        }
    }
    /// One window, from its opening to its end.
    fn round(mut child: Child, asked: &Asked, single: bool) -> Result<(Place, Log, Option<Tally>), String> {
        let (mut place, mut log, mut sent) = (None, None, None::<JoinHandle<Given>>);
        let lines = BufReader::new(child.stdout.take().ok_or("no output")?).lines();
        let (process, child) = (child.id(), Arc::new(Mutex::new(child)));
        let ended = Arc::new(AtomicBool::new(false));
        for line in lines.map_while(Result::ok) {
            if let Ok(l) = serde_json::from_str::<Log>(&line) {
                log = Some(l);
            } else if let Ok(p) = serde_json::from_str::<Place>(&line) {
                if asked.by == "hand" {
                    println!(
                        "{}: hold the left button in the window and turn the view, with short pauses, until the window closes.",
                        p.stop
                    );
                } else if asked.by == "system" {
                    let (p, moves) = (p.clone(), Moves::new(single, asked.inputs));
                    let (child, ended) = (child.clone(), ended.clone());
                    sent = Some(spawn(move || {
                        let mut all = give(process, &p, moves, &ended);
                        if let Err(why) = &mut all {
                            // A window that is on its way out by itself takes a moment.
                            let gone = |_| {
                                sleep(Duration::from_millis(10));
                                open(&child).try_wait().ok().flatten()
                            };
                            match (0..30).find_map(gone) {
                                Some(status) => *why += &format!(". The window ended by itself, {status}"),
                                // Nothing will come any more, so it need not wait for it.
                                None => _ = open(&child).kill(),
                            }
                        }
                        all
                    }));
                }
                place = Some(p);
            }
        }
        ended.store(true, SeqCst);
        let status = open(&child).wait().map_err(|e| e.to_string())?;
        let mut tally = None;
        if let Some(s) = sent {
            let (outside, sent) = s.join().map_err(|_| "sending inputs broke down")??;
            let seen = outside.seen()?;
            if let (true, Some(l)) = (system::MARKS, &mut log) {
                l.join(&sent, &seen);
                // The window stays a while longer than that after the last input.
                let during = sent.first().zip(sent.last()).map_or([0.0; 2], |(a, b)| [a.0, b.0 + 0.1]);
                tally = Some(Tally::of(&seen, during));
            }
        }
        let (place, log) = place.zip(log).ok_or(format!("the window told nothing, {status}"))?;
        Ok((place, log, tally))
    }

    /// What happens in the window.
    #[derive(Default)]
    struct Book {
        log: Log,
        /// The number of the system's picture that each frame was drawn on.
        pictures: Vec<usize>,
        begun: f64,
        pressed: bool,
        /// When the first and the last input came, whether they count by now, and whether that is over.
        came: Option<[f64; 2]>,
        counts: bool,
        over: bool,
        pointer: Option<(f64, f64)>,
        told: bool,
    }
    fn open<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
        what.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn tell(what: &impl Serialize) {
        println!("{}", serde_json::to_string(what).unwrap_or_default());
        _ = std::io::stdout().flush();
    }
    fn window(asked: Asked) -> Result<(), String> {
        system::watch();
        let book = Arc::new(Mutex::new(Book::default()));
        let stop = *asked.stops.first().ok_or("which stop?")?;
        let here = std::env::current_dir().map_err(|e| e.to_string())?;
        let dirs = [asked.run.clone().into()];
        let (name, named) = mpsc::channel();
        let read = move || {
            let mut desk = Desk::open(&here, &dirs, BUDGET)?;
            _ = name.send(desk.stops().get(stop).ok_or("there is no such stop")?.name);
            desk.go(stop);
            desk.pick_stop(stop);
            desk.land();
            Ok(desk)
        };
        let (hand, mouse) = (asked.by == "hand", asked.by == "system");
        // Whoever opened this window tells it nothing, but if it is gone, nobody else lets go of the button.
        spawn(move || {
            _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
            if mouse {
                system::let_go();
            }
            exit(1);
        });
        if !hand {
            // Nobody is there to close a window that got no input.
            spawn(|| {
                sleep(Duration::from_secs(300));
                eprintln!("no end after five minutes");
                exit(1);
            });
        }
        let (enough, over) = mpsc::channel::<()>();
        let b = book.clone();
        // The window's thread has other things to do. This one writes down what there was and ends the program.
        spawn(move || {
            if over.recv().is_err() {
                return;
            }
            sleep(Duration::from_millis(500));
            let mut b = open(&b);
            let b = &mut *b;
            for (picture, at) in system::shown() {
                if let Some(k) = b.pictures.iter().position(|p| *p == picture) {
                    b.log.frames[k].shown = Some(at).filter(|t| *t > 0.0);
                }
            }
            tell(&b.log);
            exit(0);
        });
        let (by, single, inputs) = (asked.by, asked.single, asked.inputs);
        let mut place = None;
        let number = Arc::new(AtomicUsize::new(0));
        let watch = move |m: Moment| {
            let now = system::now();
            let mut b = open(&book);
            match m {
                Moment::There { window, ctx, painter } => {
                    place = Some(Place::of(window, named.recv().unwrap_or_default()));
                    if system::MARKS {
                        let number = number.clone();
                        ctx.on_begin_pass("mark", Arc::new(move |ctx| lag::mark(ctx, number.load(SeqCst))));
                    }
                    let device = painter.gpu.device.clone();
                    // Someone has to ask the card often whether it has finished, or it is noticed only at the next frame.
                    spawn(move || {
                        loop {
                            _ = device.poll(wgpu::PollType::Poll);
                            sleep(Duration::from_micros(250));
                        }
                    });
                }
                Moment::Came(WindowEvent::MouseInput { state, button: MouseButton::Left, .. }) => {
                    b.pressed = *state == ElementState::Pressed;
                    if !b.pressed && b.counts && !hand {
                        b.over = true;
                        _ = enough.send(());
                    }
                }
                Moment::Came(WindowEvent::CursorMoved { position, .. }) if b.pressed && !b.over => {
                    let at = system::stamp().unwrap_or(now);
                    let [first, last] = b.came.unwrap_or([at, at]);
                    // A hand warms up for as long as a program does, which then makes a pause.
                    b.counts |= if hand { at - first > 1.5 } else { at - last > 0.5 };
                    b.came = Some([first, at]);
                    // Letting go tells the place once more.
                    let there = Some((position.x, position.y));
                    let moved = std::mem::replace(&mut b.pointer, there) != there;
                    if b.counts && moved {
                        let frame = b.log.frames.len();
                        b.log.inputs.push(Input { at, came: now, frame, x: position.x });
                    }
                }
                // The pointer is not theirs at the moment, and the keyboard reaches only this window.
                Moment::Came(WindowEvent::KeyboardInput { event, is_synthetic: false, .. })
                    if mouse && event.state == ElementState::Pressed =>
                {
                    eprintln!("A key was pressed in the window, so it ends.");
                    exit(1);
                }
                Moment::Came(_) => {}
                Moment::Begun => b.begun = now,
                Moment::Taken => {
                    number.store(b.log.frames.len(), SeqCst);
                    let begun = b.begun;
                    b.log.frames.push(Frame { begun, taken: now, ..Frame::default() });
                    b.pictures.push(system::picture());
                }
                Moment::Handed { moved, painter } => {
                    let k = b.log.frames.len() - 1;
                    let traced = painter.samples() > 0;
                    b.log.frames[k] = Frame { handed: now, moved, traced, ..b.log.frames[k] };
                    let done = book.clone();
                    painter.gpu.queue.on_submitted_work_done(move || {
                        let now = system::now();
                        open(&done).log.frames[k].done = Some(now);
                    });
                    if hand && !b.over && b.log.inputs.len() >= lag::MOVING * inputs {
                        b.over = true;
                        _ = enough.send(());
                    }
                    let whole = painter.state() == State::Ready && painter.samples() > 8;
                    let Some(p) = place.as_ref().filter(|_| whole && !b.told) else { return };
                    b.told = true;
                    // Seen from the lower left corner, as the system does. In the middle that makes no difference.
                    let middle = p.inside.map(|v| v / p.ratio);
                    let covered = system::covered(middle);
                    if covered && mouse {
                        eprintln!("Another window covers this one. Nothing was pressed.");
                        exit(1);
                    }
                    tell(&Place { window: system::number(), ..p.clone() });
                    if by == "inside" {
                        spawn(move || {
                            turn(Moves::new(single, inputs), |kind, by, _| {
                                system::post(kind, [middle[0] + by, middle[1]]);
                                Ok(())
                            })
                        });
                    }
                }
            }
        };
        let [w, h] = asked.size;
        let how = How { aside: !hand, watch: Some(Box::new(watch)), ..How::default() };
        Shell::run(read, LogicalSize::new(w, h).into(), how)
    }
}
