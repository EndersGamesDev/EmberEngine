# Engine design — authority to surface

Status: design reference for EO-04; proposed contracts are implementation gates until measured.

Claims use the corpus vocabulary: **Verified** means checked against the cited repository evidence, **Derived** means a consequence of verified facts, and **Proposed** means a design choice that remains subject to its stated rejection measurement.

## 1. The engine is a forward compiler

`ASTs → lock boundary → DAGs → descriptors → heaps → kernels → geo → projection → scene → re-projection → surface`

**Verified — the labelled backlog already defines EC-01 through EC-10 as this chain and EL-02 as its authority law.** It calls the engine a compiler from world descriptions to GPU tables, the render loop its runtime, every arrow a pure function of the preceding stage plus time, and every stage after the AST presentation or prediction rather than truth (`docs/plans/engine-chain-backlog.md:5-34`).

**Verified — EL-01, EL-02, EL-03, EL-04, EL-05, EL-06, and EL-07 bind the chain's substrate, authority, exclusive ownership, regional traffic, measurement honesty, readable failure, and scratch-copy safety.** The design below adds no exception to those laws (`docs/plans/engine-chain-backlog.md:24-34`).

**Proposed — this document is EO-04's executable design reference.** An implementation conforms only when it can identify the input version, explicit time value, output version, ownership transition, bounded work, and rejection result at every arrow; an implicit read of mutable state is an undeclared backward arrow (`docs/plans/engine-chain-backlog.md:46-57`).

**Derived — “pure” describes the semantic transform, not an allocation strategy.** A stage may reuse storage, issue regional GPU writes, or submit work, but the bytes and commands it produces must be determined by the preceding stage's published version plus an explicit time or refresh stamp; memory addresses, queue timing, and which worker happened to run may not change meaning.

**Proposed — time is an input, never a global engine clock.** Every time-sensitive transform names the domain it consumes: a simulation tick, producer epoch, scene deadline, refresh sequence, or presentation time. A stage that needs two domains carries both and their causal identity rather than subtracting unrelated clocks (`docs/state-model.md:29-40`).

**Proposed — no arrow points backward.** Surface visibility, GPU completion, scene quality, descriptor residency, and channel pressure may produce telemetry to the producer that owns the relevant policy, but they may not mutate an earlier stage's truth. Feedback becomes a new AST edit at the responsible producer or remains observation.

**Derived — recomputation and loss are safe to the right of the lock boundary because authority remains left.** A stale scene can cost freshness, a missing descriptor can draw the missing resource, and a rejected warp can hold or clear; none may rewrite world state. This is the same distinction the state model draws between authoritative state, rendered sampling, and presentation (`docs/state-model.md:15-29`, `docs/state-model.md:58-64`).

### 1.1 Stage contracts

**Proposed — the following table fixes each stage's input, publication, and lawful loss boundary.**

|Label|Stage|Consumes|Publishes|May discard or retry|
|-----|-----|--------|---------|--------------------|
|EC-01|ASTs|Producer-owned intent, state, and private time|Epoch-stamped edit batches|Only under that producer's semantics|
|EC-02|Lock boundary|Owned edit buffers|An atomic drain snapshot and returned credit|Unpublished producer drafts|
|EC-03|DAGs|Drain snapshots, prior back graph, explicit time|Versioned dependency graph and dirty frontier|Unpublished back-copy work|
|EC-04|Descriptors|Topologically ordered dirty nodes|Regional table and instance writes|Superseded regions before publication|
|EC-05|Heaps|Handles, descriptor records, resource payloads|Stable slots behind immutable bindings|Unreferenced generations|
|EC-06|Kernels|Dialect programs and heap spans|GPU-resident derived spans|Superseded scratch results before copy|
|EC-07|Geo|Instance and geometry handles|GPU-resident primitives|Culled or invalid instances|
|EC-07|Projection|Geometry and explicit view state|Projected primitives and depth|Unprojectable primitives|
|EC-08|Scene|Projected primitives, materials, one scene target|A stamped completed scene|Incomplete or superseded submissions|
|EC-09|Re-projection|Completed scene and refresh-time hot values|A measured warp, redraw, hold, or clear decision|Unsafe corrections|
|EC-10|Surface|One completed presentation submission|Visible pixels and presentation facts|Stale tokens and failed generations|

**Proposed — every boundary exposes typed refusal rather than best effort.** Cycles, stale generations, incompatible epochs, invalid projection, exhausted capacity, missed safety guards, unsupported devices, and unsafe reprojection are distinct results because silently guessing would erase the evidence needed to accept or reject the design.

## 2. ASTs own truth and time

**Verified — EC-01 names many independent producers: game worlds, UI, network replicas, an editor, and a lab.** Each producer is the only owner of its truth; the current arena, fire, and Julibrot viewer supply single-world evidence but do not establish the multi-AST engine (`docs/plans/engine-chain-backlog.md:11-15`).

**Proposed — an AST is any producer-owned description from which engine-visible edits can be compiled.** It need not be a syntax tree in memory: a deterministic game world, retained UI tree, replicated remote snapshot, editor document, or laboratory control model qualifies when it has stable identities, versioned meaning, and exclusive mutation.

**Proposed — AST identity is a pair of producer identity and producer-local object identity.** No central registry may silently merge two producers' names. Cross-AST references are explicit imported handles or declared relations, so destroying one producer cannot make another producer's unrelated local ID change meaning.

**Derived — producer plurality forbids a single “world update” callback as the engine contract.** Such a callback would make unrelated authors share a clock and mutation window; edit channels instead allow each AST to publish whenever its own semantics say a coherent change exists.

**Verified — the fixed 60 Hz simulation tick belongs to authoritative simulation rather than presentation.** The state model treats the simulation's fixed step as one state level's clock, and the ATW design separates that clock from scene and display cadence (`docs/state-model.md:23-40`; `docs/atw-first-rendering.md:35-49`).

**Proposed — 60 Hz is one AST's private rhythm, not the engine's clock.** UI may publish on input, a network replica on packet acceptance, an editor on transaction commit, and a lab on control change. Their epochs establish order within each producer; they do not pretend to be comparable timestamps across producers.

**Proposed — each AST adapter emits intent at the highest semantic level the DAG compiler understands.** It names created, removed, or changed identities and properties; it does not calculate heap coordinates, command draw order, mutate graph nodes, or retain a graph reference.

