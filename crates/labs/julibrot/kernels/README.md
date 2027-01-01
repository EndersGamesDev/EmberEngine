# Julibrot kernels

`ember-julibrot-kernels` exposes shallow iteration, reference-orbit perturbation, refinement plans, heap execution and paired output types (`src/lib.rs:16–51`).

The app requests levels and presentation reads their grids. The comparison code in `src/conformance.rs:287–355` needs the [precision ledger](../../../../docs/julibrot/precision-ledger.md) to interpret disagreements.

`src/gpu.rs:1325–1346` connects level publication to the shared heap executor.

Record layouts, numerical tolerances, shader dialect, refinement policy, and conformance cases are defined in [`../../../../docs/julibrot/kernels.md`](../../../../docs/julibrot/kernels.md).
