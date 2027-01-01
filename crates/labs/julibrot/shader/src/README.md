# Julibrot shader template source

`lib.rs` exports the descriptions, renderer and `production_template_test!` macro used by the presenter. `type_meta.rs` defines padded vectors and `impl_wgsl_struct!` for field layouts. `impl_wgsl_enum!` in `enum_meta.rs` reads the Rust discriminants.

In `runtime.rs`, `render` expands a `ShaderContext`, verifies filter output with `strip_emission_markers` and returns a `RenderedShader` with its hash. Native rendering also runs Naga and `audit_context`. `oracle.rs` exercises the layouts in `oracle_context` and the diagnostic in `unregistered_type_failure_names_the_missing_type`.

Follow the [lab implementation note](../../../../../docs/julibrot/shaders.md) and its links to the common policy.