**Derived — the authority rule gives recovery a single direction.** When any derived stage is lost, reset, or found corrupt, the engine reconstructs it from AST snapshots and subsequent edits. Recovering an AST from descriptors, pixels, or heap contents would reverse the chain and is forbidden.

## 3. The lock boundary

**Verified — EC-02 and EL-03 have a concrete channel example.** The [Julibrot worker](julibrot/worker.md) uses four buffers, nine message kinds and credit on return. Its two transports have distinct fixtures. The ownership comparison admits differences in request slot and observation epoch (`crates/labs/julibrot/worker/src/wire.rs:41–63`, `channel.rs:1305–1452`).

**Proposed — each AST has one producer endpoint exposing two independently bounded edit lanes, PRE-PROJECTION and MAIN, and both lanes terminate at the single DAG owner thread.** Every buffer header carries `graph_kind`; each refresh drains each lane once and swaps its matching graph. Credit, apply wall, budget remaining, applied epoch, suffix age, and guard stops are returned per `(producer_id, graph_kind)`, so MAIN pressure cannot consume PRE-PROJECTION capacity. PRE-PROJECTION refuses or defers a complete transaction before it can cross the hard guard; MAIN retains an unapplied ordered suffix for the next slice.

**Proposed — the dual-lane boundary is crossbeam-shaped: many producer endpoints in aggregate and exactly one DAG consumer.** “Crossbeam-shaped” specifies exclusive send/receive ownership and independently bounded queues; it does not require the browser lowering to implement shared-memory queues or a particular Rust channel crate.

**Proposed — an edit buffer header carries producer identity, graph kind, monotonically increasing producer epoch, buffer identity and generation, payload length, and the last consumer credit returned for that lane.** The payload is a sequence of framed transactions whose internal order is authoritative for that producer and graph kind.

**Proposed — the DAG thread drains each lane atomically at a named boundary.** Atomic drain means ownership of the currently available complete buffers transfers as one snapshot: edits arriving after the boundary wait for the next drain, and no producer can mutate a transferred buffer. It does not mean every drained MAIN transaction must fit in one budget slice.

**Proposed — epochs reject ambiguity rather than repair it.** A duplicate epoch is idempotently reported, a skipped epoch is a typed gap requiring producer recovery, and an older epoch is stale. The consumer never invents a missing edit or reorders epochs to improve throughput.

**Proposed — no AST ever holds the DAG.** Producers receive handles, schemas, credits, and statistics; they never receive a graph node reference, mutation closure, lock guard, or callback executed inside the graph. The single consumer is therefore the only place graph invariants can be violated.

**Derived — there is no mutual-exclusion lock in the transfer proof.** The “lock” is the point where an immutable semantic transaction crosses by exclusive buffer ownership. A native mutex around a shared graph would allow producer code to run inside the graph's critical section and would fail this contract even if it happened not to contend.

**Proposed — one producer lane cannot block another's drain.** Each bounded lane is polled independently in stable `(producer_id, graph_kind)` order with a lane-local maximum accepted byte count learned from credit; a starved or corrupt lane produces facts and refusal for its identity while other lanes remain drainable.

**Proposed — boundary measurements record queued buffers, queued bytes, drain wall, suffix age, gaps, stale arrivals, returned buffers, guard stops, and buffer-starvation events per `(producer_id, graph_kind)`.** Reject the boundary if a producer lane obeying its credit can exhaust the pool, if PRE-PROJECTION drain p95 breaks its hard guard, if MAIN pressure changes PRE-PROJECTION credit, or if any interleaving changes a lane's accepted epoch sequence.

**Verified — EO-08 requires replay from recorded epoch-stamped edit batches before the general DAGs.** Recording the boundary bytes and delivery order therefore supplies P-01's frame-reproduction input without treating a derived graph as authority (`docs/plans/engine-chain-backlog.md:57`).

## 4. The AST-to-DAG compiler

**Verified — EC-03 distinguishes the future graphs from the current owner.** The lab publishes one paired state at either drain (`crates/labs/julibrot/worker/src/owner.rs:754–798`). Section 11 identifies where graph compilation would replace direct scheduling.

**Proposed — each graph is one `petgraph::StableGraph` containing the resource graph and frame graph together.** Stable indices support long-lived engine handles, while an engine generation beside each index prevents removal and reuse from reviving an old reference. The active dependency relation must remain acyclic even though the container alone cannot guarantee that property.

**Proposed — a node is a stable, typed declaration with source provenance, inputs, output identity, last-applied producer epochs, dirty state, and one pure evaluator.** Resource nodes declare durable data such as meshes, images, materials, kernel spans, and descriptor regions; frame nodes declare transient derivations such as instance sets, kernel dispatches, geometry bins, projections, scene passes, and publication records.

**Proposed — an edge is a typed forward dependency from a node whose published output is consumed by another node.** Edge kinds distinguish semantic data dependence, resource lifetime, execution order, and write hazard; they never encode reverse notification. Dirty propagation follows the forward adjacency regardless of edge kind, while scheduling may apply the stricter kind-specific constraints.

**Derived — placing resources and passes in one graph makes lifetime and execution order jointly checkable.** A pass cannot read a resource that has no live producing path, and resource relocation can dirty every consuming pass without a second graph's identity join. “Resource graph plus frame graph” denotes two roles in one acyclic dependency structure, not two separately synchronized databases.

**Proposed — compilation is a deterministic fold of each drained transaction into the back graph.** Create resolves or allocates stable nodes, update changes declared inputs, relate adds or removes typed edges, and destroy tombstones the identity after dependents are either removed or redirected to the missing resource. Invalid identity, generation, schema, or cycle closes the transaction without publishing half of it.

**Proposed — cycle detection is an admission gate.** Edge insertion checks whether the destination already reaches the source in the active relation; a cycle is a typed compiler error attributed to the producer, its epoch, and the proposed edge. The engine does not break the cycle by deleting an arbitrary dependency.

**Proposed — dirty marking records causes, not merely a boolean.** A node carries the earliest unapplied producer epoch per contributing AST and reason bits for value, topology, resource, pass-order, or time invalidation; repeated causes merge without losing the oldest provenance needed for latency accounting.

**Proposed — the dirty walk uses a stable topological order over the affected forward closure.** A node evaluates only after all dirty predecessors have produced their new back-copy outputs; stable node identity breaks otherwise equivalent ordering ties, so producer interleavings that yield the same epoch snapshot yield the same bytes.

