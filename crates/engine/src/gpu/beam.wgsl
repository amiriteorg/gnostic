// Sunlight that comes in through an opening in a blind.
struct Sun {
  // The middle of the opening, and how many slits it has side by side.
  mid: vec3f, slits: u32,
  // Where the light goes, and from one slit to the next.
  along: vec3f, every: f32,
  // Across the opening and up it, whether it is round, and half the angle that the sun takes up.
  u: vec3f, round: u32,
  v: vec3f, angle: f32,
  // Half the size of a slit; how bright it is, times `day`, in W/m²/µm on what stands upright in it; the next photon.
  half: vec2f, bright: f32, first: u32,
  // X, Y and Z of `day`; how many photons a picture gets.
  whole: vec3f, many: u32,
  // The piece of the bench that is watched, and the wide one around it, more roughly: the lower corner, how many cells lie
  // along a centimetre, and along a side.
  plate: vec4f, wide: vec4f,
  // The mist: its lower corner, and how bright the room is around it, as `bright` counts; how many cells lie along a centimetre each way, and how much of the light is thrown aside on
  // one; how many cells there are, and whether there is any.
  fog: vec4f, grain: vec4f, fog_n: vec4u,
  // What one count is in a cell of the one, the other and the mist, and how much the last pictures still count.
  worth: vec3f, keep: f32,
  // What one count is in a pixel, in thousands of candela per square metre, if every photon of a picture had just one.
  speck: vec4f,
}
