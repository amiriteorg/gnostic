gnostic · Engine implementation docket 02

Mandate Build a native scientific instrument with photorealistic 3D observation, continuous spatial navigation and coupled physics across 13 subjects.
Delivery state Specification for coding agents. The existing browser volume is a prototype. None of the native release gates below has been passed.
Priority Start with a working electronics experiment. Expand through shared contracts and verified boundary conditions. Preserve all 52 exploration stops.
Revision rule This section through §10 supersedes docket 01 for scope, sequencing and release criteria. The retained appendix supplies useful formulas, tests and original ticket IDs. Newton’s rings remains a calibration case. It does not count towards the 13 subjects.

1. First playable experiment

Open an exposed computer board under an adjustable studio light. Pick a copper pad supplying memory. Scroll into the plated barrel, orbit underneath the return plane and follow the selected net to a package contact. Pause on a memory access. Inspect the local supply waveform and the charge shared between a capacitor and a bit line. Zoom out and see where repeated reads heat the assembly. Change cooling, replay the identical workload and compare voltage drop, retention margin and temperature at the original bookmarks.

The first useful release can do this for a small reference board, one package and a representative memory test circuit. Every displayed result must identify the physical instance or the separate representative model it came from. A proprietary die image cannot establish connectivity. Use a designed test vehicle with known wiring for the continuous journey.

Definition of fully coupled Within a declared experiment, advance every material interaction needed for its target observables, including feedback, under one accepted time history. Declare approximations, ignored pathways and their error budgets. Resolve mutual feedback to convergence. A physical chain may have one-way edges when back-action is negligible at the target tolerance. Demonstrate that with a sensitivity run or report the limitation. A common playhead, synchronized particle motion or a temperature texture cannot satisfy this gate.

Scope across 13 subjects Deliver 13 independently testable packs and three integrated investigations in §7. Expose all in one application. Cross-domain interfaces need a physical connection. Do not invent reciprocal forces between a galaxy and a detector, or integrate a galaxy and a transistor at the same timestep. Full fidelity for every process at every scale is an open research problem. Qualify specific observables over stated ranges. Keep unresolved levels inspectable as references with a persistent status.

2. Migrate the working prototype

Baseline inputs are gnostic-studio.zip, gnostic-3D.html, gnostic-seven.html and gnostic-rings.html. The source archive is the build input for the browser prototype. Preserve an unmodified copy with its checksum. Proposed native paths below do not imply an existing Rust repository.

|Current source                                |Reuse                                                    |Replace or test                                                                                                                                                                               |
|----------------------------------------------|---------------------------------------------------------|----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
|`engine/main.js` data, select, build and check|Names, notes, four bookmarks per subject and camera tests|Convert numeric indices to stable pack and entity IDs. Export the manifest mechanically. Assert 13 × 4 unique stops.                                                                          |
|physics, biology, gravity, electronics        |Analytic fixtures and explicit parameter ranges          |Separate solver state from geometry. Every update closure gets classified as static, display-only, prescribed boundary, analytic or numerical.                                                |
|frame and zoom                                |Orbit, pan, focus, speed, scrub and keyboard intent      |Remove shared phase as a physical clock, normalized scene swaps and dual-target cross-dissolve from registered navigation. Measure the existing default views for comparison.                 |
|`engine/data.py`, mol.json, nerve.json        |Reference coordinates and 301-point cable trace          |Re-import original structures with chain, residue, atom, assembly, occupancy, alternate location and provenance. Preserve exact solver inputs. Compare against an independently refined run.  |
|`engine/ui`, make, generated_images           |Offline prototype, media examples and notes              |Keep a browser build as an optional viewer. Generated macro plates are composition references only. Never reconstruct geometry, device dimensions, material spectra or circuit nets from them.|

First work order. Build the original browser app in a disposable directory. Record screenshots with check(chapter, stop) at fixed viewport and phase. Check prototype indices 0–12 in §6 order, independent of navigation order. Store the fixture manifest, source notices, dimensions, hashes and expected failures. Keep browser and native outputs separate. Preserve hand edits and inspect local repository guidance before creating paths.

3. Native runtime and simulation contracts

Use Rust for the runtime, winit and wgpu for desktop presentation, WGSL for portable interactive passes, and a headless float64 CPU oracle. Start on macOS Apple Silicon and Windows discrete GPUs with Linux CPU CI. Probe capabilities. A software BVH or offline CPU path tracer must cover devices without hardware ray queries. Mobile playback follows desktop correctness. Integrate external solvers as versioned workers. Keep vendor formats, licenses and execution privileges outside the core.

