# Minimum device requirements

Ember targets low-specification devices through one substrate, wgpu 24 on WebGL2, and this document is the floor that substrate is held to: what a device must expose for Ember to run, what Ember deliberately does not require, and what happens when the floor is missing.

## 1. The floor

WebGL2, that is OpenGL ES 3.0 semantics in the browser, is required; WebGL1 is not supported and no ES 2.0 path exists or is planned.

`EXT_color_buffer_float` is required: it makes `RGBA32F` and `RGBA16F` textures renderable as colour attachments, and Ember's DATA heap, its fragment-compute kernels and its GPU-resident geometry pipeline all render into `RGBA32F` array layers (`docs/gpu-resource-heap.md`, `docs/gpu-heap-lattice.md`); without the extension there is no kernel path, and a device without it is unsupported rather than degraded.

The decision rests on where the extension is missing: WebGL2 implementations on desktop GPUs, on Apple GPUs since the WebGL2 introduction in Safari, and on the Adreno, Mali and PowerVR generations that expose WebGL2 at all carry it; the devices that lack it are overwhelmingly devices that lack WebGL2 entirely, so requiring the extension excludes almost nobody the WebGL2 requirement did not already exclude.

A combined depth-and-stencil attachment, `Depth24PlusStencil8` in wgpu and `DEPTH24_STENCIL8` in the underlying API, is required. OpenGL ES 3.0 makes it a mandatory renderbuffer-renderable format and WebGL2 exposes it without an extension, so it sits inside the floor rather than raising it, and WebGPU lists `depth24plus-stencil8` as a core format needing no feature. Ember asks for the stencil because two independently sampled surfaces of the same field cannot be composed by depth: the Julibrot scene pass stamps the main grid's fragments and admits the coverage backdrop only where no stamp is present (`docs/julibrot/present.md`). A device that cannot allocate the combined format is refused the usual way rather than silently losing the composition rule.

The WebGL2 guaranteed minimums Ember relies on, and therefore never queries as if they were optional, are 4 colour attachments (the dialect's maximum of four kernel outputs is chosen to match), 16 KiB uniform blocks (1,024 descriptor records), 16 vertex-stage texture units, 256 texture-array layers and 2,048 texels of texture dimension; a device may expose more, and the runtime capability probe reports what it actually exposes, but the design must work at the minimums.

## 2. What is deliberately not required

`OES_texture_float_linear` is not required: every float heap is sampled nearest and unfiltered by contract, so linear filtering of float textures is never requested.

`EXT_float_blend` is not required: blending on `RGBA32F` targets is never requested, and wgpu already refuses it on this backend, so every compute colour target carries no blend state.

Timestamp queries are not required: all timing is wall time around a four-byte mapped fence, and a GPU timestamp series appears only as a separately labelled extra when the path exposes one.

**Browser substrate invariant.** Ember's browser product runs its GPU work on WebGL2 through wgpu and must depend on no WebGPU. New browser builds select only the GL backend, exclude the WebGPU backend from their resolved build features, and neither probe nor request WebGPU from pages, workers or generated glue. The scope includes the engine, games, diagnostics and browser labs, including labs not yet in the launcher. Native builds may retain their native backends; their presence must not enable a second browser path. Retained historical bundles may be brought onto their own compiled WebGL2 path once admitted to declared page care under [versioning](versioning.md), not rebuilt: the care makes `navigator.gpu` absent before evaluation in every realm that loads the bundle's glue or wasm. Their unused compiled WebGPU code remains part of the frozen bytes. Each retained version needs evidence of its first GL frame, reaching play and one scene or level change, and a recorded missing-WebGL2 refusal before this care applies; an unproved or incompatible version keeps its original behavior with an explicit page disclosure. This historical exception is per version, not an exemption for new builds.

**Temporary source-build exception.** Only the live `what-is-this` package may resolve wgpu's `webgpu` feature and select that backend while its WebGPU compute stage and progress bar await the What Is This 1.1.0 migration in series 2 of the [WebGL2 design](webgl2-design.md). The exception ends when that release lands; series 2 removes it from the locked feature-graph check. Until then the live diagnostic keeps its present behavior: its non-GPU stages and downloadable partial report remain available, and it reports unavailable GPU work rather than silently presenting a WebGL2 result. The target-resolved `cargo tree -e features --target wasm32-unknown-unknown --locked -p what-is-this -i wgpu` identifies its explicit `webgpu` and `wgsl` features; the same check rejects `webgpu` in every other browser artifact. The exception does not apply when building this package together with another browser artifact, because Cargo would unify their wgpu features.

One browser GPU path makes the supported device floor, shader dialect, failure behavior and test evidence agree. Choosing WebGPU when available would make a successful test on a powerful browser evidence about a different path from the one weaker devices use. WebGL2 plus the floor above is therefore the target, not a fallback; a missing floor produces a typed refusal, never a switch to WebGPU. A diagnostic may still finish its non-GPU stages and make its partial report downloadable after that refusal. A future exception needs an explicit change to this statement, its scope and its conformance evidence before implementation.

This is the required invariant, not a claim that every current bundle satisfies it. The [browser migration design](webgl2-design.md) records the engine and diagnostic gaps, enforcement owners, release treatment and checks still needed. It also records the missing repository label convention; this named statement does not invent one.

Shared-memory threads are not required: concurrency is Web Workers with message passing and ownership transfer, so no page depends on cross-origin isolation headers.

The Gamepad API and its `vibrationActuator` are **not required**. Ember reads `navigator.getGamepads()` when it exists and treats an absent API, an absent actuator (Firefox, Safari) or a rejected `playEffect` as "keyboard and mouse only": every intent has a key, and rumble is a silent no-op. No WebGL capability changes. The arena page reports the probe result (`gamepad: none | input-only | input+rumble`) in its status line once a pad is seen, beside the existing renderer probe, so a player without rumble can tell a missing feature from a broken one.

## 3. When the floor is missing

Initialization probes the adapter once and reports the exact missing capability as a typed refusal with the adapter string, the backend and the failed usage, in the page and in any submitted report; it never falls back to a silently different renderer, never retries a lesser format on its own, and never presents a blank canvas as a running game.

The probe result is a displayed fact beside every capacity wall a page computes, so a reader can tell a refused device from a refused workload.

## 4. How the floor is verified

The output-path golden spike in the heap lab (`web/labs/heap/spike.html`) is the standing conformance test for the floor: it renders into an `RGBA32F` array layer, copies the result into the heap, selects a dispatch header by dynamic uniform offset, loads the record from the vertex stage and demands an exact readback; a device that passes it meets this document.

Adding a requirement to this floor is a project decision and is recorded here first, with the feature that needs it and the devices it would exclude, before any code depends on it.
