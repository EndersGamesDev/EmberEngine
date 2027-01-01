# Shared shader source

`lib.rs` exports the metadata, renderer and `production_template_test!` macro used by the engine. `impl_wgsl_struct!` in `type_meta.rs` derives field layouts and `impl_wgsl_enum!` in `enum_meta.rs` derives signed and unsigned constants.

In `runtime.rs`, `render` expands a pipeline's `ShaderContext` with a fresh emission record and returns a `RenderedShader` with the source and stable hash. Native rendering also runs Naga and `audit_context`. In `oracle.rs`, `oracle_context` supplies the padded layout and discriminants, and `unregistered_type_failure_names_the_missing_type` checks the diagnostic.

See the [repository shader policy](../../../docs/shaders.md) for the common design and browser checks.