|Proposed path                         |Sole responsibility                                                                  |Public test                                            |
|--------------------------------------|-------------------------------------------------------------------------------------|-------------------------------------------------------|
|`crates/units`, `frames`              |Dimensions, frame tree, physical clocks, exact local transforms                      |Unit rejection and large-offset atomic picking         |
|`crates/world`, `store`               |Immutable state, geometry versions, hierarchy, multiresolution chunks and checkpoints|Reload a branch after cache eviction                   |
|`crates/coupler`, `workers`           |Ports, rollback, event timing, conservation and convergence                          |Reject a stale or divergent exchange without publishing|
|`crates/navigation`, `observe`        |Focus anchors, cuts, sensors, probes and uncertainty                                 |Identical values before and after a camera move        |
|`crates/render`, `reference`          |Real-time PBR and independent high-sample reference                                  |Linear radiance comparisons                            |
|`apps/gnostic`, `apps/gnostic-cli`    |Interaction and reproducible headless runs                                           |Reopen the same receipt in GUI and CLI                 |
|`packs/<id>/`, `experiments/<id>/`    |Domain physics, bounds, calibration and scenario graph                               |Each pack passes its own falsification test            |
|`fixtures/`, `tests/system/`, `bench/`|Independent oracles, golden scenes and performance traces                            |Clean offline verification                             |

Contract to implement before a second solver

// Interface sketch. Use owned handles across process boundaries.
trait Participant {
    fn describe(&self) -> ModelSpec;
    fn checkpoint(&self) -> Result<StateRef, Fault>;
    fn restore(&mut self, state: &StateRef) -> Result<(), Fault>;
    fn propose_step(&self, now: Tick) -> StepLimit;
    fn trial(&mut self, window: Window, input: &Waveforms) -> Result<Trial, Fault>;
    fn commit(&mut self, trial: TrialId) -> Result<StateRef, Fault>;
    fn observe(&self, state: &StateRef, request: &Probe) -> Result<Sample, Fault>;
}

• ModelSpec declares equations, regime, spatial support, state variables, solver tolerances, determinism, boundary ports, numerical floors, timestep restrictions, restart capabilities and invalidation events.
• Each port carries quantity kind, unit, reference potential or sign, local frame, support mesh and orientation, intensive versus extensive semantics, sampling times and uncertainty. Voltage requires a reference node. Flux requires a normal. Map integrated quantities conservatively.
• Trial includes accepted internal steps, dense output or explicit samples, outgoing waveforms, ledger deltas, local errors, earliest discrete event and a candidate state digest. RunReceipt includes source/license IDs, geometry and material revisions, seeds, solver builds, mesh, numerical settings, platform, input digests, commit log and all acceptance reports.
• Serialize manifests as versioned JSON. Keep bulk fields chunked by space, time and refinement level. Implement typed local shared-memory buffers first. Use a bounded job queue, cancellation and generation IDs. Add out-of-process workers for reference solves. Validate data shape, ownership and finite values before mapping a buffer. No executable plugin code in specimen files.
• Keep an append-only event log and atomic checkpoint index. Freeze one generation for every rendered frame. Never mix predicted geometry with committed heat or voltage. On a worker crash, recover the last complete generation, report the failed participant and retain the prior valid image.

First integration fixture

{
  "schema": 1,
  "id": "board-read-01",
  "clock": {"tick_s": "1e-15", "first_window_ticks": 10000},
  "participants": ["supply", "pcb", "package", "dram", "heat"],
  "ports": [
    ["supply.out", "pcb.in", "electrical_pair"],
    ["pcb.out", "package.in", "electrical_pair"],
    ["package.out", "dram.vdd", "electrical_pair"],
    ["pcb.loss", "heat.board", "energy_J"],
    ["package.loss", "heat.package", "energy_J"],
    ["dram.loss", "heat.die", "energy_J"],
    ["heat.local_T", "pcb.temperature", "temperature_K"],
    ["heat.package_T", "package.temperature", "temperature_K"],
    ["heat.die_T", "dram.temperature", "temperature_K"]
  ],
  "probes": ["pcb.pad.V", "dram.BL.V", "heat.die_T"]
}

Define electrical_pair as shared terminal voltage relative to the paired return plus equal and opposite currents. Test with 1 V DC source, 50 Ω source resistance, 100 mm lossless line at 50 Ω with effective relative permittivity 3 and a matched dummy load first. Verify 0.5 V first arrival near 578 ps. Then replace the dummy with a power network and explicit DRAM fixture, reinitializing equilibrium. Never use the matched voltage as the DRAM supply assumption. Thermal tests start at 300 K with documented convection and a second insulated limit case.

4. Coupling algorithm and time machine

Begin with one monolithic reference circuit and a partitioned replica. Split only where solver ownership or resolution warrants it. Assign each loss mechanism to exactly one participant. Solve a strongly connected component together. Topologically order the remaining directed graph.

