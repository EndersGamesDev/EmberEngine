# Julibrot presentation source

`lib.rs` re-exports frame and event contracts, presentation facts and ledgers, `Presenter`, readback routes, warp plans, mesh and homography helpers, palettes, uniforms, shaders, and shared tile identities.

`contract.rs`, `state.rs`, and `fence.rs` model ownership and completion; `planner.rs`, `lattice.rs`, and `homography.rs` decide retained-image coverage; `mesh.rs` reconstructs relief geometry; and `palette.rs` maps escape records to visible values.

`uniform.rs`, `shader.rs`, `shade_shader.rs`, and `warp_shader.rs` pin CPU/GPU layouts and shader construction, while `gpu.rs` is the exclusive device lowering. Only `shade_shader` renders an embedded template through `ember-julibrot-shader`. The [remaining presentation sources](../../../../../docs/julibrot/shaders.md#migration-order) include `scene_shader`, `glitch_count_shader` and `warp_shader`.

Unit tests cover ledgers, fences, homographies, geometry, palette sentinels, warp ceilings, uniform layouts, shader validation, and tile transitions under the interface record in [`../../../../../docs/julibrot/present.md`](../../../../../docs/julibrot/present.md).

The app consumes the frame and event contracts in `contract.rs:10–73,153–208,426–506`. Scene ownership (`state.rs:64–254`) and fence decisions (`fence.rs:5–34`) determine which scene is available. The placement path spans `planner.rs:127–218`, `lattice.rs:126–208` and `homography.rs:5–89`.

The [device implementation](gpu/README.md) enters through `gpu.rs:3–6`. The mesh and uniforms (`mesh.rs:34–121`, `uniform.rs:7–83`) feed relief placement in `shader.rs:140–234`. Image sampling is in `warp_shader.rs:17–30`, palette selection in `palette.rs:51–104` and final colour in `shade_shader.rs:14–59`.
