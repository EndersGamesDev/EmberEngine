# Julibrot precision ledger

The question is which errors change the selected slice, a terminal classification, placement or visible colour. Precision mode, refinement level, reference verification and the picture actually presented answer different parts of that question. Source references start at `crates/labs/julibrot/` at `3afa557f17b355630ccab5472b0253421c6c29d7`. Historical dates below identify the evidence records where acquisition dates are unavailable.

## Four kinds of evidence

|Picture or comparison|What it can say|What still needs evidence|
|---|---|---|
|Moving feedback|A moving frame can reuse compatible values, redraw relief or supply a cheap draft. Lower resolution, cap and deferred reference checks can buy response time. A stale hold, exposure, uncertainty or glitch needs its own meaning.|An old slice shown as current, a fabricated position or a cap reported as set membership would give false information even for one refresh.|
|Fast Final|The fast ladder has reached its delivered extent and cap. The orbit may still be Deferred. A better compatible image can bypass the drafts.|This level alone says nothing about a higher-precision comparison, agreement with a deterministic result or static promotion.|
|Deterministic result|An explicit precision policy with reproducible inputs and stronger reference checks where an orbit is used. It is also the intended replacement for a settled fast picture.|A stable reference cannot certify every perturbation after cancellation. GPU rasterization and transcendental results can differ across devices.|
|Independent truth|Direct higher-precision evaluation at the very same selected point can test escape and timing of escape. Compare with increased precision or certified margins and retain unresolved cases.|A finite cap proves only survival through its tested states. A pair of implementations sharing the same rounding error cannot certify each other.|