choose window end from participant limits, next input edge and requested sample
checkpoint all mutable participants, random streams, buffers and event queues
predict boundary waveforms from accepted history
repeat up to 12 outer iterations
    restore checkpoint before every trial, including integrator histories
    subcycle each solver on its stable grid to the same window end
    if an earlier event occurs, roll back everyone and split at that event
    transfer conservative flux integrals and time-resolved effort variables
    check interface residual, state increments, local errors and conservation
    if all pass, prepare every candidate then publish one atomic generation
    otherwise relax updated waveforms and iterate
on failure halve the window, invalidate all dependent trials and retry
after 8 reductions or the configured minimum step, stop with diagnostics

• Start block Gauss–Seidel with bounded relaxation. Add Aitken acceleration only after failing and oscillatory fixtures are covered. Use a coupled Newton solve or merge partitions when stiffness defeats iteration. A worker without rollback is limited to replay or an independently justified one-way edge.
• On a common temporal grid use maximum normalized residual |a−b|/(absolute tolerance + relative tolerance × max(|a|,|b|)). Require ≤1 per interface. Start at relative 10⁻⁴ and absolute 1 µV, 1 nA, 1 mK for board-scale comparisons. Override floors per regime, especially tunnelling currents. Require event agreement at integer ticks, a separate local truncation check and a full-step versus two-half-step comparison. These are engineering targets pending calibration.
• Ledger signed energy entering minus leaving minus change in stored energy. Include electrical storage, elastic work, radiation, chemistry and heat as applicable. Count internal exchanges once on each side with opposite signs. Require imbalance ≤0.1% of gross exchanged energy over the declared validation interval plus a documented absolute floor. Independently audit charge, mass, stoichiometry and angular momentum wherever relevant. Test zero input, reversed normals and a deliberately duplicated heat term.
• Couple fast electrical events to slow heat with integrated joules per thermal window. Recompute the fast solve if updated temperature changes loss outside tolerance. Qualify cycle averaging against explicit repeated cycles. A reduced model must declare its training range, holdout errors and fallback. Never extrapolate silently.
• Slow motion uses accepted simulation time. Store rational time units per run, integer ticks and separate presentation and exposure clocks. Offer physical seconds per wall second, 0.01× to 2× relative rate, single accepted step, freeze, backward seek, repeat region and frame export. Rewind restores a checkpoint and replays events. Never reverse dissipative physics. Avoid interpolation across discontinuities or topology changes.
• Distinguish solve, precomputed replay, validated reduced model, static data and parameter sweep in the HUD. A slow solver displays its actual progress and last committed time while orbiting stays responsive. Parameter edits branch history and invalidate dependent cached results. Camera edits cannot change state. Compare two runs at identical physical times and probe coordinates.

5. Photorealistic observation and continuous zoom

Coordinate system. Use metre-based local float64 frames with integer tile origins and separately stored local offsets. Compose differences through the nearest shared ancestor. Upload camera-relative geometry to GPU float32 only after rebasing. Use a reversed depth buffer and local depth partitions where needed. Annotate detector and sky coordinates separately. A perspective scale is valid on the focus plane only.

Anchor. Store specimen, instance, frame, material point or surface barycentric coordinates, mesh revision, sample time and covariance. Follow deformation via the material map. Reproject to descendants with explicit source correspondence. If a fracture destroys the point, report detachment and offer both fragments. Pan and orbit around the selected feature. Support six-axis free flight, cursor and pinch zoom, interior clipping, section thickness, arbitrary bookmarks and restoring the previous focus. Collision bypass changes visibility only.

Streaming. Drive zoom by continuous logarithmic field width. Use projected error, prefetch adjacent bricks, parent fallback and hysteresis. Start refinement at 1.25 pixels and coarsen below 0.65. Keep mapped parent and child in identical coordinates. Replace tessellation with shared edge constraints and geometric morphs only where correspondence is known. A field uses conservative restriction and verified prolongation. Never blend independent solutions for visual continuity. A valid probe always reads its physical sample support. Camera refinement does not launch a new physical branch.

Crossing a scale. Require shared specimen ID, transform, uncertainty, time interval, matched boundary conditions and overlap tests. Pass a fixed pad through board, via, bump and die hierarchy using actual CAD placement. If a microscopic arrangement is statistically sampled, retain its seed and show a conditioned-model border. For unrelated specimens require an explicit example link and reversible breadcrumb. Never depict a specific protein appearing from unmeasured tissue or a fabricated nanometre map of a commercial CPU. The no-gap requirement applies to registered regions. Missing data ends physical descent.

Rendering work order

