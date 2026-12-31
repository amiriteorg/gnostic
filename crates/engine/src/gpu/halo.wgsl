// Light that a lens scatters: a little of what is very bright lands all around it.
struct Halo { size: vec2u, small: vec2u, way: vec2i, p: vec2u }
@group(0) @binding(0) var<uniform> H: Halo;
@group(0) @binding(1) var<storage, read> from_: array<vec4f>;
@group(0) @binding(2) var<storage, read_write> to: array<vec4f>;

@compute @workgroup_size(8, 8)
fn shrink(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= H.small)) { return; }
  var sum = vec3f(0.0);
  var n = 0.0;
  for (var i = 0u; i < 64u; i++) {
    let p = id.xy * 8u + vec2u(i % 8u, i / 8u);
    if (all(p < H.size)) { sum += from_[p.x + H.size.x * p.y].xyz; n += 1.0; }
  }
  to[id.x + H.small.x * id.y] = vec4f(sum / max(n, 1.0), 1.0);
}
@compute @workgroup_size(8, 8)
fn blur(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= H.small)) { return; }
  var sum = vec3f(0.0);
  var w = 0.0;
  for (var i = -40; i <= 40; i++) {
    let p = clamp(vec2i(id.xy) + H.way * i, vec2i(0), vec2i(H.small) - 1);
    let r = f32(abs(i));
    // A narrow bright core and a wide faint skirt.
    let k = 0.6 * exp(-r * r / 2.0) + 0.12 * exp(-r / 4.0) + 0.02 * exp(-r / 14.0);
    sum += from_[u32(p.x) + H.small.x * u32(p.y)].xyz * k;
    w += k;
  }
  to[id.x + H.small.x * id.y] = vec4f(sum / w, 1.0);
}
