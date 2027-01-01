# Julibrot shader templates

Julibrot keeps `ember-julibrot-shader`, the design upstream for the shared crate. The [repository policy](../shaders.md) explains why Rust owns the interface, how generation works and what a port must demonstrate. In Julibrot, **only the shade pass** currently uses a registered production template. Scene, glitch count, warp and the kernel bodies still have the [sources below](#migration-order).

Unless marked otherwise, paths here are relative to `crates/labs/julibrot/` at `3afa557f17b355630ccab5472b0253421c6c29d7`.

## Mechanism

`shader/src/runtime.rs:12–13,69–85,400–440,1081–1168` embeds `present-shade.wgsl.jinja` and keeps the fixture registry under test configuration. Each expansion builds its environment and emission record from the supplied context without a global cache. Native diagnostics identify the template and include the rendered WGSL line and text when Naga supplies a location (`shader/src/runtime.rs:447–519`).

The shader crate requests built-ins, deserialization, macros, multiple templates, adjacent loop items, standard collections, Serde and loop controls. `json`, `urlencode`, `unicode`, `custom_syntax`, `fuel`, `loader`, `preserve_order` and `speedups` remain disabled because no shader template needs them, and each is added when a template does (`shader/Cargo.toml:6–17`). The presenter enables the shader crate's `template-debug` feature for tests (`present/Cargo.toml:21–23`).

The local layout descriptions include padded three-lane vectors and a specific array of four `F32Vec4` values. That mapping does not extend to arbitrary arrays or matrices (`shader/src/type_meta.rs:37–60,91–130,142–169`). The [layout check](../shaders.md#what-the-layout-check-proves) runs on the production context. Separate fixtures exercise padding after a three-lane vector, signed and unsigned enum discriminants and a missing type (`shader/src/oracle.rs:50–93`).

## Anti-drift oracle

For `JB-PRESENT-SHADE`, `ember-julibrot-present` converts a `PaletteRecord` into an aligned `PaletteUniform` with three four-lane fields. It registers that type, `PaletteId`, three binding slots, status codes, diagnostic colors and lighting bounds. The template consumes these declarations through filters (`present/src/shade_shader.rs:14–83`, `shader/templates/present-shade.wgsl.jinja:2–18`). GPU initialization renders the template once, passes a typed `RenderedShader` to module creation and keeps the result with the pipeline (`present/src/gpu/device.rs:318,747–779`, `present/src/gpu/device/shade.rs:55–65`).

The [production test](../shaders.md#accepting-a-port) is `production_template_shade_shader_renders_and_validates` (`present/src/shade_shader.rs:86–95`). The macro's probe must produce a Naga diagnostic naming `ember_shader_validation_probe_missing` (`shader/src/lib.rs:41–83`, repository `deploy/tests/test-shaders.sh:612–639,697–728`). [WebGL2 translation](../shaders.md#browser-validation) has separate coverage.

A correct layout alone cannot prove that a status selects the right color. Tests compare all the palette bytes, parsed field offsets and span, enum values and status branches, and check that scene and warp do not read the palette (`present/src/shade_shader.rs:103–179`). A native readback exercises all eight statuses with the Classic, Ember and Ice palettes (`present/src/gpu/device/tests.rs:641–665,698–788`). For a port, also compare the served whole grid. The browser fixture checks the exact RGBA output for preset 0 and deterministic facts, reporting load-dependent differences separately (repository `web/labs/julibrot/whole-grid-oracle.html:25–27,263–313`). That pixel comparison does not freeze the old WGSL text.

## Migration order

See the [lab overview](../julibrot-lab.md) and [implementation index](README.md) for projection priorities. Within shader migration, finish the other presentation inputs and their fixture first. They exercise the same presenter as shade. Then migrate the kernel bodies together with the descriptors and reconstruction that consume them. The [relative order with Heap and Layer](../shaders.md#order-and-dependencies) remains open.

The [repository inventory](../shaders.md#closed-migration-debt) explains how to read the [Julibrot exceptions](../../deploy/tests/julibrot-shader-allowlist.txt). The checker currently recognizes only the typed call in `create_shade_pipeline` and requires exactly one such call (repository `deploy/tests/test-shaders.sh:841–863,927–936`). Additional typed module creation sites need corresponding recognition before their exceptions can disappear.

|Row|Owner and input|What still couples the sources|
|---|---|---|
|`JB-PRESENT-SCENE`|Presenter scene and glitch count|Both concatenate a common prefix with different bodies and use the same pipeline constructor (`present/src/shader.rs:3,42,237,281–320`, `present/src/gpu/device.rs:687–719`, `present/src/gpu/device/scene.rs:86`).|
|`JB-PRESENT-WARP`|Presenter warp|The inline source goes directly to wgpu (`present/src/warp_shader.rs:1–37`, `present/src/gpu/device/warp.rs:550`).|
|`JB-PRESENT-NATIVE-TEST`|Presenter split-value fixture|The native fixture supplies its own source and module alongside the presentation tests (`present/src/gpu/device/tests.rs:404–423,489`).|
|`JB-KERNEL-SHALLOW`|Shallow escape|The descriptor includes the body and specifies the uniform type and byte count (`kernels/src/dialect.rs:27,32–42`, `kernels/src/shallow.wgsl:88`).|
|`JB-KERNEL-PERTURB`|Scaled perturbation|The descriptor also names a reference accessor (`kernels/src/dialect.rs:26–28,46–56`, `kernels/src/perturb.wgsl:191`).|
|`JB-KERNEL-DIALECT`|Kernel integration with Heap dialect v2|This row groups the two descriptors above. Tests register their bodies with Heap and translate the assembled vertex and fragment stages to GLSL ES 3.00 (`kernels/src/dialect.rs:97–178`).|
|`JB-KERNEL-RECONSTRUCTION`|Paired reconstruction|The generator substitutes uniform names and extracts a declaration from the value kernel by splitting its source at a blank line. Changing the body format alone can break registration (`kernels/src/gpu.rs:789,934–993`).|
|`JB-APP-PAIRED-TEST`|App readback fixture|Migrate with reconstruction. One inline template supplies the value and reconstruction readback pipelines (`app/src/frame/loop/tests.rs:3414,3591–3623`).|

The paired output introduced in `7d8b1cb4` accounts for the reconstruction body and the separate test source and module creation records. Both the production and test paths expose the same risk of a byte layout drifting away from its reader.

## Measured bundle cost

The following measurements concern release `ember_lab_julibrot.wasm` before wasm-bindgen (`app/Cargo.toml:6–8`). The records span 2026-09-08 and 2026-09-09. The dates identify the source or measurement record where the exact build time is unavailable. The comparison uses the 6,870,688-byte baseline throughout.

Four source revisions in the table predate integration. Published history does not contain `9fd626ca`, `64a04bef`, `f5f0ff9e` or `d8544175`, so line citations into those trees cannot be followed there. For those rows, the configuration column points to published examples of the same features or checks. The sizes belong to the original builds.

|Source or record|Configuration|Bytes|Change from baseline|
|---|---|---:|---:|
|`1e81e358` (2026-09-08)|Before template generation|6,870,688|0|
|`9fd626ca` (2026-09-08)|Debug and multiple templates, direct Naga validation (`shader/Cargo.toml:8–9` at `3b602282`)|7,620,846|+750,158 (+10.9%)|
|`f1641888` (2026-09-09), build ID unknown|Reported as default features with debug and direct validation|7,620,854|+750,166 (+10.9%)|
|`f1641888`, build ID unknown|Full generation features without debug, direct validation|7,653,093|+782,405 (+11.4%)|
|`f1641888`, build ID unknown|Full generation features without debug, native-only direct validation|7,615,046|+744,358 (+10.8%)|
|`64a04bef` (2026-09-09)|Field layout checks (`shader/src/runtime.rs:439–445` at `9c9a0920`)|7,615,863|+745,175|
|`f5f0ff9e` (2026-09-09)|Declaration provenance (`shader/src/runtime.rs:468–510` at `5f7408e6`)|7,633,778|+763,090|
|`d8544175` (2026-09-09)|Exact emission bytes (`shader/src/runtime.rs:1216` at `437695a5`)|7,640,932|+770,244 (+11.2%)|
|`24f68e45` (2026-09-09)|Full application after the series version change|7,669,363|+798,675|

The first debug measurement used explicit `debug` and `multi_template` features with defaults disabled. The published manifest confirms the configuration only. The second debug figure comes from the earlier table in this document at `f1641888` (lines 37–42). The available evidence does not explain the eight-byte difference. That table also reports reduced-feature diagnostic builds of 7,578,154 bytes without debug and 7,539,257 bytes with direct validation moved to native only. Their exact build revisions are unknown. These configurations isolate costs but lack the full dynamic generation feature set.

The published table in this document at `1be8f1e3` (lines 39–44) records the layout and provenance measurements, a difference of 17,915 bytes. The exact emission check adds another 7,154 bytes. The message of `24f68e45` identifies the source of the exact emission measurement and records the subsequent full application size. For the feature settings of all three checks see `shader/Cargo.toml:6–17` at `9c9a0920`, `5f7408e6` and `437695a5` respectively.

The separate `arena.wasm` control measured 44,934,492 bytes at `1e81e358` (this document at `bad49915`). A matching after value is unconfirmed. The [shared engine measurement](../shaders.md#measured-cost) has a different baseline. To resolve the missing comparisons, build the same application on one host and toolchain with each recorded feature set, pin the source and resolved features for each build and compare release bytes before wasm-bindgen.