1. Import dimensioned solids and layer stacks with preserved part IDs. Tessellate CAD with pixel error bounds. Instance memory cells and atoms. Stream sparse volumes. Verify handedness, film thickness, closed interfaces, mesh normals and ID picking before shading.
2. Build an offline spectral reference integrator with physically normalized emitters, multiple importance sampling, reflection and refraction, conductor optical constants, dielectric dispersion, heterogeneous volume transport and sensor response. Store linear high-dynamic-range frames, depth, normals, instance ID and variance. Validate vacuum, diffuse furnace, Fresnel slab, inverse-square light, absorbing volume and calibrated colour target.
3. Build interactive clustered PBR, image-based lighting, reflection/transmission, local shadows and adaptive volume integration. Add ray-based refinement while stationary. Reject temporal history when material ID, time, topology or scale changes. Compare against independent converged reference images. Disable denoising for measurement passes.
4. Model actual optical instruments separately. Feed field amplitude and phase through wave optics for coherent imaging. Use intensity point-spread functions only where justified. Apply exposure integration, spectral response, photon statistics, read noise, saturation and display transform in order. Separate a diffraction-limited observation from a virtual cutaway. Require explicit labels for false colour, stylized molecular surfaces and flux maps.
5. Art direction for electronics includes etched copper sidewalls, realistic solder menisci, pad openings, laminate weave, silicon passivation, oxide interference and lens sag. Derive dimensions from fabrication data. Procedural microtexture must respect feature size and measured roughness. No baked signal glow. Offer a switch between optical appearance and field overlays with units, limits and legends.

Render gates. Test at normal and grazing angles, in motion and at rest. For first calibrated fixtures require ≤2% normalized linear radiance RMS against a converged reference with reported Monte Carlo uncertainty. Inspect saturated highlights separately. Require no artificial luminance jump over 2% at a registered LOD switch on a stationary test scene. Run 100 inward/outward traversals, <0.5 physical pixel focus drift, original entity recovered, and no scientific value changes from camera motion. Reject any unlabelled scale exaggeration.

6. Thirteen pack contracts

Every P ticket owns packs/<id>/ with manifest, source receipts, geometry compiler, solver adapter, observation operators, four camera anchors, one intervention, independent baseline, convergence report and failure fixture. Index is the original browser chapter ID. Treat dimensions below as fixture parameters. Record their sources before claiming device-specific accuracy.

P00 · electricity · Cable / Signal / Power / Skin

• Import dielectric and conductor cross-sections, termination and material properties. Solve the lossy telegrapher equations with frequency-dependent RLGC. Compare selected discontinuities against a resolved Maxwell solve with absorbing boundaries and a grid refinement study.
• Exchange terminal waves with the PCB. Deposit conductor and dielectric losses into heat. Return conductivity and permittivity as functions of temperature. Integrate the Poynting vector over a section and compare to terminal power. Use actual impedance from geometry. A specified 50 Ω line needs compatible dielectric and radii.
• Change termination. Recover zero reflection when matched and opposite reflection signs for open and short. At 1 GHz, 58 MS/m and relative permeability 1, check copper skin depth near 2.09 µm. Match analytic attenuation and delay to 1% in the uniform test. Do not equate carrier drift with wave speed.

P01 · muscle · Bundle / Sarcomere / Motor / Pocket

• Drive an excitable fibre with a declared neuromuscular junction model, excitation–contraction coupling, calcium release and uptake, calcium-dependent cross-bridge states, series elasticity and a force-balance solver. Exchange force and velocity with the mechanical load. Return length and strain rate to kinetics. Track ATP consumption, work and dissipated energy with one chemical reference.
• Fit rates on a named dataset and reserve twitch and force–velocity curves for evaluation. Change load at fixed stimulus. Check populations sum to one, nonnegative occupancy, volume preservation in the incompressible limit and zero external work during isometric contraction.
• Keep 1VOM as an inspected, static analogue. Animate molecular transitions only from compatible measured states or validated dynamics with stated uncertainty. A rigid interpolation cannot validate chemical timing. The sarcomere is the first predictive scale until independent molecular calibration exists.

P02 · copper · Wire / Slip / Plane / Core

• Begin with finite-strain elastoplastic bending and unloading. Add a measured grain map and FCC crystal plasticity. Couple resolved shear to local dislocation dynamics and return plastic slip to the continuum. Pass plastic dissipation to heat and temperature to mobility. Couple deformed cross-section and contact pressure into conductor resistance.
• Use an independently verified atomistic patch to estimate a local constitutive response under declared boundaries. Match traction, displacement and energy in an overlap band. Treat the old arctangent profile as a manufactured test only. Resolve partial dislocations before claiming a copper core reconstruction.
• Verify zero permanent strain below yield, mesh-converged residual curvature, dissipated work ≥0 over an unloaded cycle and a perfect lattice translation near 0.256 nm for the reference lattice. Change bend radius and compare springback against held-out data.

