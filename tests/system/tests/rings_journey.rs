//! The rings journey as commands: select, lock, dive, lift, compare, track, recolour, save, reopen.
use gnostic::session::{Command, Session};
use gnostic_rings::Action;
use gnostic_store::Backend;
use gnostic_world::{Kind, Mode, Quantity};

fn lift(nm: f64) -> Command {
    Command::Commit(Action::Lift(Quantity::declared(nm / 1e9, Kind::Length)))
}
fn light(nm: f64) -> Command {
    Command::Commit(Action::Wavelength(Quantity::declared(nm / 1e9, Kind::VacuumWavelength)))
}
fn session() -> Session {
    let mut s = Session::default();
    s.still = true;
    s
}
fn radius(p: [f64; 3]) -> f64 {
    p[0].hypot(p[1])
}

#[test]
fn a_fixed_bookmark_and_a_moving_minimum_part_ways() {
    let mut s = session();
    // Three pixels off dark ring 4, as a hand would click it.
    let ring = s.film().dark_radius(4).unwrap();
    let px = s.view.project(s.viewport, [ring, 0.0, 0.0]);
    s.apply(Command::Pick([px[0] + 3.0, px[1]]));
    assert_eq!(s.selected.unwrap().ring, Some(4), "{:?}", s.notice);
    s.apply(Command::Lock);
    s.apply(Command::Track(true));
    let mark = radius(s.marks[0].bookmark.point.at);
    assert!((mark - 1.048808e-3).abs() < 1e-9);
    let overhead = s.view;

    s.apply(Command::Look(Mode::Section));
    let [_, foot] = s.view.project(s.viewport, [mark, 0.0, 0.0]);
    let [_, top] = s.view.project(s.viewport, [mark, 0.0, s.film().gap(mark)]);
    let read = (foot - top) * s.view.per_pixel(s.viewport);
    assert!((read - 1100e-9).abs() < 1e-15, "the section is to scale: {read:e}");

    s.apply(lift(137.5));
    let f = s.film();
    assert_eq!(radius(s.marks[0].bookmark.point.at), mark, "the bookmark stays on the glass");
    assert!((f.gap(mark) - 1237.5e-9).abs() < 1e-18 && (f.reflected(mark) - 0.147929).abs() < 1e-6);
    let minimum = f.dark_radius(s.tracked.unwrap()).unwrap();
    assert!((minimum - 0.981070e-3).abs() < 1e-9, "the minimum moved to {minimum:e}");

    s.apply(Command::Compare(true));
    let (before, _) = s.comparing().unwrap();
    assert_eq!(before.state.lift.si, 0.0);
    s.apply(Command::Look(Mode::Instrument));
    assert_eq!(s.view, overhead, "the original view comes back exactly");

    s.apply(lift(0.0));
    s.apply(light(450.0));
    assert!((s.film().gap(mark) - 1100e-9).abs() < 1e-18, "the gap does not depend on the light");
    assert!(s.film().dark_radius(4).unwrap() < mark, "at 450 nm ring 4 lies further in");

    let text = s.receipt(Backend::cpu(), &[]).to_json();
    let mut again = session();
    let replay = again.reopen(&text).unwrap();
    assert_eq!((replay.readings, replay.identical), (12, 12));
    assert_eq!((again.run, again.view, &again.marks), (s.run, s.view, &s.marks));
    assert_eq!(again.receipt(Backend::cpu(), &[]).to_json(), text, "saving again gives the same file");
}

#[test]
fn refusals_change_nothing() {
    let mut s = session();
    let (run, runs) = (s.run, s.history.runs().len());
    for c in [
        lift(-1.0),
        lift(20_000.0),
        light(1064.0),
        Command::Lock,
        Command::Compare(true),
        Command::Track(true),
    ] {
        s.apply(c);
        assert!(s.notice.is_some(), "{c:?} was accepted");
        assert_eq!((s.run, s.history.runs().len()), (run, runs));
    }
    s.apply(Command::Pick([1.0, 1.0]));
    assert!(s.notice.is_some() && s.selected.is_none(), "there is no glass in the corner");
}

#[test]
fn altered_receipts_are_refused() {
    let mut s = session();
    s.apply(Command::SelectRing(4));
    s.apply(Command::Lock);
    let text = s.receipt(Backend::cpu(), &[]).to_json();
    for (from, to) in
        [("5.5e-7", "5.6e-7"), ("gnostic.receipt.v1", "gnostic.receipt.v9"), ("\"rings\"", "\"film\"")]
    {
        assert!(text.contains(from));
        let mut other = session();
        assert!(other.reopen(&text.replace(from, to)).is_err(), "{from} changed to {to} was accepted");
        assert!(other.marks.is_empty(), "a refused receipt must leave the session alone");
    }
    assert!(session().reopen("{}").is_err() && session().reopen("not json").is_err());
}
