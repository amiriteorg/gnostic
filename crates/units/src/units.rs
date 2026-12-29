//! Quantities with a dimension *and* a kind. Dimension alone cannot tell an absolute temperature from a
//! difference, or a vacuum wavelength from the wavelength inside glass, so a unit that leaves this open is refused.
use serde::{Deserialize, Serialize};
use std::fmt;

/// Exponents of metre, kilogram, second, ampere, kelvin, mole, candela.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dimension(pub [i8; 7]);

impl Dimension {
    pub const NONE: Self = Self([0; 7]);
    pub const LENGTH: Self = Self([1, 0, 0, 0, 0, 0, 0]);
    pub const TIME: Self = Self([0, 0, 1, 0, 0, 0, 0]);
    pub const TEMPERATURE: Self = Self([0, 0, 0, 0, 1, 0, 0]);
    pub const PER_TIME: Self = Self([0, 0, -1, 0, 0, 0, 0]);
    pub const PER_LENGTH: Self = Self([-1, 0, 0, 0, 0, 0, 0]);
}

macro_rules! kinds {
    ($($kind:ident $unit:literal [$($d:literal),*];)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum Kind { $($kind),* }
        impl Kind {
            pub const ALL: &[Kind] = &[$(Kind::$kind),*];
            pub const fn dimension(self) -> Dimension {
                match self { $(Kind::$kind => Dimension([$($d),*])),* }
            }
            pub const fn si_unit(self) -> &'static str {
                match self { $(Kind::$kind => $unit),* }
            }
        }
    };
}
// Exponents of m, kg, s, A, K, mol, cd.
kinds! {
    Length "m" [1, 0, 0, 0, 0, 0, 0];
    VacuumWavelength "m" [1, 0, 0, 0, 0, 0, 0];
    MediumWavelength "m" [1, 0, 0, 0, 0, 0, 0];
    Area "m2" [2, 0, 0, 0, 0, 0, 0];
    Duration "s" [0, 0, 1, 0, 0, 0, 0];
    Frequency "Hz" [0, 0, -1, 0, 0, 0, 0];
    AngularFrequency "rad/s" [0, 0, -1, 0, 0, 0, 0];
    AbsoluteTemperature "K" [0, 0, 0, 0, 1, 0, 0];
    TemperatureDifference "K" [0, 0, 0, 0, 1, 0, 0];
    TemperatureCoefficient "1/K" [0, 0, 0, 0, -1, 0, 0];
    SpatialFrequency "1/m" [-1, 0, 0, 0, 0, 0, 0];
    Angle "rad" [0, 0, 0, 0, 0, 0, 0];
    Ratio "1" [0, 0, 0, 0, 0, 0, 0];
    Voltage "V" [2, 1, -3, -1, 0, 0, 0];
    Current "A" [0, 0, 0, 1, 0, 0, 0];
    Charge "C" [0, 0, 1, 1, 0, 0, 0];
    Resistance "ohm" [2, 1, -3, -2, 0, 0, 0];
    Capacitance "F" [-2, -1, 4, 2, 0, 0, 0];
    Inductance "H" [2, 1, -2, -2, 0, 0, 0];
    Conductivity "S/m" [-3, -1, 3, 2, 0, 0, 0];
    Energy "J" [2, 1, -2, 0, 0, 0, 0];
    Power "W" [2, 1, -3, 0, 0, 0, 0];
    HeatCapacity "J/K" [2, 1, -2, 0, -1, 0, 0];
    ThermalConductance "W/K" [2, 1, -3, 0, -1, 0, 0];
    ThermalConductivity "W/(m K)" [1, 1, -3, 0, -1, 0, 0];
    HeatTransferCoefficient "W/(m2 K)" [0, 1, -3, 0, -1, 0, 0];
}

/// Parameter names end in their unit, as `h_W_m2K` does. A name whose ending is not listed here is refused.
const SUFFIXES: &[(&str, Kind)] = &[
    ("W_m2K", Kind::HeatTransferCoefficient),
    ("W_mK", Kind::ThermalConductivity),
    ("W_K", Kind::ThermalConductance),
    ("J_K", Kind::HeatCapacity),
    ("S_m", Kind::Conductivity),
    ("per_K", Kind::TemperatureCoefficient),
    ("ohm", Kind::Resistance),
    ("ratio", Kind::Ratio),
    ("n", Kind::Ratio),
    ("Hz", Kind::Frequency),
    ("m2", Kind::Area),
    ("m", Kind::Length),
    ("s", Kind::Duration),
    ("K", Kind::AbsoluteTemperature),
    ("V", Kind::Voltage),
    ("A", Kind::Current),
    ("C", Kind::Charge),
    ("F", Kind::Capacitance),
    ("H", Kind::Inductance),
    ("J", Kind::Energy),
    ("W", Kind::Power),
];

