# Julibrot lab

The lab asks whether a viewer can steer through a mathematical object at display cadence while a slower renderer refines the picture. It exercises the [engine's presentation design](engine-design.md) on one real object, without a simulation tick, a general resource graph or gameplay authority. Start with the [document map](julibrot/README.md) for the calculation, implementation and evidence behind each decision.

## The picture

The mathematical Julibrot consists of pairs of complex numbers `(z,c)` for which repeated application of `z → z² + c` stays bounded. Fixing `z = 0` gives the Mandelbrot set. Fixing `c` gives a filled Julia set. The viewer samples a two-dimensional affine plane in these four real coordinates. Finite escape records describe the sampled iterations. Reaching the cap cannot prove membership.

An object rotation in SO(4) and an origin choose the slice. Escape height lifts it along a fifth coordinate. An independent camera rotates in SO(5) and translates, followed by two perspective reductions and the observer. The requested zoom frames the floor, so changing relief need not change the selected scale. A preset assigns continuous controls. Changing the viewpoint can reuse the same samples, whereas tilting the slice generally asks for points the old picture never contained. This distinction makes reprojection useful for aiming and explains its limit.

## Two rates, one surface

The [presentation policy](atw-first-rendering.md) lets the latest input reach the surface while a scene is in flight. The lab separates hot view updates from slower reference and scene work. The [browser floor](minimum-requirements.md) is wgpu over WebGL2 with `EXT_color_buffer_float`. The app requests GL and checks the adapter (`crates/labs/julibrot/app/src/runtime.rs:80–112`). A faster path that requires another backend would exclude the devices this experiment is for.

The renderer samples a whole grid. One completed scene supplies the retained view, with a second texture for replacement. Reprojection works on values and presentation applies the palette, so a display change need not recompute the orbit (`crates/labs/julibrot/present/src/state.rs:64–69`, `present/src/gpu/device.rs:57,298–326`, `present/src/gpu/device/warp.rs:334–405`, paths relative to `crates/labs/julibrot/` at `3afa557f`). The [rendered-tile study](julibrot/tiled-reprojection.md) explains how several views could supply coverage a single view lacks.

The [presenter](julibrot/present.md#retention-and-delivery) records the draw that reached the surface. The [viewer](julibrot/app.md#programmatic-entry) uses that record to identify the picture, check settlement and attribute a copy. A completed replacement can be ready while the old scene remains visible. Dragging follows the two pointer positions on the base plane. If a ray misses the floor, the gesture stops at the last accepted edit and the explanation stays beside the picture status. See the [implementation and browser evidence](plans/julibrot-presentation-and-drag.md#implementation-and-evidence).

The escape grid stays on the GPU except for measurement and conformance. Reading it back on the display path would make a fresh view wait for a GPU transfer and CPU synchronization. The conformance exception covers readback of shallow and perturbation samples for comparison with CPU oracles (`kernels/src/conformance.rs:51–56,117–150`).

## What fast and robust mean

**Fast** means continuous visible response to input, a short wait for the first useful new sample and convergence after motion stops. Measure foreground input to actual presentation, intervals between useful presents, stale-picture age, time to first new coverage and time to the requested settled result separately. A rapid stream of identical holds can have excellent cadence while aiming is frozen. Record requested and delivered extent, cap and quality, memory high-water mark, discarded work and refusals alongside latency. The [navigation inventory](julibrot/navigation-calculations.md) separates CPU edit bounds from these end-to-end costs.

**Robust** means preserving the selected point and slice, showing only compatible samples as current, making gaps and uncertainty visible, and retaining a route to progress or a reported refusal under rapid changes, finite memory and stalled work. The intended display order is reprojection, coarse feedback when needed, fast completion, then deterministic completion on a still view or explicit request. An accepted better picture can skip drafts. The [precision ledger](julibrot/precision-ledger.md) distinguishes moving feedback, fast Final, deterministic computation and independent truth. A level name alone certifies none of the other three.

Two rendering rules protect smooth steering under input. Holding still buys accuracy.

- **A moving frame may be inaccurate but never wrong.** A coarse sample can help aim if its tier and uncertainty are clear. A picture at the wrong scale or a face spanning empty space asserts false geometry, even if it arrives on time (`present/src/lattice.rs:180–184`, `present/src/gpu/device/ledger.rs:368–371`, `present/src/gpu/device/tests.rs:1878–1881,2020–2023,2613–2614`).
- **A covered zoom-in must never present the clear colour, only lower resolution.** When retained samples cover the closer view, losing the picture would take away the landmark that guides the gesture just when it is needed.

Browser thresholds remain open. On the [supported floor](webgl2-design.md), replay the same foreground edits across shallow and deep views, camera poses, relief, reference changes and rapid reversals, then let each view settle. Separate warm-up, sample foreground refresh opportunities, compare median, p95 and worst stalls with the refresh interval and inspect presented pixels and status together. Repeat under memory pressure and after visibility changes. Those distributions and the cost of the worst acceptable visible gaps would set the device classes, time budgets and coverage tolerances. The [engine timing proposals](dynamic-scene-timing-and-scaling.md) supply measurement ideas. They set no measured Julibrot target.

## When is the 2D projection finished?

The completion boundary is open. Both answers require the response, placement, provenance and progress evidence above.

- **Whole-grid completion** would demonstrate that one retained view, relief redraw and the coarse coverage grid meet the agreed bar. This keeps the current memory and scheduling model and leaves multi-view storage, depth composition and regional work for later. The [critical covered relief experiment](plans/julibrot-covered-relief.md#one-pixel-to-watch) found an old triangle bridging newly visible space, leaving the acceptable delay for correction open. Discarding it can expose a hole while keeping it can put the wrong surface under the pointer. A bounded, honestly labelled hold is useful only if the delay and subsequent correction remain acceptable.
- **Completion through multi-view composition** would also demonstrate that independently posed retained samples can reconstruct their target positions and resolve overlaps by depth, keeping coarse coverage ahead of detail. That costs paired sample storage, reconstruction, overlap handling, extra raster work and bounded scheduling. Whole views can test the geometry before subdivision. How much regional caching and eviction is needed then depends on coverage and measured resource limits. A finite cache still cannot recover points no source observed.

If a single view cannot meet both the coverage and placement requirements within the allowed delay, that result rules out the first answer. A second view earns its cost by supplying the missing samples in the same experiment. The [presentation evidence](julibrot/present.md) describes the conflict and its present limits. The design of rendered tiles is settled separately from the question of when they are needed.

## Dependencies and later work

Presented-frame identity and trustworthy timings make performance comparisons interpretable. Navigation and coverage evidence must separate an incorrect placement from a change of sample lattice. Independent deep samples are needed to judge numerical detectors. Optimization depends on measuring the bottleneck on the same workload before and after the change. The [backlog](plans/backlog.md) records the remaining work.

The interface follows completion of the 2D projection. A later study asks how a sampled plane relates to volume and hypervolume representations, which domain has bounded support and how that support would determine clipping. A cut can discard samples, while increasing dimension needs new ones. Neither the numerical escape bailout nor a perspective singularity guard establishes a geometric bound.
