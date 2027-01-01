# Julibrot presentation contracts

The app depends on the surface in `api_contract.rs:18–56`. The allocation harness starts at `allocation_contract.rs:63`.

`reprojection_oracle.rs:49–86` builds comparison poses. `steep_row.rs:14–24` explains why the binary32 payload matters.

`steep_frame.rs` compares redraws with fresh samples. Its [covered relief measurements](steep_frame/README.md) separate disagreement, holes and changes due to resolution.

The [presentation contract](../../../../../docs/julibrot/present.md) explains what these comparisons can establish.