P03 · magnetism · Coil / Domains / Wall / Moments

• Couple a winding circuit to the magnetoquasistatic field. Return flux linkage and induced voltage to the same circuit. Supply local field, stress and temperature to a Landau–Lifshitz–Gilbert patch with exchange, demagnetization and anisotropy. Return averaged magnetization with consistent demagnetizing-field ownership.
• Refine below the material exchange length and test step convergence. Check unit magnetization length, damping at zero drive, Faraday sign and stored plus dissipated energy. Compare the 180° wall with the uniaxial analytic limit. A real iron sample requires its own anisotropy, geometry and pinning data.
• Sweep current and reverse it. Compare hysteresis against independent material data. Render Kerr contrast through a calibrated observation model. A local moment glyph is a field encoding.

P04 · nerve · Fascicle / Impulse / Channel / Filter

• Preserve the original unmyelinated Hodgkin–Huxley fixture. Independently solve the cable with an implicit spatial method and bounded gate updates. Pass membrane potential to channel kinetics and ionic currents back into the cable. Add nodal and internodal compartments before claiming myelinated propagation.
• Baseline is 3 cm, 301 sites, 0.001 ms integration step, 0.02 ms saved interval and 6.3 °C. Test resting stability, stimulated propagation, refractory response, boundary effects and <2% change in arrival time on mesh and timestep refinement. Changing playback speed cannot change propagation speed.
• Human Naᵥ1.7 structure 6J8J and the squid cable are separate contexts. Preserve the blocked-state label. Use a matched species and physiological calibration for the motor pathway. A sensory channel does not establish a motor neuron’s parameters.

P05 · tunnelling · Probe / Apex / Atoms / Barrier

• Solve a biased barrier with a transfer-matrix reference. Use the low-bias exponential envelope only within a tested interval. Exchange gap and bias for tunnelling current. Feed current error into a finite-bandwidth height controller with actuator limits, sampling delay and saturation. Return actuator motion to the gap.
• Increase the gap by 0.1 nm at 4 eV effective barrier height. The low-bias model predicts a current ratio near 0.129. Compare to the analytical approximation independently. Test a flat sample, a known terrace step and feedback instability. Stop the model at contact.
• Add a local density-of-states dataset before interpreting atomic contrast as electronic structure. Display density and measured current separately. No inferred particle trajectory.

P06 · gravity · Field / Paths / Ring / Arc

• Supply a mass model, distances, source spectrum and motion. Integrate null geodesics for the declared metric or solve the weak-field lens map within its verified regime. Use an adaptive ray bundle near critical curves. Provide a freely navigable 3D light-path view and a detector plane with angular calibration.
• Transfer spectral radiance and arrival times to P11. Include redshift and cosmological time factors where applicable. Detector back-action is neglected under the test-light assumption. A static lens has no physical sweep duration. Label a moving-source scenario with its own clock.
• For a singular isothermal sphere with Einstein radius 1 arcsecond verify the aligned ring, image parity and two-image positions β ± θE for 0 < |β| < θE. Check surface brightness conservation at matched frequency in the static model. Compare integrated flux under adaptive refinement. Never use an exaggerated ray diagram for astrometry.

P07 · CPU · Package / Core / Wiring / Gate

• Choose a redistributable small processor design with RTL, test programs, process rules, layout, timing library, extracted parasitics and package placement. Maintain stable links from instruction to switching event, cell instance, pin, net, via and geometry. Synthesize and route a real test block. Mark any separately drawn chiplet overview as a reference.
• Simulate instruction execution and event timing. Feed switching traces through a characterized cell power model into the supply network. Return rail droop, temperature and delay to timing, leakage and clock policy. Use transistor-level simulation for selected paths, replacing the equivalent lumped load in those regions.
• Compare architectural state to an independent instruction simulator. Compare inverter delay, switching energy and supply current to circuit reference under voltage and load sweeps. Verify no simultaneous detailed and aggregate power charge. Use a calibrated device solution before displaying a physical inversion-density field.

P08 · DRAM · DIMM / Bank / Row / Cell

• Model the controller, command legality, precharge, row activation, bit-line sharing, differential sensing, restore, leakage and refresh. Couple access device, cell and bit-line capacitance in a transient circuit. Return sense margin, completion, current waveform and error status. Feed local supply and die temperature back into retention and timing.
• First fixture uses 25 fF at 1 V and 250 fF at 0.5 V. Before amplification recover 0.54545 V within 0.1 mV for ideal charge sharing. Repeat with a zero bit for 0.45455 V. Check charge conservation, read disturbance, restoration and loss of margin as refresh is delayed.
• Route one byte from a controller address through bank and row to a cell and back. Represent the access device and capacitor as connected geometry. Disclose reduced array size and data-dependent current assumptions.

