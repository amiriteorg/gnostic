//! Every program for the card is well formed, checked without a card.
#[test]
fn programs_are_well_formed() {
    for (name, text) in [
        (
            "eye",
            concat!(
                include_str!("../src/gpu/beam.wgsl"),
                include_str!("../src/gpu/solid.wgsl"),
                include_str!("../src/gpu/optics.wgsl"),
                include_str!("../src/gpu/eye.wgsl")
            ),
        ),
        (
            "sun",
            concat!(
                include_str!("../src/gpu/beam.wgsl"),
                include_str!("../src/gpu/solid.wgsl"),
                include_str!("../src/gpu/optics.wgsl"),
                include_str!("../src/gpu/rays.wgsl"),
                include_str!("../src/gpu/sun.wgsl")
            ),
        ),
        (
            "bask",
            concat!(
                include_str!("../src/gpu/beam.wgsl"),
                include_str!("../src/gpu/solid.wgsl"),
                include_str!("../src/gpu/optics.wgsl"),
                include_str!("../src/gpu/rays.wgsl"),
                include_str!("../src/gpu/bask.wgsl")
            ),
        ),
        ("store", include_str!("../src/gpu/store.wgsl")),
        ("give", include_str!("../src/gpu/give.wgsl")),
        ("hull", concat!(include_str!("../src/gpu/solid.wgsl"), include_str!("../src/gpu/hull.wgsl"))),
        ("settle", concat!(include_str!("../src/gpu/beam.wgsl"), include_str!("../src/gpu/settle.wgsl"))),
        ("heat", concat!(include_str!("../src/gpu/law.wgsl"), include_str!("../src/gpu/heat.wgsl"))),
        (
            "glow",
            concat!(
                include_str!("../src/gpu/solid.wgsl"),
                include_str!("../src/gpu/law.wgsl"),
                include_str!("../src/gpu/glow.wgsl")
            ),
        ),
        ("hull", concat!(include_str!("../src/gpu/solid.wgsl"), include_str!("../src/gpu/hull.wgsl"))),
        ("flow", include_str!("../src/gpu/flow.wgsl")),
        ("press", include_str!("../src/gpu/press.wgsl")),
        ("melt", include_str!("../src/gpu/melt.wgsl")),
        ("develop", include_str!("../src/gpu/develop.wgsl")),
        ("halo", include_str!("../src/gpu/halo.wgsl")),
        ("paint", include_str!("../src/gpu/paint.wgsl")),
        ("drift", include_str!("../src/gpu/drift.wgsl")),
        ("air", include_str!("../src/gpu/air.wgsl")),
        ("hand", include_str!("../src/gpu/hand.wgsl")),
        ("ink", include_str!("../src/gpu/ink.wgsl")),
        ("strain", include_str!("../src/gpu/strain.wgsl")),
        ("thaw", include_str!("../src/gpu/thaw.wgsl")),
        ("wade", include_str!("../src/gpu/wade.wgsl")),
    ] {
        let module = wgpu::naga::front::wgsl::parse_str(text)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(text)));
        // Two halves of a number in one word are part of every browser's language; only very old cards lack them.
        let halves = wgpu::naga::valid::Capabilities::SHADER_FLOAT16_IN_FLOAT32;
        let mut v = wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(), halves);
        if let Err(e) = v.validate(&module) {
            panic!("{name}: {}", e.emit_to_string(text));
        }
    }
}
