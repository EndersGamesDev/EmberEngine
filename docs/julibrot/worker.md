# Reference worker and viewer state

The main thread owns the view. A producer can spend time on one expensive orbit while edits replace its next request. The transport carries a centre and returns rounded orbit words. It has no authority to choose the image to show. Unless marked otherwise, source locations below are in `crates/labs/julibrot/worker/src/` at `3afa557f17b355630ccab5472b0253421c6c29d7`.

## Which result belongs to a view?

`ViewerOwner` stores staged HOT controls and MAIN resource state in cells alongside a published snapshot. Both drains publish **both** staged records under one checked epoch, even without an edit. Exhaustion freezes publication and sets a flag. The drain names describe when the caller observes the state. They do not identify separate clocks or independent partial swaps (`owner.rs:15–80,206–238,627–646,754–798`).

The [application](app.md) can supply an externally selected camera snapshot. The requested generation, centre revision, applied MAIN generation, reference generation, snapshot epoch and pool epoch are distinct. Generations identify work, the revision identifies a centre, the snapshot identifies an observation and the pool epoch identifies transferable storage. Generation and revision refusal must leave the previous selection usable. See `owner.rs:239–349,512–546,942–1076` and `endpoint.rs:283–358,370–428,595–601`. The [presentation record](present.md#retention-and-delivery) keeps the orbit generation used for sampling separate from the revision of the view submitted for display. A newer acceptance cannot relabel a retained grid.

* A shallow submission can publish without an orbit. Reusing an accepted deep lease can advance the view without installing a replacement. Both paths check the in-flight and requested generation and staged revision (`owner.rs:647–714,1194–1269`).
* A new orbit carries a handle into the app's resource registry. The owner rejects stale generations before installation. A corrected reference can lie away from the view centre. Conflating reference shift with view displacement would make a redraw jump. See `owner.rs:717–751`, `registry.rs:15–71` and [the conversion inventory](navigation-calculations.md#publication-and-presentation).
* The older quarter-width or two-octave movement triggers belong to a different question from whether a lease is adequate. The [browser checks](app.md) include actual delivered precision and length. A short escaped orbit and one that ran to the cap can have different usefulness even when the centre stays fixed.

## Storage and return

The module and wire ABI is 4. The new pan export and presentation fields advanced the shared number. The worker header carries 4 in the existing version field (`008ec204`, `wire.rs:7`). Its layout and payloads are unchanged from 3. The page and driver check the imported lab version, the lab checks main wasm and the module worker checks its wasm and the version probe (`web/labs/julibrot/` at `008ec204`, `main.ts.j2:744–746`, `drive.ts.j2:146–148`, `lab.ts.j2:131–133`, `worker.ts.j2:42–59`).

The browser input adapter reads the module URL and supplies the performance clock. A provided worker can replace direct spawning (`browser_owner.rs:24–45,70–101,399–411`). A same-thread transport gives a reproducible ownership comparison without a browser task queue. The two ports share the owner core, with separate fixed traces for genuine differences in handoff, clock and shutdown. A native trace cannot establish browser detachment or the absence of engine copies (`browser_owner.rs:70–124,249–309,391–398`, `browser.rs:646–737`, `channel.rs:206–270,1251–1304,1414–1481`).

Two request slots travel to the producer and back as OrbitRequest and RequestReturn. Two orbit slots travel to the consumer as OrbitResponse or OrbitCancelled and back as CreditApplied or CreditStale. ChannelError, Shutdown and ShutdownAck complete the message set. Main can replace the one unstarted request, never coalesce a return. A two-slot FIFO refuses overflow. The consumer must return each lease once, including stale, cancelled and failed installations. The `Drop` implementation uses a debug-only assertion to detect a missing return. Retaining a slot across refreshes can starve the next generation (`wire.rs:41–63`, `endpoint.rs:27–74,224–267,283–428,792–919`, `channel.rs:787–922`).

|Version 4 region|Meaning and source|
|---|---|
|32-byte little-endian header|JBL1, version, generation, kind, length, precision bits, compute µs, credit µs. The kind determines the meaning of length. Validation checks the message against its immutable 16-byte JBLT pool trailer and capacity (`008ec204`, `wire.rs:7–39,87–178,387–432,677–731`).|
|Request|Depth, reason and pass bits, centre revision, limb count, four 16-byte sign/exponent/range descriptors, mode, then limbs from byte 116. Ranges partition the limbs in order. Zero has no limbs, sign or exponent. Nonzero values need a nonzero high limb. The decoder rejects unknown policies and malformed partitions (`codec.rs:16–97,144–184,470–582`).|
|Response|Each record carries two binary32 words in orbit order. Only the declared prefix is data. A fixed 16-byte fact block precedes the trailer. Deferred uses an unavailable error sentinel and zero escalations. Stable admits at most two ulps in consumed words. Reserved bits and status are checked (`wire.rs:193–300,563–641,830–866`). This is [reference evidence](precision-ledger.md), separate from pixel accuracy.|
|Error|A 16-byte record preserves the typed failure and context. Timing, malformed input, missing buffers and arithmetic refusal need different recovery (`wire.rs:179–192,302–337`, `error.rs:8–86`, `compute.rs:228–280`).|

Capacity for cap M is max(644, 64 + 8M) bytes per slot. The floor accommodates a 628-byte request and trailer even at M = 64. At M = 4,096 the four buffers cost 131,328 bytes excluding semantic storage, each module's linear memory and browser overhead. The browser validates and bulk copies only the request prefix. It writes the response one record and ultimately one byte at a time through the typed array. Returning credit can leave unread capacity dirty. Poisoned tails must have no observable effect (`browser.rs:308–426,981–988`, `endpoint.rs:1871–1905`, `wire.rs:732–745,830–866`).

A smaller cap can use the existing pool. Browser growth can replace an idle pre-handshake pool or coalesce increases behind one drain. Normal completion needs acknowledgment and all four slots home. On observing 4,000,000 µs elapsed without reconciliation the owner restarts for growth or finishes closing and reports BufferStarved. Progress requires calls into the owner. Same-thread growth can reclaim an idle pool directly (`channel.rs:31–36`, `endpoint.rs:294–308,607–705,756–813,1578–1795`).

## Admission and cancellation

The owner charges actual work, including discarded work. The producer uses a projected balance so admission never has to block the edit path. The bucket holds one second of its 250,000 µs/s refill. Overfeed is the portion beyond available credit. Each side uses elapsed time on its own clock. A regression is a timing failure (`credit.rs:29–68,107–188,227–240,300–313`, `endpoint.rs:895–919`).

One unpriced start after initialization or resize waits for its first return before further starts. A larger nonzero observation replaces estimate E immediately. A smaller one closes half the gap, rounding down. Zero leaves E unchanged. With no usable price the producer reports TimingUnavailable. Price P = min(E, 250,000) keeps expensive requests reachable. The delay for insufficient balance C is ceil((P − C) × 1,000,000 / 250,000) µs before reconsideration, at most one second for that calculation. Multiple waits and browser timer latency can exceed that (`credit.rs:110–234`, `browser.rs:762–834`).

A poll advances at most 64 records, observing a 2,000 µs target every eight. A pending poll yields a browser task. A newer generation observed on resumption cancels the old computation without publishing a prefix. A single expensive arithmetic step cannot be pre-empted. Measured work includes centre decoding and builder setup, active chunks and, on browser success, response writing. Timer waits, transfer, upload and drawing need separate clocks (`compute.rs:12–18,115–212`, `browser.rs:835–905,944–978`).

The synthetic over-budget fixture charges 852,293 µs, leaving zero credit and 602,293 µs overfeed. A 1,000,000 µs delay permits another start. A 1,000 µs job leaves 249,000 µs credit and the next delay is 4,000 µs (`channel.rs:1176–1224`). This checks recovery even when a computation exceeds bucket capacity.

## Rejected alternatives

- The page and worker load the same wasm artifact into separate instances. A second artifact would add a URL, a cache identity and another loader failure mode without saving any message bytes (repository paths `web/labs/julibrot/lab.ts.j2:26,129`, `web/labs/julibrot/worker.ts.j2:41`).
- With one slot per pool, delivery would block replacement and upload would block production. The request pair lets main replace the waiting edit during delivery. The orbit pair lets the producer fill one while the consumer uploads and credits the other (`endpoint.rs:27–74,224–267,283–316`, `channel.rs:787–922`).
- A microtask yield alone would keep posted edits waiting. The zero-delay timer yields to the browser task queue so a newer generation can cancel work at the next poll (`browser.rs:853–871,956–978`).
- Exact zoom equality would force another upload even for a tiny change with enough precision. Renewal tests the required bits and full-cap length instead. Zooming out on a renewed lease can still enlarge perturbations and degrade accuracy before the shallow switch. Normalization and glitch detection expose failures they detect, without certifying the remaining samples (`../../app/src/frame/loop.rs:355–363,502–519`, `../../app/src/frame/loop/browser/reference.rs:491–542`, `../../kernels/src/perturb.wgsl:191–289`).
- A maximum that never decays would charge every cheap orbit for one expensive outlier. Halving the excess reaches a repeated lower price in finitely many returns while a cost increase takes effect immediately (`credit.rs:209–225`).

## Historical cost evidence

The native fixture uses centre zero, zoom 100, width 960, median of seven computations and 256 packing repeats. The paired Deterministic Final comparator packs 16 bytes per record. PictureFast Preview packs eight. Production transports eight in either mode. The comparison changes verification work as well as payload. Admission price in these samples equals compute time and the depleted wait is calculated at four times that price (`compute.rs:289–321,384–411,452–553`).

|Evidence and cap|Paired → single, µs|Payload bytes|Mean pack ns|Depleted wait µs|
|---|---:|---:|---:|---:|
|2026-09-03 earlier record `62f0e796cefcecafca0e1d9050e19142c6ca38b3`, 512|1,416 → 324|8,192 → 4,096|19,681 → 6,076|5,664 → 1,296|
|Same, 4,096|6,740 → 2,572|65,536 → 32,768|94,821 → 47,981|26,960 → 10,288|
|2026-09-03 `f93cd1bab9da550af768b5c9c3f3b631946db541`, 512|623 → 313|8,192 → 4,096|12,347 → 6,682|2,492 → 1,252|
|Same, 4,096|5,015 → 2,471|65,536 → 32,768|92,331 → 52,695|20,060 → 9,884|
|2026-09-05 `eb5ce23e956f2f96b557f3ae99a8cf9d0e867eba`, 512|634 → 307|8,192 → 4,096|11,936 → 6,534|2,536 → 1,228|
|Same, 4,096|5,097 → 2,568|65,536 → 32,768|95,386 → 57,471|20,388 → 10,272|

The 2026-09-03 record `f93cd1bab9da550af768b5c9c3f3b631946db541` also compares single-orbit generation with `cee30ec191bd4017b7735306ee42407a886511e3` before batching deadline reads. At 512 and 4,096 it fell from 583 to 313 and 4,664 to 2,471 µs. Eight times the earlier mean of 1.14 µs gives about 9.2 µs between observations on that sample, no worst-case guarantee. Avoiding unused-tail clearing reduced mean pack from 11,886 to 6,682 and 101,494 to 52,695 ns. These are native PF-R1–R3 observations.

On 2026-09-04 (`d9b8d93e4e10bfa8b6e94ab41a9e4937be107870`), 20 million native drains fell from 74,485 to 43,507 µs with the ring (PF-V5). Across 20,000 canonical cap-4,096 copies, reducing 32,832 to 628 bytes reduced native copy time from 15,739 to 590 µs. The 2026-09-05 sample at `eb5ce23e956f2f96b557f3ae99a8cf9d0e867eba` measured 14,290 to 675 µs for copies and 81,690 to 42,863 µs for the 20 million drains. The earlier hashes identify evidence records where executable revisions or acquisition dates were not recorded. Browser prefix copying, allocation and clearing, per-byte stores, cancellation latency and time to the first useful image still need direct measurements. A faster native memcpy cannot price any of them.
