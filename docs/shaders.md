# Repository shader policy

New shader-bearing code renders WGSL at runtime from the Rust items that define the CPU side of the interface. Use `ember-shader` throughout the engine, games and other labs. [Julibrot](julibrot/shaders.md) keeps its own implementation, `ember-julibrot-shader`, and leads the design. The same runtime generation rule applies to both implementations. The [migration inventory](#closed-migration-debt) identifies the remaining exceptions. [Current and retained clients](#current-source-and-retained-versions) have different evidence.

A Rust structure and a handwritten WGSL declaration can each compile while disagreeing about the offset of a field. The first symptom might be a device rejecting a binding, or a plausible picture computed from the wrong bytes. Deriving types, enum discriminants, group and binding numbers, vertex locations and named constants from the items used to upload, decode and construct the pipeline gives the two sides a common source.

Templates may express arithmetic, control flow, entry-point bodies, shader-private stage plumbing and local data inside functions. They must not hand-write a type, enum value, binding number, location or named constant that the CPU stores, uploads, decodes or uses to construct a layout or pipeline. Emit those declarations through context filters from the same Rust items. A second spelling of a CPU-visible fact recreates the risk of silent drift.

Source locations below refer to `3afa557f17b355630ccab5472b0253421c6c29d7` unless another revision is given. They describe the implementation and the scope of its tests. Measurements are identified separately.

## Upstream and mechanism

`crates/labs/julibrot/shader` remains the design upstream. Mechanism changes originate there and are copied into `crates/ember-shader`. The shared crate never becomes a Julibrot dependency and does not diverge without the corresponding upstream change. This lets the lab exercise changes against its own pipelines while the engine stays independent of lab packages. The engine imports the shared implementation and the Julibrot presenter imports the local one (`crates/ember-engine/Cargo.toml:11`, `crates/labs/julibrot/present/Cargo.toml:11`). The [browser validation macro](#browser-validation) departs from this rule.

For new code, runtime context rendering is the sole dynamic shader-generation path. New code must not lower raw WGSL directly. Only the [recorded exceptions](#closed-migration-debt) may continue using other paths.

The pipeline owner registers `WgslType` and `WgslEnum` descriptions, bindings and constants as needed in a `ShaderContext` and renders an embedded `.wgsl.jinja` template for that context. Native tests and the browser execute the same rendering, with validation specific to each target. The same template can serve different runtime inputs without a build script enumerating every combination. Reloading arbitrary WGSL from disk would bypass the connection to Rust. The engine retains the resulting `RenderedShader` values beside its pipelines, with the exact source and stable hash available for diagnosis (`crates/ember-engine/src/shader_templates.rs:60–112`, `crates/ember-engine/src/renderer.rs:523–531,684–685,1081–1090,1318–1328`, `crates/ember-shader/src/runtime.rs:11–16,76–95,324–407,410–450`).

Both crates use strict Minijinja rendering and keep the code-generation features needed for dynamic shaders, including macros, multiple templates, filters and loop controls. The default shader dependencies omit Minijinja's source-context diagnostics to keep debug machinery out of release wasm. Tests or the explicit `template-debug` feature enable them. The shader crates' direct Naga 24 validation runs on native builds. See `Cargo.toml:6–17` in each shader crate, `crates/ember-shader/src/runtime.rs:1091–1178` and `crates/labs/julibrot/shader/src/runtime.rs:1081–1168`.

### What the layout check proves

1. Descriptions of `bytemuck::Pod` structures type-check each listed field and derive field offsets, structure size and alignment from the host type. Signed and unsigned enum values come from the Rust variants. Scalar and vector mappings have compile-time size and alignment checks. A padded three-lane vector occupies 16 bytes with an explicit `@size(16)` member attribute. The four-element `F32Vec4` array mapping covers the engine's point lights. The scene shader reconstructs matrices from columns (`crates/ember-shader/src/type_meta.rs:31–53,91–130,142–169`, `crates/ember-shader/src/enum_meta.rs:39–70`, `crates/ember-shader/src/runtime.rs:1311–1324`, `crates/ember-engine/src/renderer.rs:293–350,2863`, `crates/ember-shader/templates/engine-scene.wgsl.jinja:2–34`).
2. On both targets, declaration filters record emissions for this render. Expansion verifies their markers and exact bytes, removes the markers and records the output ranges. This catches omitted, repeated or altered emissions even when filters run in a different order from their output (`crates/ember-shader/src/runtime.rs:410–426,1192–1265`, `crates/labs/julibrot/shader/src/runtime.rs:400–416,1182–1255`).
3. Native rendering parses and validates the module with Naga. Both crates reject any bound global without a registered `wgsl_binding` emission and any structure directly backing such a binding without registration. They also reject any module-scope `const` without a `wgsl_constant` or `wgsl_enum` emission, even if only the shader uses it. Register such constants or keep shader-local values inside functions (`crates/ember-shader/src/runtime.rs:539–648`, `crates/labs/julibrot/shader/src/runtime.rs:529–638`).
4. The native audit checks the registered declarations against the emission ranges and compares structure members, types, offsets, alignments, spans, enum values, bindings and constants against the parsed module. A missing type is diagnosed by name. Wasm drops the trace after expansion and relies on wgpu for module validation. The native layout comparison therefore needs the real production context (`crates/ember-shader/src/runtime.rs:440–450,480–519,667–815,857–1030`, `crates/ember-shader/src/oracle.rs:50–93`, `crates/labs/julibrot/shader/src/runtime.rs:430–440,470–509,657–805,847–1020`).

**Limits of the audit.** The audit cannot trace vertex-input attribute types, layouts of other unregistered structures or numbers inside function bodies back to Rust. It does not check what each `@location` site uses. A literal can bypass the registered values, and even a valid constant can select the wrong attribute.

The engine's scene template writes vertex-input attribute types by hand while the pipeline states the same facts as vertex formats. For example, the mesh position is `vec3<f32>` in `VsIn` and `wgpu::VertexFormat::Float32x3` in `VERTEX_ATTRIBUTES`. Whether the rule against a second spelling covers these formats remains open (`crates/ember-engine/src/shader_templates.rs:47–58,75–100,118–144`, `crates/ember-engine/src/renderer.rs:2103–2146,2174–2195`, `crates/ember-shader/templates/engine-scene.wgsl.jinja:2–14,36–60`, `crates/ember-shader/src/runtime.rs:539–568`).

## Accepting a port

**Trace the interface to Rust.** Read the template alongside the CPU layouts, uploads, decoders and pipeline descriptors. Check each shared declaration and value for a second handwritten spelling, including the [cases the audit misses](#what-the-layout-check-proves). Verify that the template uses each Rust-derived value in the right place.

**Follow each source through assembly.** Inspect kernel bodies, generated stages, fixtures and the final module handed to wgpu. An empty exception list cannot prove a port complete. The [shared scan](#closed-migration-debt) misses inline bodies without an entry point (`deploy/tests/repository_shader_check.py:323–341`).

**Register the module.** In each shader crate the production files under `templates/` correspond to `EMBEDDED_TEMPLATES` in `src/runtime.rs`. Files ending in `-test.wgsl.jinja` belong outside that registry. Both checks compare tracked files to registered names and require a production validation pair for each module (`deploy/tests/repository_shader_check.py:380–448,469–565`, `deploy/tests/test-shaders.sh:745–810,884–902`).

**Exercise the production renderer.** Each production registry entry has one absolute `::ember_shader::production_template_test!` or `::ember_julibrot_shader::production_template_test!` invocation in the consuming crate's `production_validation` module. The pairing files in `deploy/tests/` are `shader-validation-tests.txt:1–3` and `julibrot-shader-validation-tests.txt:1–2`. The checkers require the derived name `production_template_<render_fn>_renders_and_validates` to occur once in the owning crate's stripped Rust, as the third macro argument. They reject direct `cfg` or `cfg_attr` on the invocation, handwritten replacements, macro redefinitions and rebinding the reserved extern name.

**Confirm validation runs.** Locked Cargo metadata identifies the dependency and the compiled listing confirms the test exists. The checkers run it normally and with a fresh `EMBER_SHADER_VALIDATION_PROBE` value. The latter requires a matching receipt from a deliberately invalid module, so an empty passing test cannot stand in for validation. The shared checker passes `--locked` and sets `CARGO_NET_OFFLINE=true` for these Cargo calls (`deploy/tests/repository_shader_check.py:459–565,650–838`, `deploy/tests/test-shaders.sh:263–335,396–453,517–728`).

**Check the result.** A port may improve the shader. Preserve the CPU-visible behavior with focused tests and check the rendered picture in the served application. For an engine port, combine structural assertions for both modules and native pixel readback for a Rust-authored scene with a browser run of at least one engine game. Julibrot has its own [palette and whole-grid evidence](julibrot/shaders.md). A source hash or byte-for-byte match to the previous WGSL cannot establish correct colors, bindings or readback. The exact byte comparison above concerns only what the filters emitted in this render (`crates/ember-engine/src/shader_templates.rs:118–161`, `crates/ember-engine/src/renderer_gpu_test.rs:496–543`).

### Browser validation

The [device floor](minimum-requirements.md) applies to browser labs as well as games and diagnostics. Target wgpu on WebGL2 with `EXT_color_buffer_float`. In particular, Heap and Layer implement computation with vertex and fragment stages, without a WebGPU compute entry point or storage buffers (`crates/labs/heap/src/dialect.rs:263–298,509–553`, `crates/labs/layer/src/compute.rs:341–383,449–495,1298–1303`). Float filtering, float blending and timestamp queries cannot be assumed. The [browser conformance design](webgl2-design.md) separates translation from actual browser pipeline creation, resource limits, visible output and refusal on an unsupported device. A shader exception grants no backend exception.

|Production test|What the code checks|
|---|---|
|Shared crate|The fourth macro argument is a callback on the normally validated source. The engine supplies a validator with no optional Naga capabilities and translates every entry point to WebGL2 GLSL ES 3.00. The checker recognizes the callback argument, while the implementation determines its coverage (`crates/ember-shader/src/lib.rs:38–81`, `crates/ember-engine/src/shader_templates.rs:168–219`, `deploy/tests/repository_shader_check.py:508–513`).|
|Julibrot|The three-argument macro validates the rendered WGSL. A separate presentation test uses all Naga capabilities and translates named vertex and fragment entries for scene, warp and shade to GLSL ES 3.00. The shader script selects that test. A different test translates the glitch-count entries (`crates/labs/julibrot/shader/src/lib.rs:41–83`, `crates/labs/julibrot/present/src/shader.rs:347–413,466–490`, `deploy/tests/test-shaders.sh:1607–1608`).|

At `3afa557f` the shared macro has a fourth argument with no corresponding upstream change. This contradicts the [rule against divergence](#upstream-and-mechanism).

**Open question.** Should the rule stand or be amended for browser validation?

- Keep the rule and restore the three-argument macro. Move engine translation into a separate test selected by `deploy/tests/test-shaders.sh`, as for Julibrot. The new test would need to keep covering every engine entry point as templates change.
- Keep the rule and introduce the callback upstream, then copy the change into the shared crate. This requires updating both sets of macro invocations and their checkers while retaining translation tests for the lab's unported sources.
- Amend the rule to permit a shared-only callback as a consumer adaptation. This keeps two ways to establish translation coverage and requires a clear boundary for future adaptations.

## Current source and retained versions

|Population|What uses the shader mechanism|
|---|---|
|Current source|Arena, End Game, Fire, Kings, League and the native editor enter through `ember_engine::run` (under `crates/`, `arena/src/lib.rs:240,304`, `end-game/src/lib.rs:1212`, `fire/src/lib.rs:46,70`, `kings/src/lib.rs:36,59`, `league/src/lib.rs:61,80`, `ember-editor/src/main.rs:11`, `ember-engine/src/app.rs:739,760`). What Is This uses the same renderer through its canvas entry. The labs have the separate coverage below.|
|Hosted historical contracts|The Arena v1–v12, Fire v1 and What Is This v1 packages under `games/` supply simulation, wire or report contracts to the server. They carry no renderer to port. `ember-legacy` supplies host capabilities and has no engine dependency (`games/hosted.toml:5–113`, `games/arena/v012/src/lib.rs:1–15`, `games/fire/v001/src/lib.rs:6–17`, `games/what-is-this/v001/src/lib.rs:1–5`, `crates/ember-legacy/Cargo.toml:6–12`).|
|Published earlier clients|[Versioning](versioning.md#series-and-crates) preserves the game bundle, glue and wasm. [Page care](webgl2-design.md#retained-page-care) can select a WebGL2 backend already compiled into a particular publication. The [admission evidence](retained-webgl2-admissions.md) covers 45 admitted slots, with Fire v1 disclosed separately (`deploy/cared-pages.txt:1–46`, especially line 41). Neither that evidence nor a current engine test establishes how an archived shader was generated.|

**Open question.** What would count as covering earlier clients, including a separate rebuild of an earlier version?

- Limit migration to current development. A historical rebuild could retain its original shader mechanism for fidelity, leaving its Rust and WGSL agreement to be established separately. Any raw sources brought into the current tree would still face the repository check.
- Apply the shader rule to every new shader-bearing build, including an earlier client rebuilt today. This parallels the [backend rule for new builds](minimum-requirements.md) (`docs/minimum-requirements.md:25`), whose historical exception concerns the backend alone. A port would require recovering the matching renderer and proving gameplay and picture compatibility per version.
- Require separate shared-crate builds as evidence for every earlier publication. This would add the cost of reconstructing and maintaining parallel artifacts even for versions that would otherwise never be rebuilt.

All options preserve the published bytes. Offering reconstructed builds to players would require a new publication and compatibility policy.

## Closed migration debt

`deploy/tests/test-shaders.sh:927–937,1597–1608` checks Julibrot locally and invokes `repository_shader_check.py` for the other tracked packages, including `games/` and newly added packages. The shared scan looks for raw WGSL files, literal `.wgsl` paths in `include_str!`, Rust literals containing a stage annotation and an opening brace, and calls to `ShaderSource::Wgsl` outside the recognized typed forms. The shared typed forms pass `shader.source()` through `.into()` or `Cow::Borrowed`. The checker looks for a parameter of type `&ember_shader::RenderedShader` with no earlier use in the function body. Julibrot checks its own shader files, raw string assignments, quoted assignments containing stage or group annotations and module creation sites. Test fixtures also count (`deploy/tests/repository_shader_check.py:126–161,291–378`, `deploy/tests/test-shaders.sh:745–759,812–864`).

**Count records separately from programs.** A ceiling is the fixed set of eligible exceptions. The active list contains the records still needed by the source. Both checks reject records outside the ceiling, unlisted findings and stale records. The policy is to remove exceptions as their sources migrate, down to zero. The checks compare against fixed sets, so they do not prove monotonic shrinkage across history. A new exception outside the set would require changing the ceiling and explaining why (`deploy/tests/repository_shader_check.py:32–74,607–642`, `deploy/tests/test-shaders.sh:33–50,98–112,866–883`).

The `end-game` and `end-game-core` packages are in scope, have no shader findings, add no exception records and receive no exemption (`deploy/tests/repository_shader_check.py:32–74,126–161,344–378`, `crates/end-game/Cargo.toml:1–15`, `crates/end-game-core/Cargo.toml:1–7`, `deploy/tests/shader-allowlist.txt:1–30`).

|Scope|Ceiling and active records at the cited revision|Programs and sources|
|---|---|---|
|Shared|40 at opening. Removing eight engine and four diagnostic records leaves 28 in [the shared list](../deploy/tests/shader-allowlist.txt).|Heap has 24 records and Layer has four. Each generator still produces vertex and fragment stages from kernel bodies.|
|Julibrot|13 in the current ceiling and 13 in [the lab list](../deploy/tests/julibrot-shader-allowlist.txt), including the reconstruction source and its paired test source and lowering.|Scene, glitch count, warp, shallow escape, perturbation and paired reconstruction, plus fixtures. The [lab note](julibrot/shaders.md#migration-order) maps each row to its consumer.|

One program can account for a file, an include and a call that passes WGSL to wgpu. One generator can also emit multiple programs. An entry-point-free body such as Heap's rotation kernel has no stage annotation for the shared literal scan to find. Counting records as programs would therefore misstate the work in both directions (`crates/labs/heap/src/lattice.rs:9–43`, `crates/labs/heap/src/lattice_gpu.rs:741–762`, `deploy/tests/repository_shader_check.py:323–341`).

|Row|Owner and current state|Evidence or remaining work|
|---|---|---|
|`SH-ENGINE`|`ember-engine` renders the scene and presenter through `ember-shader`.|Both templates are registered. Scene covers meshes, sky, shadows and particles. The presenter samples the scene texture (`crates/ember-engine/src/shader_templates.rs:95–161`, `crates/ember-shader/templates/engine-present.wgsl.jinja:6–31`).|
|`SH-WHAT-IS-THIS`|`what-is-this` supplies bar instances through `Renderer::from_canvas`.|The private bar and compute shaders were removed. The diagnostic measures presentation through the engine (`c56d6c05`, `crates/what-is-this/src/render_bar.rs:39–63,94–149`, `crates/ember-engine/src/renderer.rs:882–916`).|
|`SH-HEAP`|`ember-lab-heap` still embeds fetch, draw and lattice modules and assembles fragment kernels. For the heap fetch and draw shaders, `heap_shader` substitutes one runtime input, the descriptor capacity derived from the adapter's uniform buffer limit. `mode_a_shader` and `mode_c_shader` substitute descriptor and span capacities and the number of four-handle groups from `DialectLimits`. The executor takes the handle capacity from the span directory. `assemble` uses the same three array lengths in the generated stages.|Port the direct and heap fetches, traditional and heap draws, mode A and C draws, Layer comparison draw and kernel, spike producer and consumer, mode A rotation body, generated stages, fixtures and module creation. Under `crates/labs/heap/src/` see `kernels.rs:21–27`, `lattice.rs:9–43,256–264`, `mode_c.rs:8–14,166,248–282`, `spike.rs:8–30,206–214`, `executor.rs:694–699,1457–1466`, `span.rs:162,202,343`, `lattice_gpu.rs:372–374,495–497,741–762`, `wasm.rs:272–280,685–711,1098–1100`, `dialect.rs:509–553,578–592,628–635` and [the source and lowering records](../deploy/tests/shader-allowlist.txt).|
|`SH-LAYER`|`ember-lab-layer` still assembles its own kernel stages and embeds its demo renderer.|The demo supplies the lattice-edge body. The golden self-test supplies its own body. Cover those, the separate vertex and edge kernel definitions, generated stages, demo rendering, refusal fixtures and both module creation sites. Under `crates/labs/layer/src/` see `kernels.rs:56–119,190`, `compute.rs:383–495,759–810,1213–1231,1268–1335` and `demo.rs:18–122,299,500–508`.|

### Order and dependencies

Heap comes next on the shared path, then Layer. Heap exercises a generator with configurable inputs and multiple outputs. Establishing how Rust supplies the interface of the assembled module there lets Layer reuse that design. The dependency runs the other way for one input. Heap consumes Layer's lattice-edge body for both mode C and the comparator, so that body needs joint treatment even while the two generators migrate separately (`crates/labs/heap/Cargo.toml:11`, `crates/labs/heap/src/dialect.rs:312–380,509–553`, `crates/labs/heap/src/mode_c.rs:8,147–166,260–275`).

Julibrot supplies its own kernel bodies to [Heap dialect v2](gpu-heap-lattice.md#8-kernel-dialect-v2-over-heap-handles) and its executor. The lab's app, presenter and kernels depend on Heap, as does its worker on wasm (under `crates/labs/julibrot/`, see `app/Cargo.toml:18`, `present/Cargo.toml:8`, `kernels/Cargo.toml:9`, `worker/Cargo.toml:12–13`, `kernels/src/dialect.rs:27–55` and `kernels/src/gpu.rs:78–85,942–978`). An unconditional shared shader dependency in Heap or Layer would therefore reach Julibrot transitively.

**Open question.** Where should body rendering and stage assembly meet under the [dependency rule](#upstream-and-mechanism)?

- Let each pipeline owner render the full module. This keeps the two shader crates independent but requires both to understand the generated stages.
- Keep assembly in Heap and let Julibrot's own implementation validate the completed module. This avoids duplicating stage logic but requires a way to preserve the origin of declarations across assembly.
- Make the shared dependency conditional on a feature that Julibrot leaves disabled. This requires checking two Heap configurations and confirming that other consumers cannot enable the shared dependency in a Julibrot build.

**Open question.** How should the shared and Julibrot migrations interleave? Starting with the lab's kernels tests the upstream design on real inputs but may require adapting twice to Heap's interface. Starting with Heap risks designing around its own cases alone. Coordinating the body and stage boundary first could reduce rework, at the cost of coupling the two migrations. See the [lab's own migration order](julibrot/shaders.md#migration-order).

## Measured cost

The Arena release wasm comparison covers a single game before the point-light layout change. The published measurement record of 2026-09-09 gives both hosts' figures (`docs/shaders.md:28–31` at `2560a895`). The message of `83ba7996` also records the same-host pair.

The measured revisions `317681d1` and `0d0cf51b` predate integration. Published history contains neither revision, so line citations into those trees cannot be followed there. Both measured sources pin the scene uniform at 368 bytes (`crates/ember-engine/src/renderer.rs:2309` and `:2364` respectively). The same layout is visible in published history at `24f68e45` (`crates/ember-engine/src/renderer.rs:2309`). The published port at `bd0e13ee` shows the shader dependency in `crates/ember-engine/Cargo.toml:12` and the enlarged 496-byte uniform in `crates/ember-engine/src/renderer.rs:2468` (line 2863 at `3afa557f`). The figures below belong to the earlier builds.

|Arena revision|Configuration|Release wasm bytes|Comparison|
|---|---|---:|---|
|`317681d1`|Shared metadata, engine without the runtime dependency|44,934,485|Baseline|
|`0d0cf51b`|Runtime generation for scene and presentation on the same host|45,690,043|+755,558 bytes (+1.68%)|
|`0d0cf51b`|Same source on a second host|45,658,978|31,065 bytes below the first host's result|

The two hosts give different totals for the same source. Only the same-host pair supports attribution. A current cost estimate needs matched release builds for each bundle of interest, holding the toolchain, host, features unrelated to generation, shader workload and measurement point fixed. No such figure for the point-light layout follows from these rows.
