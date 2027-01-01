# Shared shader templates

`ember-shader` renders WGSL from Rust-owned GPU interfaces. The engine supplies the scene and presentation contexts through `scene_shader` and `present_shader` in `../ember-engine/src/shader_templates.rs`. The [source](src/) owns the renderer and metadata, and the [templates](templates/) hold the shader logic.

Julibrot's [`ember-julibrot-shader`](../labs/julibrot/shader/) crate remains the upstream design source and stays independent of this crate. Mechanism changes originate there and are copied here. This shared implementation does not diverge without the corresponding upstream change.

The [repository shader policy](../../docs/shaders.md) describes the evidence for a port and the remaining sources. Its [browser validation section](../../docs/shaders.md#browser-validation) explains the current departure from the upstream rule in `production_template_test!`.
