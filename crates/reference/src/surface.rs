//! What a place on a surface looks like, once grain, cloth, plating and films are taken into account. For the eye only.
use crate::{
    Kind, Matter, Pattern, Ray, Rgb, Scene, Solid,
    matter::{fresnel_clear, fresnel_metal, kept_inside, unit},
    relief::{STEEP, askew, cloth, flake, grain, mesh, noise},
    solid::Hit,
};
use gnostic_frames::{Vec3, add, dot, scale, sub};

/// Way there and back through a film, in thicknesses: straight up to the eye and down under a lamp at 45 degrees.
pub const THERE_AND_BACK: f64 = 2.1;
/// Beyond this much absorption a film is as dark as one without end.
const OPAQUE: f64 = 20.0;
/// Under a film, what is neither paint nor metal.
const DEEP: Rgb = [0.045, 0.05, 0.04];
pub const RESIN: Rgb = [0.32, 0.225, 0.095];
/// Resin between the filaments of a yarn, darker for the many faces around it.
pub const PACKED: Rgb = [0.19, 0.145, 0.07];
/// Filaments cut across glow with the light they lead up from below. Those that lie in the cut let the eye through to
/// the resin.
pub const LYING: Rgb = [0.42, 0.355, 0.215];
pub const STANDING: Rgb = [0.60, 0.56, 0.45];
/// A level face of laminate, over glass and over a gap of the cloth.
pub const OVER_GLASS: Rgb = [0.386, 0.340, 0.140];
pub const OVER_GAP: Rgb = [0.299, 0.256, 0.101];
/// Light that enters a laminate wanders before it leaves. What gets under copper is lost, and this is the share of red, green
/// and blue where copper lies all around: `bench/E05/look/laminate.py`.
const UNDER_COPPER: Rgb = [0.958, 0.929, 0.618];
/// The colour below the skin of a laminate with this share of copper around it. What leaves it shrinks, and that is more than
/// the colour itself, because light bounces between the two.
pub fn darkened(c: Rgb, kept: f64, around: f64) -> Rgb {
    [0, 1, 2].map(|k| {
        let out = c[k] / (1.0 - c[k] * kept) * (1.0 - UNDER_COPPER[k] * around);
        out / (1.0 + out * kept)
    })
}
/// The line where plating grew on foil, etched a little deeper than either.
pub const SEAM: Rgb = [0.10, 0.045, 0.025];

const BARED: f64 = 5e-8;

/// How far a line on a cut strays, in waves of 31 and of 5.2 µm. Across, a drilled wall is rough; up, the side of a foil that was
/// bonded is; what was etched, printed or soldered is smoother.
const WALL: [f64; 2] = [7e-6, 2e-6];
const TEETH: [f64; 2] = [1.5e-6, 3e-6];
const PLAIN: [f64; 2] = [1.5e-6, 0.7e-6];
const WAVES: [f64; 2] = [31e-6, 5.2e-6];

/// What polishing leaves of the bumps and patches a material has inside.
const POLISHED: f64 = 0.3;
/// Glass balls in a moulding compound: spacing of each size and the colour of the clear ones. They are cut through at
/// any height, so all smaller circles are there too.
pub const BALLS: [f64; 5] = [64e-6, 41e-6, 26e-6, 16e-6, 9.5e-6];
pub const BALL: Rgb = [0.062, 0.063, 0.066];
/// Share of its cells' area that one size of balls covers.
const COVERS: f64 = 0.096;
/// Dark grains in solder: their spacing, how large a crowd of them is, and their colour.
pub const DOTS: f64 = 3.6e-6;
pub const CROWD: f64 = 75e-6;
pub const DOT: Rgb = [0.055, 0.055, 0.06];
/// The compound of tin and copper that grows where solder wets copper: mean thickness and colour.
pub const COMPOUND: f64 = 3e-6;
pub const GREY: Rgb = [0.40, 0.40, 0.43];

