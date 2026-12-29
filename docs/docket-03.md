gnostic · Engine implementation docket 03

Mandate Build a native scientific instrument with photorealistic 3D observation, continuous spatial navigation and coupled physics across 13 subjects.
Delivery state Specification for coding agents. The existing browser volume is a prototype. None of the native release gates below has been passed.
Priority Start with a working electronics experiment. Expand through shared contracts and verified boundary conditions. Preserve all 52 exploration stops.
Revision rule This section through §13 supersedes docket 01 for scope, sequencing and release criteria. The retained appendix supplies useful formulas, tests and original ticket IDs. Newton’s rings remains a calibration case. It does not count towards the 13 subjects.

Research index See §11 for the engine shortlist, §12 for papers and reproduction tasks, and §13 for six comparisons. The companion gnostic-source-register.csv contains 106 unique linked entries, including 28 papers and one thesis.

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

11. Engine selection and code to study

Revision 03 decision. Build a small native instrument around independently qualified scientific workers. Keep the world model, persistent specimen IDs, scale transitions, time history, units, validation and interaction in gnostic. Borrow solvers and rendering algorithms where independent references exist. An engine that produces a beautiful picture and a solver that predicts a voltage require different evidence.

These are proposed evaluations based on primary publications, official documentation and source repositories. No tool here has passed a gnostic benchmark merely by being listed. The companion CSV is a work queue. Copy the relevant rows into the owning ticket, pin a revision and record a test result.

11.1. Start with these decisions

|Decision             |Preferred first experiment                                                                                                                                   |Reason to change course                                                                                                            |
|---------------------|-------------------------------------------------------------------------------------------------------------------------------------------------------------|-----------------------------------------------------------------------------------------------------------------------------------|
|Interactive rendering|Retain Rust and wgpu. Build one board-to-via cutaway with stable object IDs and a linear framebuffer.                                                        |If frame time or platform support fails, benchmark Filament on identical geometry and lighting. Keep picking and units independent.|
|Optical reference    |Run Mitsuba 3 offline on CPU for one metal and glass scene. Reproduce in pbrt-v4 using matched scattering conventions.                                       |If a material, polarization or spectral mode differs, narrow the shared fixture and document the missing physics.                  |
|Circuit truth        |Run a standalone ngspice netlist before writing a live adapter. Compare with analytic charge sharing and Xyce on supported devices.                          |If a solver cannot restore internal state, keep it as an offline oracle. A waveform export alone cannot close a feedback loop.     |
|Coupling             |Keep one deterministic monolithic toy system. Compare a partitioned worker implementation with preCICE on the same toy.                                      |Promote preCICE for supported field coupling only after rollback, conservation and packaging pass.                                 |
|Thermal solve        |Start with a conservative finite-volume slab. Use MFEM or MOOSE as an independent spatial reference.                                                         |Add PETSc or hypre only after profiling identifies linear algebra as the bottleneck.                                               |
|Processor and memory |Route a small Ibex test configuration. Use Ramulator 2.0 for command scheduling and a separate circuit model for the selected DRAM bit.                      |A missing mapping terminates physical zoom. A trace-driven experiment remains useful with its evidence label.                      |
|Large datasets       |Keep the local chunk store until measured access patterns justify another format. Test OME-Zarr for registered microscopy and openPMD for particle histories.|Reject any conversion that drops physical axes, time, component staggering, sparse topology or precision.                          |

11.2. Compute engines and numerical infrastructure

Each line identifies a specific action. Pilot belongs in the first relevant milestone. Compare is an independent benchmark. Study is design guidance or a later option. Data is a calibration or interchange input. The ratings below indicate intended roles, not measured performance.

