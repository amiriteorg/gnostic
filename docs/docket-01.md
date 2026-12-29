gnostic

Implementation docket 01 · The impossible microscope

Status Proposed build plan · Audience Engineering, scientific review and visual design · First release Desktop, local, offline

Place a cursor on a dark ring reflected in glass. Dive through the surface and measure the air gap at that exact point. Raise one piece of glass by a fraction of a wavelength. Return to the original view and see which rings moved. Every view reads the same experiment.

The product is an instrument for exploring physical mechanisms. Its defining capability is preserving what the user is looking at, what they changed and what the evidence supports across radically different scales.

Decisions and assumptions

• The project and executable are named gnostic. Start in a new workspace unless an existing repository is assigned. No repository structure is assumed to exist.
• Proposed first targets are Apple Silicon macOS and Windows x64, with Linux headless tests. Design touch controls now. Qualify iPadOS after the desktop reference is stable. No account, network or GPU compute service required for the first experiment.
• Use the earlier Matter prototype as a catalogue of questions. Its photographs are generated illustrations. Keep them out of calibration, runtime geometry and scientific regression tests. Rebuild the equilibrium film and import the haemoglobin coordinates from their sources.
• Begin with a CPU reference, interactive GPU rendering and optional offline solvers. A renderer cannot infer missing experimental state. Real-time navigation must remain available when physics advances more slowly.
• Release one deep instrument before funding a catalogue. Gate the architecture on a second, unrelated domain before declaring the plugin contract stable.

1 · What the observer can do

The specimen fills the viewport. Keep a physical scale, time, observation mode and evidence status visible at the edges. Hide everything else until invoked. Use near-black surrounds, warm white typography and an amber selection mark. Preserve scientific colours inside the viewport. No decorative particle trails, glowing field lines or permanent dashboard.

|Gesture           |Behaviour                                                                                                 |Failure behaviour                                                                                         |
|------------------|----------------------------------------------------------------------------------------------------------|----------------------------------------------------------------------------------------------------------|
|Scroll or pinch   |Change field width logarithmically around a picked point. Keep it under the cursor.                       |At the last resolved scale allow magnification, mark it as resampling and offer an available deeper model.|
|Drag or orbit     |Rotate about a material point or translate a section plane.                                               |If the point leaves the material, keep a world bookmark and report loss of attachment.                    |
|Hold to inspect   |Read position, value, units, sampling volume, time interval, origin, precision and applicable assumptions.|Show unknowns explicitly. Never print extra digits to fill a panel.                                       |
|Peel              |Clip the observation to expose the interior without changing the boundary conditions.                     |Physically cutting a specimen is a separate intervention requiring a supported model.                     |
|Change a parameter|Fork a run at a recorded state. Compare before and after at matched camera, scale and time.               |Show pending state and retain the last valid frame with its timestamp.                                    |
|Drag time         |Seek recorded states or replay from a checkpoint. Offer local slow motion with an explicit time ratio.    |A static crystal structure has no playback. Disable controls that imply dynamics.                         |

Three observation modes answer different questions.

1. Instrument estimates what a declared sensor would register. Store source spectrum, aperture, resolution, exposure, transfer model, sampling and noise assumptions. A real photograph keeps its measured calibration. A synthetic image always carries its simulation status.
2. Section grants impossible access to modeled geometry. Show real proportions by default. Label clipped boundaries, omitted objects and any vertical exaggeration. Keep an unmodified measurement overlay available.
3. Field exposes a computed quantity such as energy density. Name the variable, units, range and mapping. Brightness or colour here is a visual encoding. It must never masquerade as visible emission.

For example, conventional visible optics cannot resolve individual haem atoms. Approaching that scale in Instrument mode enlarges the blurred signal. Entering Section opens the coordinate reconstruction with a persistent change of evidence label.

2 · Two independent kinds of zoom

Spatial navigation changes camera and sampling within one state. Model changes decide whether a different description is justified. Never tie a solver switch to scroll position alone.

