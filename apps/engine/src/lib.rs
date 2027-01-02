//! What a page or a window needs to know, in words that JavaScript understands too.
use gnostic_engine::{desk::*, gpu::Band, motion::BENCH, strain::pulled, vec::len};
use gnostic_matter::Material;
use serde_json::{Value, json};

#[cfg(target_arch = "wasm32")]
mod page;
#[cfg(target_arch = "wasm32")]
pub use page::*;

fn digits(x: f64, n: i32) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return if x == 0.0 { 0.0 } else { f64::NAN };
    }
    let k = 10f64.powi(n - 1 - x.abs().log10().floor() as i32);
    (x * k).round() / k
}
/// Everything that may change from one picture to the next.
pub fn status(d: &Desk, probe: Option<Spot>) -> Value {
    let (share, samples, held, exposure) = d.stage();
    let stress = d.strains().filter(|_| d.band == Band::Stress);
    let bodies: Vec<_> = d
        .world
        .bodies
        .iter()
        .zip(&d.now)
        .enumerate()
        .map(|(i, (b, n))| {
            let m = d.motion();
            let (speed, spin) = m.speed(i);
            let blow = d.blows[i].map(|b| {
                let other = if b.bodies[0] == i { b.bodies[1] } else { b.bodies[0] };
                let on = (other != BENCH).then(|| d.world.bodies[other].name.clone());
                json!({ "on": on, "speed": digits(b.speed, 3), "back": digits(b.back, 3) })
            });
            json!({
                "name": b.name, "line": b.line, "material": b.part.material.id,
                "least": n.least, "most": n.most, "mean": n.mean, "liquid": n.liquid, "left": digits(d.left(i), 3), "gives": n.gives.map(|w| digits(w, 3)), "basks": digits(n.basks, 3),
                "at": [b.pose.at[0] * 1e3, b.pose.at[1] * 1e3],
                "fixed": b.fixed, "rests": m.rests(i), "grams": digits(1e3 * b.part.solid.size()[0] * b.part.material.density, 3),
                "tug": digits(m.tugged(i), 3), "speed": digits(len(speed), 3), "spins": digits(len(spin) / std::f64::consts::TAU, 3), "blow": blow,
                "pulled": stress.and_then(|s| s.most(i)).map(|v| digits(v, 3)), "breaks": b.part.material.strained().map(|s| 1e-6 * s.breaks),
            })
        })
        .collect();
    json!({
        "time": d.time, "running": d.running, "speed": d.speed, "pace": d.pace, "done": d.done, "toil": digits(d.toil, 2),
        "share": share, "parts": d.parts(), "samples": samples, "held": held, "exposure": exposure, "boxes": d.boxes(),
        "scale": d.scale, "room": d.world.room, "bench": digits(d.bench, 5), "bodies": bodies,
        "band": match d.band { Band::Light => "light", Band::Heat => "heat", Band::Xray(_) => "xray", Band::Laser => "laser", Band::Air => "air", Band::Stress => "stress" },
        "probe": probe.and_then(|p| at(d, p)),
    })
}
/// What is known about one place on one body or on the bench.
pub fn at(d: &Desk, s: Spot) -> Option<Value> {
    let b = d.world.bodies.get(s.body);
    let m = b.map_or(Material::stone(), |b| b.part.material);
    let t = d.kelvin(s);
    let place = d.find(s);
    let cut = |v: Option<f64>| v.map(|v| digits(v, 3));
    let field = d.motion().field.as_ref();
    let magnet = field.and_then(|f| f.strength(s.body)).map(|(tesla, left)| {
        json!({ "tesla": digits(tesla, 3), "lost": digits(1.0 - left, 2), "ends": m.hard().map(|h| h.curie) })
    });
    let iron = field
        .and_then(|f| f.filled(s.body))
        .map(|share| json!({ "share": digits(share, 2), "ends": m.soft().map(|h| h.curie) }));
    Some(json!({
        "body": b.map(|_| s.body), "line": b.map(|b| b.line), "name": b.map_or("Bench", |b| b.name.as_str()), "material": m.name, "id": m.id, "formula": m.formula, "metal": m.metal,
        "oxide": digits(d.oxide(s), 2), "magnet": magnet, "iron": iron, "tesla": cut(d.tesla(s)),
        "skin": b.filter(|b| !b.part.film).and_then(|b| b.part.skin).map(|m| m.name.clone()),
        "flakes": b.is_some_and(|b| b.part.film),
        "kelvin": t, "phase": phase(m, t, d.world.air), "apparent": d.apparent(s), "glows": digits(d.glows(s, t), 2),
        "conductivity": cut(m.conductivity(t)), "capacity": cut(m.heat_capacity(t)), "resistivity": cut(m.resistivity(t)),
        "density": m.density, "melts": m.melts(), "boils": m.boils(), "hottest": m.hottest(), "known": m.conducts(),
        "swings": digits(d.swings(s), 3),
        "stress": d.strains().filter(|_| d.band == Band::Stress && b.is_some()).and_then(|s| s.here()).map(|t| pulled(&t).map(|v| digits(v, 3))),
        "breaks": m.strained().map(|s| 1e-6 * s.breaks), "clear": m.strained().is_some(),
        "x": place.map(|p| p.0), "y": place.map(|p| p.1), "free": place.is_some_and(|p| p.2),
    }))
}
/// All materials with the papers their numbers come from.
pub fn materials() -> Value {
    Material::all()
        .iter()
        .map(|m| {
            let s = &m.sources;
            json!({
                "id": m.id, "name": m.name, "formula": m.formula, "metal": m.metal, "melts": m.melts(), "known": m.conducts(), "note": m.note,
                "sources": { "optics": s.optics, "heat": s.heat, "conductivity": s.conductivity, "resistivity": s.resistivity, "xray": s.xray, "stiffness": s.stiffness, "melt": s.melt,
                    "oxide": m.oxide().map_or(&[][..], |o| &o.sources), "magnetism": m.magnetism(),
                    "ringing": m.ringing().map_or(&[][..], |l| &l.sources),
                    "stress": m.strained().map_or(&[][..], |s| &s.sources) },
            })
        })
        .collect()
}
