# Live browser diagnostic

This directory holds the live v1 page for the eight-stage WebGL2 browser and hardware diagnostic, including the Julibrot fast-slide probe and optional report submission.

Edit [main.ts.j2](main.ts.j2) for the [typed diagnostic](../../../../docs/plans/typed-web-study.md#current-surfaces). The shell imports the stamped `main.js` (`index.html:173`). [Assembly](../../../../deploy/deploy-pages.sh) adds that module and the `what_is_this` bundle (lines 328–350,476–518,985–1001). The emitted suite uses browser doubles for optional submission, wasm load failure, iframe controls and renderer recovery (`main.test.mts.j2:276,338,364,468–634`).

Keep probes resilient when a feature is unavailable, keep upload a separate choice, and apply the release rules in [`docs/versioning.md`](../../../../docs/versioning.md).