Store scene positions as a parent frame ID plus local float64 coordinates, orientation and explicit unit scale. Use local origins for each specimen, cell and molecule. Compute relative transforms in a common nearby ancestor before conversion to GPU float32. Never construct an astronomical absolute position and then subtract two atomic positions from it. Keep depth ranges local, use reversed depth where supported and render distant layers separately. Pick against source geometry in float64.

Define field width as the horizontal extent on the focus plane. Orthographic scale is field width divided by physical viewport pixels. In perspective derive scale by unprojecting neighbouring pixels at the focus depth. Label the reference plane. Recalculate after resizing and device pixel ratio changes.

Every proposed descent has one of four relations.

|Relation              |Example                                               |Promise                                                                |
|----------------------|------------------------------------------------------|-----------------------------------------------------------------------|
|Same state            |Glass surface to its local air gap                    |Identical coordinates and run, new sampling                            |
|Registered measurement|A segmented region aligned to a microscope stack      |Transform with registration residual and resolution                    |
|Conditioned model     |A finer thermal mesh driven by parent boundary fluxes |A compatible numerical solution with stated error                      |
|Representative example|Red cell interior to a deposited haemoglobin structure|A related specimen. No claim that this molecule occupied that location.|

A fifth outcome, unavailable, is normal. Offer the nearest defensible view. Do not generate intermediate physical facts to smooth the flight.

Transition protocol

1. Resolve the focus object, material coordinates, observable, time and target sampling footprint. Filter candidate models by support, initial conditions, uncertainty and cost.
2. Preload nearby data. Initially request finer visual sampling when source spacing exceeds 1.25 screen pixels and coarsen below 0.65. These are tuning parameters for representation only.
3. For a new physical model, create a child run with a typed boundary exchange. Compare the shared observable over an overlap region using compatible averaging, units and time windows. Require a pack-specific tolerance and a documented reference.
4. Commit the new state atomically only after validation. If incompatible, preserve the old state and explain the failed check. Switch unrelated examples through an explicit cut with a breadcrumb. Never blend densities, atom identities or time steps to hide a discontinuity.
5. On return restore the parent and original bookmark. Only explicitly implemented two-way coupling may modify a parent. Test conservation and convergence before enabling feedback.

Maintain integer step counts with per-run rational time quanta and a local epoch. Separate presentation clock, solver clock and observation exposure. A child trajectory sampled from a statistical distribution has its own clock and seed. Never synchronize by matching frame numbers.

3 · Architecture and ownership

Proposed Rust workspace with Cargo, winit, wgpu and WGSL. Use egui for initial controls behind a narrow UI boundary. Prefer Metal on macOS and D3D12 on Windows. Pin a working toolchain and dependencies in CI after the first adapter probe. No engine-wide Python runtime. Support Python and native scientific programs through isolated offline workers with versioned input and output files.

|Path to create                              |Responsibility                                                    |Must never own                                |
|--------------------------------------------|------------------------------------------------------------------|----------------------------------------------|
|apps/gnostic                                |Window, gestures, inspector, comparison, accessibility            |Scientific equations                          |
|crates/core                                 |Units, frames, clocks, IDs, immutable snapshots, provenance       |GPU handles                                   |
|crates/navigation                           |Picking, anchored zoom, bookmarks, transition eligibility         |Physical state mutation                       |
|crates/runtime                              |Job cancellation, scheduling, cache, replay, branch history       |Per-domain approximations                     |
|crates/observation                          |Sensor response, section operators, field mapping, sample metadata|Solver integration steps                      |
|crates/render                               |GPU buffers, visibility, surfaces, volumes, compositing, export   |Source-of-truth measurements                  |
|crates/pack                                 |Versioned manifest, data validation, capabilities and migrations  |Arbitrary code execution from downloaded packs|
|packs/{rings,film,haem,wire}                |Models, source data references, probes, interventions and tests   |Changes to the application shell              |
|tools/reference                             |Independent numerical or analytic oracles and fixture generation  |Production shader reuse                       |
|tests/{contracts,science,visual,performance}|Cross-pack conformance and evidence                               |Unreviewed updates to baselines               |

Minimum contracts

Implement these as internal typed interfaces first. Keep external data declarative. Do not stabilize a binary plugin ABI in v0.

