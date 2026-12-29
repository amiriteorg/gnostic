//! P08. One bit of dynamic memory, from the controller's address to the charge in a cell and back.
pub mod array;
pub mod cell;
pub mod controller;
pub mod design;
pub mod die;
pub mod gds;

use array::*;
use controller::*;
use design::*;
use gnostic_world::Gate;

/// The cell voltage below which a stored one is read as a zero, for one amplifier mismatch.
pub fn lost_below(d: &Design, t: &Timing, offset_v: f64, kelvin: f64, step: i64) -> Result<f64, String> {
    let (mut bad, mut good) = (0.0, d.supply_v);
    for _ in 0..16 {
        let cell_v = 0.5 * (good + bad);
        let o = read(d, t, &[Columns { count: 1.0, cell_v, offset_v }], Steps::default(), kelvin, step);
        if o.map_err(|e| e.to_string())?.bit(d, t, 0, 0).value { good = cell_v } else { bad = cell_v }
    }
    Ok(good)
}

/// Every P08 gate. `refine` divides the circuit's step.
pub fn verify(refine: u32) -> Result<Vec<Gate>, String> {
    let (d, t) = (Design::default(), Timing::default());
    let step = 10 * PS / refine.max(1) as i64;
    let mut g = vec![];
    let run = |d: &Design, c: &[Columns], s: Steps, kelvin: f64, step| {
        read(d, &t, c, s, kelvin, step).map_err(|e| e.to_string())
    };
    let one = Steps::default();
    let quiet = Steps { amplify: false, ..one };

    // Charge sharing alone, with no leakage and no amplifier, given time to finish.
    let case = "P08 sharing";
    let ideal = Design { leak_a: 0.0, ..d.clone() };
    let slow = Timing { sense: 25_000 * PS, ..t.clone() };
    for (v, want) in [(1.0, 0.54545), (0.0, 0.45455)] {
        let tag = |what: &str| format!("stored {v}: {what}");
        let o = read(&ideal, &slow, &[Columns::one(v)], quiet, 300.0, step).map_err(|e| e.to_string())?;
        let at = |name: &str, ns: i64| o.seen.at(&format!("dram.{name}0"), ns * 1000 * PS);
        let charge = |ns| d.bit_line_f * at("BL", ns) + d.cell_f * at("cell", ns);
        g.push(Gate::within(case, &tag("bit line"), "V", want, at("BL", 30), 1e-4, "docket 03, P08"));
        g.push(Gate::within(case, &tag("cell"), "V", want, at("cell", 30), 1e-4, "docket 03, P08"));
        let before = d.bit_line_f * d.rest_v + d.cell_f * v;
        g.push(Gate::within(
            case,
            &tag("charge"),
            "fC",
            before * 1e15,
            charge(30) * 1e15,
            1e-3 * before * 1e15,
            "charge is conserved",
        ));
        let heat = 0.5 * d.cell_f * d.bit_line_f / (d.cell_f + d.bit_line_f) * (v - d.rest_v).powi(2);
        let mut b = array(&ideal, &slow, &[Columns::one(v)], Feed::Ohms(0.05), quiet, step);
        b.kelvin = 300.0;
        let mut r = gnostic_coupler::Runner::new(vec![Box::new(b)], vec![], TICK_S, 0, 20 * PS, settings())?;
        r.run(30_000 * PS, |_, _| {}).map_err(|e| e.to_string())?;
        let lost = r.totals["dram"].losses["access"];
        g.push(Gate::within(
            case,
            &tag("heat in the access device"),
            "fJ",
            heat * 1e15,
            lost * 1e15,
            0.01 * heat * 1e15,
            "half of the series capacitance times the difference squared",
        ));
    }

    // The whole read, for both bits, and again straight after.
    let case = "P08 read";
    for v in [1.0, 0.0] {
        let tag = |what: &str| format!("stored {v}: {what}");
        let o = run(&d, &[Columns::one(v)], Steps { cycles: 3, ..one }, 300.0, step)?;
        let (a, z) = (o.bit(&d, &t, 0, 0), o.bit(&d, &t, 0, 2 * t.cycle()));
        g.push(Gate::holds(
            case,
            &tag("the same bit comes back"),
            a.value == (v > 0.5) && a.status == Status::Ok,
            "P08",
        ));
        g.push(Gate::within(
            case,
            &tag("pair apart before the amplifiers"),
            "mV",
            d.margin(v) * 1e3,
            a.margin_v * 1e3,
            0.1,
            "charge sharing",
        ));
        g.push(Gate::at_most(
            case,
            &tag("cell restored after"),
            "ns",
            t.ras as f64 / 1e6,
            a.restored_s.unwrap_or(f64::NAN) * 1e9,
            "tRAS of this design",
        ));
        g.push(Gate::at_most(
            case,
            &tag("cell away from its rail when closed"),
            "mV",
            d.restored * 1e3,
            (a.cell_v - v).abs() * 1e3,
            "5% of the supply",
        ));
        g.push(Gate::at_most(
            case,
            &tag("cell drift over three reads"),
            "mV",
            1.0,
            (z.cell_v - a.cell_v).abs() * 1e3,
            "no build-up",
        ));
        g.push(Gate::at_most(
            case,
            &tag("energy out of balance"),
            "fJ",
            1e-3 * o.supply_j * 1e15,
            o.imbalance_j.abs() * 1e15,
            "0.1% of the supply energy",
        ));
        let fine = run(&d, &[Columns::one(v)], one, 300.0, step / 2)?.bit(&d, &t, 0, 0);
        let (x, y) = (a.restored_s.unwrap_or(f64::NAN), fine.restored_s.unwrap_or(f64::NAN));
        g.push(Gate::at_most(
            case,
            &tag("restore time moves when the step is halved"),
            "ps",
            0.01 * y * 1e12,
            (x - y).abs() * 1e12,
            "1%",
        ));
    }
    // What reading does to a cell when nothing writes it back: the next read has an eleventh of the margin.
    let o = run(&d, &[Columns::one(1.0)], Steps { amplify: false, cycles: 2, ..one }, 300.0, step)?;
    let again = o.bit(&d, &t, 0, t.cycle()).margin_v;
    g.push(Gate::within(
        case,
        "without restore: margin of a second read",
        "mV",
        d.margin(1.0) / 11.0 * 1e3,
        again * 1e3,
        0.1,
        "charge sharing, twice",
    ));

    // Waiting. A cell loses charge until the amplifier takes it for the other bit.
    let case = "P08 retention";
    let hot = 358.0;
    let junction = Design { access_beta: 1e-30, ..d.clone() };
    let drop = d.leak_a * 2f64.powf(5.8) * t.refresh_s / d.cell_f;
    g.push(Gate::within(
        case,
        "drop in 64 ms at 358 K, junction only",
        "V",
        drop,
        1.0 - junction.idle(1.0, t.refresh_s, hot),
        1e-3 * drop,
        "I t / C",
    ));
    let ratio = d.holds_until(0.75, 300.0) / d.holds_until(0.75, 310.0);
    g.push(Gate::within(
        case,
        "holding time for 10 K less",
        "1",
        2.0,
        ratio,
        0.02,
        "leakage doubles in 10 K",
    ));
    let (mut last, mut falls, mut kept) = (f64::MAX, true, vec![]);
    for ms in [0.0, 32.0, 64.0, 96.0, 128.0] {
        let v = d.idle(1.0, ms * 1e-3, hot);
        let b = run(&d, &[Columns { offset_v: 0.01, ..Columns::one(v) }], one, hot, step)?.bit(&d, &t, 0, 0);
        falls &= b.margin_v < last;
        last = b.margin_v;
        kept.push(b.value);
    }
    g.push(Gate::holds(case, "margin falls with every delay from 0 to 128 ms", falls, "P08"));
    g.push(Gate::holds(
        case,
        "a one survives 64 ms at 358 K with 10 mV of mismatch",
        kept[2],
        "refresh interval of this design",
    ));
    // Where the bit is lost. The mismatch sits in the n-channel pair alone and the p-channel pair does not share it,
    // so it counts for less than its full size. Far below n k T / q (40 mV) it has to act in proportion.
    let lost = [0.0, 0.01, 0.001, 0.002].map(|m| lost_below(&d, &t, m, hot, step));
    let [none, ten, small, double] = lost.map(|v| v.unwrap_or(f64::NAN));
    g.push(Gate::at_most(
        case,
        "10 mV mismatch: a one is lost below",
        "V",
        d.rest_v + 0.01 * (d.cell_f + d.bit_line_f) / d.cell_f,
        ten,
        "where the margin is all of the mismatch",
    ));
    g.push(Gate::at_least(
        case,
        "10 mV mismatch: higher than without mismatch by",
        "mV",
        11.0,
        (ten - none) * 1e3,
        "a tenth of the mismatch",
    ));
    g.push(Gate::within(
        case,
        "small mismatch: 2 mV moves it twice as far as 1 mV",
        "1",
        2.0,
        (double - none) / (small - none),
        0.1,
        "small signals add",
    ));
    g.push(Gate::at_least(
        case,
        "delay at which the one is lost, 358 K",
        "ms",
        t.refresh_s * 1e3,
        d.holds_until(ten, hot) * 1e3,
        "later than the refresh interval",
    ));

    // The die's own supply and temperature act on the timing.
    let case = "P08 feedback";
    let base = run(&d, &[Columns::one(1.0)], one, 300.0, step)?.bit(&d, &t, 0, 0);
    let warm = run(&d, &[Columns::one(1.0)], one, hot, step)?.bit(&d, &t, 0, 0);
    let ps = |b: &Bit| b.sensed_s.unwrap_or(f64::NAN) * 1e12;
    g.push(Gate::at_least(
        case,
        "sensing is later at 358 K than at 300 K by",
        "ps",
        1.0,
        ps(&warm) - ps(&base),
        "carriers slow down",
    ));
    let low = Design { supply_v: 0.95, ..d.clone() };
    let sag = run(&low, &[Columns::one(0.95)], one, 300.0, step)?.bit(&low, &t, 0, 0);
    g.push(Gate::at_least(
        case,
        "sensing is later at 0.95 V than at 1 V by",
        "ps",
        1.0,
        ps(&sag) - ps(&base),
        "less drive",
    ));

    // Commands and addresses.
    let case = "P08 controller";
    let shape = Shape { banks: 4, rows: 64, columns: 64 };
    let all = (0..shape.bytes()).all(|a| shape.place(a).is_some_and(|p| shape.address(p) == a));
    g.push(Gate::holds(
        case,
        "every address leads to one place and back",
        all && shape.place(shape.bytes()).is_none(),
        "P08",
    ));
    let (act, rd, pre) = (
        Command::Activate { bank: 1, row: 7 },
        Command::Read { bank: 1, column: 8 },
        Command::Precharge { bank: 1 },
    );
    let ok = [(0, act), (t.rcd, rd), (t.ras, pre), (t.cycle(), act)];
    g.push(Gate::holds(
        case,
        "a legal sequence is accepted",
        check(&ok, &t, shape).is_ok(),
        "timing of this design",
    ));
    type Wrong = (&'static str, Vec<(i64, Command)>, &'static str);
    let wrong: [Wrong; 5] = [
        ("reading before tRCD", vec![(0, act), (t.rcd - 1, rd)], "tRCD"),
        ("closing before tRAS", vec![(0, act), (t.ras - 1, pre)], "tRAS"),
        ("opening before tRP", vec![(0, act), (t.ras, pre), (t.cycle() - 1, act)], "tRP"),
        ("reading a closed bank", vec![(0, rd)], "no open row"),
        ("opening an open bank", vec![(0, act), (t.cycle(), act)], "already has"),
    ];
    for (what, list, rule) in wrong {
        let e = check(&list, &t, shape).err();
        let named = e.is_some_and(|e| e.index == list.len() - 1 && e.rule.contains(rule));
        g.push(Gate::holds(
            case,
            &format!("{what} is refused, and the rule is named"),
            named,
            "timing of this design",
        ));
    }
    let data = |a: u32| (a.wrapping_mul(2_654_435_761) >> 24) as u8;
    let mut m = Memory::new(shape, &d, data);
    let mut right = 0;
    let picks = [0, 13, 777, shape.bytes() - 1];
    let mut least = f64::MAX;
    for (k, a) in picks.into_iter().enumerate() {
        let r = m.read(&d, &t, a, k as f64 * 1e-3, 330.0)?;
        right += (r.byte == data(a) && r.status == Status::Ok && !r.overdue) as u32;
        least = r.cells_after_v.iter().map(|v| (v - 0.5).abs()).fold(least, f64::min);
    }
    g.push(Gate::within(
        case,
        "bytes routed to eight cells and back unchanged",
        "1",
        4.0,
        right as f64,
        0.0,
        "stored pattern",
    ));
    g.push(Gate::at_least(
        case,
        "weakest cell after the reads, from the middle",
        "V",
        0.45,
        least,
        "5% of the supply",
    ));

    // The cell as an object.
    let case = "P08 cell";
    let c = cell::Cell::of(&d);
    g.push(Gate::within(
        case,
        "capacitance of the modelled solids",
        "fF",
        25.0,
        c.capacitance() * 1e15,
        0.01,
        "coaxial film",
    ));
    g.push(Gate::holds(case, "each net is one touching piece", c.loose().is_empty(), "shared faces"));
    g.push(Gate::holds(case, "no two nets touch", c.shorts().is_empty(), "shared faces"));
    let touch = |a: &str, b: &str| cell::contact(&c.solid(a).shape, &c.solid(b).shape) > 0.0;
    g.push(Gate::holds(
        case,
        "the channel joins source and drain under the gate oxide",
        touch("source", "channel")
            && touch("channel", "drain")
            && touch("gate oxide", "channel")
            && touch("gate oxide", "word line"),
        "shared faces",
    ));
    let span = |id: &str, k: usize| match c.solid(id).shape {
        cell::Shape::Box { min, max } => max[k] - min[k],
        cell::Shape::Tube { .. } => f64::NAN,
    };
    g.push(Gate::holds(
        case,
        "word and bit lines cross and run on into the next cells",
        (span("bit line", 0) - cell::PITCH[0]).abs() < 1e-15
            && (span("word line", 1) - cell::PITCH[1]).abs() < 1e-15,
        "each spans one pitch, at right angles",
    ));
    let inside = c.solids.iter().all(|s| {
        let (low, high) = match s.shape {
            cell::Shape::Box { min, max } => ([min[0], min[1]], [max[0], max[1]]),
            cell::Shape::Tube { x, y, outer, .. } => ([x - outer, y - outer], [x + outer, y + outer]),
        };
        (0..2)
            .all(|k| low[k] >= cell::CORNER[k] - 1e-15 && high[k] <= cell::CORNER[k] + cell::PITCH[k] + 1e-15)
    });
    g.push(Gate::holds(case, "nothing reaches into the neighbour's area", inside, "extent of every solid"));
    Ok(g)
}

#[cfg(test)]
mod tests {
    #[test]
    fn gates() {
        let g = super::verify(1).unwrap();
        g.iter().for_each(|g| println!("{g}"));
        assert!(g.iter().all(|g| g.passed()));
    }
}
