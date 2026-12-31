//! Every program for the card is well formed, checked without a card.
#[test]
fn programs_are_well_formed() {
    for (name, text) in [
        ("eye", concat!(include_str!("../src/gpu/solid.wgsl"), include_str!("../src/gpu/eye.wgsl"))),
        ("flow", include_str!("../src/gpu/flow.wgsl")),
        ("press", include_str!("../src/gpu/press.wgsl")),
        ("melt", include_str!("../src/gpu/melt.wgsl")),
        ("develop", include_str!("../src/gpu/develop.wgsl")),
        ("halo", include_str!("../src/gpu/halo.wgsl")),
        ("paint", include_str!("../src/gpu/paint.wgsl")),
        ("heat", concat!(include_str!("../src/gpu/law.wgsl"), include_str!("../src/gpu/heat.wgsl"))),
        (
            "glow",
            concat!(
                include_str!("../src/gpu/solid.wgsl"),
                include_str!("../src/gpu/law.wgsl"),
                include_str!("../src/gpu/glow.wgsl")
            ),
        ),
    ] {
        let module = wgpu::naga::front::wgsl::parse_str(text)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(text)));
        let mut v =
            wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(), Default::default());
        if let Err(e) = v.validate(&module) {
            panic!("{name}: {}", e.emit_to_string(text));
        }
    }
}