P09 · GPU · Board / Die / Cluster / Warp

• Implement a trace-driven compute model or adapter with instruction events, predicates, dependencies, memory requests and resource contention. Couple queues to P08. Return data and stalls. Feed switching activity to power domains and local temperature back to voltage/frequency policy.
• Reference kernel uses 32 logical lanes, branch at lane 12 and a verified output buffer. Require masks of 12 and 20, reconvergence and identical scalar results under timing changes. Use timing counters only for the hardware and configuration measured. A logical mask is an overlay, never a physical arrangement of transistors.
• Vary memory latency. A dependent kernel must change timing while an independent workload should respond according to its dependencies. Check memory transactions and energy against held-out traces.

P10 · PCB · Board / Stack / Via / Trace

• Import a versioned KiCad test board, footprint placements, pad stacks, drill information, layer materials and net identities. Cross-check artwork and drill outputs. Require physical copper connectivity and a real return path. Build plated barrels, antipads, solder, dielectric and mask. Exploded inspection never modifies simulation spacing.
• Extract RLC and frequency-dependent line or passive network models. Solve the package and board power distribution network with P00 and device ports. Exchange heat with planes, vias and cooling boundaries. Return temperature-dependent resistance, geometry changes and optional magnetic component response.
• Verify 100 mm propagation near 578 ps for effective permittivity 3, matched reflection, DC drop, via resistance and net continuity. Change a return path and compare TDR response against a refined field solve or fixture. Check passivity before connecting imported networks.

P11 · camera · Sensor / Mosaic / Pixel / Exposure

• Import lens sag, refractive indices, field angle, colour filter transmission, microlens geometry, quantum efficiency and pixel pitch. Propagate spectral irradiance into silicon. Use a wave-optics patch when features approach wavelength. Couple optical absorption to carrier generation, potential and transport, transfer gate, floating diffusion, readout and ADC. Couple power and temperature to dark current and gain.
• Distinguish photons incident at the package from those already at the photodiode. Apply optical loss once. Integrate over rolling or global shutter exposures, with reproducible photon statistics, clipping and read noise. Preserve linear raw data before demosaicing or tone mapping.
• With 2 × 10⁶ photons/s at the diode, 70% efficiency and 10,000 electrons full well, expect 1,400 electrons at 1 ms and saturation near 7.14 ms. Verify dark frame, flat field, shot-noise variance and RGGB orientation. Compare predicted point-spread function and signal transfer to calibrated measurements.

P12 · NAND · SSD / Stack / String / Trap

• Model logical request, address translation, queueing, page and block operations, vertical string selection, pass biases, read reference and ECC. Implement a calibrated trap-occupancy model coupled to electrostatic threshold shift. Return sense current, latency, corrected data and power. Feed voltage, wear state and temperature back to transport and retention.
• Validate a small synthetic string before aggregating pages. Check bounded occupancy, the direction of threshold shift for electron trapping, inhibited-cell behaviour, read margin and data after reset. Vary temperature and compare retention curves only inside a measured calibration range.
• Link a stored frame back to its original bytes through the controller. A schematic concentric cylinder establishes geometry only. Do not infer write time or durability from a colour ramp.

7. Integration investigations and release tests

|ID                           |Real connection                                                                                                                                             |Intervention                                                                                          |Pass condition                                                                                                                                                                                                          |
|-----------------------------|------------------------------------------------------------------------------------------------------------------------------------------------------------|------------------------------------------------------------------------------------------------------|------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
|X1 · Powered imaging computer|P00 source and P03 inductor feed P10 with P02 copper. P11 sends raw pixels through P08 to P09, with P07 controlling P12.                                    |Replay identical input under two thermal boundaries. Introduce a calibrated trace resistance change.  |Recover the expected frame bytes. Trace every request and energy contribution. Show changed junction temperatures and supply waveforms. Feed them back into delays and errors. Compare coupled and frozen-feedback runs.|
|X2 · Motor unit              |P04 matched motor axon drives a junction, muscle membrane and P01 contractile unit. A load sensor can close an explicitly modeled controller loop.          |Increase load at a fixed stimulus, then change stimulation frequency.                                 |Recover conduction latency, calcium response, force and work. Demonstrate load-dependent shortening. Show no output with excitation disabled. A controller is only enabled when its delay and sensor are defined.       |
|X3 · Two instruments         |P06 supplies radiance to P11 and the X1 recording chain. Separately, P05 scans a prepared P02 surface through a P10 current amplifier and P07 feedback task.|Move the source off axis. In the independent scan, cross a known surface step at two controller gains.|Compare ring position and photon counts before and after readout. Verify the tip follows the step with predictable lag and no collision. Keep the two input datasets independent.                                       |

