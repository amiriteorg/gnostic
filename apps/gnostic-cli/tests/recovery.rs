//! A solver in another process dies halfway. What was committed stands, and a fresh worker carries on from it.
#![cfg_attr(not(unix), allow(unused))]
use gnostic_coupler::{Failure, Fault};
use gnostic_experiments::r01::{EXPERIMENT, Physics, build, build_with};
use gnostic_store::RunLog;
use gnostic_workers::Remote;
use gnostic_world::Experiment;
use std::{fs, io::Write, path::PathBuf, process::Command, time::Duration};

const WINDOW: i64 = 50_000;
const END: i64 = 3_000_000;

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gnostic-{name}-{}", std::process::id()));
    _ = fs::remove_dir_all(&d);
    d
}
fn worker() -> Remote {
    let mut c = Command::new(env!("CARGO_BIN_EXE_gnostic-cli"));
    c.args(["worker", "r01-mass"]);
    Remote::spawn(c, Duration::from_secs(10)).unwrap()
}
fn physics() -> Physics {
    Physics::of(&Experiment::from_json(EXPERIMENT).unwrap(), false).unwrap()
}

#[test]
fn a_worker_process_gives_the_same_bits() {
    let mut here = build(physics(), WINDOW).unwrap();
    let mut there = build_with(physics(), WINDOW, Box::new(worker())).unwrap();
    here.run(END, |_, _| {}).unwrap();
    there.run(END, |_, _| {}).unwrap();
    assert_eq!(here.states(), there.states());
}

#[cfg(unix)]
#[test]
fn a_dead_worker_costs_nothing_that_was_committed() {
    let dir = folder("recovery");
    let mut whole = build(physics(), WINDOW).unwrap();
    whole.run(END, |_, _| {}).unwrap();
    let want = whole.observe("mass.T").unwrap().value;

    let w = worker();
    let id = w.process();
    let mut r = build_with(physics(), WINDOW, Box::new(w)).unwrap();
    let mut log = RunLog::create(&dir, EXPERIMENT, 8).unwrap();
    let stop = r
        .run(END, |r, g| {
            if g.number == 26 {
                assert!(r.now() == g.end);
                assert!(Command::new("kill").args(["-9", &id.to_string()]).status().unwrap().success());
            }
            log.push(g).unwrap();
        })
        .unwrap_err();
    // The stop names who failed and where, and the runner still holds the last complete generation.
    assert_eq!(stop.last, 26);
    let Failure::Fault { participant, fault: Fault::Crashed(_) } = &stop.why else { panic!("{stop}") };
    assert_eq!(participant, "mass");
    assert!(r.states().iter().all(|s| s.tick == 26 * WINDOW));
    // The program dies too, in the middle of writing a line.
    drop(log);
    let mut f = fs::OpenOptions::new().append(true).open(dir.join("log.jsonl")).unwrap();
    f.write_all(b"0123abcd {\"first\":25,\"la").unwrap();
    drop(f);

    assert!(RunLog::create(&dir, EXPERIMENT, 8).is_err(), "a run is never written over");
    let (mut log, found) = RunLog::recover(&dir, 8).unwrap();
    assert_eq!(found.damaged.as_ref().unwrap().1, "the last line is not finished");
    let last = found.chunks.last().unwrap();
    assert_eq!((last.last, last.end), (24, 24 * WINDOW));
    let mut again = build_with(physics(), WINDOW, Box::new(worker())).unwrap();
    again.resume(&found.states(last).unwrap(), last.last).unwrap();
    again.run(END, |_, g| log.push(g).unwrap()).unwrap();
    log.flush().unwrap();
    let got = again.observe("mass.T").unwrap().value;
    assert!((got - want).abs() < 1e-9, "{got} against {want}");

    let o = RunLog::read(&dir).unwrap();
    assert!(o.damaged.is_none());
    let numbers: Vec<_> =
        o.chunks.iter().flat_map(|c| o.records(c).unwrap()).map(|r| (r.number, r.end)).collect();
    assert_eq!(numbers, (1..=60).map(|k| (k as u64, k * WINDOW)).collect::<Vec<_>>());

    // An altered object is noticed, and everything before it still stands.
    let name = o.chunks[5].records.to_string();
    let path = dir.join("objects").join(&name[..2]).join(&name[2..]);
    let text = fs::read_to_string(&path).unwrap().replacen('3', "4", 1);
    fs::write(&path, text).unwrap();
    let o = RunLog::read(&dir).unwrap();
    assert_eq!(o.chunks.len(), 5);
    assert!(o.damaged.unwrap().1.contains("altered"));
    fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn a_stalled_worker_is_ended() {
    let mut c = Command::new("sleep");
    c.arg("30");
    let e = Remote::spawn(c, Duration::from_millis(100)).map(|_| ()).unwrap_err();
    assert!(matches!(&e, Fault::Crashed(w) if w.contains("no answer")), "{e}");
}
