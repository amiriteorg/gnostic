// From light to the screen, with measured quantities laid over it as colour. Nothing here feeds back into the light.
struct Show {
    eye: vec3f, exposure: f32,
    into: vec3f, selected: u32,
    right: vec3f, cell: u32,
    up: vec3f, flags: u32,          // 1 heat by distance from the chip, 2 cell states
    size: vec2f, out: vec2f,
    corner: vec2f, chip: vec2f,
    rings: vec4f,                   // outer radii of the board's bodies in metres
    warm: vec4f,                    // their place on the heat scale, 0 to 1
    count: vec2u, row: u32, near: u32,
    volts: vec4f,                   // of the open row: cell holding one, cell holding zero, their bit lines
    word: f32, together: u32, fade: f32,
    electron: f32,                  // radiance of one electron in a pixel, 0 for light
}
@group(0) @binding(0) var<uniform> show: Show;
@group(0) @binding(1) var<storage, read> light: array<vec4f>;
@group(0) @binding(2) var<storage, read> seen: array<vec4f>;
// One colour per entity, 8 bits each of red, green, blue and strength.
@group(0) @binding(3) var<storage, read> marks: array<u32>;
// Which page holds each brick, and the pages: 64 x 64 voltages in quarter steps of a byte.
@group(0) @binding(4) var<storage, read> table: array<u32>;
@group(0) @binding(5) var<storage, read> pages: array<u32>;