End-to-end order. Use synthetic boundary sources first. Replace one with a live participant at a time. At each replacement, compare the reduced case, a refined small case and a negative control with feedback disabled. Record sensitivity, residuals, accumulated drift, wall time and memory. No subject is complete because its four cameras work.

Evidence levels. L0 illustration, L1 dimensioned geometry or deposited static state, L2 verified isolated solver, L3 converged coupled scenario, L4 independently validated within a specified experimental range. Grade each observable separately. Display numerical uncertainty and measurement uncertainty separately. An unknown value remains unknown. Block automatic promotion. Require a reproducible report and independent reviewer for L3 and L4. Photorealism grants no evidence credit.

8. Execution queue

These tickets replace the original order. Dependencies listed here are required for integration. Independent pack research and source acquisition can start immediately. Each ticket lands as a small reviewed change with a failing fixture first, implementation, checks and reproduction notes. Never mark a worker complete solely on screenshots.

|ID |Owner          |Depends on   |Acceptance artifact                                                                          |
|---|---------------|-------------|---------------------------------------------------------------------------------------------|
|E01|migration      |—            |Frozen baseline, license register, 52-stop manifest and failure inventory                    |
|E02|runtime        |E01          |Workspace, versioned schema, unit checker, CI and offline fixture reader                     |
|E03|geometry       |E02          |P10 reference board, net IDs, hierarchical transforms and dimensional audit                  |
|E04|solver         |E02          |Participant runner, rollback, event splitting, monolithic versus partitioned circuit         |
|E05|graphics       |E03          |Headless path reference, PBR viewport, calibrated material ball and via section              |
|E06|navigation     |E03          |Continuous pad-to-barrel traversal with picking, eviction, bookmark and resize tests         |
|E07|circuits       |E04          |P00 matched line, P08 one-bit read, reference circuit traces                                 |
|E08|thermal        |E03, E04, E07|P10 coupled board-read fixture with reversible thermal intervention and ledger               |
|E09|application    |E05, E06, E08|First playable §1 journey, pause, slow motion, branch comparison and export                  |
|E10|graphics       |E09          |Camera model, optical calibration, volume streaming and film reference                       |
|E11|compute        |E09          |P07, P08, P09, P12 transaction replay, stalls and independently checked bytes                |
|E12|materials      |E09          |P02 deformation and P03 winding feedback with loss ownership tests                           |
|E13|imaging        |E10          |P06 to P11 radiometry plus raw detector tests                                                |
|E14|instrumentation|E09, E12     |P05 scan loop with test amplifier and measured delay                                         |
|E15|physiology     |E04, E06     |P04 and P01 matched excitation and load fixtures with provenance                             |
|E16|integration    |E11, E12, E13|X1 workload with supply, thermal and memory feedback                                         |
|E17|integration    |E15, E10     |X2 validated replay and camera moves during simulation                                       |
|E18|integration    |E14, E16     |X3 dual instrument tests, reproducible on a clean worker                                     |
|E19|release        |E16, E17, E18|All 13 pack reports, 52 anchors, support matrix, reproducible offline bundles and limitations|

Start now. E01 owns the baseline. E02 owns public types and schema review. After E02, E03 and E04 can proceed in parallel. Freeze only the minimal shared interfaces needed by E07. Keep pack-specific dependencies out of the core. If rights, measurements or compute are unavailable, ship a synthetic reference with a visible evidence ceiling and record the precise missing input. Never lower a gate to meet a date.

Legacy crosswalk. GNO-001/002/004/008 map to E01–06. GNO-003/005/006/007/009 become optical acceptance fixtures in E09–10. GNO-010/011 map to E06 and E15. GNO-012/013 become thermal transfer tests in E08. GNO-014 becomes E19. Previous 16-week estimates applied to a much narrower prototype and must not be used for this release. Estimate remaining work after E09 using measured solver throughput and data availability.

Command contract for agents

Commands below are targets to implement. A successful verify must exit zero only after named gates pass. The first failing assertion must report case, units, expected value, actual value and source snapshot.

cargo test --workspace --locked
cargo run -p gnostic-cli -- audit fixtures/browser --expect-stops 52
cargo run -p gnostic-cli -- verify board-read-01 --backend cpu --refine 2
cargo run -p gnostic-cli -- run board-read-01 --out runs/base
cargo run -p gnostic-cli -- branch runs/base --set heat.h_W_m2K=25 --out runs/cooled
cargo run -p gnostic-cli -- compare runs/base runs/cooled --align physical-time
cargo run -p gnostic -- open runs/base --offline
cargo run -p gnostic-cli -- verify all --require-ledgers --report out/qualification

9. Qualification and failure policy

