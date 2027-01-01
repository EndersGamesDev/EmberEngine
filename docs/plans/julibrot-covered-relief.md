# Julibrot · what covers a relief zoom?

**Keep the completion question open.** On a covered, centred zoom the retained mesh can win with a face that the destination does not support. Dropping that face loses the ground. Even a newly sampled wider grid can fill the gap with a different wrong face. An independently posed view can supply a much closer sample, but the improvement depends on where it looked. The [browser run](#staged-browser-observations) reproduced the probe's colour change and showed an explicit hold. Recovery from that hold briefly lost the picture.

These observations test the [two rendering rules and the completion alternatives](../julibrot-lab.md#what-fast-and-robust-mean). They do not set a tolerable delay, change the guard, or establish that a finite collection of views can meet the rules. The [retained-view design](../julibrot/tiled-reprojection.md) describes the production questions left after the point experiment.

## One pixel to watch

Use the [saved row](#staged-browser-procedure) at 960×540, height 3.565, cap 512, distances 8, settled at q = 1.2587890625. Select the base-plane point at the screen centre and increase q by 0.5. Watch **(426.5, 35.5)** in top-down canvas coordinates, the centre of pixel (426,35). This is a probe of the resulting image. Clicking there before zooming would select a different view.

The retained triangle joins record 404611, escaping at smooth iteration 22.538, to 404612 and 405571, both surviving the cap. Its three projected corners are (424.03,88.13), (430.12,−4.77) and (428.23,−7.02). One source cell spans 95 screen pixels vertically. Its interpolated depth beats the fresh surface. Projecting its winning record at its interpolated chart coordinates puts it 51.76 screen pixels away from the probe. The corresponding fresh residual is 0.154 px. The geometry of the bridge and the sampled height tell different stories.

|At the probe|Chart winner in target units|Raster depth before quantization|Observed value|
|---|---:|---:|---|
|Keep the triangle|−808.923, 166.960|0.9857523|22.538, RGB (107,213,125)|
|Reject excess stretch|absent|unwritten|hole over fresh ground|
|Unmoved hold|old pose|old pose|survived cap, RGB (12,12,17), stale|
|Half-size source redrawn|−806.236, 166.583|0.9857733|11.774|
|Fresh 480×270 backdrop alone|−807.080, 166.702|0.9857667|13.461, RGB (191,211,106)|
|Fresh main, also the composed winner|−785.791, 163.708|0.9859306|7.757, RGB (229,206,115)|
|Fresh 1440×810 mesh|−785.732, 163.700|0.9859311|7.728|
|Fresh 1920×1080 mesh|−785.830, 163.714|0.9859303|7.832|
|Visible points from A|absent|unwritten|no returned point|
|A plus face-on B|−789.577, 164.456|0.9859031|8.198|
|A plus aimed B|−787.176, 163.718|0.9859206|7.942|

The old winner lies 23.36 chart pixels from the fresh one, the backdrop 21.50. Increasing the fresh sampling density moves the winner by less than 0.06 and 0.04 respectively. The two-view distances are 3.86 and 1.38. The last case uses the answer to aim the camera. It is an existence example.

Here are the same 5×5 pixels, columns 424–428, rows 33–37, with the probe in the middle. Each column represents one image. `=` means nearby with matching class, `X` distant, `.` missing over fresh ground, `?` no fresh main winner, `+` a point over no main winner. The mesh columns intentionally leave every no-reference pixel as `?`.

```text
keep   guard  coarse A      A+B    aimed
?????  ?????  ?????  ?????  ?????  ?????
?????  ?????  ?????  ?????  +????  +????
XXX??  X=.??  XXX??  ...??  X=X++  XX=++
XXXXX  XXX==  XXXXX  .....  XXXX=  XXX=X
XXXXX  ===XX  XXXXX  .....  ===XX  X.XXX
```

This is a selected witness near a silhouette. Of the 9,931 distant-to-hole transitions below, two also had the retained winner in front, separation above 8 chart pixels, both denser references within 1.5 chart pixels and in agreement with the fresh class, and fresh record reprojection below 0.25 screen pixel. The other is (430,36). The search excludes a narrow border to read a complete neighbourhood and ranks by neighbours passing those tests, then integer separation. These are selection filters. The smaller zoom had no such witness. In particular (957,157) there looks persuasive by distance alone, but its fresh record misses by about 3.43 px.

## What was compared

Measurements on 2027-01-01 use the release tests in `0d59598c94aa34253c26d7511b62976f5c45fbbc` and the same experiment sources before commit, based on `cebb5ce6302d10fcbb04652099dd3fd7e34d5992`. The measurement revision is unpublished. The linked tests reproduce its inputs and comparison code. The only later changes to the Rust tests are a cross-reference and the [three-extent hold check](#what-the-ledger-can-establish). The [historical oracle](../../crates/labs/julibrot/present/tests/steep_frame.rs) reproduced its original counts. For +0.1, guard off then on, holes were 438 and 30,691, strict disagreements 36,862 and 18,256. Of the guarded holes, 28,795 were clear over fresh ground. The rest were rejected over empty reference pixels. See the [earlier comparison](../julibrot/present.md#the-coverage-conflict) for the other rows.

The second experiment round-trips the saved row through the [controller](../../crates/labs/julibrot/app/src/frame/loop/tests.rs) and pins the accepted zoom, displacement and absolute sampling centre. It uses the accepted object angle −0.16322687823179852 on axes 13 and 24. The historical row starts at q = 1.25919483101392 with angle −0.16322687888361853. The [pixel comparison](../../crates/labs/julibrot/present/tests/steep_frame/coverage.rs) samples about the selected centre and maps retained records with respect to the common reference. Reusing the plane origin as the selected centre changes the experiment.

|Independent edit from the saved source|Accepted q|Displacement in destination chart pixels|Chart covered|Planner|
|---|---:|---:|---|---|
|Centre +0.1|1.3583984375|33.174807, −6.608974|yes|ReliefRedraw|
|Centre +0.5|1.7587890625|192.233061, −38.296028|yes|ReliefRedraw|
|Box (300,150) to (600,350)|0.7880859375|361.860551, −78.895009|no|ClearOnly, exposure 12.76%|
|Centre −0.5|0.7587890625|−135.929301, 27.079381|no|outward control|

The historical box magnifies by 2.7 about (−30,+20) in centred upward coordinates. The controller maps two corners to the base plane before fitting the quantized exponent. Here it zooms **out**. Neither an uncovered clear nor agreement with the proxy answers whether the box fits the intended surface.

Three observations matter independently.

1. The [coverage predicate](../../crates/labs/julibrot/present/src/planner.rs) inverts the affine chart relation at all four destination corners and allows half a delivered source texel per axis. The minimum horizontal and vertical margins at full delivery are approximately (1.56,12.34) and (5.16,52.50) source pixels for the two covered edits. The 65×65 exposure estimate and 8% admission ceiling answer a different question.
2. A usable compatible source must still be available. The raster comparison has full records. The turn experiment also withdraws them. The real redraw has no fresh backdrop to draw beneath it. Even when a backdrop is ready for ordinary composition, its separate depth band gives main priority wherever main draws.
3. At each of 518,400 output pixel centres compare the winners after visibility. The Rust mirror uses binary32 shallow escape records, binary64 raster calculations, the floor height law and the existing one-pixel excess-stretch candidate. The fresh target is a finite-density placement reference. It cannot certify mathematical membership or a browser fragment.

For comparable main meshes, call two winners distant beyond (2^Δq + 1)/√2 plus 10⁻⁹ chart pixels. This is the sum of the two nominal half-diagonals on the target chart, 1.465 and 1.707 here. Double the source step for half delivery. Use (2 × apron + 1)/√2 for the coarse comparison, 3.536 for apron 2. This screens for disagreements. Local perspective, folds and the sample phase can defeat a nominal distance bound. Report depths and actual distances alongside it. Within reach, compare record class, allowing adjacent integer smooth escape bins. The class may agree even if the record changes.

## How much went missing

All counts are pixels. Missing means fresh main ground without a fragment. Extra means a fragment without a fresh main winner, which may include legitimate backdrop coverage. Far means distant when both draw. Resolution means nearby but differing class. The largest hole uses four-neighbour connectivity over missing ground only. The last two columns measure chart separation where both draw.

|Edit and arm|Missing|Largest|Extra|Far|Resolution|p95|Maximum|
|---|---:|---:|---:|---:|---:|---:|---:|
|+0.1 keep|459|124|2,548|35,315|4,878|3.526|5,531.65|
|+0.1 reject|28,827|28,119|711|17,770|0|0.045|5,015.12|
|+0.5 keep|173|4|9,630|18,351|3,682|1.385|299.26|
|+0.5 reject|20,982|20,803|5,628|9,093|0|0.029|299.26|
|+0.5 half-size retained, keep|605|15|9,602|20,536|3,615|2.698|299.26|
|+0.5 height 2.165, keep|270|5|5,857|10,716|2,366|0.044|153.47|
|+0.5 height 2.165, reject|14,488|14,199|4,516|4,476|0|0.019|153.47|
|+0.5 cap 128, keep|176|4|36,340|96,951|12,953|543.570|4,323.58|
|+0.5 cap 128, reject|57,451|57,252|3,600|54,359|0|536.385|3,779.83|

The two default retained centre probes are within 0.001 and 0.004 chart pixel of fresh. The small p95 under rejection partly reflects removing the hard pixels. The two guarded rows also discard over 1,837 and 4,002 already empty pixels. A flat identity control covers every pixel with the same records with and without the guard. Lowering the cap also rescales the lift, so the low-cap row changes the surface as well as work.

|Default zoom|Fresh survivors / escapes|No fresh main, unmapped / mapped base ray|Fresh main ∪ backdrop|Missing over union, keep / reject|
|---|---:|---:|---:|---:|
|+0.1|118,870 / 301,886|17,556 / 80,088|457,850|35,505 / 65,215|
|+0.5|35,316 / 376,588|17,556 / 88,940|423,543|2,218 / 27,029|

Neither fresh main has an uncertain, malformed or horizon **winner**. An unmapped ray indicates the base-plane horizon. A mapped ray without a winner remains unclassified. Neither a dark colour nor a missing fragment alone proves sky. The selected [backdrop](../../crates/labs/julibrot/app/src/frame/loop/browser/backdrop.rs) adds 37,094 and 11,639 pixels beyond main if ready at 480×270. This is 129,600 additional records, 2,073,600 logical bytes at 16 bytes each.

Suppose that fresh backdrop were already available under the guarded redraw. Of 28,827 missing pixels at +0.1 it leaves 267 empty, fills 26,361 far away, 1,428 nearby in agreement and 771 nearby with a class change. At +0.5 the corresponding counts are 121, 13,633, 4,414 and 2,814. This hypothetical fill cannot displace a false foreground winner. Restricting the comparison to exactly those distant pixels that rejection turns into holes, coarse coverage lands within reach at 854 of 11,380 and 3,134 of 9,931. The coarse cost and wait are payable even for that partial recovery.

## Can another whole view supply the point?

The [second experiment](../../crates/labs/julibrot/present/tests/steep_frame/views.rs) uses A at the original pose and at most one B with the same slice, zoom, exact centre, height and cap. B faces the plane with camera rotations 13 and 24 at −1.407569448563098 and the rest zero. Compare no translation, a half-sample phase shift (−1/480 in the first two axes), and an aimed translation (1.746704030965966, −0.3715829243633084, 0, 0, 0). The aimed arm uses the fresh chart point to choose the sampling phase near the middle of B. A live cache could not assume that answer.

For each **visible** winner pair its nearest value with its own interpolated chart coordinates and the linear depth recovered from its raster depth. Round the three reconstruction lanes through binary32. Check the [source receipt](../../crates/labs/julibrot/math/src/reprojection.rs) within the descriptor example's 0.25 pixel and 0.01 linear depth. Refuse missing or nonregular records and inconsistent receipts. The nearest value can disagree with the interpolated geometry at a cliff. Of A's 421,732 winners, 358,833 return to their source pixel. Of the 518,323 face-on B winners, 516,814 return. The absence of a point in the result alone cannot distinguish occlusion from receipt rejection, sample density or sampling phase.

Project accepted points using the full zoom ratio and negative target centre displacement. Bin each into one destination pixel with no extrapolation between points. Resolve by smaller target raster depth in a shared binary64 buffer, breaking exact ties by stable source then sample id. Reversing the view submission order gave identical winners everywhere for each pair. A point test isolates supply without adding another interpolated bridge. It gives up the coverage a validated mesh might provide. The same 1.707 chart-pixel comparison makes the numbers comparable across arms, with no claim that it bounds the footprint of an oblique sample.

**How sparse is the point test?** At +0.5 the target scale is √2 times either source scale on each axis. Even on a face-on patch there can be gaps between projected samples. A sends 180,080 points to 179,653 distinct target pixels after 427 overlaps. That count is 43.6% of the size of the fresh main set. Of those pixels 779 are outside that set, leaving 178,874 of 411,904 (43.4%) with a point over fresh ground. The table measures supply at sample points. Its largest group counts connected main pixels without a point. It cannot say how much ground a validated footprint would cover.

|Retained|Main pixels without a point|Largest group|Extra|Far|Nearby, class agrees|Within the 9,931 transitions, no point / far / agrees|
|---|---:|---:|---:|---:|---:|---:|
|A|233,030|188,945|779|116,748|62,120|9,925 / 4 / 2|
|A + face-on|118,232|29,235|3,731|179,834|113,819|9,733 / 157 / 41|
|A + half phase|118,542|29,342|3,745|180,139|113,205|9,748 / 144 / 39|
|A + aimed|148,944|61,962|4,040|147,108|115,809|9,595 / 192 / 144|

The face-on view supplies points at 114,798 main pixels that A missed. Of these 62,635 agree, 13 have a class change and 52,150 are far. It also displaces 14,248 nearby winners with distant ones and changes 3,312 the other way. Resolving by depth cannot repair bad source geometry. The aimed view recovers the probe. With A and that view, 9,595 of the 9,931 transitions (96.6%) still have no point. This demonstrates that a second view can supply a missing sample. The gaps combine point spacing and visibility effects, so their count alone cannot judge view selection.

### Cost of the extra observation

A 960×540 grid of 16-byte values costs 8,294,400 logical bytes. One whole paired value and depth column costs 16,588,800 bytes, two cost 33,177,600, plus for example 2,073,600 bytes at four bytes per target depth. This uses the [design's packing](../julibrot/tiled-reprojection.md), excluding headers, alignment, other attachments and scratch. It is not a measured browser high-water mark. The CPU instrument also retains triangle indices and binary64 diagnostics.

Each additional source grid rasterizes up to 1,033,802 triangles before rejection. A alone submits 180,080 target points with 427 overlaps. The face-on B adds 480,267 points, making 362,944 overlaps. Aimed B adds 243,852, making 156,932 overlaps. An overlap is an arrival at an already occupied pixel, including repeats within one view. Initializing and resolving the buffer took a median 15.8 ms for A, 21.3 ms for A then face-on B, 20.9 ms in reverse. Median sampling and source raster cost was 664 ms for A, 385 ms for face-on B and 872 ms for aimed B. Median receipt and target projection cost was 230, 293 and 335 ms respectively. Source construction is a prior cost for a resident view. Reprojection and overlap resolution remain due.

## How long does correction take?

Three warm release invocations on 2027-01-01 gave identical geometry and counts. Times are CPU wall milliseconds, median [minimum, maximum] in fixed arm order. Keep and reject start with records, coarse and fresh include resampling. The raster mirror allocates diagnostic buffers and computes shading. These costs compare the experiment arms on a shared CPU. They exclude app scheduling, browser paint and GPU submission.

|Zoom|Keep|Reject|Fresh coarse|Fresh main|
|---|---:|---:|---:|---:|
|+0.1|359 [352,395]|511 [505,645]|400 [386,495]|569 [562,715]|
|+0.5|285 [277,312]|485 [460,497]|236 [232,240]|463 [431,492]|

In the CPU model at +0.5, the median for the entire guarded redraw was 485 ms, compared with 285 ms for keep, 236 ms for fresh coarse and 463 ms for fresh main. These are separate jobs in the [binary64 raster comparison](../../crates/labs/julibrot/present/tests/steep_frame.rs). The difference between medians does not isolate the cost of the stretch test. In production the [fragment shader](../../crates/labs/julibrot/present/src/shader.rs) can discard a stretched fragment during redraw. The [guard is switched off](../../crates/labs/julibrot/present/src/gpu/device/redraw.rs). Its GPU cost was not measured.

At +0.5 coarse alone misses 495 fresh main pixels and is distant at 47,187. At the main stage the probe agrees by construction and the two denser references support it. For +0.1 coarse alone misses 485 and is distant at 293,471. Those gaps motivate comparing direct main delivery against coarse first at equal delivered cap. There is no measured browser knee yet.

The [turn fixture](../../crates/labs/julibrot/app/src/frame/loop/tests.rs) models 12 turns per warp and 30 per scene, with no conversion to seconds. Replay an isolated +0.5 or give it the same destination after +102/1024, +410/1024, −0.5, +0.5 at turns 0, 2, 5 and 7. These are simulated presentation opportunities.

|Source and edits|Observed presentations by turn|First corrected Final after last edit|
|---|---|---:|
|Available, isolated|12 redraw, 54 corrected|54 turns|
|Unavailable records, image held|12, 24 and 36 unmoved, 48 corrected|48 turns|
|Available, rapid reversal|12 and 24 redraws, 66 corrected|59 turns|

In the hold control, Final is complete at the turn-36 hold. A budget of one or two 12-turn opportunities would expire without movement. Even three would leave the old image up. Four suffice here. With available records the first redraw buys movement at the cost of the measured errors until correction. In the rapid case the first warp was already submitted before the last request. Counting that warp as response to the last input would understate latency. The experiment bounds the observation window and scores possible release deadlines. It does not impose a new timeout on the app.

Separately, the [native presenter test](../../crates/labs/julibrot/present/src/gpu/device/tests.rs) starts after hold selection, uses a split test image and checks actual wgpu submission, committed ledger, offscreen copy and replacement. On a Vulkan software adapter (Mesa 26.2.8, LLVM 23.1.5) three warm uncopied holds took 4.90, 5.38 and 5.43 ms in one run and 4.82, 4.02 and 2.58 ms in a second run, from submission through poll observation. The copied hold in the first run took 7.34 ms. Scene 37 stayed byte-identical and marked stale until the distinct scene 38 replaced it. The fixture stamps are synthetic and separate from these walls. The software adapter and CPU comparisons leave WebGL2 relief shader timing unmeasured.

### Repeat the native comparisons

Run the following separate release tests from the repository root with a native adapter supporting the presentation value target. The two large measurements are opt-in. The original comparison still checks the historical box, redraw and guard. Print the saved row with the controller test.

```sh
cargo test --locked --release -p ember-julibrot-present --test steep_frame measured_relief_zoom_redraw_pins_the_native_pixel_oracle -- --exact --nocapture
cargo test --locked --release -p ember-julibrot-app --lib covered_relief_ -- --nocapture --test-threads=1
cargo test --locked --release -p ember-julibrot-present --test steep_frame coverage::covered_relief_pixels -- --exact --ignored --nocapture
cargo test --locked --release -p ember-julibrot-present --test steep_frame coverage::views::whole_views -- --exact --ignored --nocapture
cargo test --locked --release -p ember-julibrot-present --lib covered_relief_hold_and_recovery -- --nocapture
```

## Staged browser procedure

Open `/labs/julibrot/drive.html` without a query and wait for “lab open; no row yet”. Record the build identity and whether this is a cold page. Use the existing [driver](../../web/labs/julibrot/drive.ts.j2) and [lab module](../../web/labs/julibrot/lab.ts.j2). Their ordinary row census waits until settlement. To observe motion, paste this once in the page console. It uses no new exports. Each call returns its accumulated observations on success, refusal or timeout. The default 10 s is an attention limit. A blocked event loop can delay the timeout itself.

```js
globalThis.reliefRow = {"camera_pitch":0.0,"camera_yaw":0.0,"centre":{"coords":[{"exponent":-54,"limbs":[4119135765,1870849],"sign":1},{"exponent":-54,"limbs":[1468401021,152872],"sign":1},{"exponent":-51,"limbs":[3087872701,538909],"sign":0},{"exponent":-53,"limbs":[503001077,430561],"sign":1}],"precision_bits":512},"centre_f64":[-0.4460453889515475,-0.03644760653704521,1.0278887156512995,-0.2053075395174334],"distance_five":8.0,"distance_four":8.0,"height_scale":3.565,"o12":0.0,"o13":-0.16322687823179852,"o14":0.0,"o23":0.0,"o24":-0.16322687823179852,"o34":0.0,"origin":[-0.629,0.0,-0.083,0.016],"q12":0.387171329215743,"q13":0.945997639356507,"q14":-1.18533991559897,"q15":2.01166641683424,"q23":-0.756473212467682,"q24":-0.236634784429762,"q25":0.504134975524275,"q34":-1.77015814714163,"q35":-0.665501487561046,"q45":0.374175368514795,"t1":-0.04,"t2":0.258,"t3":0.0,"t4":0.0,"t5":0.0,"target":null,"zoom_log2":1.2587890625}
globalThis.probe = async function (op, value = 0.5, budget = 10000) {
  const L = globalThis.lab, now = () => performance.now()
  const out = {op, value, start: now(), edits: [], turns: [], draws: [], peaks: {}}
  const left = () => Math.max(1, budget - (now() - out.start))
  const edit = (name, f) => {
    const event = {name, at: now()}
    out.edits.push(event)
    f()
    event.returned = now()
  }
  let release
  try {
    const rect = L.canvas.getBoundingClientRect()
    out.conditions = [location.href, navigator.userAgent, devicePixelRatio,
      L.canvas.width, L.canvas.height, rect.width, rect.height, document.visibilityState]
    const before = L.facts()
    out.before = before.presentation_ledger.at(-1)
    out.counts0 = L.counts()
    const seen = new Set(before.presentation_ledger.map(p => p.warp_id))
    release = L.onTurn((f, failure) => {
      const t = now()
      if (failure) out.failure = String(failure)
      if (!f) return
      for (const p of f.presentation_ledger) {
        if (seen.has(p.warp_id)) continue
        seen.add(p.warp_id)
        out.draws.push(p)
      }
      out.turns.push([t, document.visibilityState, f.requested_zoom_log2,
        f.completed_scene_id, f.presentation_ledger.at(-1)?.warp_id,
        f.stale_age_ms, f.scene_update_pending, f.refinement_pending,
        f.picture_finished, f.transient_fence_refusals, f.loop_stopped_reason])
      for (const k of ["logical_heap_bytes", "reserved_heap_bytes", "scratch_bytes",
                       "navigation_pending_depth", "outstanding_reference_count"]) {
        if (f[k] != null) out.peaks[k] = Math.max(out.peaks[k] ?? 0, f[k])
      }
    })
    const settle = async need => {
      const f = await L.settle({level:"Final", requireNewScene:need, timeoutMs:left()})
      out.settled = f.presentation_ledger.at(-1)
      out.settledAt = now()
    }
    const copy = async older => {
      const c = await L.frame({allowOlderScene:older, timeoutMs:left()})
      const {width, height, route, scene_id, current, presentation:p} = c
      out.copy = {width, height, route, scene_id, current, p}
      if (width === 960 && height === 540) {
        out.copy.patch = Array.from({length:5}, (_, j) => {
          const i = 4 * ((33 + j) * width + 424)
          return Array.from(c.rgba.slice(i, i + 20))
        })
      }
      const f = L.facts(), prior = out.settled ?? out.before
      out.copy.matchesFinal = !!(current && prior && f.picture_finished &&
        scene_id === f.completed_scene_id && scene_id === prior.scene_id &&
        p.request_revision != null && p.request_revision === prior.request_revision &&
        p.palette_id === prior.palette_id && p.level === "Final" && prior.level === p.level)
    }
    if (op === "reset") {
      edit("source", () => L.set("scene_mode",1).set("precision",1)
        .set("iteration_cap",512).applyRow(reliefRow))
      await settle(false)
    } else if (op === "copy") {
      await copy(false)
    } else if (op === "update") {
      edit("update", () => L.updateScene())
      await settle(true)
    } else if (op === "wait") {
      L.requestFrame()
      await settle(false)
    } else {
      const manual = ["manual","hold","box"].includes(op)
      L.set("scene_mode", manual ? 0 : 1)
      const scale = d => edit("scale " + d, () => L.set("scale", reliefRow.zoom_log2 + d))
      if (op === "hold") edit("t1", () => L.set("t1",0.75))
      else if (op === "box") edit("box", () => {
        L.api.app_zoom_box(300,150,600,350,960,540)
        L.requestFrame()
      })
      else if (op === "precision" || op === "iteration_cap" || op === "scale")
        edit(op, () => L.set(op,value))
      else if (op === "manual" || op === "auto" || op === "burst") {
        L.api.app_set_target(480,270,960,540)
        if (op === "burst") {
          for (const d of [0.1,0.5,0,0.5]) {
            if (left() <= 1) throw Error("burst deadline")
            scale(d)
            if (out.edits.length < 4) await new Promise(r => setTimeout(r, Math.min(60,left())))
          }
        } else scale(value)
      } else throw Error("unknown operation")
      if (manual) await copy(true)
      else await settle(true)
    }
  } catch (e) {
    out.error = String(e)
  } finally {
    release?.()
    out.end = now()
    try {
      out.counts1 = L.counts()
      out.after = L.facts()
      out.row = JSON.parse(L.api.app_saved_view_json())
    } catch (e) { out.snapshotError = String(e) }
  }
  return out
}
```

Run the following calls **one at a time**. Keep the returned objects, including errors. A timeout is a censored wait. Use `await probe("wait")` to observe more of the same request, or reload after a stopped loop. On a smaller surface the copy deliberately omits the patch.

|Call|Read before continuing|
|---|---|
|`await probe("reset")`|Source Final, PictureFast, q = 1.2587890625, cap 512. Check the actual extent, row and source samples.|
|`await probe("copy")`|Source scene, route and 5×5 RGBA. Require `matchesFinal` for settled comparisons.|
|`await probe("manual",0.5)`|The retained attempt and its copy. Check target q = 1.7587890625, actual warp kind, source id and sample, refusal, destination lattice and copied revision.|
|`await probe("update")`|First displayed correction, then settled Final with a new scene.|
|`await probe("copy")`|Corrected pixels, especially `copy.patch[2].slice(8,12)`. Compare with the moving copy and inspect the neighbourhood.|
|`await probe("reset")` then `await probe("hold")`|Manual t₁ = 0.75. In the native controller this same-chart camera change predicts 12.071% exposed and qualifies for a hold. Check whether a hold was actually drawn, whether its patch stayed still, and how the stale age changed.|
|`await probe("update")` then `await probe("copy")`|Recovery from the hold attempt. Confirm a different current scene and no stale marker.|

Reset separately before `await probe("manual",0.1)` and `await probe("box")`. Check the expected q and coverage distinction, then use update and copy. A copy requests another draw. Retain its own warp identity and classify it separately if the revision, effective source or placement changed. The raw bytes are top-down. A shade match cannot identify a surface. On the WebGL2 floor expect the offscreen replay and record the actual route. Direct surface copying, visible paint and target depth remain separate observations.

For timing, reset first, then run `await probe("auto",0.5)` without copying. Repeat from reset for 0.1 and `await probe("burst")`. The latter asks for four edits about 60 ms apart. Compare their actual stamps and supersessions, including any coalesced before a turn. In separate short calls after reset, try `await probe("scale",14)`, then `await probe("scale",54)`, `await probe("iteration_cap",1024)` and `await probe("precision",0)`. These last controls test reference and cap changes and an explicit deterministic request. Record the delivered policy and verification. A surviving cap or Final alone proves neither independent truth nor automatic deterministic replacement.

### Visible marker and real gesture

Use a disposable browser profile on the same origin with an empty A slot. From the driver after installing the helper, run `if (localStorage.getItem("julibrot.view.a") === null) localStorage.setItem("julibrot.view.a", JSON.stringify(reliefRow))`. Open `/labs/julibrot/` in that profile, load A, confirm cap 512 and let it settle. Turn Auto scene off and move t₁ to 0.75. The equivalent control event is `document.getElementById("t1").value = "0.75"` followed by `document.getElementById("t1").dispatchEvent(new Event("input",{bubbles:true}))`. Inspect the canvas and status together across subsequent turns. Look for “Holding scene”, stale age, refusal, recorded scene and lattice, then Update scene and recovery. If no hold appears, preserve the actual draw and refusal. A deferred redraw is different from an unmoved hold. The driver and control page have separate sessions, so match cases and behaviour across them, never their numeric ids.

Reload A with Auto scene enabled, settle and click the canvas centre before moving the scale. For the box use a real Shift-drag, scaling the recorded coordinates by the client rectangle. Record any clipping, target discrepancy or status change. Use only a temporary profile so personal rows are untouched.

### Reading a short run

- The turn columns are callback wall ms, visibility, requested q, completed scene, newest committed warp, current stale age ms, manual update pending, refinement pending, finished, transient refusal count and stopped cause. `draws` preserves newly observed ledger entries. Keep `before`, the exact returned row and `after.level_timings`. Treat a missing revision or an overwritten entry as missing evidence.
- Use only the same window's clock. Pair the edit stamp with a matching revision and accepted pose. Compute `present_us / 1000 - edit.at` for first response and independently for first useful placement. Record plausible alternatives as ambiguous if an edit has been overtaken. Count changed useful presentations and their intervals, holds, clears, stale lower bounds, first new sample and time from last edit to a matching settled presentation. A new scene id cannot identify the first newly covered pixel. Leave that time unavailable unless a status comparison establishes it.
- Record requested and delivered extent, cap, layer, level, palette, precision, verification, pending work, skipped drafts, discarded pixels and iterations, refused or retired references, maximum observed heap and scratch bytes separately, and whether progress resumed. The sampled peaks can miss allocations between turns. Separate worker generation, upload, callback and fence observations. The [navigation bounds](../julibrot/navigation-calculations.md) and [precision costs](../julibrot/precision-ledger.md#work-estimates-and-timing-limits) exclude parts of this path.
- Compare `counts0` and `counts1`. The 250 ms fallback can turn without a paint. If callbacks are starved, ordering, elapsed waits under those conditions, provenance, pixel comparisons and refusals remain meaningful. Neither callback cadence nor surface-return time supplies compositor timing. Do not inject a timer as an animation callback. A healthy foreground repeat needs independent refresh observations, timer quantum, warm-up separated, sample counts, median, p95 and worst stalls. Measure the main page's facts rebuild on pointer events separately with the panel open and closed.

## Staged browser observations

On 2027-01-01 the [procedure](#staged-browser-procedure) ran from a cold driver page on a staged build of `85bf84f64bd26878252602d322aecb99023503c2` in Chromium 156 on Linux x86-64 using WebGL2. The staged revision is unpublished. The lab implementation, lock, catalog and pasted procedure are unchanged here. The differences are the two test edits described [above](#what-was-compared), documentation, the changelog and unrelated deployment files. The driver canvas and its client rectangle were both 960×540, device pixel ratio 1.667. The document reported `visible`. An independent counter saw 121 animation callbacks in the first two seconds, then the lab ran mostly on its 250 ms fallback. No substitute animation clock was installed.

Times below are elapsed milliseconds in one window from the named edit to the ledger's `present_us` unless marked as a turn or settlement. They include scheduling. The [surface return](../../crates/labs/julibrot/app/src/frame/loop.rs) precedes this stamp. Neither paint nor GPU duration was measured. A copy requested its own presentation and every copy came from the offscreen shade replay.

### Copies and recovery

The cold reset took 12 animation turns and 300 ms to settle, with a clear followed 116 ms later by scene 3 Final. Its 5×5 patch was entirely RGB (12,12,17). The manual +0.5 edit returned in 2 ms. The first turn at 19 ms reported an update pending. At 270 ms warp 5 placed scene 3 Final from q = 1.2587890625 at q = 1.7587890625 by `ReliefRedraw`. The copy was current, `matchesFinal` was false and the picture was unfinished. After Update scene, scene 5 had completed by the 519 ms turn. Warp 6 placed it by `AnchorHomography` at 1,020 ms. The settled copy matched Final.

|Top-down row 35|424|425|426|427|428|
|---|---|---|---|---|---|
|Retained RGB|212,208,106|10,10,15|**106,213,125**|11,11,16|201,208,104|
|Corrected RGB|226,198,114|231,212,116|**229,206,115**|187,207,103|190,210,105|

The narrow green stripe at x = 426 appeared in rows 35–37, with dark neighbours on both sides. The corrected patch had no dark gap. The retained red channel differs by one from the [native keep result](#one-pixel-to-watch). The corrected triple agrees exactly. This reproduces the colour change at the predicted location. Only the native comparison identifies the winning triangle and depth.

|Manual call from the saved source|Draw and copy|After Update scene, measured from that command|
|---|---|---|
|+0.1|Warp 23 redrew scene 14 at q = 1.3583984375 after 511 ms. All 25 pixels stayed (12,12,17).|Scene 16 Final at 1,503 ms, same patch.|
|Box|Warp 30 at q = 0.7880859375 was `ClearOnly`, `ReliefExposure` 0.1276, no scene, copy current false, all 25 pixels (33,36,44).|Scene 22 Final at 1,763 ms. Both settled zoom and box copies matched Final.|
|t₁ = 0.75|Warp 13 held scene 8 Final unmoved, `ReliefExposure` 0.1207, exposure 0, current false, unchanged dark patch, hold generation 4. The three holds had stale lower bounds 326.4, 838.4 and 1,184.4 ms. A 3 s wait timed out with age 3,339 ms and no new scene.|On revision 4 warp 16 cleared at 635 ms (0.1399), warp 17 held scene 10 Preview at 902 ms (relief records unavailable, generation 4, age 0 ms), warp 18 placed scene 11 Final at 1,404 ms. The settled copy matched Final, again dark.|

The clear during recovery lasted **267 ms between presentations**, followed by 502 ms of Preview hold. Returns to the source also included clears. After manual +0.5 the clear (0.4270) arrived at 710 ms, scene 6 Final at 1,732 ms and scene 8 Final at 2,227 ms. Returning from t₁ = 0.75 held scene 11 at 550 ms (0.1969), cleared at 1,034 ms (0.2144) and reached scene 14 Final at 1,799 ms. Returns from the auto zooms included an extra draw of the previous revision, already stale by about 515 ms, then a clear (0.4270 after +0.5, 0.1456 after +0.1) before Final.

**Control page, separate session.** With the saved row loaded and Auto scene off, an input event set t₁ to 0.75. The first status sample about 12 s later read “Holding scene 5 · PictureFast Final · 960×540 · sampled cap 512 · stale for at least 11813 ms · ReliefExposure(predicted_fraction=0.1207,limit=0.0800) · Update scene to re-render”. The age advanced about 250 ms per sample over two seconds.

After Update scene the hold remained about 760 ms. “Clear · ReliefExposure(predicted_fraction=0.1399,limit=0.0800) · 7 ready · update pending” lasted about 500 ms, then the clear named 8 ready for about 250 ms. “Holding scene 7 · PictureFast Preview · 120×68 · sampled cap 32 · stale for at least 0 ms · relief records unavailable · 8 ready · update pending” lasted about 500 ms before “Scene 8 · PictureFast Final · 960×540 · sampled cap 512 · reprojected”. These are status samples. Their order agrees with the driver. They do not measure its intervals.

### Uncopied runs

|Automatic edit|First retained redraw from the settled source|Correction|
|---|---|---|
|+0.5|Scene 25 at 765 ms|Scene 27 Final at 2,034 ms|
|+0.1|Scene 30 at 766 ms|Scene 32 Final at 2,032 ms|
|Burst|Scene 35 at 765 ms from first edit, about 582 ms from last|Scene 37 Final at 2,031 ms from first, about 1,848 ms from last|

The burst edits were stamped at 0.2, 61.1, 121.8 and 182.9 ms. Of revisions 14–17 only 17 reached the ledger. For +0.5 the recorded turn samples were at 265, 522, 766, 1,530 and 2,035 ms. All four zoom increments, including the deep steps below, gave the same redraw `exposure` of 0.071952160494 and no redraw refusal.

|Request|Presentations in order|Reported delivery|
|---|---|---|
|q = 14 from the source|Scene 40 redrawn at 764 and 1,530 ms (first stale lower bound 763.7 ms), scene 42 Final at 2,540 ms, settled scene 44 at 3,556 ms|PictureFast Perturbation, sampled cap 512, 64 bits, orbit length 5, Deferred. One outstanding reference at peak.|
|q = 54 from q = 14|Scene 44 presented again then redrawn, scene 46 Final then scene 48 settled at 3,307 ms|Perturbation, 103 bits, orbit length 5, Deferred.|
|Cap 1024 from the source|Previous scene again, clear without refusal text at 514 ms, scene 54 Final at 2,032 ms|Sampled cap 1024.|
|Explicit Deterministic from the source|Clear at 514 ms, scene 58 Preview at 1,531 ms, scene 60 Interactive held at 2,296 ms with relief records unavailable, scene 61 Final at 2,547 ms|Scene and warp both Deterministic. The snapshot also reported Deferred.|

The sampled dispatch peaks were 8,294,400 logical heap bytes, 8,388,608 reserved and 16,777,216 scratch. Navigation pending depth peaked at zero in the samples. No loop stop, failure callback or transient fence refusal was reported. These observations cannot exclude work or allocations between turns.

### What the ledger can establish

**The hold is conditional on each draw.** The [browser loop](../../crates/labs/julibrot/app/src/frame/loop.rs) authorizes a hold when a completed scene exists. The [presenter](../../crates/labs/julibrot/present/src/gpu/device/warp.rs) still needs a compatible retained source, a qualifying relief plan or refusal, [chart coverage](../../crates/labs/julibrot/present/src/planner.rs) and a valid [lattice pair](../../crates/labs/julibrot/present/src/gpu/device/ledger.rs). For the manual translation the chart stays covered at full extent even though the image estimate exceeds 8%. The refusal describes the attempted placement. Zero exposure describes the unmoved hold. The [hold generation](../../crates/labs/julibrot/present/src/contract.rs) is the source's MAIN generation, so generation 4 can describe both scenes 8 and 10. A sourceless clear ends the stale interval. A new hold can therefore start at zero even after a long wait.

Update scene [restarts refinement](../../crates/labs/julibrot/app/src/frame/schedule.rs) at Preview. The [prepared grid](../../crates/labs/julibrot/app/src/frame/loop/browser/submit.rs) can change the warp destination at the same requested pose. PictureFast [rounds each dimension up](../../crates/labs/julibrot/kernels/src/refinement.rs) after dividing by eight. At unchanged zoom and centre, [scale follows width](../../crates/labs/julibrot/math/src/scale.rs). The 120×68 chart reaches ±34 × 960/120 = ±272 old chart pixels vertically. The 960×540 source reaches only ±270.5 including half a texel.

On 2027-01-01 the native [manual hold test](../../crates/labs/julibrot/app/src/frame/loop/tests.rs) kept the 960×540 Final source and t₁ = 0.75 edit fixed and varied only the destination passed to `drain_hot`. All three plans refuse redraw with `ReliefExposure` above 0.08 and select `ClearOnly` before hold policy. The corner test admits an unmoved hold at the two larger extents only.

|Destination|Vertical reach in source pixels|Predicted exposure|Hold eligible|
|---|---:|---:|---|
|960×540|±270|510 / 4,225 ≈ 0.1207|yes|
|480×270|±270|510 / 4,225 ≈ 0.1207|yes|
|120×68|±272|591 / 4,225 ≈ 0.1399|no|

The native result reproduces both reported fractions and explains how warp 16 could lose the hold without another edit. The browser record preserved the Preview **source** size on the control page but omitted the clear's `destination_extent`. Keep that field, the preceding source and any `lattice_refusal` on a repeat to identify the actual path. A clear at full extent with the same eligible source would need another explanation.

In the reverse direction the rounded Preview covers Final. The loop can reuse the same record span for the next level, withdrawing the old records before writing while retaining the image. “Relief records unavailable” means the source failed the redraw readiness check. A covered image can still be held. The message alone cannot distinguish a missing grid from a failed [grid or uniform check](../../crates/labs/julibrot/present/src/gpu/device/redraw.rs). The coverage check and fallback are deliberate. Whether recovery should ever lose this landmark remains open.

**Other clears have different causes.** Returning from a closer view needs a wider chart. Returning from the translation can first hold and then encounter the same rounded Preview extent. The [box](#what-was-compared) fits outward and fails the corner test. Its 12.76% prediction refuses the redraw and the uncovered chart rules out a hold. Manual mode postpones new scene work without guaranteeing retention. None of these is a clear during the covered +0.5 zoom. Changing cap or precision [rebuilds the grids](../../crates/labs/julibrot/app/src/frame/loop/browser/submit.rs) and [invalidates incompatible sources](../../crates/labs/julibrot/present/src/state.rs). Without an eligible retained scene the presenter can clear without a geometric refusal. These are allowed paths. Their visible cost and the alternative of explicitly holding an older policy remain unmeasured.

**Exposure is a prediction.** For these generalized redraws `relief_redraw_exposed_fraction` takes the larger of a pose-dependent 65×65 footprint census and the [historical allowance](../julibrot/present.md#the-coverage-conflict) (438 holes + 36,862 strict disagreements) / 518,400. The measured fraction rounds to 0.071952160494. The exact family uses the census alone. When the image approximation exceeds its error ceiling or refuses corpus samples, a prediction at or below 0.08 admits a redraw and clears that refusal. The ledger takes this prediction directly (`present/src/planner.rs:177–205,283–322`, `present/src/gpu/device/warp.rs:587–596` under `crates/labs/julibrot/`). It counts no fragments here. The increments of 12.7412109375 and 40 correspond to nominal scale ratios of about 6,847 and 2⁴⁰. There is no separate magnification veto on this path. The admission test permits both steps. No deep patch or target depth was measured to check their surface error.

**Placement and verification answer different questions.** A [current placement](../../crates/labs/julibrot/app/src/frame/loop/browser/facts.rs) can redraw the latest completed scene into the requested pose while an update is pending. Final names the source level. The [copy](../../web/labs/julibrot/lab.ts.j2) also checks the completed id. Only the additional finish and identity checks support the settled comparison. A ready id can precede its presentation, and an older submitted revision can return after an edit.

At q ≥ 14 the [kernel](../../crates/labs/julibrot/kernels/src/records.rs) selects Perturbation. PictureFast [requests a Preview reference](../../crates/labs/julibrot/worker/src/codec.rs), which [defers the second orbit](../../crates/labs/julibrot/math/src/orbit.rs) even if the image later reaches Final. At the shallow source q, the [navigation path](../../crates/labs/julibrot/app/src/frame/loop/browser/reference.rs) needs no orbit. The top-level `reference_verification` describes the last accepted receipt and can still read Deferred after the deep calls. The [per-draw sample](../../crates/labs/julibrot/app/src/facts.rs) attaches verification only to a matching perturbation dispatch (`app/src/frame/loop.rs:391–405`). For that shallow Deterministic draw expect `main.verification` to be null. No verification failure or automatic promotion follows from the reported value.

**The timer is a fallback.** The [page](../../web/labs/julibrot/lab.ts.j2) lets an animation callback and a 250 ms timer compete for one ticket. A timer can release an idle ticket without running a turn. Fence observation and surface return need loop progress. The [scheduler](../../crates/labs/julibrot/app/src/frame/schedule.rs) can defer main work for the first redraw and suppress another redraw while the scene runs. The automatic waits resemble three and eight timer intervals. These elapsed times cannot establish the number of turns or the number of paints. Only five turn times were listed for auto +0.5. Keep all `turns` and the deltas of `frames_from_raf` and `frames_from_fallback` for each repeat. The manual +0.5 update, for example, recorded one animation turn and four fallback turns. Its scene callback observations were 507.2 and 515.3 ms and its warp observation 501.4 ms. These waits can overlap and include polling delay.

## What to build next

Measure **continuity through correction** as well as time to a trustworthy replacement. Score the same covered zoom and the translation separately. For each, follow the last usable picture through every hold, clear, draft and replacement. Check the prepared extent against the corner test, and compare direct main delivery with coarse first at equal delivered cap. Record both time without a usable landmark and time to the first correctly placed new ground. A clear followed by a low-resolution hold cannot be charged as one continuous hold.

This needs an actively painted foreground window on a supported WebGL2 device. Use an independent animation counter to check cadence against display refresh throughout each call and check how often the fallback ran. Pair this with a presentation trace or a synchronized recording of canvas and status to check actual paint. Repeat the [uncopied calls](#staged-browser-procedure) from a warm settled source and report distributions separately from cold startup and captured comparisons. A visible document flag and a short burst of callbacks at load are insufficient. Until the callbacks stay live, the staged waits describe starvation and supply no foreground threshold.

If a bounded hold and honest coarse or fresh replacement fit the eventual coverage, placement and delay budgets together across the intended journeys, whole-grid completion remains plausible. If scheduling is the bottleneck, compare delivery order before increasing storage. If the measured wait is unacceptable even with timely scheduling and every eligible single-view alternative either loses ground or asserts the wrong surface, that rules out whole-grid completion for that bar.

The second view earns further work where it supplies valid points. Before proposing retention or eviction, test independent pose selection without the fresh answer, local receipt failures and certified reconstruction over a footprint instead of one point per sample. Repeat the same witness with actual shader depth and reversed draw order, including competing quality levels. One successful aimed point does not establish a viable cache. A finite source history can still miss the required surface altogether.

This run did not exercise a real pointer click or Shift-drag, record the canvas beside the status, measure visible paint, copy directly from a surface or repeat in another browser. A healthy foreground repeat, public delivery, other devices, resumption after a hidden tab, pressure, device loss, real touch cancellation, edge-on recovery and independent deep numerical checks remain open.