/// The kind a parameter name declares through its ending.
pub fn kind_of_name(name: &str) -> Result<Kind, UnitError> {
    // In `h_W_m2` the word before `m2` is a unit too. That is a compound this table does not know, not an area.
    let plain = |rest: &str| {
        let word = rest.strip_suffix('_').and_then(|r| r.rsplit('_').next());
        word.is_some_and(|w| !w.is_empty() && !SUFFIXES.iter().any(|(s, _)| *s == w))
    };
    SUFFIXES
        .iter()
        .find(|(s, _)| name.strip_suffix(s).is_some_and(plain))
        .map(|(_, k)| *k)
        .ok_or_else(|| UnitError::UnknownUnit(name.into()))
}

/// Unknown is a statement, never a zero.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Uncertainty {
    Unknown,
    /// Declared by the experiment, not measured.
    Declared,
    /// One standard uncertainty, SI units.
    Standard(f64),
}

/// SI value with its kind. Written with its SI unit; reading back checks the unit against the kind.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Written", into = "Written")]
pub struct Quantity {
    pub si: f64,
    pub kind: Kind,
    pub uncertainty: Uncertainty,
}

#[derive(Serialize, Deserialize)]
struct Written {
    value: f64,
    unit: String,
    kind: Kind,
    uncertainty: Uncertainty,
}
impl From<Quantity> for Written {
    fn from(q: Quantity) -> Self {
        Self { value: q.si, unit: q.kind.si_unit().into(), kind: q.kind, uncertainty: q.uncertainty }
    }
}
impl TryFrom<Written> for Quantity {
    type Error = UnitError;
    fn try_from(w: Written) -> Result<Self, UnitError> {
        if w.unit != w.kind.si_unit() {
            return Err(UnitError::WrongDimension { unit: w.unit, kind: w.kind });
        }
        Self { si: w.value, kind: w.kind, uncertainty: w.uncertainty }.checked()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum UnitError {
    Malformed(String),
    UnknownUnit(String),
    Ambiguous { unit: String, choices: [Kind; 2] },
    WrongDimension { unit: String, kind: Kind },
    Incompatible { op: &'static str, a: Kind, b: Kind },
    NotFinite,
    BelowAbsoluteZero,
}

impl fmt::Display for UnitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(s) => write!(f, "cannot read '{s}' as a number and a unit"),
            Self::UnknownUnit(u) => write!(f, "unknown unit '{u}'"),
            Self::Ambiguous { unit, choices: [a, b] } => {
                write!(f, "'{unit}' could mean {a:?} or {b:?}; say which")
            }
            Self::WrongDimension { unit, kind } => write!(f, "'{unit}' does not measure {kind:?}"),
            Self::Incompatible { op, a, b } => write!(f, "cannot {op} {a:?} and {b:?}"),
            Self::NotFinite => write!(f, "value is not finite"),
            Self::BelowAbsoluteZero => write!(f, "temperature is below absolute zero"),
        }
    }
}
impl std::error::Error for UnitError {}

