# Deploy test fixtures

Most inputs are copied into ignored build staging by shell suites. The missing-variant template deliberately omits one generated protocol case so the pinned compiler must reject it; it contains no Jinja and uses the template suffix only so no bare TypeScript source is tracked. The wasm-bindgen symbol template reproduces the disposal member emitted by the pinned Rust binding tool so the ES2022 compatibility declaration remains necessary and exercised.

`end-game-retained-initializer.mjs.j2` contains the retained initializer functions needed by the Node progress tests when the archived glue objects are unavailable. It is imported as data by the test and uses the template suffix so no bare JavaScript source is tracked.

`julibrot-main-boot.mts.j2` is a rendered Node test, not a copied staging input. The generator imports its Rust saved-view wire declaration, the Node project compiles it, and the TypeScript suite runs the emitted test against the emitted control module and tracked page. Its DOM double lists one built-in row and checks control binding through the first frame request.
