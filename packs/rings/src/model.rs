use crate::film::Film;
use gnostic_store::{Diagnostic, Model};
use gnostic_world::{
    Evidence, FrameId, FramePoint, FrameTree, Kind, Probe, Quantity, Snapshot, Support, TimeModel,
    TimeWindow, Transform, show,
};
use serde::{Deserialize, Serialize};

pub const LAB: FrameId = FrameId(0);
pub const PLATE: FrameId = FrameId(1);
pub const LENS: FrameId = FrameId(2);

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RingsState {
    pub wavelength: Quantity,
    pub n_gap: Quantity,
    pub n_glass: Quantity,
    pub sphere_radius: Quantity,
    pub clear_radius: Quantity,
    pub lift: Quantity,
}

impl Default for RingsState {
    /// The reference case.
    fn default() -> Self {
        Self {
            wavelength: Quantity::declared(550e-9, Kind::VacuumWavelength),
            n_gap: Quantity::declared(1.0, Kind::Ratio),
            n_glass: Quantity::declared(1.5, Kind::Ratio),
            sphere_radius: Quantity::declared(0.5, Kind::Length),
            clear_radius: Quantity::declared(5e-3, Kind::Length),
            lift: Quantity::declared(0.0, Kind::Length),
        }
    }
}

impl RingsState {
    pub fn film(&self) -> Film {
        Film {
            wavelength: self.wavelength.si,
            n_gap: self.n_gap.si,
            n_glass: self.n_glass.si,
            sphere: self.sphere_radius.si,
            clear: self.clear_radius.si,
            lift: self.lift.si,
        }
    }
    /// The bodies: the plate stays with the lab, the lens rises with the lift.
    pub fn frames(&self) -> FrameTree {
        let (mut t, lab) = FrameTree::root("lab");
        for (name, z) in [("plate", 0.0), ("lens", self.lift.si)] {
            t.add(name, lab, Transform::at([0.0, 0.0, z], 1.0)).expect("a validated lift is finite");
        }
        t
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Observable {
    Gap,
    ReflectedFraction,
    /// Squared field amplitude relative to the light coming down.
    FieldIntensity,
    /// Radius of a dark ring. A ring is a place in the pattern, not a piece of glass.
    DarkRadius {
        order: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Lift(Quantity),
    Wavelength(Quantity),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rings;

impl Model for Rings {
    type State = RingsState;
    type Observable = Observable;
    type Action = Action;
    const NAME: &'static str = "rings";
    const REVISION: u32 = 1;
    const TIME: TimeModel = TimeModel::Static;

    fn validate(s: &RingsState) -> Vec<Diagnostic> {
        let inputs = [
            ("wavelength", s.wavelength, Kind::VacuumWavelength),
            ("gap index", s.n_gap, Kind::Ratio),
            ("glass index", s.n_glass, Kind::Ratio),
            ("sphere radius", s.sphere_radius, Kind::Length),
            ("clear radius", s.clear_radius, Kind::Length),
            ("lift", s.lift, Kind::Length),
        ];
        let mut out: Vec<_> = inputs
            .into_iter()
            .filter(|(_, q, kind)| q.kind != *kind || !q.si.is_finite())
            .map(|(name, q, kind)| Diagnostic::new(name, format!("expected a finite {kind:?}, got {q:?}")))
            .collect();
        let f = s.film();
        let mut need = |ok: bool, field, reason: &str| {
            if !ok {
                out.push(Diagnostic::new(field, reason));
            }
        };
        need((380e-9..=750e-9).contains(&f.wavelength), "wavelength", "must be visible, 380 to 750 nm");
        need((1.0..=2.5).contains(&f.n_gap), "gap index", "must be between 1 and 2.5");
        need((1.0..=2.5).contains(&f.n_glass), "glass index", "must be between 1 and 2.5");
        need(f.sphere > 0.0 && f.sphere <= 1e3, "sphere radius", "must be positive, up to 1 km");
        need(
            f.clear > 0.0 && f.clear <= 0.05 * f.sphere,
            "clear radius",
            "must be positive and at most a twentieth of the sphere radius, where the surfaces stay nearly parallel",
        );
        need(f.lift >= 0.0, "lift", "cannot be negative: the lens would pass through the plate");
        need(f.lift <= 10e-6, "lift", "cannot exceed 10 \u{b5}m, because coherence is not modelled");
        out
    }

    fn sample(
        run: &Snapshot<RingsState>,
        support: Support,
        observable: &Observable,
    ) -> Result<Probe<Observable>, Diagnostic> {
        let film = run.state.film();
        let at = |p: FramePoint| {
            let [x, y, z] = run
                .state
                .frames()
                .convert(p, PLATE)
                .map_err(|e| Diagnostic::new("support", e.to_string()))?;
            let r = x.hypot(y);
            // Hold the edge itself inside despite rounding in x and y.
            if r.is_nan() || r > film.clear * (1.0 + 1e-12) {
                let edge = show::length(film.clear, 4);
                return Err(Diagnostic::new("support", format!("outside the {edge} clear radius")));
            }
            Ok((x, y, z, r))
        };
        let mismatch =
            || Diagnostic::new("support", format!("{observable:?} cannot be read over {support:?}"));
        let mut validity = String::from("Ideal model. See the assumptions.");
        let (value, method, error) = match (*observable, support) {
            (Observable::Gap, Support::Point(p)) => {
                let q = Quantity::computed(film.gap(at(p)?.3), Kind::Length);
                (Some(q), "Height of the sphere above the plate, exact geometry", 1e-18)
            }
            (Observable::ReflectedFraction, Support::Point(p)) => {
                let q = Quantity::computed(film.reflected(at(p)?.3), Kind::Ratio);
                (Some(q), "All reflections between two surfaces, closed form", 1e-10)
            }
            (Observable::ReflectedFraction, Support::Square { at: p, width }) => {
                if !(width.is_finite() && width >= 0.0) {
                    return Err(mismatch());
                }
                let (x, y, ..) = at(p)?;
                let q = Quantity::computed(film.reflected_over(x, y, width), Kind::Ratio);
                (Some(q), "Closed form averaged over the square, term by term", film.over_error(width))
            }
            (Observable::FieldIntensity, Support::Point(p)) => {
                let (_, _, z, r) = at(p)?;
                let q = Quantity::computed(film.intensity(r, z), Kind::Ratio);
                (Some(q), "Standing wave between parallel surfaces, closed form", 1e-10)
            }
            (Observable::DarkRadius { order }, Support::Specimen) => {
                let r = film.dark_radius(order);
                if r.is_none() {
                    validity = if film.order(film.lift) > order as f64 {
                        format!("Order {order} is absent: the gap is already wider than that everywhere.")
                    } else {
                        format!("Order {order} lies outside the clear radius.")
                    };
                }
                let q = r.map(|r| Quantity::computed(r, Kind::Length));
                (q, "Radius where a whole number of half waves fits in the gap", 1e-15)
            }
            _ => return Err(mismatch()),
        };
        Ok(Probe {
            run: run.run,
            observable: *observable,
            value,
            support,
            time: TimeWindow::NoClock,
            evidence: Evidence::Derived,
            method: method.into(),
            numerical_error: Some(error),
            validity,
        })
    }

    fn intervene(state: &RingsState, action: Action) -> Result<RingsState, Diagnostic> {
        let next = match action {
            Action::Lift(lift) => RingsState { lift, ..*state },
            Action::Wavelength(wavelength) => RingsState { wavelength, ..*state },
        };
        Self::validate(&next).into_iter().next().map_or(Ok(next), Err)
    }
}
