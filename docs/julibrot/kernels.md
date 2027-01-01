# Escape grids and refinement

A grid answers a sampling request. [Math](math.md) owns the slice, coordinates and reference precision. The [app](app.md) chooses when to run a level. [Presentation](present.md) places and shades records. A successful encode establishes neither GPU completion nor that the view still wants this image. Source locations are in `crates/labs/julibrot/kernels/src/` at `3afa557f17b355630ccab5472b0253421c6c29d7` unless qualified.

## What one record says

A row-major RGBA32F texel at jW + i carries smooth iteration, escaped flag, rebase count and status. Status must be decoded before interpreting the first lane. See `records.rs:19–94,172–188`, `shallow.wgsl:88–137` and `perturb.wgsl:185–289`.

|Status|Interpretation|
|---|---|
|0 Sampled|An escape has flag 1 and smooth value n + 1 − log₂(log₂‖zₙ‖). A cap has flag 0 and value −1. A finite cap says nothing beyond the tested states.|
|1 Glitch|Flag 0. Value −1 means the reference ran out while the pixel was still live. Only this kind gives a lower bound useful in selecting a longer reference. Value −2 means arithmetic failure, including a failed cancellation guard.|
|2 Horizon|Nonpositive projective denominator. No orbit test. The first three lanes are (−1, 0, 0). This differs from a gap in retained coverage.|
|3 MapUncertain|A finite sample can retain the result with a warning. A nonsampleable quotient or nonfinite offset can instead produce (0, 1, 0, 3). Neither result certifies a location.|

## Mapping and escape

The grid uses pixel centres x = i + ½ − W/2 and y = j + ½ − H/2 with +y up. The kernels evaluate the three padded rows of the normalized inverse in binary32, then divide both numerators by the denominator w. The mirror and shaders estimate each row error with eight unit roundoffs times the sum of absolute products. Unresolved denominator sign or squared quotient error above 0.0625 plane pixels squared marks uncertainty. A small colour change cannot justify relaxing a quarter-pixel location budget across an escape boundary (`records.rs:96–153`, `shallow.wgsl:28–71`, `perturb.wgsl:27–69`).

For finite normal arithmetic the bound uses u = 2⁻²⁴, X = W/2 − ½, Y = H/2 − ½ and Sₖ = |mₖ₀|X + |mₖ₁|Y + |mₖ₂| before packing. A scalar dot bound including coefficient rounding is Eₖ = 5u Sₖ/(1 − 5u). For |w| > E₂ and exact quotient oₖ, the intermediate bound is Aₖ = (Eₖ + |oₖ|E₂)/(|w| − E₂). The component error including division is bounded by Aₖ + u(|oₖ| + Aₖ). The per-pixel guard uses a vector test. The component estimate alone does not bound its norm by the same number.

At 960×540 the largest centred coordinates are 479.5 and 269.5. The identity map evaluates exactly, with a conservative component estimate near 0.000315 pixel. On a flat face-on chart with matched aspect and observer yaw α and pitch β, w = 1 − 4(tan α sec β x − tan β y)/(W d₄). The horizon first enters when 4(X|tan α sec β| + Y|tan β|) ≥ W d₄. At d₄ = 8 the pure yaw and pitch crossings are about 75.98° and 82.01°. Earlier estimates of quarter-pixel loss near 75.02° and 81.45° illustrate why uncertainty can precede a geometric horizon. For other orientations use the actual rows.

Below zoom exponent 14 the 144-byte shallow block contains the basis, map, split centre, scale and level parameters. The kernel forms the offset from both basis directions, then adds high + (low + offset). The first complex pair is z₀ and the second c. It tests states 0 through cap − 1 before advancing z ← z² + c. The squared bailout is strictly greater than 256. The CPU mirror keeps the integer escape index for conformance separately from the smooth value (`records.rs:84–94,190–210`, `shallow.rs:11–38,67–137`, `shallow.wgsl:72–137`).

At 14 and above the 112-byte perturbation block carries a scale mantissa and signed exponent plus the usable reference length. A single orbit provides binary32 complex Zᵣ. The kernel represents z = Zᵣ + 2ᵉδ′ and the offset in c as 2ᵉδc′. The same plane can move either or both complex pairs. To avoid forming a tiny absolute pixel scale, the kernel keeps δ′ in range by rescaling both offsets together in powers of 2⁶⁴, compensating the exponent. The WebGL2 implementation constructs factors from bits, handles large signed exponents and refuses normalization failures (`records.rs:248–285`, `perturb.wgsl:78–183,191–227`, [browser floor](../webgl2-design.md)).

1. The kernel refuses an unavailable reference index or nonfinite reconstruction. It tests escape before the cancellation guard |z|² < 10⁻⁶ |Zᵣ|². The guard catches roughly ten bits lost in one subtraction. The kernel tests the cap before the next advance.
2. When |z| < |2ᵉδ′|, the kernel resets r to zero and represents z − Z₀ at the current scale. It normalizes and counts the rebase. It refuses an unrepresentable count or exponent. The cap of 4,096 is well below the 2²⁴ exact count limit.
3. The kernel advances once with δ′ ← 2Zᵣδ′ + 2ᵉ(δ′)² + δc′, advances r and normalizes again. A rebase consumes no extra outer iteration. Index zero is loaded separately before the loop.