Experiment  = id, revision, sources[], frames[], models[], observations[], actions[]
Quantity    = value, dimension, unit, quantity_kind, uncertainty_or_unknown
Snapshot    = run_id, parent, model_revision, time, state_digest, frame, data_refs[]
Probe       = quantity, support_region, time_window, evidence, method, resolution, validity
Transfer    = parent_region, child_region, mapping, fields[], averaging, residuals, limits
Observation = snapshot_id, camera, mode, sensor_or_mapping, exposure, display_transform
RunReceipt  = inputs, versions, seeds, backend, tolerances, solver_log, output_digests

Model.validate(inputs) -> diagnostics
Model.initialize(inputs) -> Snapshot
Model.advance(snapshot, stop_condition, budget) -> Snapshot | Pending | Failure
Model.sample(snapshot, region, observable) -> Probe
Model.intervene(snapshot, action) -> child_run | Unsupported
Observer.prepare(snapshot, camera, request) -> render_payload + validity_mask
Bridge.propose(parent, target, region) -> transfer_plan | Unavailable
Bridge.verify(plan, child) -> report

Support static, equilibrium, transient and recorded models independently. Static models cannot advance. Equilibrium parameter sweeps have no elapsed physical time. Represent scalar, vector and tensor fields on regular grids or meshes, particle sets with stable IDs, implicit surfaces and coordinate sets. Implement only the first pack’s necessary types, then add a second backend through conformance tests.

Use SI at interchange boundaries, allowing native units and nondimensional calculations inside solvers. Distinguish absolute temperature from differences, frequency from angular frequency and vacuum from medium wavelength. Reject ambiguous units. Serialize small manifests in JSON with schemas and immutable bulk data in content-addressed chunks. Preserve native source files or a retrieval recipe with checksum, license and citation. Abort on missing chunks, invalid extents or incompatible schema. A data pack cannot launch a worker.

Evidence belongs to individual quantities. Track measured, fitted, analytically derived, numerically simulated, statistically sampled and illustrative origins separately from observation mode. Record both input uncertainty and numerical error where known. Unknown is never zero. Exports must retain provenance in a sidecar and visible mode information in ordinary screenshots.

4 · First experiment — light trapped between two pieces of glass

Question Why can a transparent gap look black, and why does lifting the lens by just 137.5 nm reverse the centre?

Use a plano-convex spherical surface above a flat plate. Start at a 12 mm horizontal field, normal incidence, monochromatic 550 nm vacuum wavelength, ideal air index 1, equal glass indices 1.5, curvature radius 0.5 m, clear radius 5 mm and central gap 0. Ignore contact deformation, roughness, absorption, outer-surface reflections and finite coherence in this reference case. State these limitations in the inspector. Use the local parallel-film approximation in the small-slope region.

User journey Select the fourth dark ring, lock a bookmark to the plate there, orbit into a true-scale section and inspect the gap. Return overhead. Lift the lens while the bookmark remains fixed. Offer a separate tracking control to follow the moving intensity minimum. A fringe is not a material object.

CPU oracle and GPU implementation

For radial distance r, sphere radius R and central gap d, use the cancellation-resistant expression

h = d + r² / (R + sqrt(R² − r²))
δ = 4π n_gap h / λ_vac
ρ = ((n_glass − n_gap) / (n_glass + n_gap))²
F = 4ρ / (1 − ρ)²
reflected_fraction = F sin²(δ/2) / (1 + F sin²(δ/2))

This symmetric lossless film accounts for repeated internal reflections and the opposite signs of the two interface reflections. Compute transmitted fraction independently in the reference tests. Verify the sum is one. Implement the independent oracle with complex interface amplitudes. Keep raw linear reflectance available before exposure and tone mapping. Integrate over the pixel footprint when fringes approach the sampling limit. Verify against converged supersampling. Avoid fabricated moving photons and decorative waves.

At d = 0, dark order m has h = mλ/(2n_gap) and r = √(2Rh − h²). With a lift, replace h in the radius expression by h − d and omit orders outside the physical gap range.

