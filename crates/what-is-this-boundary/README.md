# What Is This boundary

`what-is-this-boundary` owns the host-side Serde mirror and boundary descriptions of the frozen v1 diagnostic report payload. It contains data definitions only, so declaration generation does not link the diagnostic application's numerical or graphics dependencies.

The frozen report in `games/what-is-this/v001` remains the wire authority. The `what-is-this` client's native test checks representative frozen reports against the mirror's schema and exact JSON round trips. The report module is host-only and is not part of the wasm runtime.
