# Julibrot shader templates

`ember-julibrot-shader` is the lab's own implementation of the [repository shader policy](../../../../docs/shaders.md). It leads the design of the separate shared crate.

The [source](src/) renders embedded [templates](templates/) with Rust-owned interfaces. The presenter calls `shade_shader` in `../present/src/shade_shader.rs` to render `PRESENT_SHADE_TEMPLATE` for its value-to-color pass.

See [Julibrot shader templates](../../../../docs/julibrot/shaders.md) for the palette proof, remaining presentation and kernel sources, and measured bundle cost.