@vertex
fn corner(@builtin(vertex_index) k: u32) -> @builtin(position) vec4f {
    return vec4f(f32(k & 1u) * 4.0 - 1.0, f32(k >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
fn encoded(y: vec3f) -> vec3f {
    return select(1.055 * pow(y, vec3f(1.0 / 2.4)) - 0.055, 12.92 * y, y <= vec3f(0.0031308));
}
fn linear(c: vec3f) -> vec3f {
    return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045));
}
// Straight up to 0.7, then a shoulder, so that measured colours keep their values.
fn tone(c: vec3f) -> vec3f {
    let x = max(c, vec3f(0.0));
    return encoded(select(x, 0.7 + 0.3 * (1.0 - exp(-(x - 0.7) / 0.3)), x > vec3f(0.7)));
}
// One hue from dark to pale. The legend in the window repeats these three colours.
fn heat(x: f32) -> vec3f {
    let t = clamp(x, 0.0, 1.0) * 2.0;
    let a = vec3f(0.16, 0.09, 0.07);
    let b = vec3f(0.78, 0.33, 0.13);
    let c = vec3f(1.0, 0.88, 0.66);
    return linear(select(mix(b, c, t - 1.0), mix(a, b, t), t < 1.0));
}
// Volts as a share of the supply, straight in linear light: the colour of a mean is then the mean of the colours, and
// nothing changes in brightness when a coarser level takes over.
fn charge(x: f32) -> vec3f {
    return mix(vec3f(0.030, 0.045, 0.090), vec3f(0.52, 0.93, 0.70), clamp(x, 0.0, 1.0));
}
fn hash(v: u32) -> u32 {
    var x = v * 747796405u + 2891336453u;
    x = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
    return (x >> 22u) ^ x;
}
// A normal random number for each pixel of the target, always the same one.
fn chance(at: vec2u) -> f32 {
    let a = hash(at.x ^ hash(at.y ^ hash(5u)));
    let u = (vec2f(f32(a >> 8u), f32(hash(a) >> 8u)) + 0.5) / 16777216.0;
    return sqrt(-2.0 * log(u.x)) * cos(6.2831853 * u.y);
}
struct Level { width: u32, first: u32 }
// Voltage of a cell, from the finest page that is here, `from` a level on, and the level of that page. Negative when
// nothing is.
fn stored(cell: vec2u, from_level: u32) -> vec2f {
    var first = 0u;
    for (var level = 0u; level < 8u; level++) {
        let texels = (show.count + (1u << level) - 1u) >> vec2u(level);
        let bricks = (texels + 63u) / 64u;
        if level >= from_level {
            let texel = cell >> vec2u(level);
            let brick = texel / 64u;
            let page = table[first + brick.y * bricks.x + brick.x];
            if page != 0xffffffffu {
                let t = texel % 64u;
                let k = t.y * 64u + t.x;
                let word = pages[page * 1024u + k / 4u];
                return vec2f(f32((word >> (8u * (k % 4u))) & 255u) / 255.0, f32(level));
            }
        }
        first += bricks.x * bricks.y;
    }
    return vec2f(-1.0, 0.0);
}
fn index(p: vec2i) -> u32 {
    let q = clamp(p, vec2i(0), vec2i(show.size) - 1);
    return u32(q.y) * u32(show.size.x) + u32(q.x);
}
fn chosen(k: u32) -> bool {
    let s = seen[k];
    if s.x < 0.0 || show.selected == 0u { return false; }
    // A part of the cell without a copy stands for the whole array.
    if show.selected == 0xffffffffu { return bitcast<u32>(s.w) != 0xffffffffu; }
    return (bitcast<u32>(s.y) & 0x3fffffffu) == show.selected && (show.cell == 0xffffffffu || bitcast<u32>(s.w) == show.cell);
}

// Voltage of a storage node or of a bit line as one level of detail knows it. In the open row the two kinds of cells
// take the voltages of the run. A level that holds several cells in one value cannot tell them apart; half the cells of
// a row hold a one, so there the row shows the mean.
fn known(cell: vec2u, bit_line: bool, level: u32) -> f32 {
    let open = cell.x == show.row;
    let s = stored(select(cell, vec2u(show.row, cell.y), bit_line), level);
    if s.x < 0.0 || !(open || bit_line) { return s.x; }
    let two = select(show.volts.xy, show.volts.zw, bit_line);
    if s.y > 0.0 { return 0.5 * (two.x + two.y); }
    return select(two.y, two.x, s.x > 0.5);
}
// Voltage to colour one pixel with, or below zero: of the storage node, the bit line or the word line it shows.
fn volts(k: u32) -> f32 {
    let bits = bitcast<u32>(seen[k].w);
    if seen[k].x < 0.0 || bits == 0xffffffffu { return -1.0; }
    let mark = marks[bitcast<u32>(seen[k].y) & 0x3fffffffu];
    if (mark >> 24u) != 0u { return -1.0; }
    // Copies are counted along +y, columns the other way.
    let cell = vec2u(bits >> 16u, show.count.y - 1u - (bits & 0xffffu));
    let role = mark & 0xffu;
    if role == 3u { return select(0.0, show.word, cell.x == show.row); }
    if role != 1u && role != 2u { return -1.0; }
    let fine = known(cell, role == 2u, show.near);
    if show.fade <= 0.0 || fine < 0.0 { return fine; }
    // On its way to the next level: all the way there before the desk changes over.
    return mix(fine, known(cell, role == 2u, show.near + 1u), show.fade);
}

@fragment
fn paint(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let p = (at.xy - show.corner) / show.out * show.size;
    let k = index(vec2i(floor(p)));
    // Colours are smoothed between pixels when the picture is smaller than the screen; names are not.
    let q = p - 0.5;
    let f = fract(q);
    let i = vec2i(floor(q));
    let own = bitcast<u32>(seen[k].y);
    var c = vec3f(0.0);
    var w = 0.0;
    for (var n = 0; n < 4; n++) {
        let d = vec2i(n & 1, n >> 1);
        let j = index(i + d);
        let share = select(1.0 - f.x, f.x, d.x == 1) * select(1.0 - f.y, f.y, d.y == 1);
        // An edge stays an edge.
        let a = share * select(0.02, 1.0, bitcast<u32>(seen[j].y) == own) + 1e-6;
        c += a * light[j].xyz;
        w += a;
    }
    c /= w;
    // Electrons are counted one by one: a mean of n strays by the root of n.
    if show.electron > 0.0 {
        let mean = max(c.y, 0.0);
        c = vec3f(max(mean + chance(vec2u(at.xy)) * sqrt(mean * show.electron), 0.0));
    }
    c *= show.exposure;
    let s = seen[k];
    if s.x < 0.0 { return vec4f(tone(c), 1.0); }
    let id = own & 0x3fffffffu;
    // Overlays keep the shape of things: they are as bright as what they cover.
    let lit = 0.30 + 0.85 * clamp(sqrt(max(dot(c, vec3f(0.2126, 0.7152, 0.0722)), 0.0)), 0.0, 1.0);
    let mark = marks[id];
    let strength = f32(mark >> 24u) / 255.0;
    if strength > 0.0 {
        let tint = vec3f(f32(mark & 255u), f32((mark >> 8u) & 255u), f32((mark >> 16u) & 255u)) / 255.0;
        c = mix(c, linear(tint) * lit, strength);
    } else if (show.flags & 1u) != 0u {
        let v = p / show.size * 2.0 - 1.0;
        let here = show.eye + normalize(show.into + show.right * v.x - show.up * v.y) * s.x;
        let r = length(here.xy - show.chip);
        var t = show.warm.w;
        if r < show.rings.x { t = show.warm.x; } else if r < show.rings.y { t = show.warm.y; } else if r < show.rings.z { t = show.warm.z; }
        c = mix(c, heat(t) * lit, 0.75);
    }
    if (show.flags & 2u) != 0u && bitcast<u32>(s.w) != 0xffffffffu {
        // Where cells are smaller than pixels, the mean over a few pixels, since each shows only one part of one cell.
        let reach = i32(show.together) * 2;
        var over = vec3f(0.0);
        var painted = 0.0;
        for (var y = -reach; y <= reach; y++) {
            for (var x = -reach; x <= reach; x++) {
                let v = volts(index(vec2i(floor(p)) + vec2i(x, y)));
                if v >= 0.0 {
                    over += charge(v);
                    painted += 1.0;
                }
            }
        }
        let share = painted / f32((2 * reach + 1) * (2 * reach + 1));
        if painted > 0.0 { c = mix(c, over / painted * lit, 0.8 * share); }
    }
    var out = tone(c);
    if show.selected != 0u {
        let me = chosen(k);
        let step = max(1, i32(round(show.size.x / show.out.x)));
        var edge = false;
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) { edge = edge || chosen(index(vec2i(floor(p)) + step * vec2i(x, y))) != me; }
        }
        if edge { out = vec3f(1.0, 0.698, 0.141); }
    }
    return vec4f(out, 1.0);
}