pub struct Face {
    pub matter: Matter,
    pub normal: Vec3,
}
fn mix(a: Rgb, b: Rgb, w: f64) -> Rgb {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * w)
}
fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// How much of a detail of this size is left where a pixel covers `spread`: all of it above three pixels, nothing below
/// one. What is lost goes into the roughness.
pub(crate) fn left(size: f64, spread: f64) -> f64 {
    if spread <= 0.0 { 1.0 } else { smooth((size / spread - 1.0) / 2.0) }
}
/// Slope of a film on which dust still lies: steeper than between tracks, and gentler than right beside copper.
const STEEPEST: f64 = 0.06;
impl Scene {
    /// `spread` is the width of a pixel here, in metres.
    pub fn face(&self, h: &Hit, at: Vec3, along: Vec3, spread: f64) -> Face {
        let mut solid = &self.solids[h.solid as usize];
        // A cut that runs along a solid's lower face takes away what lay on it and leaves the face.
        let bared = h.cut && h.normal[2] < -0.9 && (at[2] - solid.centre[2] + solid.half[2]).abs() < BARED;
        let mut k = if h.cut && !bared { solid.matter } else { solid.skin.unwrap_or(solid.matter) };
        let bare = |k: u32, n: Vec3| Face { matter: self.matters[k as usize].clone(), normal: n };
        if let Matter::Glass { .. } = self.matters[k as usize] {
            return bare(k, h.normal);
        }
        let layered = matches!(self.matters[k as usize], Matter::Layered { .. });
        if h.cell.is_some() && !layered
            || self.grains.is_empty() && !matches!(self.matters[k as usize], Matter::Film { .. })
        {
            return bare(k, facing(h.shade, h.normal, along));
        }
        let near = WAVES.map(|x| left(x, spread));
        let drawn = |k: u32| self.grains.get(k as usize).map_or(Pattern::None, |g| g.pattern);
        let own = drawn(k);
        if h.cut && own != Pattern::None && near[0] > 0.0 {
            // Two materials never meet in a perfect line. Look a little beside this place, along the cut.
            let rough = matches!(own, Pattern::Laminate | Pattern::Copper);
            let drilled = own == Pattern::Laminate || own == Pattern::Copper && solid.seam > 0.0;
            let stray = [(drilled, WALL, 41), (rough, TEETH, 43)].map(|(yes, far, salt)| {
                let far = if yes { far } else { PLAIN };
                [0, 1]
                    .map(|i| near[i] * far[i] * noise(at.map(|x| x / WAVES[i]), salt + i as u32).0)
                    .iter()
                    .sum()
            });
            let off = [stray[0], stray[0], stray[1]];
            let off = sub(off, scale(h.normal, dot(off, h.normal)));
            const LIFT: f64 = 1e-6;
            let ray = Ray { from: add(at, add(off, scale(h.normal, LIFT))), along: scale(h.normal, -1.0) };
            // Copper is this rough towards the laminate only, and the laminate not where the edge of a foil was etched.
            let fits = |o: &Solid| match (own, drawn(o.matter)) {
                (Pattern::Copper, other) => matches!(other, Pattern::Laminate | Pattern::Copper),
                (Pattern::Laminate, Pattern::Copper) => {
                    o.seam > 0.0 || (at[2] - o.centre[2]).abs() > o.half[2]
                }
                _ => true,
            };
            if let Some(o) = self
                .hit_without(&ray, 0.0, 2.0 * LIFT, None)
                .filter(|o| o.cut && o.cell.is_none() && fits(&self.solids[o.solid as usize]))
            {
                solid = &self.solids[o.solid as usize];
                k = solid.matter;
            }
        }
        let (mut matter, normal) = self.finish(k, solid, at, h.shade, h.cut, spread);
        let normal = facing(normal, h.normal, along);
        if let Matter::Film { absorb, index, rough, deep, own } = matter {
            // Into the film, and straight on to whatever lies under it.
            let c = -dot(along, normal);
            let (_, t) = fresnel_clear(c, index);
            let ray =
                Ray { from: at, along: unit(add(scale(along, 1.0 / index), scale(normal, c / index - t))) };
            let sink = -dot(ray.along, h.normal);
            let mask = self.solids[h.solid as usize].matter;
            let under = self.hit_without(&ray, 1e-9, deep / sink.max(0.2), Some(mask));
            // Where nothing lies within its depth, as on its cut edge, only its own pigment is seen.
            let (colour, veil) = under.map_or((own, [0.0; 3]), |u| {
                let s = &self.solids[u.solid as usize];
                let (m, _) = self.finish(s.matter, s, ray.at(u.t), u.shade, u.cut, spread);
                let (below, veil) = (body(&m), absorb.map(|a| (a * u.t * sink).min(OPAQUE)));
                // The film will dim all of it. What the pigment adds on the way is enlarged by as much.
                ([0, 1, 2].map(|k| below[k] + own[k] * ((THERE_AND_BACK * veil[k]).exp() - 1.0)), veil)
            });
            matter = Matter::Coated { colour, index, rough, veil };
        }
        Face { matter, normal }
    }
    /// The matter `k` at a place, with its grain, and the bumpy normal.
    pub(crate) fn finish(
        &self,
        k: u32,
        solid: &Solid,
        at: Vec3,
        n: Vec3,
        cut: bool,
        spread: f64,
    ) -> (Matter, Vec3) {
        let mut m = self.matters[k as usize].clone();
        let Some(g) = self.grains.get(k as usize) else { return (m, n) };
        let mut lost = 0.0;
        let mut slope = [0.0; 3];
        for (i, [size, steep]) in g.bumps.into_iter().enumerate() {
            if steep <= 0.0 {
                continue;
            }
            let steep = if cut { POLISHED * steep } else { steep };
            let w = left(size, spread);
            lost += steep * steep * (1.0 - w * w);
            if w > 0.0 {
                slope = add(slope, scale(noise(at.map(|x| x / size), 51 + i as u32).1, w * steep / STEEP));
            }
        }
        let shade = if g.patches[1] > 0.0 && left(g.patches[0], spread) > 0.0 {
            let strong = if cut { POLISHED } else { 1.0 } * g.patches[1];
            1.0 + strong * left(g.patches[0], spread) * noise(at.map(|x| x / g.patches[0]), 61).0
        } else {
            1.0
        };
        let mut speck = 0.0;
        if g.specks[1] > 0.0 {
            let w = left(0.6 * g.specks[0], spread);
            // From afar only their share of the area is left, and about a tenth of a cell with a grain is grain.
            speck = 0.08 * g.specks[1] * (1.0 - w);
            if w > 0.0 {
                let p = at.map(|x| x / g.specks[0]);
                let deep = match m {
                    Matter::Film { .. } => flake(p, g.specks[1], 71),
                    _ => grain(p, g.specks[1], 71).0,
                };
                speck += w * smooth(3.0 * deep);
            }
        }
        let widened = |a: f64| (a * a + 2.0 * lost).sqrt().min(1.0);
        match &mut m {
            Matter::Diffuse { colour } => *colour = mix(colour.map(|c| c * shade), g.dust, speck),
            Matter::Coated { colour, rough, .. } => {
                *colour = mix(colour.map(|c| c * shade), g.dust, speck);
                *rough = widened(*rough * shade);
            }
            Matter::Conductor { rough, .. } => *rough = widened(*rough * shade),
            Matter::Layered { thick, rough, .. } => (*thick, *rough) = (shade, widened(*rough)),
            Matter::Film { rough, .. } => {
                *rough = widened(*rough);
                // Dust lies on the film and hides it, but does not stay on a slope.
                if speck > 0.5 && n[0].hypot(n[1]) < STEEPEST {
                    m = Matter::Diffuse { colour: g.dust };
                }
            }
            _ => {}
        }
        match g.pattern {
            Pattern::Laminate | Pattern::Covered if g.pattern == Pattern::Laminate || n[2].abs() <= 0.7 => {
                if let Matter::Coated { colour, index, .. } = &mut m {
                    let strong = left(260e-6, spread);
                    let level = n[2].abs() > 0.7;
                    // A level face is resin, and the cloth shines through from below it.
                    let (here, mean) = if let (true, Some(c)) = (level, self.cloths.first()) {
                        let (glass, over) = mesh([at[0], at[1]], c);
                        (mix(OVER_GAP, OVER_GLASS, glass).map(|c| c * (1.0 + 0.10 * over)), OVER_GLASS)
                    } else {
                        let c = cloth(at, &self.cloths);
                        let near = left(6e-6, spread);
                        let threads = 0.75 + (c.thread - 0.75) * near;
                        let tone = 1.0 + (c.tone - 1.0) * near;
                        let glass = mix(LYING, STANDING, smooth(n[c.runs].abs()));
                        let glass = [0, 1, 2]
                            .map(|k| (PACKED[k] + (glass[k] - PACKED[k]) * tone).max(0.5 * PACKED[k]));
                        let glass = mix(PACKED, glass, threads);
                        (mix(RESIN, glass, c.glass), mix(RESIN, mix(LYING, STANDING, 0.5), 0.6))
                    };
                    *colour = mix(mean, here, strong).map(|c| c * shade);
                    if let (true, Some(r)) =
                        (n[2] > 0.7, self.relief.as_ref().filter(|r| !r.around.is_empty()))
                    {
                        *colour = darkened(*colour, kept_inside(*index), r.copper([at[0], at[1]]));
                    }
                }
            }
            Pattern::Copper if cut => {
                let q = sub(at, solid.centre);
                let far = match solid.seam {
                    s if s > 0.0 => solid.half[0] - q[0].hypot(q[1]),
                    s if s < 0.0 => (at[2] - s).abs(),
                    _ => 1.0,
                };
                // Plating wraps over the foil: beside the foil there is a line, above it there is none.
                let far = if solid.seam > 0.0 && at[2] > -solid.seam { 1.0 } else { far };
                let wide = 0.55e-6 * (1.0 + 0.5 * noise(at.map(|x| x / 9e-6), 81).0);
                if far < wide.max(0.35 * spread) {
                    m = Matter::Coated { colour: SEAM, index: 1.5, rough: 0.4, veil: [0.0; 3] };
                }
            }
            Pattern::Filled if cut => {
                if let (Matter::Coated { colour, .. }, Matter::Coated { colour: resin, .. }) =
                    (&mut m, &self.matters[k as usize])
                {
                    let mut here = *resin;
                    for (n, size) in BALLS.into_iter().enumerate() {
                        let w = left(0.6 * size, spread);
                        let (deep, own) = if w > 0.0 {
                            grain(askew(at.map(|x| x / size)), 1.0, 101 + n as u32)
                        } else {
                            (0.0, 0.5)
                        };
                        // Glass lets the eye through to the black around it, some balls more than others.
                        let clear = BALL.map(|c| c * (0.35 + 1.3 * own));
                        here = mix(here, clear, w * smooth(9.0 * deep) + (1.0 - w) * COVERS);
                    }
                    *colour = here;
                }
            }
            Pattern::Solder if cut => {
                let crowd = 0.42 + 0.55 * noise(at.map(|x| x / CROWD), 111).0;
                let w = left(DOTS, spread);
                let deep = if w > 0.0 { grain(askew(at.map(|x| x / DOTS)), crowd, 112).0 } else { 0.0 };
                let high = solid.half[2] - (at[2] - solid.centre[2]).abs();
                let thick = COMPOUND * (1.0 + 0.8 * noise(at.map(|x| x / 5e-6), 113).0) * left(5e-6, spread);
                if solid.kind == Kind::Ball && high < thick {
                    m = Matter::Coated { colour: GREY, index: 1.5, rough: 0.2, veil: [0.0; 3] };
                } else if w * deep > 0.25 {
                    m = Matter::Coated { colour: DOT, index: 1.5, rough: 0.3, veil: [0.0; 3] };
                }
            }
            _ => {}
        }
        if slope == [0.0; 3] {
            return (m, n);
        }
        let flat = sub(slope, scale(n, dot(slope, n)));
        (m, unit(sub(n, flat)))
    }
}
/// A normal that at least grazes the eye. A bump may turn it away, and then nothing would be left to see.
pub(crate) fn facing(n: Vec3, own: Vec3, along: Vec3) -> Vec3 {
    const LEAST: f64 = 0.03;
    let c = -dot(n, along);
    if n == own || c >= LEAST { n } else { unit(sub(n, scale(along, LEAST - c))) }
}
/// Share of light a surface throws back from below a film, whose index hides its own skin. Copper below a mask is etched
/// rough so that the mask holds, and spreads light evenly. Spectra of real boards leave no room for a loss in its pits.
fn body(m: &Matter) -> Rgb {
    match m {
        Matter::Diffuse { colour } | Matter::Coated { colour, .. } => *colour,
        Matter::Conductor { eta, k, .. } => [0, 1, 2].map(|c| fresnel_metal(1.0, eta[c], k[c])),
        _ => DEEP,
    }
}
