# Engine chain backlog — the full system, what is built, what is paid, what remains

Status: the labelled backlog for the engine as designed in the heap-lattice and Julibrot rounds; every item carries a stable label so briefs, reports and reviews can cite it; statuses are `PAID` (proven on the reference hardware), `BUILT` (code with native gates green, browser proof pending), `DESIGNED` (contract or memory only), `OPEN` (not yet designed).

## 1. The chain

`ASTs → lock boundary → DAGs → descriptors → heaps → kernels → geo → projection → scene → re-projection → surface`

The engine is a compiler from world descriptions to GPU tables and the render loop is its runtime; each arrow is a pure function of the previous stage plus time, authority never leaves the first stage, and no arrow points backwards.

|Label|Stage|What it is|Status|Evidence and location|
|---|---|---|---|---|
|EC-01|ASTs|Many producers, each the only owner of its truth: game worlds, UI, network replicas, an editor, a lab; the simulation's fixed 60 Hz tick is one AST's private rhythm|DESIGNED (multi-AST); BUILT (single-world: arena, fire, the Julibrot viewer state)|`crates/arena-core`, `crates/fire-core`, `crates/labs/julibrot/worker/src/owner.rs:15–80,206–238`|
|EC-02|Lock boundary|Exclusive ownership moved by transfer, never shared memory; ping-pong buffer pairs; a credit header on the returned buffer; producers shape themselves to it (forward pressure); the same-thread lowering is the cheapest case of one abstraction|PAID|[Julibrot channel](../julibrot/worker.md), four buffers and nine message kinds. The native fixtures allow different request slots and fact epochs (`crates/labs/julibrot/worker/src/wire.rs:41–63`, `channel.rs:1305–1452`). EO-02 records actual browser operation.|
|EC-03|DAGs|One owner thread holds two petgraph graphs, each double-buffered: a pre-projection DAG on a hard per-refresh deadline and the main scene DAG under a soft budget applied in slices; each swap publishes through a versioned pointer with epochs; the owner is a minimal drain and all shaping lives at the producers|DESIGNED; a miniature BUILT|Julibrot publishes both staged records at either drain (`crates/labs/julibrot/worker/src/owner.rs:754–798`). The general graphs, compiler and dirty walk remain design.|
|EC-04|Descriptors|Sixteen-byte integer records {class, layer, origin, extent}; handles = index + generation, slot zero is the missing resource; two update rates: the scene-rate table written by the walk, the hot ring of three slots by dynamic offset rewritten at refresh|PAID|`crates/labs/heap` descriptor table and span directory, hot ring in the lattice and `crates/labs/julibrot/present/src/gpu/device/warp.rs:192–202,500–520`.|
|EC-05|Heaps|A fixed small set of texture arrays, one format and filter each, bound once; not bindless; relocation is a record change|PAID|`docs/gpu-resource-heap.md`; 2.81× at 1,048,576 draws with 16 B per frame; the lattice at two million edges per frame|
|EC-06|Kernels|Dialect v2: pure WGSL bodies over heap spans lowered to gather-only fragment passes, rendered into SCRATCH and copied into the heap|PAID|[Lattice](../gpu-heap-lattice.md) overlap refusal and scratch copy. The EO-02 WebGL2 record includes escape and perturbation at zoom 14.6 with a 4,096-step reference. See the [limits of that evidence](../julibrot/precision-ledger.md) and the GLSL ES 3.00 exponent workaround (`crates/labs/julibrot/kernels/src/perturb.wgsl:84–111`, `dialect.rs:110–172`).|
|EC-07|Geo and projection|Handle-fetch geometry, instances carrying mesh and material handles, few draws binned by mesh; projection is the last non-linear step, per vertex|PAID|Mode A and Mode C of the lattice; the double perspective; the rawgl presentation adopted by value with a pinned-constants test|
|EC-08|Scene|One pass, one depth buffer, no mips, no blend, no culling; a retained plus an in-flight scene texture|PAID|EO-02 observed Preview through Final. The [live frame loop](../julibrot/app.md) drives whole-grid scenes (`crates/labs/julibrot/app/src/frame/loop.rs:2947–3050`, `present/src/gpu/device/scene/submit.rs:28–190`). The [backdrop](../julibrot/present.md) adds conditional work.|
|EC-09|Re-projection|[Asynchronous presentation](../atw-first-rendering.md) uses the latest eligible source and current HOT pose. Measure deep-pan rebasing separately.|PAID for the recorded warps|EO-02 includes flat and tumbled views. The [planner](../julibrot/present.md) can also redraw, hold or clear (`crates/labs/julibrot/present/src/planner.rs:127–218,331–435`). Screen evidence for a warp cannot establish universal coverage or a deep-pan bound.|
|EC-10|Surface|Single surface ownership by a generation-tagged token, counted fences, present outside every timed region, a panic hook and a non-panicking GPU error handler before the first device call|PAID|Paid in the lattice's v8 and v9 rounds against real crashes|

## 2. The laws

