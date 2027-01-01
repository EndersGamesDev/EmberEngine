# Julibrot presentation

`ember-julibrot-present` turns heap escape grids into retained values, places them for the current view and shades at presentation (`src/gpu/device/warp.rs:311–417`).

The app supplies HOT controls and MAIN resources. Its surface handoff depends on the events in `src/contract.rs:426–506`.

Use `src/planner.rs:127–218` and `src/state.rs:105–179` to distinguish a usable source from a completed image.

Resource ownership, event order, shader interfaces, retention, and measurement rules are defined in [`../../../../docs/julibrot/present.md`](../../../../docs/julibrot/present.md), with tiled evolution in [`../../../../docs/julibrot/tiled-reprojection.md`](../../../../docs/julibrot/tiled-reprojection.md).

For the shade interface (`src/shade_shader.rs:14–59`) see [shader templates](../../../../docs/julibrot/shaders.md).
