# Julibrot kernel source

`lib.rs` re-exports escape records, shallow and perturbation CPU functions, GPU ownership, kernel construction, conformance verdicts, refinement planning, and tile identities and ledgers.

`shallow.rs` and `perturb.rs` mirror their WGSL kernels; `shallow_kernel` and `perturbation_kernel` in `dialect.rs` describe the [WGSL bodies](../../../../../docs/julibrot/shaders.md#migration-order) for [Heap to assemble](../../../../../docs/gpu-heap-lattice.md#8-kernel-dialect-v2-over-heap-handles); `gpu.rs` owns registered resources and dispatch; and `records.rs` defines the exact uniforms, grids, status values, and reference inputs crossing the GPU boundary.

`refinement.rs` selects level extents and caps, `conformance.rs` evaluates visible replay cards, and `tile_job.rs` pins tiled demand, residency, invalidation, cost, and paired-output identities for the reprojection path.

Module tests validate CPU/shader operation order, ABI offsets, grid and tile bounds, reference exhaustion and glitches, dispatch accounting, transition ownership, and conformance tolerances under [`../../../../../docs/julibrot/kernels.md`](../../../../../docs/julibrot/kernels.md).

The public surface starts at `lib.rs:16–51`. Compare the kernel descriptions in `dialect.rs:32–59` with `shallow.rs:96–137` and `perturb.rs:298–401`. The GPU path depends on the uniform layouts in `records.rs:190–262` and resident headers in `gpu.rs:199–264`.

Whole-grid delivery (`refinement.rs:114–204`) and sample comparisons (`conformance.rs:117–197`) are distinct from the demand queue in `tile_job.rs:1197–1362` for the [rendered-tile design](../../../../../docs/julibrot/tiled-reprojection.md).
