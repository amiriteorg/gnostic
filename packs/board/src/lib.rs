//! P10. The circuit board: its layers, its copper, and what current and heat meet on the way.
pub mod copper;
pub mod dress;
pub mod grid;
pub mod heat;
pub mod kicad;
pub mod look;
pub mod package;
pub mod power;
pub mod scan;
pub mod scene;
pub mod section;
pub mod sexpr;
pub mod shape;
pub mod sheet;
pub mod signal;

use gnostic_circuit::{Action, Drive, Netlist, Program, When};
use gnostic_frames::FramePoint;
use gnostic_store::Fixtures;
use gnostic_world::Gate;
use section::Section;
use shape::Shape;

pub struct Reference {
    pub board: kicad::Board,
    pub slotted: kicad::Board,
    pub package: package::Package,
    /// For the eye only.
    pub marking: package::Marking,
}
impl Reference {
    pub fn read(f: &Fixtures) -> Result<Self, String> {
        let board = |n: &str| kicad::Board::read(&f.text(&format!("board-read-01/{n}.kicad_pcb"))?);
        Ok(Self {
            board: board("board")?,
            slotted: board("board-slot")?,
            package: package::Package::read(&f.text("board-read-01/memory-36.json")?)?,
            marking: package::Marking::read(&f.text("board-read-01/marking.json")?)?,
        })
    }
}

/// Kelvin per watt found by bench/E08/heat/field.py at a step of 0.025 mm.
const DIE_K_W: f64 = 10.9968 / 0.163016;
const PACKAGE_K_W: f64 = 6.5496 / 0.163016;
const NEAR_K_W: f64 = 3.0196 / 0.163016;

/// Found by bench/E03/supply/sheets.py at a step of 0.1 mm: milliohms by which the return path grows without the
/// ground area on the top layer, and those of both paths, planes and barrels without the short tracks at the balls.
const TOP_MOHM: f64 = 0.0676;
const PATHS_MOHM: [(&str, f64); 2] = [("VDD", 1.6639), ("GND", 0.5666)];

/// Width, ends, the part that has lost the plane below, if any, and where the line lies across the board.
type TestLine = (f64, [f64; 2], Option<[f64; 2]>, f64);
/// The 100 mm test line of a board.
fn test_line(b: &kicad::Board) -> Result<TestLine, String> {
    let line = b.on("F.Cu").find_map(|c| match c.shape {
        Shape::Track { a, b, r } if c.net == "TDR" => Some((2.0 * r, a, b)),
        _ => None,
    });
    let (width, a, z) = line.ok_or("there is no test line")?;
    let below =
        b.on("In1.Cu").find(|c| matches!(c.shape, Shape::Area(_))).ok_or("there is no return plane")?;
    let n = 100_000;
    let gone: Vec<f64> = (0..=n)
        .map(|k| a[0] + (z[0] - a[0]) * k as f64 / n as f64)
        .filter(|x| !below.shape.holds([*x, a[1]]))
        .collect();
    Ok((width, [a[0], z[0]], gone.first().zip(gone.last()).map(|(a, z)| [*a, *z]), a[1]))
}
/// Line sections under one edge: 1 V behind 50 ohms, the sections, and a 50 ohm end. Returns volts at the near end.
fn reflectometer(sections: &[(f64, f64)], until: i64) -> Result<Vec<(i64, f64)>, String> {
    const FS: f64 = 1e-15;
    let mut n = Netlist::new();
    let (src, loss, level) = (n.node("source"), n.loss("ends"), n.control(0.0));
    let ramp = Action::Ramp { control: level, delay: 0, ramp: 20_000, to: 1.0 };
    n.trigger("on", When::At(Program::once(0)), vec![ramp]);
    n.force(src, Drive::Control(level));
    let near = n.node("near");
    n.resistor(src, near, 50.0, 0.0, loss);
    let mut at = near;
    for (k, (ohms, seconds)) in sections.iter().enumerate() {
        let next = n.node(&format!("s{k}"));
        n.line(at, next, *ohms, (seconds / FS).round() as i64);
        at = next;
    }
    n.resistor(at, 0, 50.0, 0.0, loss);
    let mut s = n.start(0);
    n.fire(&mut s, &[]);
    let mut out = vec![];
    while s.tick < until {
        let to = (s.tick + 5_000).min(until).min(n.next_corner(&s).unwrap_or(until));
        n.step(&mut s, to, FS, 300.0, &|_| 0.0).map_err(|e| e.to_string())?;
        out.push((s.tick, n.instant(&s, 300.0, &|_| 0.0).map_err(|e| e.to_string())?.nodes[near]));
    }
    Ok(out)
}