/// (symbol, dimension, power of ten to SI, offset, unambiguous kind)
type Unit = (&'static str, Dimension, i32, f64, Result<Kind, [Kind; 2]>);
const TEMP: [Kind; 2] = [Kind::AbsoluteTemperature, Kind::TemperatureDifference];
const UNITS: &[Unit] = &[
    ("km", Dimension::LENGTH, 3, 0.0, Ok(Kind::Length)),
    ("m", Dimension::LENGTH, 0, 0.0, Ok(Kind::Length)),
    ("mm", Dimension::LENGTH, -3, 0.0, Ok(Kind::Length)),
    ("um", Dimension::LENGTH, -6, 0.0, Ok(Kind::Length)),
    ("nm", Dimension::LENGTH, -9, 0.0, Ok(Kind::Length)),
    ("angstrom", Dimension::LENGTH, -10, 0.0, Ok(Kind::Length)),
    ("pm", Dimension::LENGTH, -12, 0.0, Ok(Kind::Length)),
    ("s", Dimension::TIME, 0, 0.0, Ok(Kind::Duration)),
    ("ms", Dimension::TIME, -3, 0.0, Ok(Kind::Duration)),
    ("fs", Dimension::TIME, -15, 0.0, Ok(Kind::Duration)),
    ("Hz", Dimension::PER_TIME, 0, 0.0, Ok(Kind::Frequency)),
    ("rad/s", Dimension::PER_TIME, 0, 0.0, Ok(Kind::AngularFrequency)),
    ("1/s", Dimension::PER_TIME, 0, 0.0, Err([Kind::Frequency, Kind::AngularFrequency])),
    ("K", Dimension::TEMPERATURE, 0, 0.0, Err(TEMP)),
    ("degC", Dimension::TEMPERATURE, 0, 273.15, Err(TEMP)),
    ("1/m", Dimension::PER_LENGTH, 0, 0.0, Ok(Kind::SpatialFrequency)),
    ("ns", Dimension::TIME, -9, 0.0, Ok(Kind::Duration)),
    ("ps", Dimension::TIME, -12, 0.0, Ok(Kind::Duration)),
    ("V", Kind::Voltage.dimension(), 0, 0.0, Ok(Kind::Voltage)),
    ("mV", Kind::Voltage.dimension(), -3, 0.0, Ok(Kind::Voltage)),
    ("A", Kind::Current.dimension(), 0, 0.0, Ok(Kind::Current)),
    ("mA", Kind::Current.dimension(), -3, 0.0, Ok(Kind::Current)),
    ("ohm", Kind::Resistance.dimension(), 0, 0.0, Ok(Kind::Resistance)),
    ("fF", Kind::Capacitance.dimension(), -15, 0.0, Ok(Kind::Capacitance)),
    ("F", Kind::Capacitance.dimension(), 0, 0.0, Ok(Kind::Capacitance)),
    ("H", Kind::Inductance.dimension(), 0, 0.0, Ok(Kind::Inductance)),
    ("J", Kind::Energy.dimension(), 0, 0.0, Ok(Kind::Energy)),
    ("W", Kind::Power.dimension(), 0, 0.0, Ok(Kind::Power)),
    ("rad", Dimension::NONE, 0, 0.0, Ok(Kind::Angle)),
    ("1", Dimension::NONE, 0, 0.0, Ok(Kind::Ratio)),
];

/// Multiply by 10^p. Powers up to 10^22 are exact, so dividing for a negative power rounds only once.
fn shift(v: f64, p: i32) -> f64 {
    let ten = 10f64.powi(p.abs());
    if p < 0 { v / ten } else { v * ten }
}

fn unit(symbol: &str) -> Result<&'static Unit, UnitError> {
    let s = match symbol {
        "\u{c5}" | "\u{212b}" | "A\u{30a}" => "angstrom",
        "\u{b5}m" | "\u{3bc}m" => "um",
        "\u{b0}C" => "degC",
        s => s,
    };
    UNITS.iter().find(|u| u.0 == s).ok_or_else(|| UnitError::UnknownUnit(symbol.into()))
}

/// Cycles and radians share a dimension, so the unit name has to settle which rate is meant.
fn rate_mismatch(unit: &str, kind: Kind) -> bool {
    matches!((unit, kind), ("Hz", Kind::AngularFrequency) | ("rad/s", Kind::Frequency))
}

impl Quantity {
    /// An SI value declared by the experiment.
    pub const fn declared(si: f64, kind: Kind) -> Self {
        Self { si, kind, uncertainty: Uncertainty::Declared }
    }
    /// A result whose input uncertainty has not been propagated.
    pub const fn computed(si: f64, kind: Kind) -> Self {
        Self { si, kind, uncertainty: Uncertainty::Unknown }
    }

    /// Reads "0.182 nm". Fails where the unit leaves the kind open, as "300 K" does.
    pub fn parse(text: &str) -> Result<Self, UnitError> {
        let (_, sym) = split(text)?;
        match unit(sym)?.4 {
            Ok(kind) => Self::parse_as(text, kind),
            Err(choices) => Err(UnitError::Ambiguous { unit: sym.into(), choices }),
        }
    }

    pub fn parse_as(text: &str, kind: Kind) -> Result<Self, UnitError> {
        let (value, sym) = split(text)?;
        let &(name, dim, power, offset, _) = unit(sym)?;
        if dim != kind.dimension() || rate_mismatch(name, kind) {
            return Err(UnitError::WrongDimension { unit: sym.into(), kind });
        }
        let si = shift(value, power) + if kind == Kind::AbsoluteTemperature { offset } else { 0.0 };
        Self::declared(si, kind).checked()
    }