|Order|Gap at minimum|Radius in mm|
|----:|-------------:|-----------:|
|1    |275 nm        |0.524404    |
|4    |1,100 nm      |1.048808    |
|9    |2,475 nm      |1.573211    |
|16   |4,400 nm      |2.097613    |
|25   |6,875 nm      |2.622013    |

At the centre, lifts 0, 137.5 and 275 nm yield reflected fractions 0, approximately 0.147929 and 0. Compare unfiltered point samples to the oracle before checking the camera output. A finite aperture can brighten the dark centre.

Observation path First ship an ideal intensity view and cross-section. Then add a declared diffraction-limited imaging approximation. For a spatially incoherent intensity imaging test use an Airy intensity point spread function and validate its first zero near 0.61λ/NA in object space. Do not apply that intensity kernel to a coherent complex field. Defer a general wave-optics camera until a separate coherent transfer test exists. Below optical resolution, the section still measures geometry.

Exit demonstration Change wavelength from 550 to 450 nm. Rings shift inward at fixed order and zero lift. The measured static gap at the plate bookmark remains unchanged. Save the run, reopen offline, repeat the probe and recover the same values.

5 · Expansion through independent experiments

Film · geometry and applied mathematics

Rebuild the two-ring catenoid at fixed ring radius 25 mm and separation D. Solve R = a cosh(D/2a) for the larger waist radius using a bracketed solver. Verify both boundary circles, vanishing mean curvature away from rims and critical D/(2R) ≈ 0.662743. At 27 mm separation expect a waist diameter near 40.71 mm. Render geometry directly. Above threshold report loss of equilibrium. A jump to two discs is a possible end state. Never animate rupture as a solved transient without a validated free-surface model.

Use this pack to prove that a mathematical object can be inspected through an experiment. A catenoid profile does not determine soap thickness. For interference require an independently declared thickness field and the correct air–film–air optical model. Do not copy the glass–air–glass parameters. Pure mathematical objects with no physical units remain explicitly mathematical.

Haem · structural biology and biochemistry

Import PDB 2DN1 from the archive, retain original identifiers, model, occupancy, alternate locations, assembly transforms, experimental method and resolution. Prefer mmCIF. Map author and label IDs explicitly. Convert ångströms to metres once. Build the biological assembly from deposited operations and verify the four globin chains and four haem sites. Allow an isolated chain A pocket with omissions listed.

Regression fixture using author IDs in the deposited coordinate frame, in ångströms:

HEM A 142 FE    40.164  29.186  15.187
OXY A 143 O1    39.051  29.107  16.621
OXY A 143 O2    38.262  28.183  16.839

Fe–O1 distance from those coordinates is 1.816966 Å. A ±0.00001 Å parser test checks arithmetic only. It says nothing about experimental certainty. Keep the 1.25 Å diffraction resolution separate. Provide full atomic radii, surface and selective clipping. Mark all element colours as artificial. A radius override must never alter measured centres.

Next add a red-cell membrane driven by a prescribed flow in a narrow channel. Verify area and volume drift, deformation and transit against a cited benchmark before promotion. Entering the protein is a representative transition. An oxygenated crystal alone cannot show oxygen binding kinetics, electron redistribution or an exact intracellular trajectory. Require separate models and validation for those capabilities.

Wire · electrical engineering, thermodynamics and light

First implement a straight uniform conductor with fixed end temperatures, constant conductivity k, cross-section A, length L and resistivity ρₑ. Drive with current I. For insulated sides and both ends at T₀, validate the steady solution T(x) = T₀ + I²ρₑ x(L−x)/(2kA²). Check total boundary heat flow equals I²ρₑL/A. Double current and confirm four times the excess temperature.

Then introduce temperature-dependent properties, transient heat capacity and radiative losses with measured emissivity data. Integrate emitted radiance over wavelength before display conversion. Distinguish exposure changes from physical heating. A helical filament additionally needs geometry, support losses and radiative exchange. Do not infer microscopic electron trajectories from macroscopic current. Add a separate electromagnetic field solver only for experiments that need wave propagation.

Further pack candidates