• CI per change. Format, lint, unit checks, JSON schema round trip, dimensions, finite values, restart, deterministic seeds, analytic fixtures and changed pack tests. Compare floating-point results with documented tolerances across GPUs. Bit equality applies only where deterministic arithmetic is guaranteed.
• Nightly. Run each solver on at least three spatial and temporal resolutions separately. Estimate observed convergence or report a nonsmooth limit. Inspect local peaks and integrated observables. Compare partitioned output with independent monolithic or laboratory baselines. Randomize worker completion order. Simulate cancellation, stale tiles, disk pressure, corrupted checkpoints and loss of a GPU.
• Per release. Reproduce all 52 anchors, continuous registered journeys, time scrub and branch isolation. Audit every model handoff, archive citation, material license, source digest, calibration file and discrepancy. Include a human-readable report of unavailable mechanisms and explicit unsupported device claims.
• Provisional performance targets. 1920 × 1080 interactive preview on an M3 Pro and a plugged-in RTX 5070 Ti Laptop system. Measure p50, p95 and p99 for 60 seconds after warmup. Aim at p95 ≤16.7 ms on the reference board, ≤33.3 ms on dense volumes, and input response under 50 ms while workers run. Benchmark reference rendering and simulated seconds per wall second separately. No promise of live full-resolution solves.
• Memory. Start with 512 MiB of streaming cache, hard budget configurable per device. Track transient BVHs, render history, timeline storage and solver memory independently. Test one-hour exploration and seeking. Reduce shading samples or evict unpinned resources under pressure. Never alter solver precision or replace missing evidence to keep animation smooth.
• Performance fallback. Persist precomputed, converged windows for heavy patches. When a parameter leaves the recorded envelope, require a new solve or label the region unavailable. All exports carry run ID, observation mode, absolute scale, frame time, playback ratio and evidence level.
• Delivery. Provide signed builds where credentials exist, standalone unsigned developer builds otherwise, source, lockfiles, scripts, checksums, attribution, portable experiment bundles and a tested offline replay. The browser viewer may advertise only its supported subset.

10. Implementation references

Use primary sources to qualify methods. Version-pin external tools after a compatibility and license check. These references do not establish calibration for a particular chip or specimen.

|Area                    |Starting point                                                                                                                                                                                                      |First use                                                                     |
|------------------------|--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|------------------------------------------------------------------------------|
|Rendering               |[Physically Based Rendering, 4th ed.](https://www.pbr-book.org/4ed/Light_Transport_I_Surface_Reflection) · [wgpu backends](https://docs.rs/wgpu/latest/wgpu/struct.Backends.html)                                   |Transport reference and adapter probes                                        |
|Coupling                |[preCICE](https://precice.org/) · [openPMD](https://www.openpmd.org/)                                                                                                                                               |Evaluate exchange and field interchange conventions before adding dependencies|
|Circuit and layout      |[ngspice](https://ngspice.sourceforge.io/docs.html) · [OpenRCX](https://openroad.readthedocs.io/en/latest/main/openroad/rcx/README.html)                                                                            |Reference transients and rule-based parasitic extraction                      |
|PCB and memory          |[TI LVDS guide](https://www.ti.com/lit/ug/snla187/snla187.pdf) · [DRAM latency study](https://www.cs.toronto.edu/~pekhimenko/Papers/aldram-hpca21.pdf)                                                              |Signal integrity and DRAM mechanisms                                          |
|Compute and storage     |[CUDA programming guide](https://docs.nvidia.com/cuda/cuda-programming-guide/03-advanced/advanced-kernel-programming.html) · [Kioxia charge traps](https://www.kioxia.com/en-jp/rd/technology/topics/topics-95.html)|Logical execution and charge-trap geometry                                    |
|Imaging                 |[Sony backside illumination](https://www.sony-semicon.com/en/technology/is/back-illuminated.html) · [lensing notes](https://www.astro.sunysb.edu/lattimer/AST390/gr_lens.pdf)                                       |Sensor stack and analytic image positions                                     |
|Structure and physiology|[1VOM](https://www.rcsb.org/structure/1VOM) · [6J8J](https://www.rcsb.org/structure/6J8J) · [Hodgkin and Huxley](https://doi.org/10.1113/jphysiol.1952.sp004764)                                                    |Static structural fixtures and excitability equations                         |
|Fields and materials    |[Micromagnetics](https://smfi.unipr.it/sites/smfi/files/2024-05/Valeriy_Slastikov-Lecture1.pdf) · [STM](https://web.stanford.edu/group/photontheory/STM.html)                                                       |Domain-wall and tunnelling limits                                             |

────────

Appendix · Retained benchmarks from docket 01

The material below is historical. Keep the numerical examples for regression. The work queue, product scope, estimates and first release definition above take precedence.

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