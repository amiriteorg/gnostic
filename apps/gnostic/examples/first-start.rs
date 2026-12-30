//! What somebody sees who starts the program for the first time, in a real window: how soon it is there, whether it
//! answers while the driver translates the programs for the graphics card, and how fast it closes.
//!
//! `cargo run --release --example first-start -- RUN [--close-after SECONDS] [--picture FILE] [--read-for SECONDS]`
//!
//! Without `--close-after` it closes once everything is ready. `--read-for` makes reading the run take that much
//! longer. With `RUST_LOG=info` it says how long every part took. A driver that knows the programs from last time is
//! fast. With `--features slow-start` every part takes `GNOSTIC_SLOW` times one to five seconds longer, and the shader
//! whose name is in `GNOSTIC_BREAK` has a mistake in it. Each of the two steps in which the card is opened takes
//! `GNOSTIC_CARD` seconds longer, and it cannot be opened if `GNOSTIC_BREAK` is `card`.
#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), String> {
    native::main()
}
#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use gnostic::desk::{BUDGET, Desk, hands::Hands, shell::Live};
    use gnostic_render::State;
    use std::{
        io::{BufRead, BufReader, Write},
        path::Path,
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    use winit::dpi::LogicalSize;

    /// The last line of the program inside before it ends.
    const CLOSING: &str = "closing";

    pub fn main() -> Result<(), String> {
        let mut args: Vec<String> = std::env::args().skip(1).collect();
        if args.first().is_some_and(|a| a == "--inside") {
            args.remove(0);
            env_logger::init();
            return inside(args);
        }
        // From outside one sees when a process really ends.
        let own = std::env::current_exe().map_err(|e| e.to_string())?;
        let clock = Instant::now();
        let child = Command::new(own).arg("--inside").args(args).stdout(Stdio::piped()).spawn();
        let mut child = child.map_err(|e| e.to_string())?;
        let lines = BufReader::new(child.stdout.take().ok_or("no output")?).lines();
        let mut closing = None;
        for line in lines.map_while(Result::ok) {
            println!("{:7.3} s  {line}", clock.elapsed().as_secs_f64());
            if line == CLOSING {
                closing = Some(Instant::now());
            }
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        let took = closing
            .map_or("without a word".into(), |t| format!("{:.0} ms later", t.elapsed().as_secs_f64() * 1e3));
        println!("{:7.3} s  ended {took}, {status}", clock.elapsed().as_secs_f64());
        Ok(())
    }
    fn say(text: &str) {
        println!("{text}");
        _ = std::io::stdout().flush();
    }
    fn inside(mut args: Vec<String>) -> Result<(), String> {
        let mut value = |name: &str| {
            let i = args.iter().position(|a| a == name)?;
            args.remove(i);
            (i < args.len()).then(|| args.remove(i))
        };
        let after = value("--close-after").and_then(|s| s.parse().ok()).map(Duration::from_secs_f64);
        let picture = value("--picture");
        let slower = value("--read-for").and_then(|s| s.parse().ok()).map(Duration::from_secs_f64);
        let run = args.first().ok_or("which run?")?.into();
        let here = std::env::current_dir().map_err(|e| e.to_string())?;
        let read = move || {
            let desk = Desk::open(&here, &[run], BUDGET)?;
            std::thread::sleep(slower.unwrap_or_default());
            say("the run is read");
            Ok(desk)
        };
        let mut h = Live::open(read, LogicalSize::new(1440, 900).into(), false)?;
        let clock = Instant::now();
        let (mut ready, mut longest, mut resized) = (None, Duration::ZERO, false);
        let [there, silent] = h.opened.map(|d| d.as_secs_f64() * 1e3);
        say(&format!(
            "the window was there {there:.0} ms after it was asked for, and from then until the run was in it it answered within {silent:.0} ms"
        ));
        loop {
            let begun = Instant::now();
            h.step(vec![])?;
            longest = longest.max(begun.elapsed());
            let waits = h.controls().waits.clone();
            let now = waits.as_ref().map(|w| (w.state.clone(), w.without));
            if ready.as_ref() != Some(&now) {
                match &now {
                    None => say("everything is ready"),
                    Some((State::Failed(e), _)) => say(&format!("failed: {e}")),
                    Some((s, None)) => say(&format!("{s:?}, no picture yet")),
                    Some((s, Some(what))) => say(&format!("{s:?}, a picture without {what}")),
                }
                ready = Some(now.clone());
            }
            if !resized && waits.is_some() && clock.elapsed() > Duration::from_secs(2) {
                let begun = Instant::now();
                let (was, _) = h.size();
                h.resize([was[0] - 160, was[1] - 100])?;
                say(&format!(
                    "from {was:?} to {:?} pixels within 30 frames, {:.0} ms",
                    h.size().0,
                    begun.elapsed().as_secs_f64() * 1e3
                ));
                resized = true;
            }
            let over = after
                .map_or(now.is_none() || matches!(now, Some((State::Failed(_), _))), |s| clock.elapsed() > s);
            if over {
                break;
            }
        }
        if let Some(p) = picture {
            h.save(Path::new(&p))?;
        }
        say(&format!("longest wait for a frame {:.0} ms", longest.as_secs_f64() * 1e3));
        say(CLOSING);
        Ok(())
    }
}