|Domain          |First defensible mechanism                 |Independent check before promotion                                                                              |
|----------------|-------------------------------------------|----------------------------------------------------------------------------------------------------------------|
|Chemistry       |Diffusion through a still liquid           |Gaussian spreading and conserved mass under declared boundaries                                                 |
|Crystallography |Vapour diffusion around a growing ice front|Mesh rotation test to reject grid-driven branches, mass balance and measured growth conditions                  |
|Acoustics       |Pressure pulse entering a second material  |Arrival time and reflected plus transmitted energy flux                                                         |
|Geophysics      |Elastic waves crossing a rock boundary     |Travel times and interface continuity with known material parameters                                            |
|Astronomy       |Transit of an opaque planet across a star  |Uniform-disc overlap and light loss before adding limb darkening                                                |
|Quantum physics |Finite one-dimensional well                |Eigenenergies and normalization. Display probability density with units and sampled detection events separately.|
|Fluid mechanics |Viscous flow in a straight tube            |Parabolic velocity and fourth-power radius dependence at fixed pressure drop                                    |
|Pure mathematics|Geodesics on a curved surface              |Great-circle distances on a sphere with explicit metric                                                         |

A new domain must supply a question, supported observables, a valid scale interval, assumptions, source rights, an intervention or explicit read-only status, an independent comparator and an example where the model fails. Avoid a universal field representation that forces every solver onto one grid.

6 · Ordered tickets for coding agents

Process dependencies in order. Separate changes that alter a numerical baseline from changes that approve it. Each pull request includes a reproduction command, a run receipt, failure tests and screenshots when appearance changes.

|Ticket |Depends on|Work and completion evidence                                                                                                                                       |
|-------|----------|-------------------------------------------------------------------------------------------------------------------------------------------------------------------|
|GNO-001|—         |Scaffold workspace, toolchain lock, formatting, lint, CPU tests and adapter probe. Record actual OS/GPU/backend. Demonstrate a headless run without a GPU.         |
|GNO-002|001       |Implement typed units, local frames, rational clock and immutable run IDs. Reject invalid dimensions and absolute-temperature misuse. Round-trip Å, nm and m.      |
|GNO-003|002       |Build rings CPU model and independent complex-amplitude tests. Emit the five radii and centre lift fixtures. Verify lossless energy balance.                       |
|GNO-004|002       |Implement anchored camera, reference-plane scale, stable picking and bookmarks. Add a nested-frame precision stress scene.                                         |
|GNO-005|003, 004  |Render the same snapshot overhead and in section. Compare raw GPU reflectance against CPU. Add footprint filtering and an aliasing regression scene.               |
|GNO-006|005       |Add lift, wavelength, split comparison, probe history and immutable export. Prove a fixed probe differs from a moving minimum.                                     |
|GNO-007|006       |Add an optical resolution test, instrument limitations and focus-plane calibration. Verify no false detail appears on optical zoom.                                |
|GNO-008|006       |Add pack schema, evidence, validation and replay. Inject missing files, bad units, malformed geometry and stale job completions.                                   |
|GNO-009|008       |Port catenoid as a separate equilibrium pack. Verify stable branch and unavailable transient controls. No geometry equations in the shell.                         |
|GNO-010|008       |Import 2DN1, add structural picking, clipping and contact distances. Generate a source receipt and verify assembly composition.                                    |
|GNO-011|009, 010  |Implement typed transitions. Test a valid registered transform, a rejected mismatch and a representative molecular jump with reversible navigation.                |
|GNO-012|008       |Implement wire steady-state and transient tests. Demonstrate time-step and mesh convergence and record energy residuals.                                           |
|GNO-013|011, 012  |Run a one-way coarse-to-fine wire transfer. Match boundary temperature, compare heat flux against the global solution and reject a deliberately inconsistent child.|
|GNO-014|007, 013  |Qualify desktop builds, offline replay, visual baselines, performance captures and reproducible export. Publish supported and unsupported claims per pack.         |

First merge objective GNO-001 through 003. A clean checkout must compute the optical fixture without a window. Start GNO-004 once frame interfaces are stable. Do not build distributed scheduling, an editor, a plugin marketplace or a general molecular dynamics solver in this milestone.