|Owner|Role   |Source                                                                                                           |First experiment                                                                                                                             |
|-----|-------|-----------------------------------------------------------------------------------------------------------------|---------------------------------------------------------------------------------------------------------------------------------------------|
|E04  |Pilot  |[preCICE](https://precice.org/docs/couple-your-code/step-by-step/implicit-coupling/)                             |Checkpoint and repeat one coupled timestep. Verify that a rejected iteration leaves no committed state.                                      |
|E04  |Compare|[FMI co-simulation specification](https://github.com/modelica/fmi-standard/blob/main/docs/4___co-simulation.adoc)|Map time negotiation, early return and state restore to the worker contract. Discover optional capabilities per model.                       |
|E04  |Pilot  |[SUNDIALS IDA](https://sundials.readthedocs.io/en/v7.5.0/ida/Introduction_link.html)                             |Use an index-one circuit DAE. Compare consistent initialization, event restart and charge residuals with the monolithic oracle.              |
|E04  |Compare|[PETSc TS](https://petsc.org/release/manualpages/TS/)                                                            |Benchmark implicit stepping of the coupled electrothermal mesh. Record nonlinear iterations, Jacobian assembly and rejected steps.           |
|E08  |Pilot  |[MFEM](https://mfem.org/parallel-tutorial/)                                                                      |Recompute a board and via thermal problem with mesh refinement and integrate outward heat flux.                                              |
|E08  |Compare|[MOOSE](https://mooseframework.inl.gov/moose/getting_started/examples_and_tutorials/examples/ex03_coupling.html) |Compare a coupled temperature and conductivity case against the partitioned solution. Keep solver inputs and boundary conditions independent.|
|E08  |Compare|[deal.II](https://github.com/dealii/dealii/blob/master/README.md)                                                |Study adaptive finite elements on the same via, including transfer error after local refinement.                                             |
|E08  |Study  |[hypre](https://github.com/hypre-space/hypre/blob/master/README.md)                                              |Evaluate algebraic multigrid on anisotropic board layers. Record setup overhead separately from iteration time.                              |
|E08  |Study  |[AMReX](https://github.com/AMReX-Codes/amrex/blob/development/README.md)                                         |Try block refinement around moving hotspots and measure coarse–fine flux mismatch.                                                           |
|E02  |Study  |[Kokkos](https://github.com/kokkos/kokkos)                                                                       |Compare CPU and accelerator implementations of the same stencil. Require a reproducible CPU path on Apple Silicon.                           |
|E10  |Study  |[NVIDIA Warp](https://github.com/NVIDIA/warp/)                                                                   |Prototype a differentiable GPU kernel on a supported worker. Do not make CUDA a desktop requirement.                                         |
|E02  |Compare|[openPMD-api](https://github.com/openpmd/openpmd-api)                                                            |Round-trip particle positions, field components and unit scaling. Reject half-cell offsets lost on import.                                   |
|E03  |Pilot  |[Open CASCADE Technology](https://github.com/Open-Cascade-SAS/OCCT)                                              |Import STEP package solids. Preserve assembly transforms and detect thin features removed by healing.                                        |
|E03  |Pilot  |[Gmsh](https://gmsh.info/)                                                                                       |Generate a tagged via mesh. Check contact area and physical group persistence through export.                                                |

11.3. Visualization engines, renderers and navigation code

|Owner|Role   |Source                                                                                                    |First experiment                                                                                                                                      |
|-----|-------|----------------------------------------------------------------------------------------------------------|------------------------------------------------------------------------------------------------------------------------------------------------------|
|E05  |Pilot  |[wgpu](https://github.com/gfx-rs/wgpu)                                                                    |Use the same shader fixtures across Metal and D3D12. Measure readback cost separately.                                                                |
|E05  |Pilot  |[Mitsuba 3](https://github.com/mitsuba-renderer/mitsuba3)                                                 |Build a spectral reference for silicon, oxide and a microlens. Check the selected variant supports the required features.                             |
|E05  |Compare|[pbrt-v4](https://github.com/mmp/pbrt-v4)                                                                 |Cross-check conductor reflectance and path throughput. Match spectral sampling, units, aperture and exposure.                                         |
|E05  |Compare|[Filament](https://github.com/google/filament)                                                            |Benchmark interactive physically based shading and image-based lighting on the identical package mesh.                                                |
|E05  |Study  |[Cycles](https://github.com/blender/cycles)                                                               |Use a separately authored studio render for visual review. Exclude artistic lighting from numerical radiometry.                                       |
|E05  |Study  |[Embree](https://github.com/RenderKit/embree/blob/master/doc/src/overview.md)                             |Benchmark CPU intersection throughput and robust near-surface picking on dense cutaways.                                                              |
|E10  |Compare|[OSPRay](https://github.com/RenderKit/ospray/blob/devel/doc/overview.md)                                  |Render a volume plus triangle surface on a CPU worker. Compare linear depth ordering and transfer-function conventions.                               |
|E10  |Compare|[ANARI SDK](https://github.com/KhronosGroup/ANARI-SDK)                                                    |Test a portable scientific scene submission layer. Verify backend support for required geometry before committing.                                    |
|E10  |Study  |[VisRTX](https://github.com/NVIDIA/VisRTX/)                                                               |Compare an NVIDIA ANARI backend to the CPU volume reference. Record differences in volume compositing.                                                |
|E10  |Study  |[Falcor](https://github.com/NVIDIA/Falcor)                                                                |Study experimental rendering passes on Windows. Do not couple the portable scene model to this framework.                                             |
|E10  |Pilot  |[OpenVDB and NanoVDB](https://github.com/AcademySoftwareFoundation/openvdb/blob/master/doc/nanovdb/FAQ.md)|Stream sparse scalar bricks to the GPU. Verify background values, interpolation and active topology at every boundary.                                |
|E06  |Study  |[OpenSpace](https://github.com/OpenSpace/OpenSpace)                                                       |Study astronomical navigation, object-relative camera motion and unit changes. Reproduce a planetary-to-local bookmark test.                          |
|E06  |Study  |[Cesium Native](https://github.com/CesiumGS/cesium-native)                                                |Study asynchronous tile selection, cancellation and parent fallback. Retain material-point correspondence separately.                                 |
|E06  |Study  |[Neuroglancer](https://github.com/google/neuroglancer/)                                                   |Study multiresolution block loading and linked orthogonal inspection of large EM volumes.                                                             |
|E06  |Compare|[napari](https://github.com/napari/napari/)                                                               |Use the same microscopy pyramid to check axial spacing, slices and channel registration.                                                              |
|E06  |Data   |[OME-Zarr](https://ome-zarr.readthedocs.io/en/latest/explanation/ome_ngff_overview.html)                  |Represent image pyramid axes and transforms explicitly. Test a non-isotropic stack with a known landmark.                                             |
|E10  |Study  |[OpenUSD](https://github.com/PixarAnimationStudios/OpenUSD)                                               |Reference geometry and authored material variants. Preserve the authoritative simulation clock and physical units in gnostic.                         |
|E10  |Compare|[VTK](https://github.com/kitware/vtk)                                                                     |Inspect structured and unstructured fields independently. Catch cell-centred versus node-centred conversion errors.                                   |
|E10  |Compare|[ParaView Catalyst](https://docs.paraview.org/en/v5.13.3/Catalyst/)                                       |Prototype in-situ extraction of sections and statistics from a worker without copying all timesteps.                                                  |
|E10  |Compare|[Ascent](https://github.com/Alpine-DAV/ascent)                                                            |Measure in-situ volume rendering, bandwidth and data duplication against Catalyst on identical fields.                                                |
|E10  |Compare|[yt](https://github.com/yt-project/yt)                                                                    |Validate line-of-sight integrals through adaptive meshes with an independent analysis stack.                                                          |
|E10  |Study  |[Mol*](https://github.com/molstar/molstar/blob/master/README.md)                                          |Copy the interaction ideas for residue identification, selection and assemblies. Preserve author labels when the renderer changes LOD.                |
|E10  |Study  |[Open Image Denoise](https://github.com/RenderKit/oidn/blob/master/doc/examples.md)                       |A/B test low-sample previews. Retain raw linear frames and exclude denoised pixels from physical measurements.                                        |
|E10  |Data   |[OpenEXR](https://openexr.com/en/latest/TechnicalIntroduction.html)                                       |Store radiance and diagnostic channels. Verify float precision for depth and preserve unambiguous object IDs.                                         |
|E10  |Pilot  |[OpenColorIO](https://github.com/AcademySoftwareFoundation/OpenColorIO/blob/main/README.md)               |Version the display transform. A monitor profile change cannot affect detector values.                                                                |
|E05  |Data   |[MERL BRDF collection](https://www.merl.com/research/downloads/BRDF)                                      |Test measured reflectance interpolation on an allowed material. Verify dataset rights and never substitute an unrelated metal for a measured specimen.|

11.4. Semiconductor and electronics toolchain

Start with two separate fixtures. One is an open processor with an auditable placement hierarchy. The other is a purpose-built DRAM test circuit at board level. Connect them through a controller contract only after specifying the actual interface. A generic CPU PDK does not supply a DRAM fabrication process.

|Owner|Role   |Source                                                                                          |First experiment                                                                                                                              |
|-----|-------|------------------------------------------------------------------------------------------------|----------------------------------------------------------------------------------------------------------------------------------------------|
|P07  |Pilot  |[lowRISC Ibex](https://github.com/lowRISC/ibex)                                                 |Use a small open CPU configuration with deterministic test code. Export the committed instruction stream and a stable RTL hierarchy.          |
|P07  |Pilot  |[Verilator](https://github.com/verilator/verilator)                                             |Run the RTL fixture and produce switching traces. Check architectural results and define the clock domain for every event.                    |
|P07  |Pilot  |[OpenROAD Flow Scripts](https://github.com/the-openroad-project/openroad-flow-scripts)          |Freeze synthesis and placement inputs. Preserve links between RTL names, standard cells, routed nets and extracted parasitics.                |
|P07  |Pilot  |[KLayout](https://github.com/KLayout/klayout)                                                   |Independently verify layout extents, array transforms, hierarchy and layer mapping from GDS or OASIS.                                         |
|P07  |Data   |[SkyWater open PDK](https://github.com/google/skywater-pdk)                                     |Evaluate an accessible process example. Confirm the selected build supports every required cell and rule deck. No commercial-node equivalence.|
|P07  |Compare|[DEVSIM](https://github.com/devsim/devsim/blob/main/README.md)                                  |Solve a calibrated device slice. Compare potential, charge and terminal current with a compact device model across biases.                    |
|P07  |Compare|[gem5](https://github.com/gem5/gem5)                                                            |Run the same ISA-level workload under an explicit CPU and memory configuration. Compare instruction outcomes before timing.                   |
|P07  |Study  |[Chipyard](https://github.com/ucb-bar/chipyard)                                                 |Evaluate a larger RISC-V system once the small test core is reproducible. Budget build time and RTL size.                                     |
|P08  |Pilot  |[Ramulator 2.0](https://github.com/CMU-SAFARI/ramulator2)                                       |Export timestamped ACT, RD, PRE and refresh events from an address trace. Check command legality against the selected configuration.          |
|P08  |Compare|[DRAMPower](https://github.com/tukl-msd/DRAMPower)                                              |Convert compatible command traces to energy. Account for background and I/O contributions exactly once.                                       |
|P08  |Compare|[Xyce](https://github.com/Xyce/Xyce)                                                            |Use a second circuit simulator on an independently parameterized bit-line fixture. Compare charge and restore transients.                     |
|P09  |Pilot  |[Accel-Sim](https://github.com/accel-sim/accel-sim-framework)                                   |Collect or replay a permitted kernel trace. Compare active masks, transactions and stalls against counters where available.                   |
|P09  |Study  |[GPGPU-Sim](https://github.com/gpgpu-sim/gpgpu-sim_distribution)                                |Inspect timing mechanisms behind the GPU model. Shared code with Accel-Sim prevents treating agreement as independent validation.             |
|P10  |Pilot  |[openEMS](https://docs.openems.de/en/stable/intro.html)                                         |Model a trace and via discontinuity. Export port data after mesh and absorbing-boundary refinement.                                           |
|P10  |Compare|[Palace](https://github.com/awslabs/palace)                                                     |Cross-check a matched frequency-domain fixture using independent finite elements. Match port normalization and reference planes.              |
|P10  |Pilot  |[scikit-rf](https://github.com/scikit-rf/scikit-rf/blob/master/README.md)                       |Read Touchstone data, verify reference impedance and inspect passivity, reciprocity where appropriate and de-embedded delay.                  |
|P10  |Study  |[HotSpot](https://github.com/EMinsight/hotspot)                                                 |Compare reduced package thermal response to a resolved board model after confirming repository lineage and package assumptions.               |
|P11  |Compare|[ISETCam](https://github.com/ISET/isetcam/blob/main/README.md)                                  |Model scene-to-sensor conversion using matched optics and response curves. Record MATLAB runtime requirements.                                |
|P11  |Pilot  |[Meep](https://github.com/NanoComp/meep/blob/master/README.md)                                  |Simulate a periodic pixel patch at several wavelengths. Compare absorbed energy with incident, reflected and transmitted flux.                |
|P11  |Data   |[EMVA 1288](https://www.emva.org/Standards-Technology/Emva-1288/Emva-Standard-1288-Downloads-2/)|Choose the applicable linear or general characterization method. Obtain dark and flat-field data before claiming sensor calibration.          |
|P12  |Pilot  |[MQSim](https://github.com/CMU-SAFARI/MQSim)                                                    |Replay I/O requests and extract controller or queue timings. Keep threshold and retention physics in a separate worker.                       |
|P12  |Compare|[SimpleSSD](https://github.com/simplessd/simplessd)                                             |Compare workload latency distributions under matched queue depth and placement assumptions. Report unsupported device behaviours.             |

11.5. Physical sciences and biological structures

|Owner|Role   |Source                                                                                                                                                                             |First experiment                                                                                                                                  |
|-----|-------|-----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|--------------------------------------------------------------------------------------------------------------------------------------------------|
|P00  |Compare|[Meep documentation and examples](https://meep.readthedocs.io/en/latest/)                                                                                                          |Compare a short 3D field solve against an analytic line limit with matched geometry and source.                                                   |
|P01  |Pilot  |[FiberSim](https://github.com/Campbell-Muscle-Lab/FiberSim)                                                                                                                        |Compare half-sarcomere force and shortening at fixed calcium and load. Capture random seeds and repeat statistics.                                |
|P01  |Study  |[OpenMM](https://github.com/openmm/openmm)                                                                                                                                         |Run a structural consistency check using an appropriate parameterized model. A standard force field alone cannot establish bond-breaking kinetics.|
|P02  |Pilot  |[LAMMPS EAM](https://docs.lammps.org/pair_eam.html)                                                                                                                                |Run a small crystalline reference and compare lattice spacing and elastic constants before defect motion.                                         |
|P02  |Data   |[NIST copper potential repository](https://www.ctcms.nist.gov/potentials/entry/2001--Mishin-Y-Mehl-M-J-Papaconstantopoulos-D-A-et-al--Cu-1/2001--Mishin-Y--Cu-1--LAMMPS--ipr1.html)|Record the exact Mishin potential implementation, citation and file digest. Check suitability against the target defect energy.                   |
|P02  |Compare|[DAMASK](https://damask-multiphysics.org/)                                                                                                                                         |Pass strain history through a crystal-plasticity reference and compare residual strain after unloading.                                           |
|P02  |Compare|[ExaConstit](https://github.com/LLNL/ExaConstit)                                                                                                                                   |Evaluate finite-element crystal plasticity as an alternative to the selected continuum worker.                                                    |
|P02  |Compare|[OVITO DXA](https://docs.ovito.org/reference/pipelines/modifiers/dislocation_analysis.html)                                                                                        |Identify dislocations on saved trajectories. Check Burgers vectors and classification sensitivity against known defects.                          |
|P03  |Pilot  |[MuMax3](https://github.com/mumax/3)                                                                                                                                               |Use a supported GPU worker for domain-wall dynamics. Refine both timestep and cell width.                                                         |
|P03  |Compare|[NIST OOMMF](https://math.nist.gov/oommf/doc/userguide11b1/userguide/userguide.html)                                                                                               |Repeat the same magnetic standard case on CPU. Match damping, units and conventions before comparing.                                             |
|P04  |Pilot  |[NEURON](https://github.com/neuronsimulator/nrn/blob/master/README.md)                                                                                                             |Independent cable trace with matched initial voltage, kinetics, temperature and boundary conditions.                                              |
|P04  |Compare|[Arbor](https://github.com/arbor-sim/arbor)                                                                                                                                        |Compare the compartment discretization and propagation delay. Assess scaling only after single-cell agreement.                                    |
|P05  |Compare|[Kwant](https://kwant-project.org/)                                                                                                                                                |Evaluate a discretized barrier with explicit leads. Compare transmission with a continuum solution as the lattice spacing decreases.              |
|P06  |Pilot  |[lenstronomy](https://github.com/lenstronomy/lenstronomy/blob/main/README.rst)                                                                                                     |Reference thin-lens image positions, magnification and extended-source mapping using the same cosmology.                                          |
|P06  |Compare|[GYOTO](https://github.com/gyoto/Gyoto)                                                                                                                                            |Evaluate relativistic photon paths for a specified metric. Compare against a weak-field limit only where the physical models overlap.             |

12. Research papers with reproduction tasks

Read the paper linked to the experiment before choosing a library. The links include author copies, journal records, standards, theses and preprints. Record the version and figure or equation used in the test receipt. A paper about a solver establishes its method, not accuracy on a new specimen.

|Owner|Role  |Source                                                                                                                                            |First experiment                                                                                                                   |
|-----|------|--------------------------------------------------------------------------------------------------------------------------------------------------|-----------------------------------------------------------------------------------------------------------------------------------|
|E04  |Paper |[preCICE v2](https://ore.eu/article/view/207)                                                                                                     |Reproduce an implicit participant retry and verify ownership of checkpoints, convergence and data mapping.                         |
|E08  |Paper |[AMReX and block-structured refinement](https://arxiv.org/abs/2009.12009)                                                                         |Regrid a localized thermal pulse and check the integrated solution before and after transfer.                                      |
|E05  |Thesis|[Veach · Robust Monte Carlo Methods for Light Transport Simulation](https://graphics.stanford.edu/papers/veach_thesis/thesis-bw.pdf#page=27)      |Compare unbiased estimates with and without multiple importance sampling on a tiny emitter and glossy conductor.                   |
|E05  |Paper |[A Practical Model for Subsurface Light Transport](https://graphics.stanford.edu/papers/bssrdf/)                                                  |Compare the diffusion approximation against a reference slab. Identify failures at thin edges.                                     |
|E06  |Paper |[BigDataViewer](https://pubmed.ncbi.nlm.nih.gov/26020499/)                                                                                        |Build an anisotropic microscopy pyramid. Follow a landmark across scale while delaying high-resolution tile arrivals.              |
|E10  |Paper |[Display of Surfaces from Volume Data](https://graphics.stanford.edu/papers/volume-cga88/)                                                        |Implement compositing with step-length correction and compare constant-density opacity at three sample rates.                      |
|E10  |Paper |[Efficient Sparse Voxel Octrees](https://research.nvidia.com/publication/2010-02_efficient-sparse-voxel-octrees)                                  |Measure empty-space skipping and slender feature loss on sparse copper traces.                                                     |
|E10  |Paper |[NanoVDB](https://research.nvidia.com/labs/prl/publication/nanovdb/)                                                                              |Compare sparse GPU sampling against original grid values with explicit index-to-world transformations.                             |
|E10  |Paper |[ReSTIR direct lighting](https://research.nvidia.com/publication/2020-07_spatiotemporal-reservoir-resampling-real-time-ray-tracing-dynamic-direct)|Measure temporal bias and disocclusion artefacts after a section cut. Clear invalid reservoirs.                                    |
|E10  |Paper |[Dr.Jit](https://arxiv.org/abs/2202.01284)                                                                                                        |Fit one unknown reflectance parameter. Compare the gradient with central differences and evaluate on a held-out view.              |
|E10  |Paper |[Real-time Neural Radiance Caching](https://research.nvidia.com/publication/2021-06_real-time-neural-radiance-caching-path-tracing/)              |Study preview acceleration only. Move the light and specimen to expose stale cache bias.                                           |
|E10  |Paper |[NeRF](https://arxiv.org/abs/2003.08934)                                                                                                          |Compare view interpolation on a captured package. Unseen interiors remain unknown.                                                 |
|E10  |Paper |[3D Gaussian Splatting](https://arxiv.org/abs/2308.04079)                                                                                         |Evaluate visual capture of an exterior and test occlusion errors. Exclude inferred splats from dimensional picking.                |
|E10  |Paper |[Instant Neural Graphics Primitives](https://arxiv.org/abs/2201.05989)                                                                            |Benchmark a compact visual field against uncompressed imagery. Store the original data and never query this proxy for solver state.|
|P01  |Paper |[FiberSim and myofilament contraction](https://pubmed.ncbi.nlm.nih.gov/34932957/)                                                                 |Reproduce a force trace using the paper’s parameter set before attempting cross-species extrapolation.                             |
|P01  |Paper |[OpenMM 8](https://pubmed.ncbi.nlm.nih.gov/37986730/)                                                                                             |Distinguish integration error from force-model error. Run timestep convergence before comparing any learned potential.             |
|P03  |Paper |[Design and verification of MuMax3](https://arxiv.org/abs/1406.7635)                                                                              |Select a standard magnetic test and compare a switching observable against an independent solver.                                  |
|P04  |Paper |[Hodgkin and Huxley · membrane current](https://pubmed.ncbi.nlm.nih.gov/12991237/)                                                                |Reproduce classic current and voltage response with documented sign, temperature and unit conventions.                             |
|P05  |Paper |[Tersoff and Hamann · scanning tunnelling microscopy](https://link.aps.org/pdf/10.1103/PhysRevLett.50.1998#page=1)                                |Distinguish electronic contrast from geometric height by changing sample states at fixed tip separation.                           |
|P05  |Paper |[Kwant · quantum transport](https://arxiv.org/abs/1309.2926)                                                                                      |Compare a finite scattering region with the known perfect-channel limit and current conservation.                                  |
|P06  |Paper |[lenstronomy](https://arxiv.org/abs/1803.09746)                                                                                                   |Render a finite source at two resolutions. Compare magnification and parity with an analytic lens.                                 |
|P06  |Paper |[GYOTO relativistic ray tracing](https://arxiv.org/abs/1109.4769)                                                                                 |Check the null condition and constants of motion along an integrated path.                                                         |
|P06  |Paper |[Gravitational lensing by spinning black holes](https://arxiv.org/abs/1502.03808)                                                                 |Compare a central ray and finite beam near a strongly varying magnification region. Treat as a later extension.                    |
|P07  |Paper |[The gem5 Simulator, version 20.0+](https://arxiv.org/abs/2007.03152)                                                                             |Separate instruction correctness, model fidelity and execution speed in benchmark reports.                                         |
|P08  |Paper |[Ramulator 2.0](https://arxiv.org/abs/2308.11030)                                                                                                 |Compare two scheduling rules on the identical address stream and report row hits, command legality and latency.                    |
|P08  |Paper |[Adaptive-Latency DRAM](https://arxiv.org/abs/1603.08454)                                                                                         |Design a held-out temperature and timing sweep. Do not copy timing margins to another part.                                        |
|P09  |Paper |[Accel-Sim · validated GPU simulation](https://engineering.purdue.edu/tgrogers/papers/khairy.isca2020.pdf#page=1)                                 |Record per-kernel error against counters. Report systematic misses even when aggregate throughput looks correct.                   |
|P12  |Paper |[MQSim · modern multi-queue SSDs](https://www.usenix.org/system/files/conference/fast18/fast18-tavakkol.pdf#page=1)                               |Separate host queue effects from flash service time and report steady-state tail latency.                                          |
|P12  |Paper |[Flash error characterization and recovery](https://arxiv.org/abs/1706.08642)                                                                     |Separate retention, wear and disturbance mechanisms in the experiment registry. Require measurements for device-specific rates.    |

13. Bake-offs and integration deliverables

A. The first six mergeable experiments

|Ticket   |Compare                                            |Inputs and report                                                                                                                                               |Stopping rule                                                                                                                                          |
|---------|---------------------------------------------------|----------------------------------------------------------------------------------------------------------------------------------------------------------------|-------------------------------------------------------------------------------------------------------------------------------------------------------|
|R01 / E04|Monolithic CPU, partitioned CPU and preCICE        |One resistor with temperature-dependent resistance, one heat capacity and a thermal sink. Run fixed current and fixed voltage. Log energy and number of retries.|Both drive modes must produce the correct direction of power feedback for a positive temperature coefficient. Require rollback after forced divergence.|
|R02 / E05|Mitsuba, pbrt and wgpu                             |Matched planar conductor, glass slab and measured material. Supply camera, illuminant, spectral range, exposure and convergence plot.                           |Resolve model mismatches before time comparisons. Apply §5 radiance gate on the shared fixture only.                                                   |
|R03 / E06|Native hierarchy, CAD and independent layout viewer|STEP package and GDS/OASIS test die with authored registration. Record landmark residuals, object IDs, memory and cold/warm traversal traces.                   |No exact physical descent without registration. Verify 100 return trips and a cancelled tile request.                                                  |
|R04 / E07|ngspice, Xyce and independent equations            |Compare the matched line, both stored bit values and energy from the supply during restore. Store netlists and raw outputs separately.                          |Require §6 plateaus and trace alignment before any animation is approved.                                                                              |
|R05 / E11|Ibex, Verilator, Ramulator and DRAMPower           |Trace a known load, cache miss, controller request, commands and restored bytes. Record clock conversion and energy ownership.                                  |Reject duplicated energy and invented event timestamps. A command trace does not identify a physical capacitor.                                        |
|R06 / E13|Meep, independent optics and raw detector model    |Plane-wave illumination of one pixel patch. Account for reflected, transmitted and absorbed flux and record gain, saturation and dark noise.                    |Reconcile the photon budget before enabling pixel-level coupling. Apply detector quantum efficiency at the correct reference plane.                    |

B. R01 numerical fixture

Use R(T) = 10 Ω × [1 + 0.004 K⁻¹ × (T − 300 K)], heat capacity 2 J/K, thermal conductance 0.5 W/K, ambient and initial temperature 300 K. Neglect all other storage. Integrate C dT/dt = P − G(T − 300 K). For each drive the initial power is 10 W.

• Under constant current 1 A, P = I²R(T). The exact temperature rise is (10/0.46)[1 − exp(−0.46t/2)] K with t in seconds.
• Under constant voltage 10 V, P = V²/R(T). The equilibrium rise is the positive root of 0.004x² + x − 20 = 0. Use a separate high-accuracy transient integration as the waveform reference.
• Compare at 0, 1, 5 and 20 s. Repeat with coupling windows of 100, 50 and 25 ms and fixed inner error controls. Log maximum temperature error, integrated supply work, rejected windows, runtime and peak memory. Force a trial rejection at 1 s. The replayed accepted history must agree with the baseline within the declared tolerance.
• Freeze electrical feedback as a negative control. Both drives then tend to 320 K. A solver producing 320 K for both active feedback cases has failed even if its residuals appear small.

Independent target values in kelvin. Current drive uses the closed form above. Voltage drive was integrated with SciPy DOP853 on the temperature rise with relative tolerance 10⁻¹² and absolute tolerance 10⁻¹³ K. Values are rounded for comparison. These check the uncoupled reference calculation only.

|Time (s)|1 A       |10 V      |
|-------:|---------:|---------:|
|0       |300.000000|300.000000|
|1       |304.466661|304.382365|
|5       |314.855722|313.740433|
|20      |321.520612|318.525781|

C. Selection rules for coding agents

1. Screen the licence first. Record the exact revision, repository licence, model and dataset terms, optional proprietary runtimes, transitive dependencies, distribution method and notices. A separate process does not automatically settle distribution obligations. Never bundle unreviewed PDKs, measurements or vendor traces.
2. Implement one adapter per question. A self-contained worker reads a manifest, produces immutable data and a receipt, and returns a stable failure code. Prefer batch files before live IPC. No direct writes into renderer-owned memory. Record exact replay or restart support as an observed capability.
3. Run on relevant machines. Use a Ryzen 9950X Linux host for reference solvers and automation, Apple Silicon for the desktop baseline and the RTX laptop for optional GPU paths. Record actual detected hardware, drivers, power limits and available memory. Do not assume Linux workers have CUDA. Compare cold startup, initial import, warm step and complete replay separately.
4. Gate first, rank second. Reject candidates failing scientific tolerances, material data rights, required platforms or reproducibility. For remaining tools score independently from 0 to 5 on numerical quality (35%), operability and restart (20%), total runtime and memory (20%), maintenance and portability (15%), adapter effort (10%). Unknowns stay unscored. Publish raw results with the decision. Avoid a combined ranking across different tasks.
5. Leave a reviewable trail. Write bench/<ticket>/<revision>/ with input data references, lockfile, compiler flags, exact commands, hashes, stdout, diagnostics, raw comparison tables, linear images where relevant, machine metadata and decision. A reviewer must be able to reproduce a result without the application UI.
6. Keep the dependency graph small. Promote only one default implementation per role. Preserve alternatives as pinned reference jobs. Never introduce a second renderer, solver or heavy interchange format solely because it appears in this register.

Exit condition for this research pass. E01 owns the CSV import and source register. E04 and E05 own the first two comparisons. E09 can claim a coupled, photorealistic prototype only after R01–R04 and its prior gates pass. R05–R06 accompany the later integrations. No benchmark result is implied by this docket.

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