|Label|Law|Status|
|---|---|---|
|EL-01|Substrate: wgpu 24 over WebGL2 only; the device floor is WebGL2 plus `EXT_color_buffer_float` (`docs/minimum-requirements.md`); WebGPU is not a target|PAID|
|EL-02|Authority stays at the AST; everything to the right is presentation or prediction and can only produce a wrong pixel|DESIGNED, honoured by every lab|
|EL-03|Exclusive ownership everywhere: transfer between threads, versioned swap inside the owner, handles into the GPU|BUILT|
|EL-04|The CPU sends integers: uniforms plus regional writes for dirtied nodes per scene frame, one ring slot per refresh|PAID|
|EL-05|Honesty is structural: requested versus delivered, walls computed from live limits and labelled apart from policies, warm-ups excluded, polls counted, never a hang, never a number that was not measured|PAID|
|EL-06|Every wasm entry installs a panic hook and replaces wgpu's fatal uncaptured-error handler before the first device call|PAID|
|EL-07|Kernel outputs never render into the array the immutable bind group samples; they land through SCRATCH and a copy|PAID|
|EL-08|Compute happens only on the servers; every action reports its wall time; commits are unsigned and authored by the loop identity|in force|

## 3. Known costs no architecture removes

|Label|Cost|Evidence|
|---|---|---|
|EK-01|The raster ceiling of an integrated GPU: a few million small triangles per frame at 60 fps|The competition's 1.8× spread across four architectures; the lattice at about 47,600 edges per millisecond|
|EK-02|The wgpu wasm footprint was estimated at about 4.5 MB. The shader translator's share is unknown.|The comparison recorded in `29369114` on 2026-09-02 puts the raw GL entry near 200 KB and the wgpu entries near 4 MB. It gives no matching build IDs or measurement dates and compares whole programs. The [Arena measurement](../shaders.md#measured-cost) concerns runtime generation separately.|
|EK-03|Fragment compute is gather-only: no scatter, no atomics, no indirect draw on WebGL2|Dialect v2's forbidden-construct list; draw merging is same-mesh instancing plus binning|
|EK-04|One format and filter per heap and a fixed small number of heap classes, bounded by the fragment stage's sixteen texture units|`docs/gpu-resource-heap.md` §2|

## 4. Open work, in the order it should run

|Label|Item|Depends on|
|---|---|---|
|EO-01|Whole-grid frame integration delivered. The 2026-09-03 record names `f23fcc2b802f23088b1843a6dfe6d79bb55787d8`. See [current refresh order](../julibrot/app.md) and `crates/labs/julibrot/app/src/frame/loop.rs:2734–3050`.|Worker transfer and reference acceptance|
|EO-02|The 2026-09-03 WebGL2 record `ffe61cb526b60e33e1ae1154c87cb765ee2ed08a` reports both presets, tumbled views, palette and cap changes, anchored zoom, perturbation at 14.6, a WebWorker with two wasm instances and applied references. The hybrid report conflicts with the outstanding hybrid case. Repeat it with a named row. Eighteen decimal digits inside the set showed no structure. The requested structured zoom past 42 decimal digits needs q > 139.5, beyond the [current q ≤ 120 range](../julibrot/navigation-calculations.md). Preserve this as a separate range question. The exact executable revision for these observations is missing.|EO-01|
|EO-03|The [lab map](../julibrot/README.md) locates contracts and historical evidence. Outstanding measurements remain with their subjects. The general design can use the demonstrated subset independently.|EO-02 observations|
|EO-04|The engine design document: the AST-to-DAG compiler, the two petgraph DAGs with double drains and swaps, the credit-based channel as the engine's producer API, the hot ring for camera and late-latched objects, the migration of the arena renderer from fixed mesh ids to handles, one tier at a time with a measured reason each — DESIGNED; evidence: `docs/engine-design.md`|EO-03; the Julibrot's evidence|
|EO-05|The arena as the first engine customer: mesh table in the heap, instance records with handles, the warp pass presenting the arena, the simulation AST in a worker over the transfer channel|EO-04|
|EO-06|A capability matrix across real low-specification devices, since the whole point is the devices where the surprises live|a device pool|
|EO-07|Measure translator cost separately from template generation on matched builds and trim unused features. Is a precompiled shader path worth its complexity and a change to the [runtime rendering rule](../shaders.md#upstream-and-mechanism)? The engine's two contexts use only compile-time Rust items today. A build-time render could use those items and ship the same bytes that native tests validate. The browser would no longer run the template renderer itself, and the resulting module could not take runtime inputs such as Heap's descriptor capacity (`crates/ember-engine/src/shader_templates.rs:10–112`, `crates/labs/heap/src/wasm.rs:272–280,685–711`, `crates/labs/heap/src/kernels.rs:26–27` at `3afa557f`).|EK-02|
|EO-08|Replay from recorded edit batches: every lock-boundary message is already serialized bytes with an epoch, so recording them makes any frame reproducible; build it before the DAGs, not after|EO-04|

## 5. Where the code lives today

Landed on main: `docs/gpu-resource-heap.md` and `crates/labs/heap`, `docs/gpu-heap-lattice.md` and the lattice inside the heap lab, `crates/labs/layer` as its comparator, `docs/minimum-requirements.md`.

The [Julibrot lab](../julibrot-lab.md) maps to [J-01 through J-12](../engine-design.md#111-current-stage-map). The implementation lives under `crates/labs/julibrot/` with heap execution in `crates/labs/heap/src/executor.rs`.

Not in the repository, by design: the engine model itself, which lives as rulings until EO-04 turns it into a document.