/// The signal traces: that each is one way from ball to finger over its return plane, all equally long, and what they are
/// as lines. Expected values come from bench/E03/signals and bench/E03/bit.
fn signals(g: &mut Vec<Gate>, r: &Reference, refine: u32) -> Result<(), String> {
    let (case, b) = ("P10 signals", &r.board);
    let s = signal::Signals::of(b, 16 * refine)?;
    let by = "bench/E03/signals";
    g.push(Gate::within(case, "traces from a ball to a finger", "1", 20.0, s.ways.len() as f64, 0.0, by));
    let mut cut = b.clone();
    let of = |c: &kicad::Copper| c.net == "DQ0" && matches!(c.shape, Shape::Track { .. });
    let middle = cut.copper.iter().position(of).ok_or("DQ0 has no trace")? + 1;
    cut.copper.remove(middle);
    g.push(Gate::holds(
        case,
        "a trace with a piece missing is refused",
        signal::legs(&cut, "DQ0").is_err(),
        "negative test",
    ));
    let long: Vec<f64> = s.ways.iter().map(|w| s.length(w) * 1e3).collect();
    let (least, most) = long.iter().fold((f64::MAX, 0.0f64), |(a, b), l| (a.min(*l), b.max(*l)));
    g.push(Gate::within(case, "length of the longest trace", "mm", 64.4482, most, 1e-3, by));
    g.push(Gate::at_most(case, "longest less shortest trace", "mm", 1e-3, most - least, by));
    let mut gone = 0.0f64;
    for w in &s.ways {
        gone = gone.max(signal::uncovered(b, &signal::legs(b, &w.net)?.2)?);
    }
    g.push(Gate::at_most(case, "share of a trace without the return plane below", "1", 0.0, gone, by));
    let (width, _, slot, y) = test_line(&r.slotted)?;
    let [from, to] = slot.ok_or("the slotted board has no slot under the line")?;
    let astray = signal::Leg { from: [from - 5e-3, y], to: [to + 5e-3, y], width };
    g.push(Gate::at_least(
        case,
        "a trace led over the slot would show",
        "1",
        0.4,
        signal::uncovered(&r.slotted, &[astray])?,
        "negative test, half of it lies over the slot",
    ));
    let by = "bench/E03/bit";
    for (width, ohms, skin, filled) in
        [(0.374e-3, 50.01, 20.88, 0.01303 / 0.015), (0.13e-3, 81.25, 40.67, 0.01226 / 0.015)]
    {
        let strip = s.strips.iter().find(|s| (s.width - width).abs() < 1e-9);
        let strip = strip.ok_or(format!("no trace is {width} m wide"))?;
        let tag = |what: &str| format!("{:.3} mm wide: {what}", width * 1e3);
        let mut near = |what: &str, unit: &str, want: f64, got: f64| {
            g.push(Gate::within(case, &tag(what), unit, want, got, 0.01 * want, &format!("1%, {by}")));
        };
        near("impedance", "ohm", ohms, strip.ohms);
        near("skin effect at 1 GHz", "ohm/m", skin, strip.skin * 1e9f64.sqrt());
        near("share of the field's energy in the dielectric", "1", filled, strip.filled);
    }
    let w = s.way("DQ0").ok_or("there is no DQ0")?;
    for (what, unit, want, got) in [
        ("delay", "ps", 371.671, s.delay(w) * 1e12),
        ("resistance at rest", "mohm", 90.866, s.ohms(w) * 1e3),
        ("loss at 1.6 GHz", "dB", 0.3599, s.loss(w, 1.6e9)),
    ] {
        g.push(Gate::within(
            case,
            &format!("DQ0: {what}"),
            unit,
            want,
            got,
            0.01 * want,
            &format!("1%, {by}"),
        ));
    }
    Ok(())
}

