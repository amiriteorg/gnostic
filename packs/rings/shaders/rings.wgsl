// One snapshot, seen from any tilt between straight down and a true-scale section.
//
// Lengths are in field widths, measured from the camera's target. Phases are in turns, so a whole number means
// a dark ring; whole turns at the target were removed in f64 before upload. Axes: x is screen right, y points
// horizontally away from the viewer, z is up.

struct Film {
    lens: vec4f,    // lens height over the target; order there; turns per field width in the gap; same in glass
    wave: vec4f,    // amplitude reflected at one surface; mean passed fraction; turns at target height: gap, glass
    colour: vec4f,  // display colour of the light divided by the white level
};
struct Uniforms {
    size: vec4f,    // width px, height px, 1/width, comparison divider px
    cam: vec4f,     // cos tilt, sin tilt, distance to the cut, plate height
    slope: vec4f,   // lens surface: 2p/S in x and y, 1/S, horizontal stretch of a pixel
    square: vec4f,  // q = xy·X + z|X|²
    edge: vec4f,    // clear aperture: distance inside the rim = x - yz·X - w|X|²
    flags: vec4f,   // paint the field; average over pixels; harmonics; 1/field range
    stops: array<vec4f, 9>,
    films: array<Film, 2>,
};
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var points: texture_2d<f32>;

const TAU = 6.2831853;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

fn cosine(turns: f32) -> f32 { return cos(TAU * (turns - round(turns))); }
fn sine(turns: f32) -> f32 { return sin(TAU * (turns - round(turns))); }
/// Mean of cos(2 pi g x) over x in [-1/2, 1/2].
fn fade(g: f32) -> f32 {
    let h = 0.5 * TAU * g;
    if abs(h) < 0.05 { return 1.0 - h * h / 6.0; }
    return sine(0.5 * g) / h;
}

/// Rise of the lens surface above its height over the target, and the root its slope divides by.
fn rise(p: vec2f) -> vec2f {
    let root = sqrt(max(1.0 - dot(u.square.xy, p) - u.square.z * dot(p, p), 1e-4));
    return vec2f((dot(u.slope.xy, p) + u.slope.z * dot(p, p)) / (1.0 + root), root);
}

/// Mean of exp(2 pi i (g x + c x²)) over one pixel, to first order in c.
fn axis(g: f32, c: f32) -> vec2f {
    let h = 0.5 * TAU * g;
    let q = h * h;
    if abs(h) < 0.6 {
        return vec2f(1.0 - q / 6.0 * (1.0 - q / 20.0 * (1.0 - q / 42.0)),
                     TAU * c * (1.0 / 12.0 - q / 40.0 + q * q / 672.0 - q * q * q / 25920.0));
    }
    let s = sine(0.5 * g);
    return vec2f(s / h, TAU * c * (s / (4.0 * h) + cosine(0.5 * g) / (2.0 * q) - s / (2.0 * q * h)));
}

/// Reflected fraction at a place on the plate, averaged over `pixel` field widths. Raw and linear.
fn reflected(f: Film, p: vec2f, pixel: f32, stretch: f32) -> f32 {
    let lift = rise(p);
    let turns = f.lens.y + f.lens.z * lift.x;
    let size = pixel * vec2f(1.0, stretch);
    let g = f.lens.z * (0.5 * u.slope.xy + u.slope.z * p) / lift.y * size;
    // Only a steeply foreshortened pixel bends more than this, and its fringes have averaged out by then.
    let c = min(f.lens.z * 0.5 * u.slope.z / lift.y * size * size, vec2f(0.3));
    let rho = f.wave.x * f.wave.x;
    var weight = 1.0;
    var sum = 0.0;
    for (var i = 1; i <= i32(u.flags.z); i++) {
        let k = f32(i);
        weight *= rho;
        let a = axis(k * g.x, k * c.x);
        let b = axis(k * g.y, k * c.y);
        sum += weight * ((a.x * b.x - a.y * b.y) * cosine(k * turns) - (a.x * b.y + a.y * b.x) * sine(k * turns));
    }
    return 1.0 - f.wave.y * (1.0 + 2.0 * sum);
}

/// Squared field amplitude at height z over a place on the plate, relative to the light coming down.
fn intensity(f: Film, p: vec2f, z: f32, pixel: f32) -> f32 {
    let up = rise(p).x;
    let passed = 1.0 - reflected(f, p, pixel, 1.0);
    if z <= u.cam.w { return passed; }
    let a = f.wave.x;
    if z <= f.lens.x + up {
        let ratio = (1.0 + a) / (1.0 - a);
        let waves = cosine(f.wave.z + f.lens.z * z) * fade(f.lens.z * pixel);
        return passed * 0.5 * (1.0 + ratio * ratio + (1.0 - ratio * ratio) * waves);
    }
    let turns = f.lens.y + f.lens.z * up;
    let e = vec2f(cosine(turns), sine(turns));
    let n = a * vec2f(1.0 - e.x, -e.y);
    let d = vec2f(1.0 - a * a * e.x, -a * a * e.y);
    let r = vec2f(n.x * d.x + n.y * d.y, n.y * d.x - n.x * d.y) / dot(d, d);
    let above = f.wave.w + f.lens.w * (z - up);
    return 1.0 + dot(r, r) + 2.0 * (r.x * cosine(above) - r.y * sine(above)) * fade(f.lens.w * pixel);
}