Proposed command contract

These commands are implementation targets. No executable ships with this plan.

cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p gnostic -- verify rings --cpu --receipt out/rings.json
cargo run -p gnostic -- open rings
cargo run -p gnostic -- replay out/rings.json --offline

Release gates and planning estimates

Assume two experienced engineers and part-time scientific review. These are estimates for planning, contingent on measured progress. Re-estimate after the first GPU and import tests.

|Gate                       |Indicative elapsed time from start|Demonstration                                                                |
|---------------------------|----------------------------------|-----------------------------------------------------------------------------|
|A · Numerical core         |Weeks 1–2                         |Headless ring fixture, unit tests and nested-frame stress test               |
|B · First usable instrument|Weeks 3–6                         |Select ring four, dive, lift, compare, change wavelength and replay          |
|C · Domain independence    |Weeks 7–10                        |Film and haem load through the same shell and provide honest scale boundaries|
|D · Coupled prototype      |Weeks 11–16                       |Wire transfer, validated playback and two desktop builds                     |

No estimate here includes full cell hydrodynamics, reactive quantum chemistry, general relativity or production mobile certification. Revisit funding after gate B based on the physical demo.

7 · Validation and performance budget

These are proposed acceptance thresholds. No performance is claimed in advance.

• Precision Place a local 0.182 nm separation in a frame nested under a parent displaced by 10¹¹ m. Local measured distance must remain within 10⁻⁶ relative error. Retain the pick within 0.5 physical pixels after 100 reciprocal zoom steps on a fixed plane. Test both 1× and 2× pixel ratios.
• Optics For 1,000 seeded point samples in the reference aperture require CPU absolute reflectance error below 10⁻¹⁰ against the independent oracle and GPU error below 5 × 10⁻⁵. Compare like sampling footprints. Verify analytic radii within 1 nm against the rounded table. Reject negative lifts or out-of-aperture samples.
• Transfer Start with a wire subinterval from 0.25L to 0.75L. Match edge temperatures and signed fluxes within 1% of the global peak excess temperature and peak flux respectively. Refine both grids twice and require decreasing discrepancy or a documented roundoff floor. Check a zero-current case with absolute bounds.
• Responsiveness Target p95 frame time ≤16.7 ms at 1920 × 1080 for the warmed rings scene on M3 Pro and RTX 5070 Ti Laptop class systems. Measure 60 seconds after warmup and record power mode. Target p95 input-to-visible-response below 50 ms. Report solver throughput separately. No blocking on readback in the navigation loop.
• Memory Begin with a configurable 512 MiB resident scene cache. Pin the active focus and most recent valid snapshot. Test cancellation, eviction, low-memory handling and a 15-minute zoom loop. Never lower physics accuracy silently to restore frame rate.
• Scientific review Require an independent equation, dataset or experiment for each promoted observable. Distinguish numerical verification from empirical validation. For the rings, collect a calibrated instrument image with actual wavelength, curvature, pixel pitch and contact uncertainty before claiming laboratory agreement. Fit parameters on one subset and report held-out radial residuals with uncertainty.
• Visual review Inspect linear output before tone mapping, section proportions, occlusion, scale accuracy and model-change disclosures. Use image comparisons for rendering regressions only. A beautiful image cannot establish correctness.

8 · Technical references and data intake

• Newton’s rings, reflected-light conditions · Check the small-gap limit separately from the spherical sag calculation.
• Ken Brakke, catenoid soap films · Stable and unstable branches and critical separation.
• RCSB PDB 2DN1 · mmCIF data · PDB coordinate fixture · Retain entry revision and deposited authorship.
• Red blood cell biomechanics review · Biological context. Choose a specific experimental benchmark before implementing the cell model.
• wgpu backends · Confirm support with the pinned release and device probes.
• Meep introduction · Future electromagnetic reference calculations. Evaluate licensing, discretization error and boundary conditions before integration.

Definition of done for the first public demonstration A reviewer can reproduce the dark-to-bright centre change, measure the gap at the original point, inspect the assumptions, recover the original state offline and identify precisely where simulated observation ends and reconstructed geometry begins.