**Proposed — evaluators emit regional descriptor writes, regional instance writes, heap uploads or relocations, kernel jobs, and pass records into an append-only back-copy publication plan.** They do not call the surface and do not mutate the front publication. EL-04's CPU contract remains uniforms plus dirtied regional writes, not a whole-table upload (`docs/plans/engine-chain-backlog.md:26-34`).

**Proposed — time dirtiness is explicit.** Nodes that depend on scene time declare their cadence or predicate and are inserted into the dirty frontier with the time stamp that triggered them; walking the entire graph merely because a frame exists is a failed implementation.

**Proposed — compiler measurements record transaction validation, nodes touched, forward-closure size, topological-walk wall, writes and bytes by region, allocation churn, cycle refusals, and no-op edits.** Reject the design if steady unchanged refreshes walk the graph, if equal snapshots emit unequal plans, or if regional traffic approaches full-table traffic under representative localized edits.

## 5. Two DAGs, four graph instances, one owner thread

**Proposed — one DAG thread owns PRE-PROJECTION and MAIN, and each DAG has a front and a back `StableGraph`.** There are four graph instances, never one graph guarded for readers. The front is immutable for its published version; only the DAG thread mutates the back.

**Proposed — PRE-PROJECTION is the hard-deadline graph.** It contains structural choices needed at surface refresh, including which handles are hot, their descriptor locations, warp inputs, UI/viewmodel membership, and required motion records. At every refresh its sequence is `drain → swap → emit hot descriptor metadata → warp`, with compilation of complete admitted transactions contained inside the bounded drain phase.

**Proposed — MAIN is the budgeted scene graph.** It receives scene-rate world, resource, and pass edits, applies coherent transactions in stable order until the safety deadline guard would be crossed, and carries the unapplied suffix forward. The producer's credit should make the guard exceptional; that thread does not invent a second pacing policy.

**Proposed — one refresh contributes one MAIN application slice.** After the refresh-critical PRE-PROJECTION path is secured, the DAG thread drains MAIN, applies a coherent prefix within the remaining declared budget, and swaps that prefix for subsequent scene work; later refreshes resume the ordered suffix rather than replaying or coalescing it.

**Proposed — every surface refresh performs two independent drains and two swaps.** PRE-PROJECTION drains and swaps before warp; MAIN drains and swaps at its scene-work boundary so a coherent applied prefix becomes available for subsequent scene submission. An empty drain still advances refresh observation but may publish the same graph version with a new refresh fact rather than clone data.

**Proposed — a graph swap exchanges front and back roles after the back represents a coherent prefix.** Once the former front has no reader lease, the DAG thread brings it from its recorded base epoch to the published baseline by replaying the committed mutation log, then applies new work there; this keeps exactly four graph instances and makes catch-up bytes and wall first-class costs.

**Derived — partial MAIN application is safe because no reader sees the graph being changed.** Transactions are atomic within the back copy, the swap exposes only the last coherent prefix, and the ordered suffix remains owned for later application. Partial does not mean a node record, descriptor write, or edge set can be visible half-formed.

**Proposed — the back graph and its emitted publication plan are invisible until swap.** Descriptor uploads or instance writes staged for an uncommitted transaction cannot leak ahead of the graph version that gives them meaning.

**Proposed — publication uses an arc-swap-shaped versioned pointer carrying graph kind, publication epoch, included producer epochs, graph generation, and descriptor-plan identity.** “Arc-swap-shaped” specifies atomic whole-version replacement and retained lifetime; browser and single-thread lowerings may implement the same semantics without shared-memory atomics.

**Proposed — a reader loads exactly one published version and holds it for a whole frame.** Scene encoding, descriptor resolution, kernel scheduling, geometry, and projection for that frame use the same MAIN version; warp reads one PRE-PROJECTION version and the one scene version stamped on its source. Reloading mid-frame is a torn-frame bug.

**Proposed — graph reader leases end after CPU frame construction and before that graph instance can become the mutable back copy; GPU submissions retain emitted tables and commands, not a graph reference.** A lease surviving into the next reuse is a typed `GraphLeaseBusy` failure that preserves the last publication and counts a missed swap rather than blocking the refresh.

**Proposed — publication epochs are monotonic per graph and carry a producer-epoch vector.** Equality of publication epochs means identity of the published graph, while producer epoch comparison answers freshness. A single scalar is insufficient to claim that independently clocked ASTs are mutually current.

**Proposed — hard and soft limits are measured separately.** PRE-PROJECTION records drain, apply, emit, and guard margin against each refresh; MAIN records admitted credit, coherent transactions applied, suffix depth, wall consumed, and budget remaining. Reject the four-graph design if copying dominates the saved work, readers retain versions until memory is unbounded, PRE-PROJECTION misses its guard, or MAIN age grows while compliant producers receive positive credit.

## 6. Credit is the producer API

