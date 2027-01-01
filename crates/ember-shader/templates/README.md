# Shared shader templates

The engine renders `engine-scene.wgsl.jinja` and `engine-present.wgsl.jinja` through `scene_shader` and `present_shader` in `../../ember-engine/src/shader_templates.rs`. The templates use the engine's uniform, locations and bindings. `../src/runtime.rs` separates `EMBEDDED_TEMPLATES` from `TEST_TEMPLATES`.

The `oracle-test.wgsl.jinja` and `unregistered-type-test.wgsl.jinja` fixtures exercise `oracle_context` and the missing-type case in `../src/oracle.rs`. The tests of `strip_emission_markers` and `render` in `../src/runtime.rs` cover hidden or altered filter output, forged markers, reordered emissions and rendered-line diagnostics.

See the [repository shader policy](../../../docs/shaders.md#accepting-a-port) for the boundary between Rust declarations and shader logic and how to validate a production template.
