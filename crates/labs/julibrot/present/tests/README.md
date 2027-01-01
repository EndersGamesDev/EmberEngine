# Julibrot presentation contracts

The app depends on the surface in `api_contract.rs:18–56`. The allocation harness starts at `allocation_contract.rs:63`.

`reprojection_oracle.rs:49–86` builds comparison poses. `steep_row.rs:14–24` explains why the binary32 payload matters.

`steep_frame.rs:1510–1709` compares redraws with fresh samples. Keep disagreement, holes and changes due to resolution separate.

The [presentation contract](../../../../../docs/julibrot/present.md) explains what these comparisons can establish.
