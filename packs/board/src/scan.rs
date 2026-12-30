//! What every matter is to the beam of an electron microscope. `look::CARDS` says where each number comes from.
use crate::scene::Stuff;
use gnostic_reference::{Element, Target};

/// Energy of the beam. The yields of silicon, tungsten, titanium nitride and silica were all measured at this one, and
/// the beam goes no deeper than the smallest parts are wide.
pub const KEV: f64 = 2.0;
/// How far the oxide between the parts was etched back behind the cut.
pub const ETCHED: f64 = 80e-9;

const fn of(number: f64, mass: f64, count: f64) -> Element {
    Element { number, mass, count }
}
const O: Element = of(8.0, 15.999, 2.0);
/// Yield, escape depth in nanometres and the share of the beam that comes back out, at 2 keV.
fn target(made: &[Element], gram_per_cm3: f64, yielded: f64, escape_nm: f64, returned: f64) -> Target {
    Target::of(made, gram_per_cm3, KEV, [yielded, escape_nm * 1e-9, returned])
}
pub fn silicon() -> Target {
    target(&[of(14.0, 28.085, 1.0)], 2.33, 0.44, 2.7, 0.204)
}
pub fn tungsten() -> Target {
    target(&[of(74.0, 183.84, 1.0)], 19.3, 0.71, 0.2, 0.41)
}
/// Crystals that lie differently to the beam send out more or fewer electrons. Glass has none.
fn grained(t: Target, grain: f64) -> Target {
    Target { grain, ..t }
}
/// In the order of [`Stuff`].
pub fn targets() -> Vec<Target> {
    let silica = target(&[of(14.0, 28.085, 1.0), O], 2.2, 0.85, 10.0, 0.255);
    let nitride = target(&[of(22.0, 47.867, 1.0), of(7.0, 14.007, 1.0)], 5.4, 1.25, 0.5, 0.207);
    let zirconia = target(&[of(40.0, 91.224, 1.0), O], 5.7, 1.0, 10.0, 0.297);
    let copper = target(&[of(29.0, 63.546, 1.0)], 8.96, 0.83, 0.6, 0.36);
    let gold = target(&[of(79.0, 196.97, 1.0)], 19.3, 0.94, 0.5, 0.43);
    let tin = target(&[of(50.0, 118.71, 1.0)], 7.3, 0.77, 1.0, 0.39);
    let titanate =
        target(&[of(56.0, 137.33, 1.0), of(22.0, 47.867, 1.0), of(8.0, 15.999, 3.0)], 6.0, 1.0, 10.0, 0.324);
    // Resins, filled or not, as if all were acrylic glass.
    let resin = target(&[of(6.0, 12.011, 5.0), of(1.0, 1.008, 8.0), O], 1.2, 1.0, 10.0, 0.07);
    let of = |k: usize| match k {
        k if k == Stuff::Silicon as usize => silicon(),
        k if k == Stuff::Channel as usize || k == Stuff::Doped as usize => silicon(),
        k if [Stuff::Oxide, Stuff::GateOxide, Stuff::Face, Stuff::Cells].iter().any(|s| *s as usize == k) => {
            silica
        }
        k if k == Stuff::Plate as usize || k == Stuff::Rod as usize => grained(nitride, 0.10),
        k if k == Stuff::Film as usize => zirconia,
        k if k == Stuff::Tungsten as usize => grained(tungsten(), 0.16),
        k if k == Stuff::Copper as usize || k == Stuff::Wall as usize => grained(copper, 0.12),
        k if k == Stuff::Gold as usize || k == Stuff::Lining as usize => gold,
        k if k == Stuff::Tin as usize || k == Stuff::Solder as usize => tin,
        k if k == Stuff::Ceramic as usize => titanate,
        _ => resin,
    };
    (0..crate::scene::matters().len()).map(of).collect()
}
