//! What the card says about a signal trace, and about the one bit that travels over it.
use super::{Desk, Pick, Span};
use gnostic_board::signal::{Signals, Way};
use gnostic_experiments::{
    out::CURVES,
    stage::{READ, stops},
};

pub type Row = (&'static str, String, String);

/// Volts on the trace at the playhead, at whichever of its two ends the picked point is nearer to.
fn here(d: &Desk, p: &Pick) -> Row {
    let away = |stop: usize| {
        let f = d.stops()[stop].orbit.focus;
        (p.at[0] - f[0]).hypot(p.at[1] - f[1])
    };
    let end = away(stops::EDGE) < away(stops::CONTACT);
    let name = if end { "At the connector now" } else { "At the ball now" };
    (name, format!("{:.1} mV", 1e3 * d.read(d.shown, CURVES[end as usize])), String::new())
}
/// The bit that the shown read found, on its way out: first what it is, then what is assumed about it.
fn bit(d: &Desk, p: &Pick) -> [Vec<Row>; 2] {
    let (m, set) = (&d.moment().sent, &d.run().done.receipt.experiment.parameters);
    let word = |b: Option<bool>| b.map_or("none", |one| if one { "one" } else { "zero" });
    let [row, column] = d.stops()[stops::CELL].cell.unwrap_or_default();
    let mut first = vec![];
    if m.bit.is_none() {
        let why = "The amplifiers had not decided when the column was read, so nothing is sent.";
        first.push(("Bit that was read", "none".into(), why.into()));
    } else {
        let from = format!("Row {row}, column {column}, at the last stop.");
        first.push(("Bit that was read", word(m.bit).into(), from));
        let way = m.arrives_ps - m.leaves_ps;
        let of = format!("Since the read began; {way:.0} ps on the trace.");
        first.push(("Arrives after", format!("{:.2} ns", 1e-3 * m.arrives_ps), of));
        let what = format!("The connector takes it for a {}.", word(m.received));
        first.push(("Level in its middle", format!("{:.1} mV", 1e3 * m.level_v), what));
        if d.clock.span == Span::Read {
            first.push(here(d, p));
        }
    }
    let assumed = format!(
        "{:.1} ns from the read command to the bit, a driver of {:.1} V and {:.0} Ω, an edge of {:.0} ps, {:.0} Mbit/s, \
         and {:.0} Ω at the far end.",
        1e9 * set["dram.read_delay_s"],
        set["dram.output_V"],
        set["dram.output_ohm"],
        1e12 * set["dram.output_rise_s"],
        1e-6 / set["dram.bit_s"],
        set["pcb.end_ohm"],
    );
    let missing = "Crosstalk, the way from the driver through die and package to the ball, the current the driver \
                   takes from the supply, and the plane between capacitors and chip.";
    [first, vec![("Assumed", String::new(), assumed), ("Not simulated", String::new(), missing.into())]]
}
/// How the trace is as a line, by the board file.
fn trace(s: &Signals, w: &Way, hertz: f64) -> [Row; 2] {
    let part = |(k, long): &(usize, f64)| format!("{:.2} mm at {:.0} Ω", long * 1e3, s.strips[*k].ohms);
    let parts: Vec<String> = w.parts.iter().map(part).collect();
    let from = format!("From ball to finger: {}.", parts.join(", "));
    let rest = format!("At {:.1} GHz. At rest the copper has {:.0} mΩ.", 1e-9 * hertz, 1e3 * s.ohms(w));
    [
        ("Trace", format!("{:.2} mm", 1e3 * s.length(w)), from),
        ("Weaker at its end by", format!("{:.2} dB", s.loss(w, hertz)), rest),
    ]
}
/// What the card says about a part of a signal net, in two parts. Nothing for any other part.
pub fn rows(d: &Desk, p: &Pick, net: &str) -> Option<[Vec<Row>; 2]> {
    let r = &d.run().done.receipt;
    let s = &r.derived.signals;
    let w = s.way(net)?;
    // One bit up, one bit down: the fastest change on such a line.
    let trace = trace(s, w, 0.5 / r.experiment.parameters["dram.bit_s"]);
    let [first, mut more] = if net == READ {
        let [first, mut more] = bit(d, p);
        more.extend(trace);
        [first, more]
    } else {
        // Not on the card of the bit. That one takes 1 ps longer, since the narrow piece between the balls throws part of
        // its edge back and forth, and two times that nearly agree would only puzzle.
        let took = format!("{:.0} ps", 1e12 * s.delay(w));
        let idle = format!("Only {READ} carries a bit in this run.");
        let mut first = vec![("Signal", "none".into(), idle), ("A wave would take", took, String::new())];
        first.extend(trace);
        [first, vec![]]
    };
    let pins =
        "A real memory of this kind has more pins: reset, calibration, data mask and separate supplies.";
    more.push(("Left out", String::new(), pins.into()));
    Some([first, more])
}
/// Femtoseconds from the start of the read to the middle of the bit at the connector.
pub fn middle(d: &Desk) -> f64 {
    let bit = d.run().done.receipt.experiment.parameters["dram.bit_s"];
    1e3 * d.moment().sent.arrives_ps + 0.5e15 * bit
}