/// Pixels inside the clear aperture's rim.
fn inside(p: vec2f) -> f32 {
    return u.size.x * (u.edge.x - dot(u.edge.yz, p) - u.edge.w * dot(p, p));
}
fn cover(px: f32) -> f32 { return clamp(px + 0.5, 0.0, 1.0); }

fn ramp(value: f32) -> vec3f {
    let t = clamp(value * u.flags.w, 0.0, 1.0) * 8.0;
    let i = min(i32(t), 7);
    return mix(u.stops[i].rgb, u.stops[i + 1].rgb, t - f32(i));
}
fn encode(c: vec3f) -> vec3f {
    let v = clamp(c, vec3f(0.0), vec3f(1.0));
    return select(1.055 * pow(v, vec3f(1.0 / 2.4)) - 0.055, 12.92 * v, v <= vec3f(0.0031308));
}

const VOID = vec3f(0.0033, 0.0031, 0.0030);
const GLASS = vec3f(0.030, 0.036, 0.040);
const SURFACE = vec3f(0.62, 0.56, 0.47);

fn screen(at: vec4f) -> vec2f {
    return vec2f(at.x - 0.5 * u.size.x, 0.5 * u.size.y - at.y) * u.size.z;
}
fn plate_under(s: vec2f) -> vec2f { return vec2f(s.x, (s.y - u.cam.w * u.cam.y) / u.cam.x); }
fn cut_height(s: vec2f) -> f32 { return (s.y + u.cam.z * u.cam.x) / u.cam.y; }

@fragment
fn fs_display(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let s = screen(at);
    let f = u.films[select(1, 0, at.x < u.size.w)];
    let pixel = u.flags.y * u.size.z;
    var rgb = VOID;
    if u.cam.x > 1e-4 {
        let p = plate_under(s);
        rgb += f.colour.rgb * max(reflected(f, p, pixel, u.slope.w), 0.0) * cover(inside(p));
    }
    if u.cam.y > 1e-4 {
        let p = vec2f(s.x, -u.cam.z);
        let z = cut_height(s);
        let lens = f.lens.x + rise(p).x;
        let to_px = u.cam.y * u.size.x;
        let above = (z - lens) * to_px;   // pixels above the lens surface
        let below = (u.cam.w - z) * to_px; // pixels below the plate surface
        let there = cover(inside(p));
        // The lens is clear from above and closes to a solid face as the view swings level. A depth cue only.
        let swing = u.cam.y * u.cam.y / max(u.cam.x * u.cam.x, 1e-6);
        let solid = 1.0 - exp(-max(z - lens, 0.0) * swing * 6.0);
        let far = max(z - lens, u.cam.w - z);
        var lens_face = GLASS * exp(-far * far * 2.5);
        var plate_face = lens_face * 0.72;
        var gap_face = rgb;
        if u.flags.x > 0.5 {
            let paint = ramp(intensity(f, p, z, pixel / u.cam.y));
            lens_face = paint;
            plate_face = paint;
            gap_face = mix(rgb, paint, u.cam.y * u.cam.y * u.cam.y);
        }
        let in_lens = cover(above) * there;
        let in_plate = cover(below) * there;
        var face = mix(rgb, gap_face, there);
        face = mix(face, lens_face, in_lens * max(solid, u.flags.x * u.cam.y * u.cam.y * u.cam.y));
        face = mix(face, plate_face, in_plate);
        let lines = max(1.0 - smoothstep(0.4, 1.5, abs(above)), 1.0 - smoothstep(0.4, 1.5, abs(below)));
        rgb = mix(face, SURFACE, lines * there * 0.75);
    }
    return vec4f(encode(rgb), 1.0);
}

/// Before any display step: reflected fraction, coverage by the aperture, squared field amplitude, height.
@fragment
fn fs_raw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let s = screen(at);
    let f = u.films[select(1, 0, at.x < u.size.w)];
    let pixel = u.flags.y * u.size.z;
    var out = vec4f(0.0);
    if u.cam.x > 1e-4 {
        let p = plate_under(s);
        out.x = reflected(f, p, pixel, u.slope.w);
        out.y = cover(inside(p));
    }
    if u.cam.y > 1e-4 {
        let z = cut_height(s);
        out.z = intensity(f, vec2f(s.x, -u.cam.z), z, pixel / u.cam.y);
        out.w = z;
    }
    return out;
}

/// Unaveraged samples at listed places, for comparison with the CPU.
@fragment
fn fs_points(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let p = textureLoad(points, vec2i(at.xy), 0).xy;
    return vec4f(reflected(u.films[1], p, 0.0, 1.0), 0.0, 0.0, 1.0);
}
