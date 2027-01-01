# Julibrot · identify the picture and keep a drag under the pointer

The first useful test of the [2D explorer](../julibrot-lab.md) is to grab a point, move it and watch the picture sharpen. Did the selected point move to the pointer? Did the old samples move with it? Did the new samples arrive? At the base a status line can announce the replacement while the surface still shows the old picture. Even a perfectly placed replacement can miss the pointer if the drag selected the wrong centre.

Start with two changes that can be judged independently. Carry the identity of a presentation through to the page and its pixel copy. Then translate the camera using the endpoints of the drag. These work with a single retained view and give the [engine](../engine-design.md) tests for scene publication, reprojection, surface ownership and aiming that also apply when several views contribute.

Keep reprojection first. When new samples are needed, PictureFast can run Preview then Final, or skip the draft when a useful picture survives. Explicit deterministic work has an Interactive step between Preview and Final (`kernels/src/refinement.rs:8–14,114–139,342–380`). Automatic deterministic replacement of a still fast picture remains a separate experiment. A fast picture can be useful long before it is accurate.

This is an implementation design. Source locations refer to `3afa557f17b355630ccab5472b0253421c6c29d7`. Paths beginning with `app/`, `boundary/`, `kernels/`, `math/`, `present/` and `worker/` start in [the lab crates](../../crates/labs/julibrot/). Page filenames start in [the browser lab](../../web/labs/julibrot/). The native reproductions confirmed both capture errors and the analytical drag prediction on the original paths. See [Pending](../../CHANGELOG.md#julibrot-engineering) for the corrections and their evidence. The [staged browser checks](#staged-browser-check) cover two builds in one configuration.

## What reached the surface?

### Reproducing the two capture errors at the base

A *scene* is a sampled picture. A *warp* is an attempt to place and shade a picture on a particular surface. Several warps can sample one scene, and a warp can draw without a scene. In this example A and B are scene ids, unrelated to the saved view boxes.

`frame_readback_route` chooses a direct copy only when the surface offers `COPY_SRC`. The WebGL2 swapchain on the device floor lacks that usage, so the lab takes the offscreen route there (`present/src/gpu/device/readback.rs:12–24,56–68`). Start with its fallback clear. The promotion test below exercises the direct route on a copyable target.

**Offscreen fallback clear.** Retain scene A in the native palette fixture. Arm the second shade draw before submitting W. When relief redraw preparation fails and a hold is ineligible, the warp falls back to `ClearOnly`. Its receipt and fence have no source. Yet the offscreen encoder labels the copy with `completed_scene_id`, still A, and the ledger builder receives the earlier source A (`present/src/gpu/device/warp.rs:356–376,412–465`, `present/src/gpu/device/readback.rs:286–325`). Compare the copy and the recorded entry separately against W's receipt.

After the fixture's usual HOT write, stage a `ReliefRedraw` plan with A's id and texture index, `source_valid` set and `destination_pose` populated. Set `hot_warp_plan` for the slot and call `write_hot` on its `hot_warp_source` with holding disabled (`present/src/gpu/device/tests.rs:530–585,1310–1324`, `present/src/gpu/device/warp.rs:199–202`). Call `forget_retained_records` on the retained grid before submitting W. This leaves A's completed image in place but prevents the redraw (`present/src/gpu/device.rs:479–484`, `present/src/gpu/device/redraw.rs:16–36`). Confirm that the plan changed from `ReliefRedraw` to `ClearOnly` and that the receipt has no source.

**Direct copy after promotion.** Submit B and then a flat warp W of A in one refresh. On a surface offering `COPY_SRC`, expect the direct copy of W to carry B's id whenever B promotes in this sequence. The queue order and the order of the polls explain why.

|Event|Evidence to retain|Expected at the base|
|---|---|---|
|Retain A, submit B and submit W using A.|Keep the returned scene ids, W's `FrameReceipt`, the target and the expected pixels of A and B.|Scene work enters the queue first. The wait for an in-flight scene applies to relief redraw, leaving this flat warp free to follow B (`app/src/frame/loop.rs:2947–3043`).|
|Observe B's promotion before resolving W.|Check that B actually replaced A and that W's completion still names A.|In queue order B finishes no later than W. `poll_fixed` polls scene before warp. Promotion sets `completed_scene_id` to B. `KeptBest` leaves A in place (`present/src/gpu/device/poll.rs:13–20,49–85,180–198`).|
|Copy W's `COPY_SRC` surface immediately before presenting it.|Record route, warp completion, copied id, full RGBA, ledger tail and completed id separately.|The direct copy receives the current completed id, now B (`app/src/frame/loop.rs:2700–2721`, `present/src/gpu/device/readback.rs:156–183`).|
|Read the result while B is still the latest completion.|Compare the copy with both references and the source of W.|The default check accepts B against B even though the bytes depict A (`lab.ts.j2:474–509`).|

Extend `present/src/gpu/device/tests.rs:228–285,456–518,530–610,847–959`. Use the fixture's split pattern for A. For B use a distinct uniform value texture at the same extent and palette. First obtain unambiguous single-source reference copies through the identity map and assert that they differ. Give the fixture's render target `COPY_SRC` as well as `RENDER_ATTACHMENT` for the direct case. Split its submit, wait, copy and record steps. Keep W's target alive. Leave the offscreen arm unset for this run.

Use a compatible Final for B so that A cannot outrank it (`present/src/state.rs:105–142,271–279`). The fixture seeds A directly and uses a dummy heap. Split the fixture's `PendingScene` setup at `SceneLedger::begin`. Fill B's texture at the returned index and submit W. Before resolving W, call `complete_preserving_accepted_best(binding_measurement(B), true)` on the ledger. Require `Some(SceneCompletion::Promoted(frame))` and pass that frame to the publication step.

In `device::poll` add `Presenter::publish_promoted_for_test` under `#[cfg(test)]` with `pub(super)` visibility for the sibling tests. Take `&mut self` and `frame: &crate::SceneFrame` and call `self.publish_promoted(frame, None)` since this fixture has no census (`present/src/gpu/device.rs:46,789`, `present/src/gpu/device/poll.rs:34–75,167–200`). This keeps production publication private and exercises its effects on the retained scene's facts. Check the completed id, retained texture and W's original receipt. Changing just a facts field bypasses the disputed transition.

**Native result at the base.** W named A and the direct copy named B. Its bytes matched A's reference and differed from B's. The offscreen copy of W kept A's id across promotion. In the separate fallback test the offscreen copy and ledger both named A for a clear with no source. Delaying B's publication until after copying and recording W kept the direct label at A. This reversal controls the test seam only. The separate queue test observed B's promotion before the flat warp completed.

Check the expected order with real scene and warp fences using the retained and pending setup at `app/src/frame/loop/tests.rs:8271–8309`. Collect both events instead of discarding the scene event in the warp wait. Check the matching app action in the surface replay at lines 4835–4890, 4916–5019 and 5277–5391. A run without promotion does not test substitution. If the direct label stays A despite promotion before the copy, trace the identity that prevented substitution before changing that path.

**Offscreen controls.** Repeat the A-to-B sequence with the offscreen copy armed before W. It is encoded with W, while A is still current, so the later promotion leaves its label intact. This is why the direct result does not predict the WebGL2 result. Also exercise a palette change on the same scene.

Force map-before-present, present-before-map and map-before-refusal. A successful map proves the draw was copied. The refresh drains copies before observing surface events (`app/src/frame/loop.rs:2734–2776,3352–3407`), so check whether an unpresented draw can become readable. The two-palette fixture already gives different bytes for scene 37.

### From sampling to presentation

The existing [presentation](../julibrot/present.md) ledger is the right owner. It holds eight entries in presentation order. The presenter stages one candidate by warp id and records it after the surface call (`present/src/contract.rs:337–383`, `present/src/gpu/device/warp.rs:425–480`). Extend that entry and use the newest one for the displayed picture. A second history reconstructed from page snapshots could miss a whole presentation between samples. A lookup by scene id alone loses a palette change, a hold or a new placement.

1. **Freeze the producing work.** Pass a compact copy of the consumed dispatch facts into the presenter's existing scene submission, beside the installed grid. Extend `PendingScene` and `SceneFrame` so the information travels through promotion, preservation of a better source and the held partition (`present/src/state.rs:9–42,85–212`, `present/src/contract.rs:151–208`, `present/src/gpu/device/scene/submit.rs:28–137`). Use the publication returned for that job before overwriting `last_dispatch` (`app/src/frame/loop/browser/submit.rs:344–486`). Bind it only on successful submission. Discard it with refused or retired work. Keep the original sampling identity when a later reference shift rebases a pose.
2. **Freeze the actual placement.** Keep the planner refusal and lattice check beside the plan in its HOT slot before a fallback loses the reason. In `Presenter::try_frame`, after selecting the source and resolving redraw preparation, form the pending entry from the final plan, selected palette and effective source used for the draw. Use that same decision for the fence, receipt and any armed copy (`present/src/gpu/device/warp.rs:85–149,200–230,296–443,624–627`).

   If a fallback clears `source_scene_id`, pass no source to `presentation_ledger_entry` either. At the base it receives the earlier `source.as_ref()` and derives the id and level from that argument even on a clear (`present/src/gpu/device/ledger.rs:9–33`).
3. **Associate the request.** Extend the app's `pending_warp_view` for every submitted warp, including holds. Keep the warp id, the submitted `ViewStamp` and `ViewerController::requested_revision()` together. The stamp describes the intended destination. It does not show that a hold moved. The revision distinguishes an edit before MAIN has drained, including a palette edit, and is local to this viewer (`app/src/state.rs:552–553,1212–1222,1694–1696`, `app/src/frame/loop.rs:2485–2536,3025–3042`, `app/src/frame/loop/browser/submit.rs:135–160`). Keep these app types out of the renderer. Pass scalar attribution to the ledger when recording the matching present.
4. **Commit at presentation.** After a successful start, an empty warp ledger means the initial runtime clear, with no sampled scene (`app/src/runtime.rs:218,333–372`). For each matching `SurfaceAction::Present`, observe the presentation at the point where `present_surface_capturing` returns (`app/src/surface.rs:99–155`, `app/src/runtime.rs:307–313`). Validate the pending warp and its optional source against the completion before offering a copy. In `BrowserSurfaceResolution::present`, supply the pending request revision and observed time to `record_presented_observation`.

After `resolve` reports presentation, read the matching ledger tail once in `complete_warp` to update the app stamp, id and any associated copy (`app/src/frame/loop.rs:841–886,2700–2721,3573–3615`). Ignore unrelated events. Treat inconsistent data for the matched warp as an attribution failure and withhold a current-picture claim. Retire matching pending data and copies on drop, cancellation, refusal or device loss, leaving the last successful entry intact. A stopped surface has a last presentation of record, with current visibility unknown.

Use the following fields in the expanded entry. Keep the existing id, level, kind and two landmarks. The field groupings describe their meaning and need no separate event protocol.

|Question|Data and source|
|---|---|
|Which draw?|Warp id, refresh id, submitted request revision, requested zoom, selected palette id and surface extent. Link to the app's matching destination stamp. The surface call is the last observable app event. Browser compositing and scanout remain unmeasured.|
|What was sampled?|Optional source scene id, original sampling generation and centre revision, sampled zoom, source role, render level, delivered grid extent, kernel mode, dispatch level, sampled cap and scene cap. Copy from the actual source frame and `DispatchFacts` (`kernels/src/refinement.rs:76–99,270–303`). Keep requested settings in the existing request fields.|
|Which arithmetic?|Source precision policy. For perturbation include the dispatched orbit generation, its available length, the length bound to the shader, registered precision bits, verification, consumed-word error and escalation count. Keep the warp's policy separate. Shallow work needs no orbit. An unavailable receipt supplies no verification claim.|
|What was placed?|Final `WarpKind`, edge-on flag, actual source and destination lattices where defined, effective destination extent, exposure estimate, sampled errors, planner and lattice refusals, and fallback cause. Preserve unavailable values. Keep a rejected pair explicitly identified as attempted geometry. For a hold include the source partition (basis, origin, scene cap, policy and generation). Include the held-since scene id only when selected from held storage (`present/src/gpu/device.rs:233–254`).|
|Where and when?|Keep the centre and upper-left floor landmark in surface pixels. Record the observed present time and, where available, onset of continuous staleness as described below. Neither the two mapped landmarks nor an exposure estimate measures the visible area of the composed picture.|

**Two caps and two levels.** With a request for 512, a PictureFast Preview can actually sample at 32 while MAIN and the scene uniform carry 512. The presenter uses the stable cap for compatibility throughout the ladder (`kernels/src/refinement.rs:116–138,367–372`, `kernels/src/gpu.rs:377,433–440`, `app/src/frame/loop.rs:528–529`, `app/src/frame/loop/tests.rs:6314–6348`). Show the sampled cap on the status line. Leave the stable cap in MAIN and the height calculation alone.

A standalone backdrop dispatches its own Final but competes as Preview (`app/src/frame/loop.rs:44`, `app/src/frame/loop/browser/backdrop.rs:148–166,265–282`, `app/src/frame/loop/browser/submit.rs:32–91`). Carry its id and sampling summary through `BackdropFlight` and `BackdropReady` when included in a later main scene (`app/src/frame/loop.rs:2497–2508,3517–3534`). Describe the layers available to the draw. A flat warp can read their combined texture, whereas a record redraw uses its selected grid (`present/src/gpu/device/redraw.rs:57–71`). Avoid attributing a particular pixel to either layer without visibility evidence.

**Precision belongs to the source.** Copy the relevant fields of `AcceptedReferenceReceipt` when binding the registered orbit to the job (`app/src/frame/loop.rs:355–400,2109–2115`, `app/src/frame/loop/browser/reference.rs:128–191,492–539,592–650`). Match the orbit handle used by the dispatch, its generation, mode and available length against the registered orbit and the accepted lease. A lease can renew for another navigation generation. Keep that generation separate from the orbit used.

For a deep Preview, `DispatchFacts.orbit_length` reports the reference length. The shader receives its minimum with the sampled cap (`kernels/src/gpu.rs:432–442,479–488`). Neither measures how far a particular pixel iterated. Report an unmatched association as unavailable and test it.

Carry `Deferred` or `Stable` as a statement about the reference only. The [precision ledger](../julibrot/precision-ledger.md) distinguishes a fast Final, deterministic computation and independently established numerical truth. A grid completion establishes neither of the latter two on its own. Leave unavailable rebase counts unavailable.

**Stale age.** Use the app's monotonic clock (`app/src/frame/loop/browser/reference.rs:662–672`) in microseconds relative to the window's performance time origin. Timestamp the surface return. Begin a stale interval at the first observation that a previously placed image trails the request, or at the first presented hold if earlier evidence is absent. Carry that start across repeated holds and further edits until current placement, a clear or loss of the surface. Keep this single start time on `BrowserFrameLoop`.

Freeze the age in milliseconds at each present and compute a separate current age when taking a page snapshot. A copy retains the age at its own present. Describe this as observed stale time, a lower bound when the edit instant is missing.

A fresh placement of a low-resolution source can end staleness before refinement finishes. Keep time since last present separate. Missing or decreasing clock readings yield unavailable ages. A quiet page can report the age at its last observation without running a timer to refresh text.

### Read the same result three ways

**Status.** Replace the inference in `main.ts.j2:230–245,316–346` and the initial text in `index.html:43` with the last committed entry from `PageFacts`. Before the first warp say “Waiting for first picture”. For a placed picture an example is “Scene 37 · PictureFast Preview · 120×68 · sampled cap 32 · reprojected”. For deep samples add the source reference verdict when available. A later completion can add “38 ready”, without changing the displayed number. A hold might read “Holding scene 37 · stale for 84 ms · update pending”.

Distinguish manual “Update scene” from automatic replacement. Show a clear with its refusal when known and edge-on sky separately. Let a stopped-loop error take precedence. Update status on edits as well as turns, keeping the prior picture identifiable while a new request is pending. The DOM crosshair follows the requested view even when a held image stays still.

Keep the existing completed, submitted and requested fields as diagnostics with those meanings. In particular `present.warp_kind` can change on a HOT write without a present, and `last_scene` can describe a draft that did not replace a better source (`present/src/gpu/device/warp.rs:200–230`, `present/src/gpu/device/poll.rs:49–84`). Read `presented_scene_id` and presented zoom from the committed result (`app/src/frame/loop/browser/facts.rs:180–199`). Use the source zoom for an unmoved hold, destination zoom for a placement and no sampled zoom for a clear. A held partition in storage alone says nothing about display.

**Settlement.** Retain the three work checks in `PictureState::finished`. The ladder is idle, no manual update is pending and no scene is in flight. Feed its other tests from the committed warp, including its own hold flag (`app/src/lib.rs:320–357`, `app/src/facts.rs:359–375`). Check for a placed source whose nonempty id matches the completed scene, a render-equivalent destination, the still-current request revision and matching displayed palette. Reject unresolved attribution. Check the policy and cap against the selection. As today, a `Deferred` reference alone does not block a requested fast Final.

Keep `settle`'s first-turn wait, requested level, optional new-scene test and bounded stop, quiet and timeout paths. Read the level from the placement (`lab.ts.j2:390–450`). An unchanged settled picture can answer again. A new palette on the same scene can settle after its own present without an orbit request. A later plan cannot change the verdict on a hold.

Keep the schedule's question “has this destination been serviced?” separate from “did it receive a finished picture?” The current stamp can advance on a clear (`app/src/frame/loop.rs:455–457`, `app/src/frame/loop/tests.rs:9973–9985`). Preserve the scheduling distinction so a terminal clear or palette change does not itself restart sampling forever (`app/src/frame/loop.rs:2789–2836`, `app/src/frame/schedule.rs:819–835`).

Test an exactly edge-on view and its return to a mapped view, tracking submissions and turns after quiet. An edge-on scene can acquire a level without a kernel dispatch (`app/src/frame/loop/browser/submit.rs:377–381,473–486`). The shader emits sky before testing source validity (`present/src/warp_shader.rs:17–25`). Compare a distinct terminal sky answer against explicit refusal for callers requesting Final. Leave this API choice open. Neither case supplies a sampled Final.

**Capture.** After reproducing each gap, carry W's warp id and effective optional source through `EncodedFrameReadback`, the pending map and `FrameReadback` (`present/src/gpu/device/readback.rs:73–141,235–270`). Supply these at the direct copy from the matched pending presentation in the surface callback, and at the offscreen copy from the resolved draw before submission. Keep the two existing routes and one copy on demand. A surface copy samples the acquired texture. An offscreen copy repeats the shade pass in the same encoder. Report which supplied the bytes.

Extend the existing `FrameCapture` slot (`app/src/frame/loop.rs:2544–2552,3287–3407`) to join two events for the same warp. For the direct route bind the slot to W on the successful copy request. For offscreen, report in the submission receipt whether this warp encoded the armed copy. Bind the app slot to that warp on receipt. An already in-flight warp may present between arming and encoding. Leave that earlier warp unrelated to the request.

Retain the committed entry and app stamp until the copy is taken, even after eight later presents. If mapping completes first, keep the bytes private. If presentation happens first, keep its entry while the map runs. Mark ready only when both agree on warp and optional source.

A dropped warp, mismatched source, failed map or expired wait ends the request with its cause and releases its resources. Preserve the existing map deadline and warp refusal policy independently. Keep turning while an outstanding copy needs service. Reject a second request while armed, waiting or ready. On a new request clear any old refusal. A read consumes bytes and metadata together. A copy failure need not discard a good surface.

Return the captured entry with `frame()`. Keep the completed-id guard by default and compare the captured stamp, request revision and palette against the current request in Rust at retrieval. Expose that verdict alongside the copy. A subsequent equivalent refresh can have a new warp id. Compare warp ids when joining the copy to its presentation. For inspection, `allowOlderScene` may return a correctly attributed older or held presentation with that status. It cannot turn a dropped draw into a presentation. Represent a captured clear with a null source and its actual outcome. Two null ids alone do not prove settlement.

Read metadata and take the bytes in the same JavaScript turn, consuming even a result rejected by the freshness check. Ensure a driver timeout or stop can release its own outstanding request. The current page exposes only arm, inspect and take (`app/src/lib.rs:535–558`). Add a cancellation entry at that boundary if needed to disarm an unsubmitted request or abandon the pending map via `present/src/gpu/device/readback.rs:191–214`. Only the caller whose arm succeeded may cancel. In `drive.ts.j2:106–133` report the captured entry alongside the settled facts and check that they still describe the same requested picture before attributing the census.

### Minimum tests for presentation

These four checks must pass after the change. Inspect the copies before the page applies its freshness check, since the page can legitimately refuse an older presentation.

1. With A still completed, the offscreen copy of W's fallback clear names W and has no source.
2. The ledger entry for that presented clear independently records `ClearOnly` with no source or source level.
3. After B promotes, the direct copy of W names W and its source A. Its bytes equal A's reference and differ from B's.
4. Each matching surface present adds exactly one entry. Dropping the frame adds none.

### Additional presentation diagnostics

Use these cases to investigate provenance, recovery and timing beyond the minimum tests.

|Exercise|What to observe|
|---|---|
|Advance A to B across W, then change HOT again before reading facts. Repeat with a preserved better source, a refused warp and an unrelated completion.|A stays visible until B presents. The copy names the drawn source or explicitly refuses. Check the original two landmarks and oldest-first wrap after nine presents.|
|Exercise fast Preview and Final, deterministic Interactive, shallow after deep, a renewed lease, a new sampled reference and a main scene with a backdrop.|Sampled extent, cap, role and verification agree with the source dispatch through replacement. No verified reference for a shallow bypass. No upgrade from Deferred just because the next reference is Stable.|
|Force redraw fallback to hold and clear, a lattice refusal, repeated holds, palette-only change and recovery in manual and automatic modes.|Compare entry, status, finish predicate and capture together. A clear has no source or landmarks. A hold has no new placed pose. Inject increasing, missing and backwards clock samples. Confirm progress or reported refusal on the on-demand schedule.|
|Delay the copy beyond ledger wrap, refuse the warp after mapping, fail or abandon the map and request again.|No bytes under another warp's identity, no double take or stranded copy. Assert the existing packed size of four bytes per pixel and top-down order on each available route.|

Use the existing presentation fixtures (`present/src/gpu/device/tests.rs:983–1032,2366–2475,2616–2678`), surface tests (`app/src/surface.rs:173–226`) and `app/tests/page_contract.rs:1268–1484`. Extend the actual Rust decision functions shared by tests and the browser. The browser coordinator itself is wasm-only. A source-string assertion can protect a binding but cannot exercise event order.

## Grab the point the pointer touched

### A drag with a calculable result

Assume the selected point lies on the [base plane](../camera.md#base-plane-navigation). Relief can be missing or stale, so following a lifted face would ask a different question. Let `p` and `q` be the drag endpoints in centred render pixels with y up. Let `F` invert the observer to local base-plane pixels, and `D` turn those pixels into the camera's four-coordinate offset at the current orientation, exponent and grid. The point grabbed is `C + D(F(p))`. To place it under q, choose

```text
C′ = C + D(F(p)) − D(F(q))
```

The original page sends a difference, losing the starting position. The controller effectively uses `D(F(0)) − D(F(q − p))` as its centre change (`main.ts.j2:401–455`, `app/src/lib.rs:599–617`, `app/src/state.rs:675–691`). With an affine inverse these agree in real arithmetic. With a perspective denominator the inverse displacement depends on location. Better arithmetic cannot recover the missing argument.

Take a face-on plane aligned to the first two axes before observer yaw, width 960, height 540, zero translation, pitch and lift, both distances 8, yaw with cosine 4/5 and sine 3/5. Along y = 0 the ideal forward screen coordinate is `u = (4/5)x / (1 + x/3200)`, hence `F(u) = u / (4/5 − u/3200)` from `crates/ember-camera/src/projection.rs:280–355`. Drag from +160 to +320. For the last column, add the amount subtracted from the centre to `F(160)` and apply the forward map. These predictions are in render pixels and require no orbit evaluation.

|Calculation|Positive amount subtracted from the horizontal centre in local pixels|Screen x of the grabbed point after the drag|
|---|---:|---:|
|Endpoint difference, with or without a stop at +240|5120/21|320.000|
|Base rule, one step of 160|640/3|301.176|
|Base rule, two steps of 80|6400/31|296.882|

Native controller tests confirmed both predictions for the original rule and the neutral control. Use the aligned axes for the scalar test and repeat through the actual facing controls (`math/src/types.rs:286–313`, `app/src/camera.rs:24–45,228–258`). Check the initial axis orientation and use the actual angle encoding for the latter. The existing tilted test compares a zoom with the position *after* the pan. It never asks whether the pan reached the pointer (`app/src/state.rs:2708–2738`).

### Change the pan path

1. In `main.ts.j2:22–23,91,337–346,397–455`, keep the captured pointer id, Shift choice, starting canvas rectangle, start and last accepted position in **canvas-relative CSS pixels**. Ignore other pointers while captured. Preserve the four CSS pixel threshold on the larger absolute displacement from the start. Below threshold leave the previous endpoint at pointer-down. The first accepted pan therefore includes the small initial motion. For a plain gesture process a distinct final pointer-up position too, even if it is the first event across threshold. A short click still only sets the target. Keep Shift-drag for box selection and leave the wheel unbound.
2. Send the previous accepted point, new point, rectangle width and height in one call, `app_pan_between(x0, y0, x1, y1, width, height)`. Add it after `app_pan_px` in `app/src/lib.rs:576–617,1042–1048` and to the wasm export selection in `lab.ts.j2:44–59`. Keep the old delta entry for callers explicitly asking for a displacement measured from screen centre. Delegate to the same controller operation with centred endpoints `(0,0)` and `(dx,−dy)` after its existing grid conversion. This preserves the order of the two fixed camera operations in `app/src/state.rs:675–690`. A delta-only call cannot encode where a finger touched.
3. Use `anchor_px_up` twice at the Rust boundary with the same full render grid (`app/src/state.rs:179–223`). This centres the canvas, scales x and y independently and flips y once. Do not feed CSS pixels, a Preview extent or an additional sign flip into the observer. In `ViewerController` build one screen and observer for both endpoints. Share the existing inversion with click and box selection (`app/src/state.rs:1547–1560`, `crates/ember-camera/src/projection.rs:156–173,271–278,449–477`). Refuse either missing intersection before editing.
4. On a private copy of `ExactView`, call the existing camera `pan` with `F(q)`, then with `−F(p)`. Each call subtracts the fixed offset, so together they implement the equation above (`crates/ember-camera/src/navigation.rs:53–67,236–250,265–290`). Keep the endpoints separate through fixed conversion. Subtracting them in binary64 first introduces an additional rounding at each event. For the new call, only the diagnostic `NavigationEdit::Pan.centre_delta_px` needs the local difference `F(p) − F(q)` (`app/src/state.rs:307–319`). Preserve the delta entry's existing readout. Neither readout drives the next edit.
5. Skip unchanged endpoints on the page. Publish a successful candidate once through `stage_camera_view`, then record the requested change and `CENTRE_THRESHOLD` reason as today (`app/src/state.rs:675–691,1621–1642,1664–1715`). Preserve the stored crosshair, exponent, orientation and latest accepted reference. Use the existing owner to stage the exact centre and recompute the displacement against that reference. A reference acceptance between moves can change the displacement without changing the grabbed point. A failed inverse, arithmetic overflow or rejected publication leaves the last accepted camera and target intact.
6. Advance the page's last endpoint immediately after the wasm edit succeeds, before the separate frame request and facts refresh. End the gesture on an edit refusal and show the cause below the live picture identity. Keep it across refreshes until another refusal replaces it or a view, target, control or row edit succeeds. A stopped loop takes precedence. At the horizon, explain where to start the next drag. On pointer cancellation, lost capture, a changed canvas rectangle or a concurrent view-changing control or row load, finish at the last accepted edit and clear the rubber band. Do not turn cancellation into a click. A new gesture takes a new baseline. These choices avoid combining two different projection maps or replaying an already applied step after a page error.

With fixed camera axes, screen, exponent and observer, the offset for the end of one segment is reproduced for the start of the next. The fixed products round symmetrically and the intermediate offset cancels under checked addition (`crates/ember-camera/src/fixed.rs:103–148,337–366`). This gives a strong test of event subdivision for successful edits.

An alternative is to retain the whole starting camera and reconstruct each move from pointer-down. The endpoint method reuses the page's existing gesture state and the controller's current reference without an extra camera lifetime. If either checked intermediate centre overflows, refuse that edit. Investigate combining the two checked offsets inside the shared camera only if real supported inputs lose valid moves this way.

### Minimum tests for dragging

These four checks must pass before judging the moving picture.

1. In the yaw example the grabbed point ends at (+320, 0) within 10⁻⁶ render pixel. Use the analytical forward map to check the result independently.
2. For the same endpoints, one step and subdivisions at +240 or at several uneven positions give identical exact centre words. Reversing the path restores the starting words.
3. Run the existing `app_pan_px` tests unmodified. At `p = (0,0)` the delegated calculation still applies `pan(F(q))` then `pan(−F(p))`, preserving the old centre bit for bit.
4. In the emitted page test, at a fixed y, press at x = 10, move to 12 then 15, and release at 18 in canvas CSS pixels. Expect no call at 12 and exactly the segments 10 → 15 and 15 → 18. Repeat with release at 15 as the first event across threshold. Expect just 10 → 15 and no click.

### Measurements of selection, placement and arithmetic

Extend the click, drag, box and publication tests in `app/src/state.rs:2388–2447,2549–2606,2657–2740,2771–2862`. Start with a flat control and the yaw case above. Then use the translated, rotated observer at lines 2710–2716. Use 960×540 with both an equal CSS extent and a fractional rectangle such as 507.5×285.46875, with a nonzero page origin. Include a near-parallel refusal. Sample exponents 0, 14, 54.5 and 120, with a deep → shallow → deep return. Exercise both precision policies with the same camera inputs.

|Check|Discriminating result|
|---|---|
|Pick a floor point away from centre. Drag horizontally, diagonally and from a second start with the same displacement. Use one step, two, many uneven steps and the reverse sequence.|Compare exact centre words after each complete path with identical endpoints. Expect identical final words for accepted subdivisions and restoration on pure reversal. Use the camera click calculation at `F(p)` before the drag and at the new endpoint after **each** step. Compare all four coordinates word for word (`crates/ember-camera/src/navigation.rs:252–263`). The two starting positions need not give the same centre change.|
|Place a separate crosshair, cross the threshold slowly, release with a last displacement, cancel, resize, reject a ray and interleave a reference acceptance.|Check the target's stored words, projected location, requested revision, pending navigation and reason. No lost initial or final segment, no partial edit on refusal and no obsolete reference restored. Allow different counts of intermediate generations.|
|Track the same point through the requested camera, first present, any hold and the settled scene.|Use an independently projected floor landmark and the matched presentation and copy. Report signed horizontal and vertical residuals and maximum distance in render pixels. A hold accounts for delay. Compare a moving lifted face separately so that a lattice change does not masquerade as an input error.|

Use the analytical example to catch a shared forward/inverse error. For ordinary well-conditioned camera fixtures, start with the existing tilted click check of 10⁻⁹ px and the [fixed projection readout bound](../camera.md#reversibility) of about 4.77 × 10⁻⁷ px for their respective operations. None of these is a browser-wide targeting guarantee. Compare the stored point at high zoom in fixed coordinates or local displacement, since subtracting two absolute binary64 readouts can erase the entire motion.

### Does a box depend on which diagonal was dragged?

Today Shift-drag inverts two corners and fits their axis-aligned local bounding box (`app/src/lib.rs:668–705`, `app/src/state.rs:267–271,781–805`, `crates/ember-camera/src/navigation.rs:197–233`). Test the same screen rectangle from all four starts, hence both diagonals and both directions, with and without intermediate moves. Include the neutral half-grid box, a wide off-centre box and a translated oblique view. Test just below and at four CSS pixels on each side, singular edges and the zoom limits.

For the diagonal comparison, use a 100×100 square on a 960×540 grid with 30° of roll and otherwise face-on geometry. The diagonals exchange the two local spans, 50(√3 + 1) and 50(√3 − 1) pixels. The rectangular viewport can then give different fits. At exactly 45° in ideal arithmetic, one diagonal has zero local width and the other zero local height. Both give `EmptySelection`. Use that case to investigate refusal and rounding near zero.

Independently intersect **all four** screen corners with the old floor and project those fixed points through the resulting view. Record refusal, chosen target, quantized exponent, signed edge margins, midpoint displacement and whether the next deeper quantum would crop. Check the homogeneous denominator across the rectangle before interpreting corners as a bounded selection. An intersection through a pole is a refusal case.

Compare the existing fit with a four-corner local envelope and a fit tested in the final projected viewport. The local envelope alone does not establish screen containment under perspective. The shared camera's one-quantum slack applies to its axis-aligned fit ([coordinate and scale law](../camera.md#coordinate-and-scale-law), [reversibility](../camera.md#reversibility)). If the diagonals disagree or the result crops, the next choice is how to reconcile centring the picked midpoint with containing all four points. Prefer containment in this comparison because a visitor can select a feature right at the edge of the box and lose it to cropping. Measure the centring cost before choosing the fit.

### Where would earlier exact arithmetic help?

Hold the endpoint geometry fixed. Compare today's CSS and two-stage binary64 inverse followed by fixed selection with a candidate that decodes the supplied pointer and rectangle values to exact ratios at entry and carries high precision through selection. The browser has already quantized its input. Use the same input bits and stored turns for both. Independently compose the rotations and intersect a ray with the floor at increasing precision until local coordinates, accepted side of the pole and exponent decision converge. Avoid using the production homography and its inverse as each other's oracle.

Separate input quantization, inverse error, fixed storage and forward readout. Report disagreement near refusals, ties, cumulative return error and per-edit CPU distributions, including the displacement publication at maximum width. Keep the existing best-of-five release checks (`app/src/state.rs:2450–2531`) separate from the new endpoint timings. The [navigation inventory](../julibrot/navigation-calculations.md) remains the place to compare the cost and error of narrowing at different stages. This correction works with either boundary.

## Implementation and evidence

1. Reproduce the offscreen clear, direct copy after promotion and analytical drag before changing the affected production paths. Use the test seam for the reversed promotion control. Keep identity placement and neutral drag as controls. Record any branch the fixtures cannot reach.
2. Carry sampling facts to the retained frame and actual warp to the ledger. Test the app's presentation decision and both capture routes, then correct the affected attribution paths. Update the status, settlement and driver consumers together with their Rust descriptions.
3. Add the endpoint call and switch the control page to it. Run the independent camera tests and the gesture tests before comparing pixels. Keep the box cases as measurements pending a fit decision.
4. Treat box fitting, earlier exact arithmetic, browser journeys and the relief comparison as measurements separate from the two minimum test sets. Run the relief comparison once presentation attribution is available. A mismatch between camera and requested endpoint belongs to selection. Correct selection followed by a displaced moving picture belongs to placement. Correct pixels paired with a different source belong to attribution.

### Wire, fixtures and version consequences

Extend the Rust serializers at `app/src/facts.rs:59–94,306–375,439–489` and `app/src/lib.rs:210–290,535–558` with the matching descriptions in `boundary/src/facts.rs:51–75,108–122,249–252,492,550–558`. Reuse `PresentationLedgerEntryWire` for the optional captured entry in `FrameCaptureWire`. Keep the old fields and their types, with unavailable new readings explicitly nullable. Register any nested descriptions with the existing `boundary_descriptions`. Compare real JSON and described values for populated, held, clear and missing samples in the serializer tests (`app/src/facts.rs:586–757,814–839`).

Give each new wide integer the explicit precision bound used for scene ids or elapsed times at lines 56–64 and 132–140. Keep the capture's age at presentation immutable. Classify live stale age as a wall duration in the browser fixture. Keep the page's view of the latest entry cheap by borrowing the ledger and formatting only the needed fields for status.

Regenerate declarations via the current templates and wasm-bindgen exports (`crates/ember-webgen/src/lib.rs:798–848,2102–2105`). Adding `app_pan_between` and the capture fields changes the exported module and wire ABI even though saved rows and worker message layouts stay the same. Advance `JULIBROT_ABI_VERSION` from 3 to 4 (`worker/src/wire.rs:6–7`). The app export and message header already use that constant (`app/src/lib.rs:295,478–479`, `worker/src/wire.rs:112,131`). Update the descriptions of the current messages and header at `worker/src/wire.rs:41,107` with the version change.

Advance the control page and driver’s expected ABI alongside the two template `ABI` constants (`lab.ts.j2:18`, `worker.ts.j2:15`), update the test name and version assertions in `app/tests/page_contract.rs:272–300` and set `stable_facts.abi_version` to 4 in `whole-grid-v1.json:111–112`. Keep the separate loader query at `?v=1`. Exercise a mixed pair through the existing `VersionSkew` checks before startup and orbit transfer (`lab.ts.j2:124–136`, `worker.ts.j2:42–59`). The page and driver also compare the imported lab module’s ABI with their own before calling `openLab`. An older lab module can pass both existing checks if its wasm and worker are equally old.

Extend the emitted page test at `deploy/tests/fixtures/julibrot-main-boot.mts.j2:23–30,86–138` to deliver turns showing different completed and presented ids, and pointer events through capture, cancellation and release. Check the wasm arguments and rendered status. Run the typed suite (`deploy/tests/test-typescript.sh:1662–1664`) and update affected binding assertions in `app/tests/page_contract.rs:626–732,1268–1484`. Exercise the generated module in the assembled site as well.

Both native whole-grid fixtures will change. Their `Debug` strings include the receipt and all ledger fields in `PresentFacts` (`present/src/gpu/device/tests.rs:797–821,847–886,906,929`). `stable_present_facts` clears only submission times. In `capture_native_palette_on` at lines 567–584, pass the synthetic warp wait time `now_ms + 1.0` to `record_presented_observation` after conversion to microseconds. Both fixtures use refresh 101, giving a fixed 102,000 µs with no stale interval for these fresh placements. This keeps wall-clock readings out of the snapshots while retaining the time fields for comparison.

Regenerate both strings with the ignored printers `print_native_whole_grid_capture_fixture` and `print_non_uniform_native_whole_grid_capture_fixture` at lines 888–898 and 917–927. Review each changed field and rerun both fixture comparisons. Expect the same RGBA runs and digests.

The browser oracle separates the load-dependent presentation ledger from stable facts (`whole-grid-oracle.html:32–98,170–183,252–296`). Keep varying presentation ids and observation times in that report. Check the captured entry directly against the expected settled scene, role, level, palette and cap. The stable record also includes `presentation_current` because a settled main picture in this case has to match the request. Stale age is clock-dependent. Keep the lossless pixel baseline and byte comparison.

For implementation, [versioning](../versioning.md#series-and-crates) and [branching](../branching.md) give one patch advance per affected series per merge. The seven dedicated manifests at this base each declare 1.4.0 at line 4, and `web/games.json:467–478` lists it in `v1`. On that unchanged baseline a single implementation merge would give Julibrot 1.4.1. Advance all seven manifests, their lock entries and the live catalog version together, keeping the slot.

The declaration and template inputs have three test registrations in `crates/ember-webgen/tests` at this base. Refresh `golden/ts__ember-julibrot-app.d.ts.golden` from the generated declaration with source id `golden`. Check the template hash and the precise integer field list in `generation.rs` against the generated manifest.

The page and driver read the entry through the existing `PageFactsWire` and `FrameCaptureWire` imports. The shared generator embeds all four Julibrot scripts and the emitted-page test with `include_str!` (`crates/ember-webgen/src/lib.rs:49–54`). Changing those templates changes the generator even when the import lists stay the same. Its crate inherits the workspace version, so advance Ember once from 1.2.0 to 1.2.1 at this base and update the inherited lock entries (`crates/ember-webgen/Cargo.toml:4`, `Cargo.toml:64–71`).

Use the then-current versions for separate changes. Record user-visible behavior, evidence, limitations and authored source ids in [Pending](../../CHANGELOG.md). A patch needs no release tag.

### Staged browser check

The first check on 2027-01-01 used a build of `d0f2e56bdba0cf0e98e5369892d1f8d6dc36c87f` in Chromium 156 using WebGL2. The viewport was 1024×768 CSS pixels at device pixel ratio 1.67. The 960×540 canvas occupied 506.84×285.09 CSS pixels. Animation callbacks were starved, so the control page used an additional timer fallback installed after load. The oracle and driver ran unmodified.

The whole-grid oracle passed against `whole-grid-v1.json` using offscreen shade replay. Driver row 0 settled at Final, 960×540, cap 512. The captured presentation and settled tail agreed on scene 2, level Final, revision 0 and palette 0. The completed id was 2. The colour census counted 369,880 exterior and 148,520 other pixels, with zero sky or clear.

With yaw 0.5 and pitch −0.7, a mouse drag from (337.32, 142.85) to (422.32, 142.85) left the crosshair at (422.428, 142.749) in canvas CSS coordinates. It began about 0.16 CSS pixel from the grab and ended about 0.15 from the pointer. Reversing restored the centre (`target_plane`) to zero. Splitting at x = 379.32 gave the same displayed centre digits as one drag, `[0,0,-0.921908455074055,-0.37205651231227477]`, and the same crosshair. The drag continued to a release 46 CSS pixels outside. A press outside followed by release inside had no effect. After a synthetic mouse cancellation, further movement had no effect.

Across three replacements the displayed scene stayed named while the update was pending, then the replacement appeared as ready before it became the displayed scene. At pitch −1.35 a floor-to-sky drag preserved earlier moves and refused the invalid step. The status explained the refusal for only about 2 ms before a refresh replaced it. This observation motivated keeping the explanation beside the changing picture identity.

A second check on 2027-01-01 used a build of `86fde1691a62a6c7dbefaa73448e8979732677ea` in the same browser with the same timer fallback. At yaw 0.5 and pitch −1.35 a real floor-to-sky drag left “Drag stopped at the horizon. Start a new drag on the ground.” below the picture identification. It stayed visible through “update pending”, “4 ready” and replacement by scene 4. It was still there five seconds later. A short drag on the ground cleared it.

The two measured revisions of this series predate integration. Published history contains neither revision. Both match the Julibrot Rust source, worker, loader, driver and oracle at `008ec204`. In the first build `web/labs/julibrot/main.ts.j2` lacked the separate refusal line, the distinction between edits and actions and the stopped-loop priority on a failed turn. Its `style.css` lacked the overlay's line breaks and pointer pass-through. The second build had those changes. Its only remaining difference in the running lab was that `tryEdit` also treated non-string exceptions as refusals. At `008ec204` those reach the failure path. The corresponding tests differ in `deploy/tests/fixtures/julibrot-main-boot.mts.j2` and the template hash in `crates/ember-webgen/tests/generation.rs`. The roughly 2 ms lifetime belongs to the first build alone. The second exercised the same string-refusal path as `008ec204`.

The emitted-page test covers a thrown error, copying, a palette edit and a refused click. Those paths still need browser checks. No unmoved hold occurred, so its marker went unseen. Real touch cancellation, other browsers, device loss, a hidden tab, timing, direct surface copy and an exactly edge-on view remain untested here. One offscreen copy does not establish compositor output.

### What only a browser can establish

Use the [assembled page](../setup.md) and repeat on the published build when available. Record build, browser, adapter, canvas and CSS extents, device pixel ratio, visibility, refresh interval, clock quantum and copy route. Exercise the existing [WebGL2 path](../webgl2-design.md) and [device floor](../minimum-requirements.md) (`app/src/runtime.rs:80–112,175–184,442–487`). Record unavailable routes and check the missing-floor refusal. A native render target cannot prove direct surface access, browser copy parity or the timing of a browser paint.

Start at 960×540 in the foreground. Replay the same centred and off-centre edits in automatic and manual operation, through fast and deterministic work, a palette change, a slice change, a change of cap, the zoom-14 case, a deep reference replacement and rapid reversals. Observe first the retained response, then Update or automatic refinement and a quiet interval. Include a hidden-tab interruption, resumption and a device-loss refusal.

Inspect the visible canvas, reticle and status together at selected steps. Match the bytes of equivalent settled presentations through both routes where available. On a continuous run distinguish an identical repeat, a hold, a clear, newly placed ground and increased detail. Keep capture runs separate from timing runs because copying adds work.

Use one window clock for input, the first useful surface return, intervals between useful presents, stale duration, first newly covered area and settle. Count skipped or discarded work, refusals and memory peaks at matched delivered sizes. Report warm-up separately and show sample count, median, p95 and worst stalls alongside the observed refresh interval. Correlate the input with its request revision and first matching warp. Report superseded edits separately.

Count the first fresh covered pixel only where a comparison of sample statuses establishes it. Otherwise mark that interval unavailable. Record a compositor observation separately where available. The [app timing ledger](../julibrot/app.md) records callback observations, and the fallback timer can drive turns without visible paints (`app/src/timing.rs:115–179`, `lab.ts.j2:329–359`).

Profile `renderFacts` separately with the panel open and closed because `main.ts.j2:263–274,316–346,435` rebuilds its DOM on input as well as turns. Compare equal journeys before and after extending the ledger. These measurements would inform the open speed and robustness thresholds.

At 1024 CSS pixels the stylesheet specifies three stage columns, a scrolling lower panel and a hidden bar note. At 900 or below it switches to one column. The gesture note disappears at 1200 or below (`style.css:8–28,42–54,68–70,90–102`, `index.html:40–43,66`). Verify at both sides of those breakpoints that the picture and controls remain reachable, status does not obscure the target or swallow a gesture, the rubber band aligns with the canvas and a visitor can discover the gestures. A page-text inventory cannot establish the layout.

## Next experiment · covered relief zoom

Replay the 960×540 relief fixture at height 3.565, zoom increments +0.1 and +0.5 and the off-centre 300×200 selection. For +0.1 the pinned native comparison has 438 holes and 36,862 strict disagreements without the stretch guard, versus 30,691 and 18,256 with it (`present/tests/steep_frame.rs:1453–1462,1533–1558,1601–1606,1641–1684`). Production leaves the guard off. The planner's 8% exposure ceiling is an admission estimate (`present/src/gpu/device/redraw.rs:8–14`, `present/src/planner.rs:19–32`).

Compare redraw with and without rejection and a bounded, labelled hold against newly sampled destination records. Repeat under slow and rapid motion. Match the warp, source, pose, layers, delivered lattices, cap, precision and capture route. Count false surfaces, holes over fresh ground, largest connected hole, sky and resolution-only differences separately. Use value statuses or calibrated pixels, since a colour bucket alone cannot establish geometry. Pair those counts with stale time and time to correction. A fresh grid supplies a placement reference at its sampling density, without proving mathematical membership.

If one view meets the eventual placement, coverage and latency budgets together, keep that simpler path as a completion candidate. If the limiting cost is waiting for new samples, profile scheduling first. If unseen surfaces defeat an otherwise timely single source, try one depth-bearing view with matched visible values and reconstruction, then measure the extra coverage from a second pose under the same budgets. The [retained-view study](../julibrot/tiled-reprojection.md) owns that design. Regional scheduling and eviction would need evidence that whole views exhaust time or storage. The 2D completion boundary stays open.

## Later choices

- Optimize the slowest measured stage after comparing equivalent delivered pictures. A faster callback can still leave the pointer looking at an old frame.
- Establish converged deep samples, including the missed zoom-14 case at pixel (696, 0) and cap 512 (`kernels/src/conformance.rs:286–347`) in the [precision ledger](../julibrot/precision-ledger.md), before choosing a cancellation detector.
- Compare interrupted automatic deterministic replacement with explicit deterministic and fast-only settlement once each replacement can be identified (`app/src/frame/schedule.rs:54–252`).
- Defer an interface redesign until projection evidence and a walkthrough of real gestures can guide it. Keep sliders continuous and presets as editable rows.
- Defer volume and support questions because selecting and placing a sampled plane does not establish a bound for a higher-dimensional model.