    pub fn checked(self) -> Result<Self, UnitError> {
        if !self.si.is_finite() {
            return Err(UnitError::NotFinite);
        }
        if self.kind == Kind::AbsoluteTemperature && self.si < 0.0 {
            return Err(UnitError::BelowAbsoluteZero);
        }
        Ok(self)
    }

    /// Value in a named unit.
    pub fn in_unit(&self, symbol: &str) -> Result<f64, UnitError> {
        let &(name, dim, power, offset, _) = unit(symbol)?;
        if dim != self.kind.dimension() || rate_mismatch(name, self.kind) {
            return Err(UnitError::WrongDimension { unit: symbol.into(), kind: self.kind });
        }
        Ok(shift(self.si - if self.kind == Kind::AbsoluteTemperature { offset } else { 0.0 }, -power))
    }

    pub fn try_add(self, b: Self) -> Result<Self, UnitError> {
        use Kind::*;
        let kind = match (self.kind, b.kind) {
            (AbsoluteTemperature, TemperatureDifference) | (TemperatureDifference, AbsoluteTemperature) => {
                AbsoluteTemperature
            }
            (a, c) if a == c && a != AbsoluteTemperature => a,
            (a, c) => return Err(UnitError::Incompatible { op: "add", a, b: c }),
        };
        Self { si: self.si + b.si, kind, uncertainty: combine(self.uncertainty, b.uncertainty) }.checked()
    }

    pub fn try_sub(self, b: Self) -> Result<Self, UnitError> {
        use Kind::*;
        let kind = match (self.kind, b.kind) {
            (AbsoluteTemperature, AbsoluteTemperature) => TemperatureDifference,
            (AbsoluteTemperature, TemperatureDifference) => AbsoluteTemperature,
            (a, c) if a == c => a,
            (a, c) => return Err(UnitError::Incompatible { op: "subtract", a, b: c }),
        };
        Self { si: self.si - b.si, kind, uncertainty: combine(self.uncertainty, b.uncertainty) }.checked()
    }
}

fn combine(a: Uncertainty, b: Uncertainty) -> Uncertainty {
    use Uncertainty::*;
    match (a, b) {
        (Unknown, _) | (_, Unknown) => Unknown,
        (Declared, Declared) => Declared,
        (Standard(x), Standard(y)) => Standard(x.hypot(y)),
        (Standard(x), Declared) | (Declared, Standard(x)) => Standard(x),
    }
}