The app starts in PictureFast even though the enum default is Deterministic (PL-01, `app/src/state.rs:71–81`, `math/src/types.rs:31–72`). Browser submission builds an ordinary request, selecting Preview for PictureFast and Final for Deterministic (PL-03, `app/src/frame/loop/browser/reference.rs:547–565`, `worker/src/codec.rs:287–306`). The [orbit builder](math.md#precision-orbit-production-and-scaling) can verify other passes, but advancing the grid does not itself request a verified orbit. Below the switch the shallow path bypasses orbit work entirely (PL-11, [reference admission](app.md#waiting-for-a-usable-reference)). The accepted reference carries verification, word error and escalation information (`app/src/frame/loop/browser/reference.rs:178–193,619–650`, `app/src/facts.rs:348–353`). See [app](app.md) for what reaches the surface and for the disabled static swap.

For the displayed or captured picture read its [presentation entry](present.md#retention-and-delivery). The main grid and backdrop can have different sampled extents, caps and levels. Each available sample carries its generation, centre revision, zoom, kernel mode and precision policy. The scene cap can exceed the sampled cap. A standalone backdrop can dispatch Final while serving as Preview. A hold retains the original sampling evidence. A clear has none.

For an orbit dispatch the sample records generation, orbit length and the prefix bound given by the smaller of orbit length and sampled cap. Bits, verification, consumed-word error and escalation count require a matching accepted reference. Missing evidence cannot be filled from the latest MAIN or worker reply. These facts identify the inputs to each layer. They cannot certify which layer won at a pixel or bound perturbation error there (`008ec204`, `app/src/frame/loop/browser/submit.rs:31–85`, `boundary/src/facts.rs:110–230`).

## Calculation ledger

These numbers preserve the calculation groups across changes to their implementation.

|Rows|Accuracy decision and reason|Where to inspect|
|---|---|---|
|1–10|CSS conversion, inverse, anchor, pan, scale, basis, centre width, mutation, mirror and reference displacement require separate budgets. Fixed offsets cancel at shared pan endpoints. CSS conversion and both floor intersections remain binary64. An absolute floating mirror loses deep history. The old adaptive edit-width equation `ceil(q+log₂W)+ceil(log₂(4E))` with a 64-bit minimum bounded a sequence of E small roundings at one scale. It cannot protect a return through arbitrary earlier scales (PL-02).|[Navigation](navigation-calculations.md), `math/src/big.rs:6–47`|
|11–15|Depth in digits is explanatory. Floor, requested and delivered precision distinguish approximation from refusal. Scalar encoding validates sign, zero and canonical mantissa, then rounds at the requested width. A width error changes orbit inputs.|[Math](math.md), `math/src/big.rs:294–525,643–711`, [worker](worker.md)|
|16–23|Generations, lengths, acceptance, resource ownership and integer counters require exact treatment. Credit timing affects latency. Reference verification concerns only consumed words. Displacement retains full precision until conversion into local pixels.|[Worker](worker.md), [navigation P1–P3](navigation-calculations.md#publication-and-presentation)|
|24–28|PL-06 separates fast and deterministic draft schedules. Extents, prefix capacities, cap, level order and scale exponent select work and addresses. A changed mantissa is a coordinate error while a changed exponent can double the scale.|[Kernels](kernels.md), `math/src/scale.rs:60–128`|
|29–40|Coordinate reconstruction, escape, smoothing, scaled advance, rescale, rebase, exhaustion and output flags need both a production mirror and an independent margin. Exact class and index are meaningful outside that margin. A count may differ while the result agrees.|[Error propagation](#error-propagation), `kernels/src/conformance.rs:1–213,1140–1193`|
|41–47|Separate sources of placement error include algebraic inversion, fitted homography, uploaded rows and the sampled admission bound (PL-07). Synthetic rotation drift measures repeated composition. View coefficients come from input. Compare the committed placement and effective lattices with the attempted mapping and refusal. Sampling and exposure also depend on actual texture extent.|[Presentation](present.md), `math/src/drift.rs:1–44`, `present/src/planner.rs:134–211`|
|48–52|Palette, height, projection, normals, lighting and surface conversion can amplify small differences. Match the captured presentation, palette and route before comparing final code values and status categories. Equal arithmetic words alone cannot establish equal coverage.|[Palette and placement](#palette-and-placement), `present/src/shader.rs:145–235`|

## Palette and placement

At width W and zoom q, a quarter pixel is `1/(W × 2^q)` plane units. At the edge of a 960-wide grid a single relative scale or basis error of 1/1,920 moves a sample about 0.25 px. Near unit magnitude, half a binary32 ulp is 2⁻²⁴, about 0.234 px at q = 14 and 0.469 px at 15. This motivates switching before deep absolute iteration aliases coordinates. Relative perturbations remain small initially, at most `2√2 × 2^−q` for a centred square with no perspective. An oblique inverse can increase that bound.

For the triangular palette, maximum slope is `6 × mix / period`. One normalized eight-bit code permits a smooth-count change of about 0.05363 iteration for Classic, 0.03565 for Ember and 0.07262 for Ice (`present/src/palette.rs:62–100,135–173`). At fixed lighting the strictest budget moves unclipped record height by at most 0.1426/cap, about 3.48 × 10⁻⁵ at 4,096. This local estimate cannot bound movement near a pole or a change of normal. Lighting ranges from 0.58 to 0.82 (`present/src/shader.rs:225–233`). Compare these local budgets with the actual conformance calculation below.

**Sample conformance.** Shallow requires a well-formed record, exact classification and integer escape index, and smooth-count error ≤10⁻⁴. Deep requires a well-formed record, matching glitch indication and, for Deterministic, matching rebase count. Its smooth tolerance is **max(0.002, propagated smooth error rounded to binary32)**. After these tests, a margin no larger than the squared-norm error yields Boundary. Outside it classification and index must agree (`kernels/src/conformance.rs:6–9,93–197`, `math/src/types.rs:61–65`). The glitch envelope can itself be infinite (`math/src/perturb.rs:475–493`). Observe the integer index separately for a device comparison because the [production record](kernels.md#what-one-record-says) omits it. Fix the comparison samples before seeing GPU results so that device-specific fusion cannot be hidden by choosing different samples after the fact (see the [bailout fixture](math.md#coordinates-and-escape)).

**Should 0.002 also be a ceiling for accepting a deep sample?** The existing comparison allows larger error when the envelope grows. A separate absolute ceiling would leave more samples unresolved and would prevent a loose estimate from licensing visible change. Compare both readings against independent samples, colour and placement, retaining boundary counts.

PL-08 compares terminal class and integer index outside the propagated boundary, escaped RGB within one code per channel, exact alpha and exact categorical colours. At `app/tests/final_conformance.rs:28–39,73–143,151–287,362–525,574–625` the corpus spans 13.999, 14, 40, 80, 100, 256, 512 and the highest accepted deterministic plan (893 < q < 894 at width 960 and cap 4,096), four caps, three planes, two centre classes and five pixels. The deterministic limit includes 16 additional verification digits. The working-only formula permits about q = 946.81 under these inputs (`math/src/scale.rs:131–164`, `app/tests/final_conformance.rs:295–326`). The deep arm builds the two references independently (PL-08A). The shallow arm has one shared calculation. Special records, clear, colour and warp helpers are shared too (PL-08B). Rescale and rebase fixtures are separate. These checks cover sampled CPU behavior at fixed light, with some numerical plans beyond the page range. They cannot establish whole-frame GPU agreement. PL-09 reserves exact word comparisons for reproducibility and diagnosis where meaningful. Neither mode can relax ownership or bounds.

## Error propagation

For PL-04 let R bound the complex residual of a stored reference word pair, D bound perturbation error, C cover the centre offset and η cover local arithmetic and subnormal losses. Expansion of the quadratic about reference Z and delta δ gives

```text
D_next ≤ 2 (|Z| + |δ|) D + D² + 2 R (|δ| + D) + C + η
D_after_rebase ≤ displayed_error + R₀ + rounding_in_rebase
squared_radius_uncertainty ≥ 2 |z| displayed_error + displayed_error²
```

The diagnostic includes half-ulp reconstruction, operation rounding, scaled subnormal floors and a separate radius allowance. It propagates the inherited error through a rebase. Renormalization cannot restore cancelled bits. Compare minimum distance from the bailout with the bound before calling a classification unambiguous (`math/src/perturb.rs:84–234,362–474`). The local `γ(20)` term uses `γ(n)=nu/(1−nu)` for binary32 unit roundoff u. Its conservatism across multiple recurrence steps remains to be tested (PF-R4, PF-R5).

A deliberately pessimistic uniform estimate illustrates the problem. With radius 16, R = √2 × 2⁻²⁰ and η = 32 × 2⁻²³ × 17², iterating `E′ = 32E + E² + R + η` from R gives about 0.00115, 0.0378 and 1.21. The local smooth derivative at radius 16 turns the last into about 0.039 iteration, already above the colour budget. This estimate fails to prove even a four-state result. It supplies no estimate of the fraction of bad pixels.

## Cancellation evidence

The 2026-09-05 native record (`d6df4c444c78c0ebc40598a3ac4ab0d755c8b9b2`, corrected in `a68e98ddfd2779f243d29d262c90bdd9a93e2c89`, baseline `eb5ce23e956f2f96b557f3ae99a8cf9d0e867eba`) separates four experiments. Acquisition times were not recorded. The current comparison sites are `math/src/orbit.rs:619–684`, `kernels/src/conformance.rs:287–355,405–520,635–846,850–967` and `kernels/src/perturb.rs:298–401`.

- PL-05 compared one consumed binary32 word per component with the rounded high-plus-low value. Across 16 fixtures (Mandelbrot and Julia, q = 14, 40, 80, 256, caps 512 and 4,096), 20,464 bounded records gave zero changes in 40,928 coordinates. Terminal Julia escapes were excluded. The earlier 16 changes in 10,000 synthetic values used extreme exponents. This supports the compact transfer on that sample.
- The boundary fixture observed maximum norm error 0.000015258788835 against 0.000045776369689, a ratio of 3.0000002086. Four mixed cases had zero violations and zero boundary witnesses. A multi-step near-escape case with rebases and both rescale directions is still needed.
- The single-step cancellation test at q = 14 on a 960×540 Seahorse Valley grid flagged 38, zero and zero pixels for 10⁻⁴, 10⁻⁶ and 10⁻⁸ respectively with the centre reference (2026-09-04 record `8cade0a3f8fb751231d1e09cea90724c0df3f98e`). With 41 reference records, pixel (696,0) survived cap 512 after 27 rebases while the direct binary64 result escaped at index 250. A corrected reference gave five numeric glitches and zero exhaustion glitches. These are different reference populations.
- The experimental accumulator starts at binary32 epsilon and on rebase multiplies by `|Zᵣ|/|zₙ|` then adds epsilon. Unconditional doubling would trip 10⁻³ in about fourteen ordinary iterations without using local conditioning. In the 518,400-point sweep, thresholds 10⁻⁴, 10⁻³ and 10⁻² flagged 3,871, 471 and 58. The corresponding counts of disagreeing escapes, agreeing escapes and non-escapes were (2,547 / 408 / 916), (347 / 2 / 122) and (23 / 0 / 35).

The corrected Final used a different reference. Its comparison excludes five existing glitches. The last column probes the 41-record centre reference separately (2026-09-04 record `8cade0a3f8fb751231d1e09cea90724c0df3f98e`).

|Candidate `E`|Flags|Agreement with binary64 among comparable flags|Pixel `(696,0)` with 41-record reference|
|------------:|----:|---------------------------------------:|:---------------------------------------|
|`10⁻³`|3,071|926/3,066 = 30.20%|Flags at rebase 25|
|`3·10⁻³`|1,474|552/1,469 = 37.58%|Not flagged|
|`10⁻²`|771|409/766 = 53.39%|Not flagged|
|`3·10⁻²`|513|344/508 = 67.72%|Not flagged|

At 10⁻³, 2,140/3,066 comparable flags disagreed with binary64 (69.80%). So did 57/1,024 systematically sampled unflagged points (5.57%). Disagreement means a change of class, more than one iteration or more than one smooth unit. The reference itself can be inaccurate. These conditional fractions cannot establish sensitivity, specificity or even an upper bound on the kernel's true error.

The next discriminating measurement is a reproducible stratified sample of both populations and the counterexample, evaluated directly with bignum arithmetic starting at 1,024 bits and checking convergence. Only then can reference-precision error tracking, Zhuoran-style rebasing and periodic re-anchoring be compared against the single-step baseline. Another threshold sweep alone has no ground truth.

The native 100,000-round cost comparison with 27 rebases per round recorded 2,115,025 µs baseline and 2,075,724 µs accumulated, a noisy −14.56 ns per rebase. A separate 102.4 million single-step comparison took 3,456,316 µs (33.75 ns per iteration). Both are from the `eb5ce23e956f2f96b557f3ae99a8cf9d0e867eba` evidence above. Browser GPU cost remains unmeasured.

## Work estimates and timing limits

PL-10 separates host work, queue and transfer delay, GPU completion observation and actual presentation. A pair of 2,000 ms readings with two polls cannot isolate GPU work (2026-09-03 record `acb533e16766c03b16e213b1d6aef86441b7c530`, device and executable revision unspecified). For a reproducible upper workload, multiply delivered area by cap and add one logical 16-byte copy per pixel. At an illustrative 10⁹ pixel-iterations/s and 10 GB/s, 960×540 at cap 4,096 costs 2,124.196 ms and at 512 costs 266.250 ms. At full caps the fast Preview costs 0.274 ms versus 2.125 ms for the larger Preview and 33.385 ms for Interactive. The two larger drafts account for 1.633% of the longer ladder’s pixel-iterations at cap 4,096 and 11.72% at 512. At 960×540 with full draft caps, fast Preview replaces 35,251,200 draft iterations with 261,120. Fast Final can still dominate motion. These normalized estimates exclude early escape, credit, dispatch, shade and discarded work. The single-orbit [library probe](math.md#interpolation-and-arithmetic-choice) extrapolates to roughly 6.2–16 ms for two 4,096-step orbits at 100–300 digits under linear scaling. Use the [worker samples](worker.md) for observed costs and the [completion experiment](../julibrot-lab.md#what-fast-and-robust-mean) for browser evidence.