**Verified — the [Julibrot channel](julibrot/worker.md#storage-and-return) returns consumer facts.** The main thread can replace the one unstarted orbit request and charges measured work on return. The [producer](julibrot/worker.md#admission-and-cancellation) uses its projected credit to admit or delay starts. Neither side can discard a required buffer return (`crates/labs/julibrot/worker/src/endpoint.rs:283–428,792–919`, `credit.rs:110–234`).

**Proposed — every returned edit buffer carries the next credit plus the consumer's apply wall, budget remaining, highest epoch applied, suffix age, guard stops, queue depth, and refusal counters for that `(producer_id, graph_kind)` lane.** These facts describe observed lane capacity; they are not promises that the next edit has zero cost.

**Proposed — credit is denominated per graph kind in estimated consumer work and capped bytes, not message count alone.** Each edit opcode has a conservative learned cost charged by touched nodes, expected forward fan-out, and payload bytes; the return path updates that lane's estimate from measured application without allowing a single underestimated edit to exceed the absolute safety cap.

**Proposed — producers own coalescing.** Before transfer, each AST may replace superseded value edits, collapse create-update chains, combine adjacent regions, or choose a lower semantic rate when its own rules allow. It must preserve transactions, epochs, destroys, cross-object ordering, and any edit whose omission changes truth.

**Proposed — producers size each lane's next batch to that lane's returned credit.** Zero credit means retain and coalesce locally; positive credit bounds the next work offered to the named graph. A correctness transaction that cannot be split and cannot fit the lane's maximum credit is a typed `EditTooLarge` configuration refusal, not permission to overfeed.

**Proposed — the DAG thread performs no coalescing, throttling, sleeps, token-bucket delay, or clock slicing.** It drains the already-shaped buffers, applies complete transactions in order, and stops MAIN only at the safety deadline guard. PRE-PROJECTION rejects or defers a buffer that cannot fit its hard boundary rather than beginning an unsafe transaction.

**Derived — overfeeding is a producer-side bug attributed to one graph lane.** The consumer reports offered work, admitted work, applied wall, guard stops, suffix age, and returned credit under `(producer_id, graph_kind)`; the engine does not hide one lane's excess by making the other graph or another AST wait.

**Proposed — initial credit is deliberately small and calibration is monotone-safe per lane.** A new producer proves each graph kind's cost with bounded batches, credit grows only from sustained margin in that lane, and any guard stop cuts only its next matching credit immediately. Reject the API if compliant lanes oscillate without converging, if cost prediction systematically understates fan-out, if MAIN pressure shrinks PRE-PROJECTION credit, or if consumer-side queueing becomes the normal backpressure mechanism.

## 7. Hot descriptors at warp rate

**Verified — EC-04 and EL-04 distinguish scene and refresh traffic.** The [Julibrot app](julibrot/app.md) polls before preparing HOT. A reference acceptance can refresh the prepared state again in that turn. The three-slot ring and its dynamic offset implement the refresh side (`crates/labs/julibrot/app/src/frame/loop.rs:2734–2946`, `present/src/uniform.rs:7–83,267–301`, `present/src/gpu/device/warp.rs:64–86,192–215,492–520` under the same lab).

**Proposed — hot descriptors are a small value class updated at WARP rate, meaning surface refresh rather than scene production.** The initial class contains camera pose, late-latched player-controlled poses such as a viewmodel, UI transforms, and motion data needed to reproject the retained scene.

**Proposed — the immutable bind group contains one fixed-identity hot UBO whose storage is a dynamic-offset ring.** The refresh chooses a slot that cannot still be in flight, writes only that slot, and binds its offset; scene submissions holding older slots never stall or observe replacement.

**Proposed — start with three slots as in [J-05](#111-current-stage-map) and measure the in-flight requirement on each target.** A slot still needed by scene or warp cannot be overwritten safely. On exhaustion use a typed `HotRingBusy` refusal or retain the previous presentation.

**Proposed — PRE-PROJECTION decides which handles are hot and publishes their stable locations; the warp pass's own producer writes their latest values directly into the selected ring slot.** This value-only path bypasses the edit-channel drain and graph mutation, while any membership, identity, layout, or resource change remains a graph edit for the next PRE-PROJECTION swap.

**Derived — bypass is safe only because it cannot change meaning.** A direct hot write may update the value of an already-declared field for an already-selected handle; it may not allocate, free, change generation, alter dependencies, switch a material, create geometry, or move truth between ASTs.

**Proposed — hot data is warp-only and cosmetic.** It is never fed into simulation, sent on the network, stored in a save, used to advance a tick, or copied back into an AST. If gameplay needs the same input, its authoritative consumer reads the input stream independently and publishes a later AST epoch (`docs/atw-first-rendering.md:90-122`; `docs/state-model.md:58-64`).

**Proposed — scene frames stamp the hot slot or pose version from which they were rendered.** Re-projection computes from that stamped source to the newest compatible destination; treating the newest hot values as both source and destination would erase the motion the warp must correct.

**Proposed — hot measurements include bytes per refresh, slot wait/refusal count, source-to-destination age, late-latch age, write wall, and warp compatibility outcome by hot class.** Reject a proposed hot class if it changes non-cosmetic truth, commonly forces redraw, makes the UBO exceed the floor, or stalls an in-flight scene often enough to miss the refresh guard.

## 8. Descriptors, heaps, and kernels

**Verified — EC-04 through EC-07 are paid stages on the WebGL2 floor.** They establish integer descriptors, fixed heaps, dialect-v2 kernels, handle-fetch geometry, and projection as the last nonlinear per-vertex step (`docs/plans/engine-chain-backlog.md:16-19`).

**Derived — sequencing is evidence-gated: the heap-lattice experiment completes first, and engine architecture advances only the bind-once and indirection mechanisms its measurements paid.** The measured throughput and upload reduction justify testing this design on real workloads; they do not predict a Julibrot or arena win.

**Verified — the heap is bind-once integer indirection, explicitly not bindless.** WebGL2 sees a fixed finite DATA texture array, IMAGE texture array, their fixed samplers, and a descriptor UBO; immutable bind-group identity survives allocation and relocation because updates change contents and records rather than bindings (`docs/gpu-resource-heap.md:5-23`, `docs/gpu-resource-heap.md:59-67`).

**Verified — descriptors and handles already have a paid lifetime contract.** The descriptor table is a UBO of fixed-size integer records, slot zero is the missing resource, and a handle combines descriptor index with a generation that changes on free so stale CPU use is rejected (`docs/gpu-resource-heap.md:33-57`).

**Proposed — the DAG compiler targets that existing ABI rather than replacing it.** Resource nodes allocate or resolve generation handles, descriptor nodes emit regional UBO writes, instance nodes carry handles, and relocation changes a descriptor record while stable upstream identities remain unchanged.

**Derived — DATA and IMAGE are heap classes, not AST categories.** An AST describes semantic resources; descriptor compilation chooses a physical heap class only after format, sampling, capacity, and lifetime requirements are known. A new format or filtering rule requires a separately measured class rather than a hidden special binding (`docs/gpu-resource-heap.md:17-31`).

**Verified — [kernel dialect v2](gpu-heap-lattice.md#8-kernel-dialect-v2-over-heap-handles) assembles gather-only fragment work over heap spans.** Dispatch rejects input and output handles that alias. Results pass through SCRATCH into sampled DATA by GPU copy and feed geometry without a CPU round trip (`crates/labs/heap/src/dialect.rs:464–482,509–553`, `executor.rs:1222–1294`, `lattice_gpu.rs:1282,1386,1502` in the same directory at `3afa557f`, `docs/plans/engine-chain-backlog.md:18,34`). This execution path still accepts WGSL strings. The [shared shader migration](shaders.md#order-and-dependencies) concerns how those inputs are produced.

**Proposed — a kernel node consumes generation-checked input spans and publishes a new output-span generation only after the scratch copy completes.** Geometry nodes may consume that published span by handle; no normal path reads kernel output back to an AST or expands it into per-instance CPU data.

**Derived — bind-once does not mean write-once.** Regional descriptor, texture, instance, and uniform writes are the intended mutation mechanism; resource identity is immutable at binding boundaries while data versions advance behind handles. Whole-table rebuilds remain evidence of a failed dirty walk, not a feature of the heap.

**Proposed — heap pressure returns through typed allocation facts to the AST producer responsible for policy.** Missing-resource substitution is legal for a derived pixel, but eviction priority, content reduction, or retry becomes a producer edit; the heap cannot delete authoritative objects merely to fit.

**Proposed — descriptor and heap gates record regional bytes, descriptor resolves, stale-generation refusals, relocations, fragmentation, live spans, scratch copies, bind changes, readbacks, and compute-to-geometry residency.** Reject the integration if graph-driven rendering reintroduces per-object bind groups, per-draw uploads, silent generation wrap, direct sampled-output overlap, or routine CPU readback.

## 9. Concurrency lowerings

**Verified — the [Julibrot worker](julibrot/worker.md) uses a module worker and transfers owned buffers.** The same-thread port exercises ownership without reproducing the browser event loop (`crates/labs/julibrot/worker/src/browser_owner.rs:70–124,249–309`, `channel.rs:1251–1304,1414–1452`).

**Proposed — Web Workers are the browser concurrency lowering.** Each producer that warrants isolation owns its AST and producer endpoint in one worker; the main or dedicated DAG worker owns the consumer endpoint and graph state. Messages carry framed transferred buffers, never references into another wasm instance.

**Proposed — the browser design has no shared-memory wasm threads and therefore no COOP/COEP dependency.** Correctness may not rely on `SharedArrayBuffer`, atomics, shared linear memory, or cross-origin isolation; a platform may still supply those features without changing this contract (`docs/minimum-requirements.md:19-29`).

**Derived — exclusive mutation does not imply physical zero-copy.** Sender detachment and unique return establish ownership. Browser copy costs and allocation behavior require [measurements](julibrot/worker.md).

**Proposed — native lowering may use bounded ownership-transfer channels with the same edit framing, epochs, credits, and returned buffers.** Native scheduling must not leak into semantics: an equal producer trace yields the same accepted transaction order and publication epochs as the browser trace.

**Proposed — single-thread wasm is the cheapest lowering of the channel abstraction, not a degraded mode.** Endpoints hand the same owned buffers through an in-process queue and run producer steps cooperatively; message kinds, epochs, credit, cancellation, statistics, and refusal results remain identical.

**Derived — “same abstraction” forbids a direct-call shortcut into the DAG.** Removing transfer overhead is permitted; removing exclusive buffer state, bounded queue, producer credit, epoch validation, or return path would create a second engine whose behavior cannot validate the worker path.

**Proposed — lowering equivalence is tested with adversarial traces.** Reordered delivery, delayed returns, cancellation, stale epochs, pool growth, zero credit, shutdown, and producer overfeed must produce the same semantic events across Web Worker, native, and single-thread modes, with only measured transport facts differing.

**Proposed — reject a concurrency lowering if it requires cross-origin isolation, permits two writers to one buffer or graph, changes accepted epoch order, strands a transferred buffer, or makes progress depend on an unbounded wait.** A performance loss alone selects another lowering; a semantic difference rejects it.

## 10. The device floor

**Verified — EL-01 fixes the target at wgpu 24 over WebGL2, not WebGPU.** The required device floor is WebGL2 plus `EXT_color_buffer_float`, and the project does not assume optional float filtering, float blending, timestamps, WebGPU, or shared-memory wasm (`docs/plans/engine-chain-backlog.md:26-34`; `docs/minimum-requirements.md:5-29`).

**Proposed — initialization requests and validates exactly that floor before the first engine resource is created.** WebGL2 context creation and the float render-target extension are conjunctive requirements; live limits then size heaps, descriptor tables, hot-ring alignment, texture extents, and in-flight work.

**Verified — a missing floor is already specified as a typed refusal rather than a degraded picture.** Initialization must name the exact absent capability and stop; it may not switch to WebGPU, CPU rendering, reduced precision, or an untested texture path (`docs/minimum-requirements.md:31-39`).

**Derived — “nothing else assumed” makes optional features optimizations with equivalence oracles.** A faster path using an exposed optional capability must retain the floor path, report which path ran, and demonstrate semantic equivalence; absence of the feature cannot change supported content meaning.

**Proposed — engine-level initialization aggregates refusals without obscuring the first cause.** Surface, heap, descriptor, shader translation, and float-target checks return typed variants carrying requested and delivered limits; UI may format them, but no subsystem replaces them with a panic or blank canvas.

**Proposed — floor conformance is rejected when any mandatory scene, kernel scratch-copy, hot-ring, reprojection, or surface path needs an undeclared capability.** A content tier may exceed live capacity and refuse that content, but the base engine must still run its minimum conformance scene on every admitted device.

## 11. The Julibrot as the first chain miniature

**Derived — the [lab](julibrot-lab.md) exercises one world's path from intent to surface.** Its four real coordinates and escape relief exercise ambient rotation, both perspective reductions and the observer camera. This makes [projection](julibrot/math.md) relevant to the arena without requiring the engine to understand orbits. The engine can exercise multiple producers and heap classes independently.

### 11.1 Current stage map

**Verified — the following boundaries describe the whole-grid path at `3afa557f17b355630ccab5472b0253421c6c29d7`.** Source paths start at `crates/labs/julibrot/`. The last column identifies the **proposed** extension at each boundary. The [projection backlog](plans/backlog.md#julibrot-app-web) distinguishes missing evidence from work already delivered.

|Boundary|Evidence|Extension|
|---|---|---|
|J-01 AST edit|Requested controls and saved rows enter a controller (`app/src/state.rs:1024–1158,1231–1259`, `app/src/saved.rs:25–66`).|Publish explicit edit batches with the requested revision.|
|J-02 ownership transfer|Endpoints return trailer-identified storage and credit (`worker/src/endpoint.rs:224–267,792–919`, `worker/src/wire.rs:387–432`).|Separate edit schema from transport and inherited browser dependencies.|
|J-03 owner and drains|One consumer publishes both staged records at a checked epoch (`worker/src/owner.rs:627–646,754–798`).|Expose changed inputs separately from observation epoch.|
|J-04 graph compilation|The app prepares and schedules work directly (`app/src/frame/loop.rs:2781–3050`).|Identify dependencies and dirty resources before compiling edits to resource and frame nodes. Keep lab types outside the graph core.|
|J-05 HOT publication|The presenter writes a 288-byte payload at a ring slot (`present/src/uniform.rs:7–83,267–301`, `present/src/gpu/device/warp.rs:64–86,192–215,492–520`).|Carry the epoch and offset through a general fixed-identity writer.|
|J-06 scene descriptors|A grid has a scene block and a sampled pose (`present/src/uniform.rs:111–144`, `present/src/state.rs:64–143`).|Emit regional descriptors with versioned identities.|
|J-07 kernel jobs|The app requests shallow or deep work against DATA through scratch (`app/src/frame/loop/browser/submit.rs:344–489`, `kernels/src/gpu.rs:354–505`).|Use graph-issued jobs and explicit publication receipts.|
|J-08 value and reconstruction|Paired output and a joint completion exist at grid indices (`kernels/src/gpu.rs:513–706,879–938`, `kernels/src/tile_job.rs:1620–1788`).|Publish the visible source sample and matching reconstruction after visibility.|
|J-09 geometry and projection|The mesh fetches samples and projects lifted vertices (`present/src/mesh.rs:34–121`, `present/src/shader.rs:43–155`, `math/src/reprojection.rs:380–484`).|Fetch instance handles and explicit pose-stamped source records.|
|J-10 scene publication|One pending scene can join a retained scene. The fence controls promotion (`present/src/gpu/device/scene/submit.rs:28–190`, `present/src/gpu/device/poll.rs:49–85`).|Publish a completed identity, resources and pose from MAIN.|
|J-11 reprojection and composition|The planner and GPU choose homography, redraw, hold or clear (`present/src/planner.rs:127–218,331–435`, `present/src/gpu/device/warp.rs:311–405`).|Compose compatible sources in target depth.|
|J-12 surface|The app holds the surface for the matching warp and resolves completion separately (`app/src/surface.rs:45–111`, `app/src/frame/loop.rs:761–926,3573–3683`).|Expose acquisition, refusal and presentation outside the measured work through one port.|

### 11.2 Tiled-reprojection constructs on the chain

**Derived — the [rendered-tile design](julibrot/tiled-reprojection.md) splits index, storage and visibility.** The chart pyramid limits candidate search. MAIN schedules holes before detail and protects backdrop coverage during replacement. Descriptors map logical identities to pose headers and paired spans. The kernel result needs source visibility before it can stand for a rendered view. Geometry reconstructs the source winner, projects it through the complete target chain and competes by target nearness. Shade the winning value in the current palette. The index cannot decide an intersection.

**Proposed — demand crosses back as a new producer edit.** Coverage and benefit telemetry inform the cache producer's next MAIN demand epoch. Keep warp-only hot values out of the edit. The [completion question](julibrot-lab.md) concerns when this path is needed for the lab.

### 11.3 Named seams and comparison

**Proposed — compare each replacement with the same whole-grid input.** Preserve per-transport events, accepted epochs, descriptor bytes, scene identities, planner outcomes, fence order and pixels within the fixture's tolerance. A lossless capture permits a byte comparison. Compare normalized facts and report the excluded timing and load fields separately. Use the [study's additional comparisons](julibrot/tiled-reprojection.md#oracle-browser-proofs-and-published-facts) for tile-only behavior.

**Verified — the fixtures cover different parts of this comparison.** See `worker/src/channel.rs:1305–1452`, `app/src/frame/loop/tests.rs:6089`, `present/src/planner.rs:1656–1746`, `present/src/gpu/device/tests.rs:1051` and the served `web/labs/julibrot/whole-grid-oracle.html:30–63,155–188,238–313` from the repository root. A stable trace for one row does not establish parity across views.

## 12. Arena migration and the 4D target

**Verified — Ember's fixed-order mesh IDs are already described as a proto-heap.** The heap contract makes allocation, lifetime, capacity, and backend lowering explicit without giving heap contents simulation authority (`docs/gpu-resource-heap.md:13-15`).

**Verified — EO-05 names the arena as the first engine customer after this EO-04 design.** Its intended entry points are the mesh table, handle-bearing instances, warp presentation, and simulation AST over the transfer channel (`docs/plans/engine-chain-backlog.md:53-55`).

**Proposed — arena migration advances one tier only when the preceding tier supplies its measured reason.** Each tier retains the previous arm as an equivalence and rollback path until its gate passes; “the heap lab was faster” cannot substitute for an arena measurement.

|Tier|Change|Measured reason to advance|Reject or remain on prior tier when|
|----|------|--------------------------|-----------------------------------|
|A0 Baseline|Instrument fixed mesh IDs, per-draw bindings, uploads, CPU encode, GPU scene, memory, and pixels without changing representation|Produces the arena-specific cost distribution and parity images needed by every later comparison|Counters are incomplete, unstable, or distort frame cost beyond the declared probe bound|
|A1 Handle shell|Replace external fixed IDs with index-plus-generation handles that resolve to the same fixed mesh table|Proves stale-reference rejection, deterministic allocation, and pixel identity before moving data|Any stale handle resolves live, generation retirement is unbounded, or CPU cost exceeds the predeclared noise band|
|A2 Descriptor mesh table|Move mesh metadata behind the descriptor UBO while keeping current geometry and draw topology|Advances only if regional bytes, binding calls, or encode wall improve on representative arena frames|Whole-table writes appear, binds rise, pixels diverge, or the improvement is below measurement resolution|
|A3 Instance handles|Make instance records carry mesh and material handles, then bin by resolved mesh|Advances only if draw/bind count or CPU encode p95 falls without unacceptable bin/build cost|Sorting dominates, instance bytes grow past budget, or stable ordering and pixel oracles fail|
|A4 DATA and IMAGE heaps|Place numeric/material data and eligible images in their declared heap classes behind immutable bindings|Advances only if upload, relocation, residency, and scene cost beat the A3 arm within live device walls|Fragmentation, class proliferation, optional-capability dependence, or missing-resource frequency exceeds its gate|
|A5 GPU-derived geometry|Let eligible dialect-v2 kernels publish spans consumed by geometry handles without CPU readback|Advances only when a real arena workload shows lower CPU/upload cost and acceptable GPU/latency cost|Readback returns, scratch-copy or GPU cost erases the gain, or derived data can influence simulation authority|
|A6 Producer and DAG|Move the simulation AST to its channel and compile arena scene edits through MAIN/PRE-PROJECTION graphs|Advances only when equal fixed-tick replays and pixels accompany bounded drain, dirty-walk, publication, and scene age|Simulation rhythm changes, a graph becomes authoritative, graph overhead exceeds regional savings, or compliant backlog grows|

**Derived — the first three tiers isolate identity from placement and placement from draw policy.** That separation gives failures a single cause: generation safety at A1, regional descriptor economics at A2, and batching economics at A3. Combining them would make a faster frame unable to prove which contract earned it.

**Proposed — arena hot adoption is likewise incremental.** Camera values enter the hot ring first, then a player-controlled viewmodel pose, then UI transforms, and finally motion data; each class advances only when late-latch age improves without increasing incompatible warp/redraws or crossing the refresh guard.

### 12.1 The unmerged 4D corpus is a target, not this design

**Verified — the unmerged `origin/docs/4d-arena` branch contains four target documents under `docs/`: `4d-first-engine.md`, `4d-content.md`, `4d-torus-world.md`, and `bound-movement.md`.** They remain a branch-only target corpus; this document does not copy their designs or promote that branch into the current engine contract (`origin/docs/4d-arena:docs/4d-first-engine.md:1`, `origin/docs/4d-arena:docs/4d-content.md:1`, `origin/docs/4d-arena:docs/4d-torus-world.md:1`, `origin/docs/4d-arena:docs/bound-movement.md:1`).

**Proposed — the chain must be able to carry three generalization points without knowing their mathematics.** The higher-dimensional world quotient belongs in the authoritative AST, the slice operation becomes an explicit derived stage, and the after-the-fact warp limit becomes the structural split between scene work and safe presentation work.

**Derived — the world quotient belongs in the AST because it defines source identity and placement, not pixels.** The target topology is a finite quotient source queried into local views; treating its manifestations as heap or scene authority would make residency decide what exists (`origin/docs/4d-arena:docs/4d-torus-world.md:9-41`; `origin/docs/4d-arena:docs/4d-content.md:19-31`).

**Derived — slicing is a stage between authoritative world data and ordinary geometry.** The target describes the visible slice as a lossy render derivation that carries slice identity into scene state; it may be discarded and rebuilt and never becomes a collider or world source (`origin/docs/4d-arena:docs/4d-first-engine.md:33-63`, `origin/docs/4d-arena:docs/4d-first-engine.md:122-156`, `origin/docs/4d-arena:docs/4d-first-engine.md:176-182`).

**Derived — the ATW limit defines the hot/cold split.** Motion that preserves the source slice may be corrected in re-projection; phase or hyperplane changes require slice and scene work, so a completed scene may be held but not reinterpreted as another slice (`origin/docs/4d-arena:docs/4d-first-engine.md:87-118`). Bound movement makes some ordinary locomotion revise phase and inherit that non-warpable path (`origin/docs/4d-arena:docs/bound-movement.md:104-118`).

**Proposed — a future slice node consumes one versioned world description, explicit slice definition, and time, then publishes generation-handled geometry plus a slice stamp.** This is only a carrier requirement: algorithms, topology policy, physics, content encoding, quotient search, and movement binding remain outside this document.

**Proposed — the 4D target rejects any engine shortcut that assumes geometry is authoritative, every hot pose is warpable, world identity is a resident instance ID, or a scene frame lacks the derivation stamp needed to prove compatibility.** Passing these negative constraints does not validate or adopt the 4D design.

## 13. Costs, failure modes, and rejection gates

**Verified — the heap lab measured 2.81× throughput at 1,048,576 draws while reducing the compared per-frame upload from 16 MiB to 16 bytes, about one million times less.** The lattice document states that this result motivates indirection and separation of data from commands but is neither a portable prediction nor proof for other workloads (`docs/gpu-heap-lattice.md:7-15`).

**Derived — that evidence is the reason to test this architecture, not its promised outcome.** The engine chain spends graph memory, compilation work, extra indirection, transferred buffers, version retention, and more failure states in pursuit of regional traffic and stable bindings; an arena or product workload may reject the trade even though the heap microbenchmark remains true.

### 13.1 Proposal register and gates

**Proposed — every unimplemented construct in this document remains conditional on the corresponding evidence below.**

**Proposed — gate readiness.** A gate specification is not an executable acceptance result until its row names an existing or newly added harness, a reference arm, captured facts, target identity, and every qualitative threshold. Harness absence is reported as `measurement unavailable`, never as a pass.

|Proposal|Construct and cost paid|Required evidence|Rejection gate|
|--------|-----------------------|-----------------|--------------|
|P-01|Forward pure-stage contract; explicit version and time metadata on every boundary|Deterministic replay from equal AST snapshots and time stamps through equal command/table hashes|Any output depends on scheduling, hidden mutable state, or a later-stage value|
|P-02|Many ASTs with producer-local identities and clocks; adapter and schema complexity|Two or more unlike producers publish concurrently without identity collision or shared cadence|A producer loses sole authority, IDs alias, or engine timing changes producer truth|
|P-03|Crossbeam-shaped dual-lane producer endpoints; buffers, graph-kind framing, validation, and return traffic|Adversarial ownership and epoch traces plus per-lane drain wall, credit, suffix age, guard, and starvation distributions|Double ownership, gaps repaired silently, compliant starvation, MAIN pressure changes PRE-PROJECTION capacity, or PRE-PROJECTION drain misses its guard|
|P-04|One combined resource/frame `StableGraph`; node/edge memory and cycle checks|Equal snapshots yield equal stable topology and plans; cycle, stale-generation, and destroy tests refuse cleanly|A cycle publishes, stable identity revives, or graph overhead exceeds the regional work saved|
|P-05|Dirty-cause propagation and stable topological walk; frontier bookkeeping|Localized edit corpus reports closure, bytes, and wall well below full-graph/table rebuild|Unchanged refresh walks, ordering changes bytes, or representative fan-out becomes effectively global|
|P-06|Two double-buffered DAGs; four graph instances and copy/version-retention cost|Refresh traces prove two drains/swaps, coherent-prefix publication, immutable frame reads, bounded retained memory|Torn reads, half transactions, hard-guard misses, copy domination, or unbounded old versions|
|P-07|Credit-shaped producer API; estimation and statistics per `(producer_id, graph_kind)`|Mixed-cost producer lanes converge to bounded queue age without cross-graph capacity theft while the DAG thread performs no ordinary shaping|Oscillation, systematic undercharge, lane cross-starvation, MAIN pressure consumes PRE-PROJECTION credit, or consumer queueing becomes normal pressure|
|P-08|Refresh-rate hot UBO ring; extra uniform bytes and compatibility checks|In-flight stress proves no overwrite/stall and measures lower late-latch age under the refresh guard|A value changes truth, ring exhaustion is routine, or redraw/refusal cost exceeds latency gain|
|P-09|DAG-to-descriptor/heap/kernel integration; indirection and allocation overhead|Regional-write, bind, generation, scratch-copy, residency, CPU, and GPU comparisons on real workloads|Per-object binding returns, readback returns, stale handles resolve, or indirection loses on the target|
|P-10|Worker/native/single-thread channel lowerings; duplicated wasm memory and transport work|Equal semantic trace across modes plus browser detachment, copy, allocation, shutdown, and wall facts|COOP/COEP becomes required, semantics diverge, a buffer strands, or progress waits without a bound|
|P-11|Typed WebGL2-floor initialization and optional-path equivalence|Minimum conformance scene and refusal fixtures on the capability matrix of EO-06|An admitted device lacks a mandatory path or an optional feature changes meaning|
|P-12|Julibrot seam extraction and tiled value/reconstruction path; dual arms, protected backdrop, and tile metadata cost|Whole-grid parity first, then descriptor round-trip, source reconstruction, full-target projection, depth-order independence, exhaustive index, protected backdrop, demand, palette-immediacy, and seam oracles|Existing traces regress, app internals leak through seams, a later-stage signal bypasses a producer edit, or tiles cost more without meeting freshness/quality gates|
|P-13|Tiered arena handle/heap/DAG migration; temporary duplicate paths and instrumentation|Every A0–A6 tier supplies its named arena-specific reason and preserves fixed-tick replay and pixel oracles|A tier cannot isolate its gain, changes authority, exceeds floor walls, or fails to beat its retained prior arm|
|P-14|Carrier seams for world quotient, slice stage, and warp/scene compatibility; added stamps and node kind|Synthetic higher-dimensional records cross the chain without geometry authority or unsafe warp acceptance|A later stage defines world identity, a slice becomes truth, or incompatible slice stamps can reach warp|

### 13.2 Cross-cutting failure modes

**Derived — `StableGraph` is not evidence of a DAG.** A container choice supplies stable slots but does not prevent cycles, stale edges, or semantically backward dependencies; only admission checks, topological oracles, and typed edge direction establish the contract.

**Derived — double buffering can move rather than remove contention.** Full graph cloning every refresh, long-held reader versions, or catch-up replay touching a wide frontier can cost more memory and wall time than a lock. P-06 rejects the design on measured catch-up and retention, not on nominal lock freedom.

**Derived — coherent-prefix publication can still be stale.** It prevents torn state but does not guarantee freshness; MAIN age and producer-epoch lag must remain visible, and the engine must hold a semantically older complete scene rather than call a growing backlog success.

**Derived — credit can become circular evidence.** If the consumer reports low credit because a producer sent too much, and the producer estimates cost only from that low credit, the system may never discover recovered capacity. Calibration therefore needs bounded probes and separate measured work cost while still keeping overfeed attributable to the producer.

**Proposed — the hot bypass is treated as the highest-risk backward path.** Its speed makes it tempting to place view-dependent gameplay, hit tests, network pose, allocation, or scene membership there; byte-layout tests alone cannot detect that authority error, so reviews and input-flow traces must prove every hot consumer terminates at presentation.

**Derived — a one-pass depth buffer proves only comparable target depth.** It cannot repair descriptors from incompatible slices, stale reference generations, unsupported reconstruction, or missing coverage. Compatibility and validity reject candidates before depth composition ([admission rules](julibrot/tiled-reprojection.md#validity-compatibility-and-invalidation)).

**Derived — immutable bindings can conceal mutable lifetime bugs.** A stable bind group does not make a reused descriptor index safe; generation checks, in-flight leases, retirement on wrap, and frame-held versions remain necessary (`docs/gpu-resource-heap.md:45-57`).

**Derived — message passing bounds ownership, not scheduling.** A hidden browser tab or busy worker can delay progress beyond a nominal timer; deadlines bound the engine's reaction once scheduled and require stale hold, cancellation, or typed refusal rather than a claim about unscheduled wall time ([worker timing](julibrot/worker.md)).

**Derived — the floor may reject content even when it admits the engine.** Live texture, layer, UBO, and memory limits can be below a content tier's requirements; honesty requires separate engine-capability and content-capacity refusals rather than an expanded device promise (`docs/minimum-requirements.md:13-29`; `docs/gpu-resource-heap.md:23-31`).

**Derived — 4D generality can be faked by widening records.** The target requires an authoritative quotient, explicit lossy slice derivation, and a non-warpable compatibility boundary; extra coordinates without those stage semantics do not demonstrate the carrier contract.

### 13.3 Acceptance posture

**Proposed — thresholds are declared before each evidence run and reported with requested versus delivered values, warm-up policy, sample count, median, p95, maxima where safety matters, and target identity.** A threshold tuned after seeing the result is exploration and cannot accept a construct.

**Proposed — comparisons retain a reference arm until the new arm passes correctness and cost gates on the same workload.** A faster wrong pixel, a lower upload count with more GPU wall, or a smoother median with guard misses is a rejection, not a partial win.

**Proposed — failure removes the smallest responsible construct.** A failed hot class returns to scene rate, a failed arena tier stays on its predecessor, a failed worker lowering selects another lowering, and a failed DAG economics test retains direct compilation; failure does not authorize weakening authority, device, or honesty laws.

**Derived — the design succeeds only if its measurements preserve the chain's asymmetry.** Performance facts may cause an AST producer to publish a new policy edit, but no derived stage may silently change what the AST meant. That is the invariant against which the Julibrot refactor, arena migration, and any later 4D generalization are reviewed.
