# Julibrot shader templates

The presenter uses `present-shade.wgsl.jinja` to obtain the `PaletteUniform` layout, `PaletteId`, status values, colors, lighting bounds and binding slots registered by `shade_shader` in `../../present/src/shade_shader.rs`.

`../src/runtime.rs` embeds `PRESENT_SHADE_TEMPLATE` in `EMBEDDED_TEMPLATES` and keeps fixtures in `TEST_TEMPLATES`. `oracle_context` in `../src/oracle.rs` exercises the layouts. The tests of `render` in `../src/runtime.rs` cover declaration provenance and rendered-line diagnostics.

See [Julibrot shader templates](../../../../../docs/julibrot/shaders.md) for the production context and evidence required when changing it.