See `perturb.wgsl:219–289` and `perturb.rs:298–401`. The defensive ceiling of 67,108,863 shifts of 64 spans the signed 32-bit exponent range (`perturb.rs:23,218,729`). The [precision ledger](precision-ledger.md) owns the single-step threshold sweep, repeated-cancellation counterexample, unresolved truth comparison and Final acceptance corpus. The accumulated-error experiment is test-only. Agreement of CPU mirrors cannot bound GPU error or independently establish escape.

## Rejected alternative

Clearing `current_orbit` and the accepted zoom on shallow acceptance would eliminate one route to stale deep dispatch. The browser keeps the last deep reference so the old view remains available for reprojection while replacement work is pending. A new perturbation dispatch still needs a current lease, including the applied generation and sufficient precision for the requested zoom (`../../app/src/frame/loop/browser/reference.rs:469–483,592–617`, `../../app/src/frame/loop.rs:480–499`, `../../app/src/frame/loop/browser/submit.rs:360–384,427–445`).

## Delivered work

`refinement.rs:8–15,108–204` and `gpu.rs:141–192` choose the first power-of-two extent divisor that satisfies the supplied span and resident-header capacity predicate. Each dimension rounds up separately. A failed 1×1 candidate is a refusal. A pair needs simultaneous capacity. Keep the requested extent, delivered extent, divisor and first resource limit visible.

|Level|Fraction of delivered dimensions, rounded up|Iteration ceiling, also limited by request|
|---|---|---:|
|PictureFast Preview|1/8|32|
|Deterministic Preview|1/4|64|
|Interactive|1/2|256|
|Final|1|4,096|

A plan defines all three levels even when the [schedule](app.md) skips one. Each grid reserves Final capacity once. A level initializes a dense prefix. Three immutable header sets select page bases and valid lengths by dynamic offset. Only successful encoding changes the active dimensions and level. The shallow path stores templates at allocation. The deep path checks policy and usable length and caches up to two sets keyed by resource words. Template reuse still requires live handle, generation and mode validation (`gpu.rs:199–264,354–505,763–786,1199–1271,1325–1346`).

The [heap](../gpu-resource-heap.md) isolates sampled DATA from scratch render targets. For the selected-set path, header resolution is outside the page loop. Metadata packing reuses vectors, and page attachments select existing scratch views. Complete rows and a possible tail copy into DATA. The separate single-page API can still compare headers per call. See `crates/labs/heap/src/executor.rs:526–535,622–640,1076–1128,1155–1173,1206–1297`. Estimates assuming fresh vectors, views and a full header comparison on every page overstate this path.

With page side q, active count N and remainder R = N mod q², the single-output cost is ceil(N/q²) pages, 16N logical bytes copied and floor(N/q²) + [R ≥ q] + [R mod q ≠ 0] copy commands. Each grid reserves 16q² ceil(WH/q²) bytes. Worst-case pixel-iterations are N times the delivered cap. Keep command count, copied bytes, reserved bytes, scratch capacity, encoder submissions and measured wall separate (`refinement.rs:222–298`).

For 960×540 and q = 256 the eight pages reserve 8,388,608 bytes with 94,208 bytes of padding. At full caps the fast Preview, larger Preview, Interactive and Final copy 130,560, 518,400, 2,073,600 and 8,294,400 bytes respectively in 2, 2, 3 and 9 commands. A 512² four-layer RGBA32F scratch array adds 16,777,216 physical bytes independently. These figures are arithmetic. The [timing model](precision-ledger.md#work-estimates-and-timing-limits) explains what they omit.

The [tile study](tiled-reprojection.md) owns the transition from a single value output to paired values and reconstruction. The paired encoders and accounting exist in `gpu.rs:105–139,278–350,513–711,1274–1324`. Two allocated grids alone do not imply a rendered-view cache. A pair requires a shared job, successful publication of both outputs and a lifetime through the consumer's last use.

## What the planning timings isolate

For 10,000 native plans per 960×540 level, the 2026-09-04 record `d9b8d93e4e10bfa8b6e94ab41a9e4937be107870` reports 3,176, 3,782 and 8,033 µs for Preview, Interactive and Final. On 2026-09-05 the `eb5ce23e956f2f96b557f3ae99a8cf9d0e867eba` sample recorded 5,815, 4,538 and 9,786 µs. Both compared against about 3 µs per 10,000 cached pointer selections. The executable revision for the first sample was not recorded. The comparator black-boxes a reference and its allocation counts are literals (`gpu.rs:1728–1748`). PF-V3 needs equivalent dispatch work, measured allocations and browser wall to price caching. Header selection, bind-group stability, device compiler behavior, subnormal handling and safe reuse across completion need separate visible evidence.
