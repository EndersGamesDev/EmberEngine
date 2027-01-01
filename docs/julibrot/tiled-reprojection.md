# Rendered-tile reprojection for the Julibrot lab

## Decision summary

Cache **rendered, pose-stamped source-screen tiles**, each with the visible value and its depth and reconstruction data. Keep multiple views of compatible content. Reproject each from its own pose into the requested pose, resolve different points by nearness there and shade the winner using current display inputs. A second source can show a fold the first never saw. A coarse sample that fills a visible hole buys coverage that a better sample elsewhere cannot supply, so demand for missing coverage comes before upgrades.

This is the retained-view design. Its place in [2D completion](../julibrot-lab.md#when-is-the-2d-projection-finished) remains open. The [coverage conflict](present.md#the-coverage-conflict) motivates the comparison. Success depends on measured placement, freshness, memory and coverage. A cache entry by itself proves none of them.

## Scope and implementation

Source locations are relative to `crates/labs/julibrot/` at `3afa557f17b355630ccab5472b0253421c6c29d7`. The [browser path](app.md#one-refresh) uses one retained scene, replacement storage, a flat image warp and a single-source relief redraw. The optional same-pose backdrop and separate final shade already address parts of the design. Alternating two value grids protects old records. That pair differs from the two **columns of one sample** below (`app/src/frame/loop/browser/submit.rs:4–22,344–489`, `present/src/state.rs:64–143`, `present/src/gpu/device/warp.rs:311–417`).

|Present at the base|What that leaves to demonstrate|
|---|---|
|Content and render keys, paired span identities, ABI and cost types in `kernels/src/tile_job.rs:162–262,515–774,789–916,1133–1193`|A live exact-anchor interner, shared header page and active instances tied to actual GPU lifetimes.|
|Pure slice certification, header and sample packing, reconstruction, requested projection and conservative chart footprint in `present/src/tile.rs:122–205,268–452`|End-to-end source visibility, a bounded chart index and an exhaustive comparison for misses.|
|Paired kernel encoders, completion records and shared-fence handling in `kernels/src/gpu.rs:513–706`, `kernels/src/tile_job.rs:1620–1788` and `app/src/frame/loop.rs:1766–1881`|An integrated **post-visibility** source, its descriptor upload, vertex reads, target-depth composition and parity on the browser. The ordinary browser jobs pass no paired allocation.|
|Demand order, same-cell comparison, partition policy and leases in `kernels/src/tile_job.rs:1197–1462,1583–1616,1816–1900`|Derive actual demand from a presented view, enforce ownership on overlapping meshes and bound residency and eviction. Policy types alone do not schedule the page.|

## Rendered-view coordinate model

Let `S` identify the canonical affine slice and let a source render pose be `F = (O_F, o_F, Q_F, t_F, h_F, d5_F, d4_F, yaw_F, pitch_F, q_F, W_F, H_F, M_F)`, where `M_F` is the accepted neutral-height source-screen-to-plane map and the remaining terms are the controls and extent used to render the source view.

In the design, after the source visibility test a pixel centre s_F stores the winning record r_F and a source-depth record, or an explicit absence. A point hidden by a fold is absent even if a pre-raster sample exists. The reconstruction record contains local plane coordinates a_F and b_F, positive linear view distance ζ_F after the perspective divides and observer rotation, and a validity bit. Quantized attachment depth cannot substitute for ζ_F.

Reconstruct the point in S from the source coordinates, basis, exact anchor and scale. Require its forward projection under F to reproduce the sampled pixel, winning surface and linear depth within declared bounds. Transform it into the target's local chart, including the zoom ratio and anchor displacement. For each pose P, lift the local four-vector by **h_P(H(r_F) + 2)/2**, then apply its camera rotation, translation, perspective reductions, observer, clipping and viewport. Compute both screen position and visibility depth under the target T. The source depth checks provenance. Using it to compare different views would compare different cameras.

The distinction has an immediate implementation consequence. `math/src/reprojection.rs:178–210,237–267,291–327,390–473` refuses to derive a lifted source from a flat inverse alone. The paired kernel writes chart coordinates and source linear depth **at grid indices**, in a second dispatch reading the first output (`kernels/src/gpu.rs:553–589,665–704,879–938`). This does not select the winning triangle at a source-screen pixel. A lifted retained view still needs the actual visible coordinates and winning value. The replay, shared fence, CPU reconstruction and GPU readback fixtures at `app/src/frame/loop/tests.rs:3221–3357,3752–3862,3926–4010` test narrower claims.

The descriptor fixtures use 0.25 source pixel, 0.01 linear depth, 10⁻⁶ reconstructed coordinate, 1 target pixel and 10⁻⁵ raster depth tolerances, a 10⁻¹² compensated split tolerance and two binary32 epsilons for factors. Their deepest exponent 1000.25 is a descriptor exercise outside the [navigation range](navigation-calculations.md). A quarter-pixel anchor change needs a material projected effect in the fixture (`present/src/tile.rs:1243–1265,1736–1798,1824–1920,2020–2046`). A vertex comparison cannot establish the error inside a triangle.

## Where the lab and arena coincide

Both can retain visible samples, move within a slice and fail to cover new content. This lab's chart names a two-parameter surface, so it can also name duplicate representations. A [three-dimensional arena slice](../4d-first-engine.md#5-the-hard-limit-of-asynchronous-timewarp) can hide a surface from every retained pose. Stable primitive or surface identity and new samples for disocclusion would then be needed. A decisive counterexample moves the target to reveal a surface occluded in all sources. A truthful gap must remain until that surface is rendered. The [bounded-view problem](../4d-torus-world.md#5-rendering-a-bounded-endless-view) is distinct from cache residency. Volume mapping, model domain and clipping remain later questions.

## Where rendered tiles live and how the chart indexes them

The baseline geometry has 256×256 physical samples, a 254×254 drawn core and one sample of apron on each edge. Integer source rectangles can extend past the screen. Adjacent tiles of one pose share edge samples. Separate poses can have unrelated axes, triangulations and densities (`kernels/src/tile_job.rs:67–80,363–515`). The following index and backdrop are design targets.

The chart pyramid has an immutable bignum anchor and signed dyadic node coordinates. Publication conservatively derives each rendered tile's canonical chart footprint, density interval, horizon cuts, and uncertainty from its source map and valid sample domain, then inserts the tile ID into every bounded index node required by that footprint. A tile may occupy several nodes, and a node may reference tiles from many render poses.

A level indexes density. It cannot turn a source-screen fragment into a chart rectangle. Invert a conservative bound of the requested screen, walk intersecting nodes from fallback toward requested density, deduplicate ids and forward-test actual transformed bounds. Work should follow visited nodes and returned candidates. A pole, relief or edge-on request can defeat a finite inverse. Use a bounded backdrop and recent-pose roster with explicit fallback and overflow counts. Compare against exhaustive selection. An unbounded footprint cannot be admitted as a finite one.

A trial backdrop uses a 3×3 window of broad source poses and three rolling replacements. Let one cell span one to two times the longest conservative view dimension. This gives at least three times the chart extent across the window, roughly 127–253 core intervals along that dimension at the current view. Only the certified part of each transformed tile contributes. A shared reference might not cover that width. Neither a teleport nor an unseen fold has guaranteed coverage.

## Rendered-tile descriptor and heap relationship

Q-01 is settled. A versioned RGBA32F descriptor map keeps the [heap](../gpu-resource-heap.md) DATA binding stable and allows a vertex to recover both provenance and sample by index. Moving placement data out of the former 192-byte uniform entry per instance leaves the [16 KiB uniform block](../minimum-requirements.md) for target pose and frame shading instead of spending 12 KiB on 64 placements. Two columns preserve the existing value ABI and add reconstruction without embedding a display colour. The [lattice](../gpu-heap-lattice.md) supplies spans and handles. The lab supplies their pose, validity and lifetime semantics.

The content key includes canonical slice, formula and record versions, MAIN and reference generation, precision and cap. The render key adds object, origin, camera, translation, observer, height and perspectives, zoom, source rectangle, extent and map, with exact-anchor id, revision and scale provenance. Lookup also needs the delivered rung. Age and publication epoch describe lifetime. The finite mirror identity cannot establish deep equality (`kernels/src/tile_job.rs:191–262,515–615`). Live placement must resolve exact anchors on CPU and express the difference relative to the request in compensated form before placement. Reject stale generations and excessive split error.

One header slot is exactly 32 RGBA32F texels, 512 bytes, aligned to the existing 16-byte heap record and to a power-of-two texel stride. In the descriptor cost model the 256×256 page reserves texels 0–63 for the frame's maximum 64 active-instance records `[header_slot,mesh_class,ownership_revision,flags]`, texels 64–2,111 for 64 complete header slots at `64+32*header_slot`, and texels 2,112–65,535 as a 63,424-record compact chart-ownership arena addressed by each header. The three regions are 1,024, 32,768, and 1,014,784 bytes and fill the 1 MiB page exactly.

The header and sample layout follows `kernels/src/tile_job.rs:789–895,969–1110,1133–1160`. These counts describe the descriptor ABI, independent of how many candidates the browser can afford.

|Header texels|RGBA32F lanes|Meaning|
|-------------|-------------|-------|
|`H00`|`tile_id, content_key_id, anchor_id, flags`|Stable tile, semantic partition, exact-anchor interner reference, and validity bits|
|`H01`|`value_span, lifted_span, ownership_base, header_generation`|Generation-checked sample-span directory indices, ownership-arena base, and header generation|
|`H02–H04`|Six ordered `(cos O_ij,sin O_ij)` factor pairs, two per texel|Six `SO(4)` object factors in `12,13,14,23,24,34` order|
|`H05–H09`|Ten ordered `(cos Q_ij,sin Q_ij)` factor pairs, two per texel|Ten `SO(5)` camera factors in `12,13,14,23,24,34,15,25,35,45` order|
|`H10`|`cos yaw,sin yaw,cos pitch,sin pitch`|Source observer rotation|
|`H11–H12`|`origin0_hi..origin3_hi, origin0_lo..origin3_lo`|Compensated four-dimensional source plane origin|
|`H13`|`t0,t1,t2,t3`|First four source camera-translation coordinates|
|`H14`|`t4,height,d5,d4`|Fifth translation, source height, and both source perspective distances|
|`H15`|`zoom_log2,extent_w,extent_h,chart_density`|Source zoom, canvas extent, and delivered density|
|`H16`|`rect_x,rect_y,rect_w,rect_h`|Integer source-screen rectangle|
|`H17`|`anchor_dx_hi,anchor_dx_lo,anchor_dy_hi,anchor_dy_lo`|Requested-pose-relative deep-anchor delta materialized before the pass|
|`H18–H20`|Three padded rows of the accepted source screen map|Source pixel-to-plane reconstruction and round-trip oracle|
|`H21`|`depth_min,depth_max,coordinate_error,reprojection_error`|Finite source-depth range and admission bounds|
|`H22`|`residency_rank,refinement_rung,iteration_cap,age_rank`|Same-surface ownership and scheduling facts|
|`H23`|`valid_count,glitch_count,uncertain_count,mesh_class`|Sample status and mesh selection|
|`H24`|`chart_scale_hi,chart_scale_lo,anchor_precision_bits,anchor_revision`|Compensated local scale and exact-anchor provenance|
|`H25`|`slice_key_id,MAIN_generation,record_ABI,reference_generation`|Semantic and record provenance checked before admission|
|`H26`|`ownership_count,ownership_revision,value_generation,lifted_generation`|Bounded same-surface mask records and sample-span generations|
|`H27–H31`|Zero|Reserved. Nonzero use requires a descriptor-map ABI revision|

H21 covers decoded coordinates including linear depth and independently measured placement error. Integer lanes use finite exact binary32 values of magnitude below 2²⁴, including signed rectangle origins. Rotation factors and compensated pairs have separate rounding bounds. Reserved texels stay positive zero. The active prefix and ownership arena are capacity reservations. A candidate run encoding [first local cell, run length, owner slot, quality rank] would use H01 and H26 to bound sorted exclusions. Refuse an unrepresentable duplicate claim without suppressing a distinct intersection.

|Sample texel|RGBA32F lanes|Bytes|Meaning|
|------------|-------------|----:|-------|
|`S0[k]`|Existing escape-record lanes unchanged|16|Palette-independent value, escape classification, rebase, and status under the existing record ABI|
|`S1[k]`|`a_F,b_F,zeta_F,validity`|16|Source-local plane coordinates, positive linear lifted source depth, and exact zero-or-one validity|

Each physical tile holds 65,536 pairs or 2,097,152 sample bytes plus 512 header bytes. Bind the shared header span and two distinct sample spans with matching lengths and checked generations. Publish as one result only after both outputs and the header agree and the fence completes. Keep failed or partial work invisible. A paired command receipt alone is insufficient to attest a complete tile.

## Validity, compatibility, and invalidation

Distinguish semantic reuse from admissible placement. A different pose can be compatible and useless. Refuse corrupt data, invalid depth, missing samples, stale handles or failed reconstruction locally where possible. Retain the old partition's last image only as explicitly stale feedback where [presentation allows a hold](present.md#reprojection-choices). The pure transition policy includes HoldPrevious for a new partition. The browser has a narrower coverage test (`kernels/src/tile_job.rs:1583–1616`, `present/src/gpu/device/ledger.rs:273–332`).

|Requested change|Semantic validity|Index action|Reprojection action|
|----------------|-----------------|------------|-------------------|
|Camera, observer, zoom or extent|Keep every matching-content tile|Query the new derived footprint|Transform each candidate mesh through the full target chain|
|Plane-preserving `O` or in-plane origin change|Keep after slice-equivalence proof|Transform request through the canonical chart|Reconstruct from each source pose and project to target|
|Palette, exposure, tone, or output change|Keep|None|Shade current fragments with new frame inputs|
|Slice tilt|Invalidate the active partition|Start a new slice index|Report missing content until replacement|
|Out-of-plane origin move|Invalidate the active partition|Start a new slice index|Report missing content until replacement|
|Cap, precision, formula or record ABI, or strict reference generation|Conservative partition|Start a new MAIN index|Never mix old records into the requested model|

Height is a render input in the key and a Keep change in the policy. Whether a different height can actually reuse a particular captured winner depends on source visibility, target lift and newly exposed cells (Q-08). The conservative content key can also retire compatible values when MAIN or a reference advances. Promotion across that boundary needs a separate proof (Q-07).

## Candidate selection and full five-dimensional reprojection

The design admits a candidate only where its transformed mesh is finite, intersects the requested screen, has valid value and source-depth samples, and carries a measured interpolation bound at most 1.0 px. Clip only the affected cells at a pole or missing sample when the remainder is independently usable.

One common mesh class can use one instanced indexed draw. In that design an instance loads its active record, then the header and paired spans. The vertex index chooses the source sample. Additional bounded classes can handle different topology in the same pass. Reconstruct in the source chart and project independently into the requested pose. A neutral-height homography is a useful comparison. It cannot reconstruct hidden geometry or replace depth-bearing placement.

A full core spans 253×253 cells. Compare edges, interior witnesses, depth extrema, five height samples, near limits and adversarial poles against independent full-chain projection. Coarser meshes need the same 1 px maximum and reported p95, including seam and subpixel motion cases. Finer tessellation cannot discover missing samples.

## One-pass depth composition and intersections

Different surface points compete by **target depth**. Clear one shared depth attachment and transform all admitted meshes into that depth domain. A near Preview must beat a farther Final for either draw order. Do not encode quality in a depth bias. Known exterior or sky needs evidence. Leave uncovered pixels visible. Apply the current palette only after placement and visibility. Display changes can reuse all valid values.

For duplicate observations of the **same** point, compare how densely each source samples the requested footprint. Obliquity can reverse nominal resolution. A source camera closer to the point need not have projected greater detail. The [same-pose backdrop shortcut](present.md#what-coverage-measures) works only within its shared sampling family. Target depth alone cannot decide which of two noisy approximations represents the same point better.

`CanonicalChartCellKey` and `TileQuality` describe one same-cell comparison. The comparator prefers Detail, higher rung, higher supplied density, lower supplied error, larger age field and smaller stable id (`kernels/src/tile_job.rs:1364–1458,2154–2182`). It can distinguish two Backdrop rungs. Density participates within a rung. This is neither a fragment ownership mask nor a proof that a rung beats denser data from another pose. How to combine projected density with reliability and this ranking remains open (Q-03).

A possible implementation assigns one owner per duplicated canonical cell before depth testing and submits exact coincident remnants in ascending quality with LessEqual. Draw order cannot settle approximate duplicates. Check shared apron edges for identical projected vertices, mixed-density overlaps for double claims and false holes, and distinct near-coincident folds for depth reversal. Reversing the catalogue and draw order should leave the visible result unchanged.

## Per-tile refinement, backdrop, and scheduling

The implemented demand queue orders jobs by (coverage class, descending visible benefit, work cost, stable id). Class zero closes at least one requested-frame hole at the coarsest sufficient admitted level. Class one improves covered pixels. Benefit is visible area times quality gain with checked arithmetic. The queue refuses duplicate stable ids (`kernels/src/tile_job.rs:1197–1362`). This order allows a draft to cover missing pixels without replacing a better incumbent.

The live scheduler still needs to enforce visibility and credit limits. Never start a new render for an invisible Detail tile. A Backdrop job whose transformed footprint closes a requested-frame hole is ordinary class-zero work and may consume the main tile budget before every Detail upgrade. Proactive off-screen maintenance of the protected 3×3 backdrop window uses only its separately bounded rolling budget, may begin only when no runnable class-zero requested-frame job remains, and may not consume the last credit, span pair, or publication slot needed to close a visible hole.

The rolling design pins nine active backdrop tiles. Three rolling rendered tiles, each with a descriptor header and paired `S0/S1` spans, let one row or column update without discarding the prior coverage. Each backdrop is still stamped with the source pose that rendered it. Rolling the chart window or changing its preferred source angle creates new rendered tiles and leaves old ones as ordinary history once pins transfer.

Use a reference lease per MAIN generation. `ReferenceLeaseSet` rejects a conflicting identity and tracks releases (`kernels/src/tile_job.rs:1816–1900`). A wider job outside its reference's usable region needs another certified solution or an explicit gap. Keep display-only changes out of the demand queue.

The eviction design first removes invalid partitions, corrupt descriptor sets, and failed drafts. It never reuses a header slot or frees either sample span of a selected, in-flight, publication-source, ownership-source, or pinned backdrop tile until all fences and frame references release the complete set.

Among valid unpinned entries, age, distance from the query, projected usefulness, source direction and unique coverage can all matter. Compare these policies under repeated returns to different poses (Q-10).

## Device-floor resource model

The [WebGL2 floor](../minimum-requirements.md) constrains texture usages, bindings and attachments independently. The design uses nearest RGBA32F access, no float blending, a shared target depth buffer and bounded instanced indexed draws. Two RGBA32F columns imply 32 bytes per sample even on a four-attachment adapter. Check actual attachment bytes, scratch capacity, spans, descriptors, header slots and copies before admission. The current two-dispatch encoder checks paired capacity separately (`kernels/src/gpu.rs:18–28,513–539,599–636`).

## Cost model and eviction

The following totals use the default geometry. Logical totals include used header slots. Physical reservation counts the shared page once, including unused header slots and the ownership arena. Avoid adding the logical headers twice. See `kernels/src/tile_job.rs:1902–2041`.

|Resident set|`S0+S1` sample bytes|Header bytes|Logical total bytes|Binary MiB|
|------------|-------------------:|-----------:|------------------:|---------:|
|One 256×256 rendered tile|2,097,152|512|2,097,664|2.000488|
|Nine active backdrop tiles|18,874,368|4,608|18,878,976|18.004395|
|Twelve protected and rolling backdrop tiles|25,165,824|6,144|25,171,968|24.005859|
|Sixteen Detail/history tiles in the 64-page profile|33,554,432|8,192|33,562,624|32.007813|
|Twenty-eight total tiles in the 64-page profile|58,720,256|14,336|58,734,592|56.013672|
|Forty-four Detail/history tiles in the expanded profile|92,274,688|22,528|92,297,216|88.021484|
|Fifty-six total tiles in the expanded profile|117,440,512|28,672|117,469,184|112.027344|

In the 64-page profile one descriptor page and seven other pages leave 56 sample pages. If the other users need eight separately, 27 tiles fit. The expanded profile uses 112 sample pages plus one descriptor and seven other pages, or 30 layers of four pages at side 512. The 28 and 56 tile profiles require 57 and 113 directory entries before other users, rounded up to 64 and 128 by the sizing model. The [browser configuration](app.md#browser-boundary) has only 16. Even with page space, a shared header and two spans per tile fit at most seven tiles there before other spans. Neither larger profile is a delivered browser fact.

One shared full-core index buffer costs 384,054 × 4 = 1,536,216 bytes. One tile contributes 64,516 vertices and 128,018 triangles. With 253 intervals per axis, alignment changes demand as follows. The figures include nine drawn backdrop tiles. The three rolling slots use storage while excluded from the draw.

|Extent and alignment|Detail demand → delivered|Drawn tiles|Referenced MiB|Vertices|Triangles|
|---|---:|---:|---:|---:|---:|
|960×540 friendly, constrained|12 → 12|21|42.010254|1,354,836|2,688,378|
|960×540 worst, unconstrained demand|20 → 20|29|58.014160|1,870,964|3,712,522|
|960×540 worst, constrained|20 → 16|25|50.012207|1,612,900|3,200,450|
|1920×1080 friendly, expanded|40 → 40|49|98.023926|3,161,284|6,272,882|
|1920×1080 worst, expanded|54 → 44|53|106.025879|3,419,348|6,784,954|

The two friendly resident sets consume 48.011719 and 104.025391 logical MiB, leaving four history slots each. At worst, four or ten Detail regions fall back to coarse coverage if available. Nine active backdrop tiles mean 589,824 pairs plus 4,608 header bytes. At cap 32 or 64 their value computations can reach 18,874,368 or 37,748,736 pixel-iterations before reconstruction and presentation.

One whole view before subdivision needs 32 bytes per pixel plus its header, reserving about 16 or 64 MiB in sample pages at these extents. Multiply by the number of views. For comparison, one full-size RGBA32F image alone uses 7.91 or 31.64 MiB. Count actual extents and distinguish texture slots, spare and retained grid spans, backdrop, presentation values, scratch and staging. Assuming two eight-bit retained images would underprice the [current path](present.md#retention-and-delivery).

A four-byte planning allowance for shared target depth adds 1.98 or 7.91 MiB. An optional frame-local RGBA16F colour target adds 3.96 or 15.82 MiB. Neither estimates driver padding. Instancing reduces draw calls but leaves projection, overdraw, clipping, shading and fence latency to measure.

## Oracle, browser proofs, and published facts

Use the [whole-grid evidence](app.md#programmatic-entry) as a comparison arm for matching poses. Preserve the last demonstrated path until the new one can explain the same inputs, events and pixels. Test descriptor byte layout and GPU reads through the actual active and vertex indices, including stale, corrupt, incomplete and out-of-range data. Compare winning surface, depth, shading and seams separately. A source self-round-trip cannot validate a target transform shared by both arms.

Seven browser comparisons distinguish useful reuse from a cache hit counter.

1. Render A, a materially different B and A again. Confirm both pose families remain, A needs no new escape work, and the vertex reads the correct headers and spans.
2. Place several whole views at an intermediate pose. Cross relief folds, reverse order and compare true target depths in one pass. Include a far Final and near Preview.
3. Pan by partial tiles at both cost-table extents. Compare a bounded direct walk with exhaustive results as unrelated population grows.
4. Exercise every camera and observer control, both perspective distances, zero and nonzero height, zoom-out, resize and display-only changes. Check transformed backdrop coverage, explicit gaps and shading against reference colour within format tolerance.
5. Contrast plane-preserving changes with tilt, off-plane origin, cap, precision and reference changes. Inspect the partition and any stale hold.
6. Reverse rung, backdrop and fence completions for overlapping poses. Compare publication of both columns, visible ownership and depth independently.
7. Give one credit to a queue containing a coarse hole fill and a Final upgrade of Preview. Permute insertion order. The hole closes first and the existing Preview survives until the upgrade wins.

For each tile capture content and render digests, pose family, source rectangle and extent, ABI, header slot, active index, exact-anchor id and revision, split error, span generations, logical and reserved bytes, status counts, depth range, source reconstruction and projected bounds. Include lifetime serials, hits, pins, replacements, evictions, diversity and backdrop delivery.

For each target capture visited nodes, returned and deduplicated ids, forward tests, admission and refusal reasons, coverage class, area, gain, work, stable id, deferred upgrades and reserved credits. Compare mesh counts, draw calls, overdraw, depth and ownership decisions, clear and sky fractions, target and seam error maxima and p95, poles, transient bytes, CPU, GPU completion observation and displayed age. Label unavailable counters. Keep estimated work separate from measured wall.

## Staged migration

The geometry dependencies are independent of the completion decision. A single visible source tests reconstruction before several sources introduce occlusion. Whole-view intersections isolate target-depth and duplicate errors before tiling adds seams, indexing and eviction. Only then can a regional schedule be compared on equivalent pictures. The [covered relief experiment](../plans/julibrot-covered-relief.md#can-another-whole-view-supply-the-point) recovered one missing sample with an aimed second view, leaving independent view selection and footprint coverage open. The [repository shader policy](../shaders.md) requires new shaders for tile placement and reconstruction to use the lab's own runtime templates. The [Julibrot inventory and migration order](shaders.md#migration-order) covers the existing paired kernel reconstruction source (`JB-KERNEL-RECONSTRUCTION`), scene, census and warp sources, standalone kernels and comparison fixtures. The existing shade template cannot stand as evidence for those paths.

## Backlog

|Reference|Dependency or remaining evidence|
|---|---|
|JB-TILE-001|Connect the existing versioned keys and rectangles to live exact-anchor interning and equality across delivered rungs.|
|JB-TILE-002|Carry the paired sample and pose header through actual source visibility, readback and target vertex placement.|
|JB-TILE-003|Join header, active list and compensated anchor to paired publication. Refuse corruption and release only after the final consumer.|
|JB-TILE-004|Retain several whole views and prove one-pass target-depth intersections.|
|JB-TILE-005|Resolve same-surface ownership without biasing distinct depths.|
|JB-TILE-006|Preserve presentation-time shade through multi-view visibility. Measure whether exposure, tone and output transfer need another transient.|
|JB-TILE-007|Subdivide source-screen views with apron, shared topology and independent lifetimes.|
|JB-TILE-008|Build bounded chart traversal, deduplication and exhaustive comparison around the footprint calculation.|
|JB-TILE-009|Measure cell-local placement, pole clipping, mesh classes, instancing and active-list overflow.|
|JB-TILE-010|Demonstrate the rolling backdrop, its coverage and reference limits.|
|JB-TILE-011|Drive the demand queue from measured holes and implement protected replacement and eviction.|
|JB-TILE-012|Report resource limits, failure recovery and the seven browser comparisons, including long navigation and device loss.|
|JB-TILE-013|Determine when certified values and source depth survive a reference change.|
|JB-TILE-014|Demonstrate the arena disocclusion counterexample before generalizing the result.|

## Open questions

Q-01 is answered in the [descriptor layout](#rendered-tile-descriptor-and-heap-relationship). The following choices remain open even where a fixture uses one option.

|Question|Alternatives and discriminating evidence|
|---|---|
|Q-02 Which geometry should ship?|Compare the default 256 side with 128 and 512 for page waste, replacement latency and seams.|
|Q-03 How should identical surface points share ownership?|Compare canonical cell masks and finer overlap tests. Test projected density versus stored rung priority and exact ties under reversed draws.|
|Q-04 Which resident profile is affordable?|Compare smaller negotiated delivery with 64 or 120 DATA pages on weak devices, including the independent directory limit.|
|Q-05 How many candidates per frame?|Compare a lower work cap with all admissible entries up to 64. Report omitted coverage and timing.|
|Q-06 Is a colour transient needed?|Compare direct final shade and frame-local linear accumulation for precision, bandwidth and output format.|
|Q-07 Can certified values survive reference regeneration?|Compare strict partitioning and proved promotion with renewed depth and error receipts.|
|Q-08 Can a changed amplitude reuse this tile?|Compare fresh visibility and re-lifting verified source winners with explicit disocclusions.|
|Q-09 How dense must the mesh be?|Compare all retained core samples with coarser certified classes against edge and interior witnesses.|
|Q-10 Which angles should eviction preserve?|Compare recency and projected utility with unique coverage and pose diversity under returns.|
|Q-11 What transfers to the arena?|Compare chart identity with stable surface or primitive identity in the occlusion counterexample.|
|Q-12 Should the cache survive reload?|Compare session-local storage and a versioned persistent format with validation, quota, privacy and corruption costs.|
|Q-13 Which deep placements can be certified?|Compare exact CPU anchors plus checked compensated deltas with more local coordinates or refusal when the pixel budget cannot be proved.|
|Q-14 Should new tiled-presentation shaders be written while the remaining ports proceed or after they finish?|Using `ember-julibrot-shader` while the remaining ports proceed would test placement sooner but could require adapting to changes in the shared inputs. Waiting for the existing ports would give stable examples and postpone the geometry comparison. Either route needs recognition of the new typed module sites and browser validation under the [same policy](../shaders.md#accepting-a-port).|