/// Every P10 gate that needs the board alone. `refine` divides the grid steps.
pub fn verify(f: &Fixtures, refine: u32) -> Result<Vec<Gate>, String> {
    let r = Reference::read(f)?;
    let mut g = vec![];
    let case = "P10 file";
    let b = &r.board;
    let [a, z] = b.outline;
    g.push(Gate::within(case, "board width", "mm", 120.0, (z[0] - a[0]) * 1e3, 1e-9, "tools/make-board.py"));
    g.push(Gate::within(case, "board height", "mm", 40.0, (z[1] - a[1]) * 1e3, 1e-9, "tools/make-board.py"));
    g.push(Gate::within(
        case,
        "thickness with both masks",
        "mm",
        1.58,
        b.thickness() * 1e3,
        1e-9,
        "sum of the stack",
    ));
    for (name, b) in [("board", b), ("slotted board", &r.slotted)] {
        let tag = |what: &str| format!("{name}: {what}");
        let file = if name == "board" { "board" } else { "board-slot" };
        let holes = copper::drill(&f.text(&format!("board-read-01/{file}.drl"))?)?;
        let (unmatched, offset) = copper::match_holes(b, &holes);
        g.push(Gate::within(
            case,
            &tag("holes missing from either file"),
            "1",
            0.0,
            unmatched as f64,
            0.0,
            "drill file against board file",
        ));
        g.push(Gate::at_most(
            case,
            &tag("largest offset between matched holes"),
            "um",
            0.1,
            offset * 1e6,
            "drill file against board file",
        ));
        let c = copper::continuity(b);
        g.push(Gate::within(
            case,
            &tag("nets that touch each other"),
            "1",
            0.0,
            c.shorts().len() as f64,
            0.0,
            "overlap of copper alone",
        ));
        g.push(Gate::within(
            case,
            &tag("nets in more than one piece"),
            "1",
            0.0,
            c.opens().len() as f64,
            0.0,
            "overlap of copper alone",
        ));
        g.push(Gate::within(
            case,
            &tag("separate pieces of copper"),
            "1",
            26.0,
            c.groups.len() as f64,
            0.0,
            "VDD, GND, the test line, 20 signals and 3 alignment marks",
        ));
        g.push(Gate::at_least(
            case,
            &tag("smallest distance between nets"),
            "mm",
            0.09,
            copper::clearance(b).0 * 1e3,
            "0.1 mm drawn, openings are polygons",
        ));
        g.push(Gate::at_least(
            case,
            &tag("smallest copper ring around a hole"),
            "mm",
            0.1 - 1e-9,
            copper::ring(b) * 1e3,
            "design rule of the fixture",
        ));
    }
    // The checks have to notice a real break and a real short.
    let mut cut = b.clone();
    cut.barrels.retain(|v| v.id != "J1.1");
    let c = copper::continuity(&cut);
    g.push(Gate::holds(
        case,
        "a missing barrel at the connector shows as an open net",
        c.opens() == [("VDD".to_string(), 4)],
        "negative test",
    ));
    let mut bridge = b.clone();
    let wrong = bridge
        .barrels
        .iter()
        .position(|v| v.net == "VDD" && v.id.starts_with("via"))
        .ok_or("no supply via")?;
    bridge.barrels[wrong].hole.diameter = 1.0e-3;
    g.push(Gate::holds(
        case,
        "a hole drilled too wide shows as a short",
        !copper::continuity(&bridge).shorts().is_empty(),
        "negative test",
    ));

    // Board, package, die and array in nested frames.
    let case = "P10 assembly";
    let asm = package::Assembly::new(b, &r.package, "U1")?;
    let fit = asm.fit(b, &r.package, "U1")?;
    g.push(Gate::within(
        case,
        "contacts from pads to die that meet, net by net",
        "1",
        72.0,
        fit.contacts as f64,
        0.0,
        "36 balls and 36 bumps",
    ));
    g.push(Gate::at_most(
        case,
        "largest offset between a ball and its pad",
        "um",
        0.001,
        fit.worst * 1e6,
        "same footprint",
    ));
    let mut turned = b.clone();
    if let Some(u) = turned.parts.iter_mut().find(|p| p.reference == "U1") {
        u.angle = std::f64::consts::PI;
    }
    let bad = package::Assembly::new(&turned, &r.package, "U1")?.fit(&turned, &r.package, "U1")?;
    g.push(Gate::at_least(
        case,
        "a package turned by half a turn misses by",
        "um",
        1000.0,
        bad.worst * 1e6,
        "negative test",
    ));
    // A point on the die, down to the board and back.
    let p = FramePoint { frame: asm.array, at: [12.5e-9, -3.25e-9, 1.6e-6] };
    let there = asm.frames.convert(p, asm.board).map_err(|e| e.to_string())?;
    let back = asm
        .frames
        .convert(FramePoint { frame: asm.board, at: there }, asm.array)
        .map_err(|e| e.to_string())?;
    let lost = (0..3).map(|k| (back[k] - p.at[k]).abs()).fold(0.0, f64::max);
    g.push(Gate::at_most(
        case,
        "a cell's position after a trip through the board frame",
        "nm",
        1e-6,
        lost * 1e9,
        "f64 at 0.1 m",
    ));

    // The test line from its cross-section.
    let case = "P10 line";
    let (width, ends, gone, _) = test_line(b)?;
    let under = b.layer("dielectric 1");
    let near = Section {
        width,
        height: under.thickness,
        thickness: b.layer("F.Cu").thickness,
        permittivity: under.permittivity,
    };
    let (coarse, fine) = (near.solve(8 * refine)?, near.solve(16 * refine)?);
    g.push(Gate::within(
        case,
        "impedance from the cross-section",
        "ohm",
        50.0,
        fine.ohms,
        0.5,
        "1%, and bench/E03/line",
    ));
    g.push(Gate::within(
        case,
        "effective permittivity",
        "1",
        3.0,
        fine.effective,
        0.03,
        "1%, and bench/E03/line",
    ));
    g.push(Gate::at_most(
        case,
        "impedance moves when the grid is halved",
        "ohm",
        0.25,
        (fine.ohms - coarse.ohms).abs(),
        "0.5%",
    ));
    let length = ends[1] - ends[0];
    g.push(Gate::within(case, "line length", "mm", 100.0, length * 1e3, 1e-6, "fixture"));
    g.push(Gate::within(
        case,
        "delay of the 100 mm line",
        "ps",
        578.0,
        fine.delay(length) * 1e12,
        5.78,
        "docket 03: near 578 ps, 1%",
    ));
    g.push(Gate::holds(case, "the return plane runs under the whole line", gone.is_none(), "In1.Cu"));
    let whole = reflectometer(&[(fine.ohms, fine.delay(length))], 1_500_000)?;
    let echo = whole.iter().filter(|p| p.0 > 30_000).map(|p| (p.1 - 0.5).abs()).fold(0.0, f64::max);
    g.push(Gate::at_most(case, "matched line: largest reflection", "mV", 5.0, echo * 1e3, "1% of 0.5 V"));
    // Take the return plane away under 10 mm. The current then returns through the bottom copper.
    let (_, _, gone, _) = test_line(&r.slotted)?;
    let [from, to] = gone.ok_or("the slotted board has no slot under the line")?;
    g.push(Gate::within(case, "slot under the line", "mm", 10.0, (to - from) * 1e3, 0.01, "fixture"));
    let deep = b.layer("F.Cu").bottom() - b.layer("B.Cu").top;
    let far = Section { height: deep, ..near };
    let over = far.solve(16 * refine)?;
    g.push(Gate::within(
        case,
        "slot: impedance of that section",
        "ohm",
        119.83,
        over.ohms,
        1.2,
        "1%, bench/E03/line at the limit of its grid",
    ));
    let sections = [
        (fine.ohms, fine.delay(from - ends[0])),
        (over.ohms, over.delay(to - from)),
        (fine.ohms, fine.delay(ends[1] - to)),
    ];
    let slot = reflectometer(&sections, 1_500_000)?;
    let bump = slot.iter().map(|p| p.1).fold(0.0, f64::max);
    // The near end is not exactly 50 ohms, so the wave passes that small step twice.
    let step = |a: f64, b: f64| (b - a) / (a + b);
    let enter = 1.0 + step(50.0, fine.ohms);
    let want = 0.5 * enter * (1.0 + step(fine.ohms, over.ohms) * (1.0 + step(fine.ohms, 50.0)));
    g.push(Gate::within(
        case,
        "slot: height of the echo at the near end",
        "V",
        want,
        bump,
        0.005,
        "reflection from the two cross-sections",
    ));
    let level = 0.5 * (0.5 * enter + want);
    let rise = slot.windows(2).find(|p| p[1].1 >= level).map_or(f64::NAN, |p| {
        let part = (level - p[0].1) / (p[1].1 - p[0].1);
        // The source takes 20 ps to rise, so half its height comes 10 ps after its start.
        (p[0].0 as f64 + part * (p[1].0 - p[0].0) as f64) * 1e-3 - 10.0
    });
    g.push(Gate::within(
        case,
        "slot: when the echo comes back",
        "ps",
        2.0 * fine.delay(from - ends[0]) * 1e12,
        rise,
        3.0,
        "twice the way to the slot",
    ));

    signals(&mut g, &r, refine)?;

    // Direct current.
    let case = "P10 supply";
    let v = b.barrels.iter().find(|v| v.id == "J1.1").ok_or("J1.1 has no barrel")?;
    let (ri, ro) = (v.hole.diameter / 2.0, v.hole.diameter / 2.0 + copper::PLATING);
    let n = 200;
    // The barrel as a stack of rings in parallel, against its closed form.
    let rings: f64 = (0..n)
        .map(|k| {
            let at = |k: usize| ri + (ro - ri) * k as f64 / n as f64;
            std::f64::consts::PI * (at(k + 1) + at(k)) * (at(k + 1) - at(k))
        })
        .sum();
    let ohms = sheet::barrel(v.hole.diameter, 1.27e-3);
    g.push(Gate::within(
        case,
        "barrel of the connector pin, 1.27 mm",
        "mohm",
        sheet::COPPER_OHM_M * 1.27e-3 / rings * 1e3,
        ohms * 1e3,
        1e-6,
        "rho l / A",
    ));
    let via = sheet::barrel(0.2e-3, 1.27e-3) * 1e3;
    g.push(Gate::within(
        case,
        "barrel of one memory via, 1.27 mm",
        "mohm",
        1.239728,
        via,
        1e-3,
        "rho l / (pi (b2 - a2)) by hand",
    ));
    let solve = |fine: f64| power::Path::of(b, &r.package, fine / refine as f64);
    let mut plain = b.clone();
    let sheet_on_top = |c: &kicad::Copper| c.layer == "F.Cu" && matches!(c.shape, Shape::Area(_));
    plain.copper.retain(|c| !sheet_on_top(c));
    let (path, rough, plain) = std::thread::scope(|s| {
        let rough = s.spawn(|| solve(power::GRID));
        let plain = s.spawn(|| sheet::resistance(&plain, "GND", "J1", "U1", power::GRID / refine as f64));
        let path = solve(0.5 * power::GRID);
        (path, rough.join(), plain.join())
    });
    let died = "the solver panicked";
    let ((path, drops), (rough, rough_drops), plain) =
        (path?, rough.map_err(|_| died)??, plain.map_err(|_| died)??);
    // The ground area on the top is part of the return path. Leave it out, and the path must grow by what a program
    // of its own finds for the two boards.
    g.push(Gate::within(
        case,
        "return path: what the ground area on the top takes off it",
        "mohm",
        TOP_MOHM,
        (plain.ohms - rough_drops[1].ohms) * 1e3,
        0.02 * TOP_MOHM,
        "2%, bench/E03/supply",
    ));
    for ((net, want), d) in PATHS_MOHM.into_iter().zip(&drops) {
        let name = format!("{net}: planes and barrels from connector to memory");
        let got = (d.planes + d.barrels) * 1e3;
        g.push(Gate::within(case, &name, "mohm", want, got, 0.02 * want, "2%, bench/E03/supply"));
    }
    g.push(Gate::at_most(
        case,
        "supply path resistance moves when the grid is halved",
        "%",
        1.0,
        (path.ohms / rough.ohms - 1.0).abs() * 100.0,
        "1%",
    ));
    let parts: f64 = drops.iter().map(|d| d.planes + d.barrels + d.tracks).sum();
    g.push(Gate::within(
        case,
        "heat in the copper at 1 A against volts x amperes",
        "mW",
        path.ohms * 1e3,
        parts * 1e3,
        1e-6 * path.ohms * 1e3,
        "conservation of energy",
    ));
    g.push(Gate::at_most(
        case,
        "loss of voltage at 1 A, both directions",
        "mV",
        10.0,
        path.ohms * 1e3,
        "1% of the supply",
    ));
    g.push(Gate::at_least(
        case,
        "the supply network never gives out energy",
        "S",
        0.0,
        path.least_loss(),
        "real part of its admittance, 1 kHz to 10 GHz",
    ));
    let active = power::Path { near: power::Reservoir { ohms: -1e-3, ..path.near }, ..path };
    g.push(Gate::holds(
        case,
        "a network with a negative resistance is caught",
        active.least_loss() < 0.0,
        "negative test",
    ));

    // Areas found by KLayout from the same file, bench/E03/copper.
    for (layer, net, want) in [
        ("F.Cu", "GND", 1396.8395),
        ("In1.Cu", "GND", 4630.9816),
        ("In2.Cu", "VDD", 2992.4902),
        ("B.Cu", "GND", 4630.9816),
    ] {
        let plane = b.on(layer).find(|c| c.net == net && matches!(c.shape, Shape::Area(_)));
        let got = plane.map_or(f64::NAN, |c| c.shape.area() * 1e6);
        g.push(Gate::within(
            "P10 file",
            &format!("{layer}: area of the {net} plane"),
            "mm2",
            want,
            got,
            1e-3,
            "KLayout",
        ));
    }

    // Heat, with one watt in the die.
    let case = "P10 heat";
    let field = |film: f64| heat::field(b, &r.package, "U1", film, 1.0, heat::GRID);
    let (still, moving) = std::thread::scope(|s| {
        let moving = s.spawn(|| field(25.0));
        (field(heat::FILM), moving.join().unwrap_or_else(|_| Err("the solver panicked".into())))
    });
    let (still, moving) = (still?, moving?);
    g.push(Gate::within(case, "heat that reaches the air", "W", 1.0, still.out, 1e-6, "one watt was put in"));
    let other = "another program at half the step, bench/E08/heat";
    for (k, name, want) in
        [(0, "die", DIE_K_W), (1, "package", PACKAGE_K_W), (heat::NEAR, "board at the pads", NEAR_K_W)]
    {
        let name = format!("{name}: rise per watt");
        g.push(Gate::within(case, &name, "K", want, still.means[k], 0.02 * want, other));
    }
    let apart =
        |rest: &[f64], field: &[f64]| (0..6).map(|k| (rest[k] / field[k] - 1.0).abs()).fold(0.0, f64::max);
    let gate = |name: &str, limit, value, why: &str| Gate::at_most(case, name, "1", limit, value, why);
    g.push(gate(
        "six bodies against the field they came from",
        1e-9,
        apart(&still.bodies.rest(heat::FILM, 1.0), &still.means),
        "same flows, same means",
    ));
    g.push(gate(
        "six bodies against another field, 25 W/m2K, die",
        0.02,
        (still.bodies.rest(25.0, 1.0)[0] / moving.means[0] - 1.0).abs(),
        "cut out at 10 W/m2K",
    ));
    Ok(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{Network, lines};
    fn fixtures() -> Fixtures {
        Fixtures::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")).unwrap()
    }
    #[test]
    fn gates() {
        let c = std::time::Instant::now();
        let g = verify(&fixtures(), 1).unwrap();
        g.iter().for_each(|g| println!("{g}"));
        println!("{:?}", c.elapsed());
        assert!(g.iter().all(|g| g.passed()));
    }
    #[test]
    fn a_ring_has_the_resistance_of_its_logarithm() {
        // Current from a small disc to the edge of a big one, on the grid the planes use.
        let (a, b) = (0.125e-3, 2e-3);
        let x = lines(-2.1e-3, 2.1e-3, &[(-a, a, a / 8.0), (-2.1e-3, 2.1e-3, 2.5e-5)], 1.25);
        let n = x.len() - 1;
        let mid = |k: usize| 0.5 * (x[k] + x[k + 1]);
        let kind = |i: usize, j: usize| {
            let r = mid(i).hypot(mid(j));
            if r <= a {
                0
            } else if r >= b {
                1
            } else {
                2 + i * n + j
            }
        };
        let mut links = vec![];
        for i in 0..n {
            for j in 0..n {
                let here = kind(i, j);
                if i + 1 < n && kind(i + 1, j) != here {
                    links.push((
                        here as u32,
                        kind(i + 1, j) as u32,
                        (x[j + 1] - x[j]) / (mid(i + 1) - mid(i)),
                    ));
                }
                if j + 1 < n && kind(i, j + 1) != here {
                    links.push((
                        here as u32,
                        kind(i, j + 1) as u32,
                        (x[i + 1] - x[i]) / (mid(j + 1) - mid(j)),
                    ));
                }
            }
        }
        let net = Network { links, nodes: 2 + n * n };
        let v = net.solve(&[(1, 0.0)], &[(0, 1.0)]).unwrap();
        let exact = (b / a).ln() / std::f64::consts::TAU;
        println!("{} against {exact}", v[0]);
        assert!((v[0] / exact - 1.0).abs() < 0.03);
    }
    #[test]
    fn unknown_boards_are_refused() {
        let text = fixtures().text("board-read-01/board.kicad_pcb").unwrap();
        let rects = |layer: &str| {
            let of = format!("(layer \"{layer}\")");
            text.lines().find(|l| l.starts_with("(gr_rect") && l.contains(&of)).unwrap()
        };
        // The outline taken away, given twice, and a rectangle where nothing would read it.
        let edge = rects("Edge.Cuts");
        let (twice, copper) = (format!("{edge}\n{edge}"), rects("F.Mask").replace("F.Mask", "F.Cu"));
        let hidden = format!("{edge}\n{copper}");
        for (from, to, why) in [
            ("20240108", "20171130", "version"),
            ("(net 2 \"VDD\")\n", "", "not listed"),
            ("(thickness 0.035)", "(thickness -0.035)", "not a size"),
            (edge, "", "no rectangular outline"),
            (edge, &twice, "more than one outline"),
            (edge, &hidden, "not supported on F.Cu"),
        ] {
            let e = kicad::Board::read(&text.replacen(from, to, 1)).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
        assert!(kicad::Board::read(&text[..text.len() / 2]).unwrap_err().contains("not closed"));
    }
}
