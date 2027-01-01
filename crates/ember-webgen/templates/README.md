# Production templates

These strict Minijinja templates render type-only declarations, a switch for each selected union and the ES2022 disposal symbol declaration for wasm-bindgen (`../src/lib.rs:1790–1855,2433–2458`). The [generator](../README.md) also hashes registered behaviour templates with their paths (`../src/lib.rs:1765–1788`). The generated switches and [independent consumers](../../../docs/plans/typed-web-study.md#what-detects-drift) detect different faults.