fn split(text: &str) -> Result<(f64, &str), UnitError> {
    let bad = || UnitError::Malformed(text.into());
    let (n, u) = text.trim().split_once(char::is_whitespace).ok_or_else(bad)?;
    let v: f64 = n.replace(',', "").parse().map_err(|_| bad())?;
    if v.is_finite() { Ok((v, u.trim())) } else { Err(UnitError::NotFinite) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angstrom_nanometre_and_metre_round_trip() {
        for (text, si) in
            [("1.82 \u{c5}", 0.182e-9), ("0.182 nm", 0.182e-9), ("550 nm", 550e-9), ("0.5 m", 0.5)]
        {
            let q = Quantity::parse(text).unwrap();
            assert!((q.si / si - 1.0).abs() < 4e-16, "{text} read as {:e}", q.si);
            for u in ["\u{c5}", "nm", "m"] {
                let back = Quantity::parse(&format!("{} {u}", q.in_unit(u).unwrap())).unwrap();
                assert!((back.si / si - 1.0).abs() < 1e-15, "{text} through {u} gave {:e}", back.si);
            }
        }
        assert_eq!(Quantity::parse("550 nm").unwrap().si, 550e-9);
    }
    #[test]
    fn wrong_dimensions_are_refused() {
        assert!(matches!(
            Quantity::parse_as("3 s", Kind::Length),
            Err(UnitError::WrongDimension { kind: Kind::Length, .. })
        ));
        assert!(Quantity::parse("5 mm").unwrap().in_unit("K").is_err());
        let (l, t) = (Quantity::parse("1 m").unwrap(), Quantity::parse("1 s").unwrap());
        assert!(matches!(l.try_add(t), Err(UnitError::Incompatible { op: "add", .. })));
        assert!(matches!(Quantity::parse("5 parsnips"), Err(UnitError::UnknownUnit(_))));
        for junk in ["5", "nm", "", "five nm", "inf m", "nan m"] {
            assert!(Quantity::parse(junk).is_err(), "{junk:?} was accepted");
        }
    }
    #[test]
    fn absolute_temperature_is_not_a_difference() {
        assert!(matches!(Quantity::parse("300 K"), Err(UnitError::Ambiguous { .. })));
        let room = Quantity::parse_as("20 \u{b0}C", Kind::AbsoluteTemperature).unwrap();
        let rise = Quantity::parse_as("20 \u{b0}C", Kind::TemperatureDifference).unwrap();
        assert_eq!((room.si, rise.si), (293.15, 20.0));
        assert!(room.try_add(room).is_err(), "two absolute temperatures have no sum");
        assert!(rise.try_sub(room).is_err());
        assert_eq!(room.try_add(rise).unwrap().kind, Kind::AbsoluteTemperature);
        assert_eq!(room.try_sub(room).unwrap(), Quantity::declared(0.0, Kind::TemperatureDifference));
        assert_eq!(Quantity::parse_as("-1 K", Kind::AbsoluteTemperature), Err(UnitError::BelowAbsoluteZero));
        assert!(Quantity::parse_as("-1 K", Kind::TemperatureDifference).is_ok());
    }
    #[test]
    fn wavelengths_and_frequencies_keep_their_kind() {
        let vac = Quantity::parse_as("550 nm", Kind::VacuumWavelength).unwrap();
        let med = Quantity::parse_as("366 nm", Kind::MediumWavelength).unwrap();
        assert!(vac.try_sub(med).is_err());
        assert!(matches!(Quantity::parse("5 1/s"), Err(UnitError::Ambiguous { .. })));
        assert!(Quantity::parse_as("5 Hz", Kind::AngularFrequency).is_err());
        assert!(Quantity::parse("5 Hz").unwrap().in_unit("rad/s").is_err());
    }
    #[test]
    fn json_carries_and_checks_the_unit() {
        let q = Quantity::declared(550e-9, Kind::VacuumWavelength);
        let text = serde_json::to_string(&q).unwrap();
        assert_eq!(serde_json::from_str::<Quantity>(&text).unwrap(), q);
        assert!(serde_json::from_str::<Quantity>(&text.replace("\"m\"", "\"nm\"")).is_err());
        let cold = r#"{"value":-3.0,"unit":"K","kind":"absolute_temperature","uncertainty":"unknown"}"#;
        assert!(serde_json::from_str::<Quantity>(cold).is_err());
    }
    #[test]
    fn electrical_and_thermal_dimensions_agree_with_each_other() {
        let d = |k: Kind| k.dimension().0;
        let times = |a: [i8; 7], b: [i8; 7]| std::array::from_fn::<i8, 7, _>(|i| a[i] + b[i]);
        use Kind::*;
        for (a, b, c) in [
            (Voltage, Current, Power),
            (Current, Resistance, Voltage),
            (Power, Duration, Energy),
            (Voltage, Charge, Energy),
            (Capacitance, Voltage, Charge),
            (Resistance, Capacitance, Duration),
            (Inductance, Current, Charge),
            (HeatTransferCoefficient, Area, ThermalConductance),
            (ThermalConductance, TemperatureDifference, Power),
            (HeatCapacity, TemperatureDifference, Energy),
            (ThermalConductivity, Length, ThermalConductance),
        ] {
            // L times I is volt seconds, not charge. It is here to show that the check can fail.
            assert_eq!(times(d(a), d(b)) == d(c), (a, b) != (Inductance, Current), "{a:?} x {b:?} = {c:?}");
        }
    }
    #[test]
    fn parameter_names_carry_their_unit() {
        for (name, kind) in [
            ("h_W_m2K", Kind::HeatTransferCoefficient),
            ("series_ohm", Kind::Resistance),
            ("cell_F", Kind::Capacitance),
            ("ambient_K", Kind::AbsoluteTemperature),
            ("copper_S_m", Kind::Conductivity),
            ("tcr_per_K", Kind::TemperatureCoefficient),
            ("columns_n", Kind::Ratio),
        ] {
            assert_eq!(kind_of_name(name), Ok(kind), "{name}");
        }
        for name in ["h", "h_W_m2", "m2K", "_V", "length_furlong", "V"] {
            assert!(kind_of_name(name).is_err(), "{name} was accepted");
        }
    }
    #[test]
    fn unknown_uncertainty_spreads() {
        let known =
            Quantity { uncertainty: Uncertainty::Standard(3.0), ..Quantity::declared(1.0, Kind::Length) };
        let other = Quantity { uncertainty: Uncertainty::Standard(4.0), ..known };
        assert_eq!(known.try_add(other).unwrap().uncertainty, Uncertainty::Standard(5.0));
        let unknown = Quantity::computed(1.0, Kind::Length);
        assert_eq!(known.try_add(unknown).unwrap().uncertainty, Uncertainty::Unknown);
    }
}
