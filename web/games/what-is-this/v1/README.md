# Live browser diagnostic

This directory holds the live v1 page for the eight-stage WebGL2 browser and hardware diagnostic, including the Julibrot fast-slide probe and optional report submission.

[`web/games.json`](../../../games.json) sends diagnostic traffic here, and [`deploy/deploy-pages.sh`](../../../../deploy/deploy-pages.sh) combines the page with the generated `what_is_this` wasm bundle and compiler-emitted `main.js`. The tracked `main.ts.j2` is the checked application source and `main.test.mts.j2` exercises its emitted module under browser doubles. The HTML keeps one stamped module bootstrap.

Keep probes resilient when a feature is unavailable, keep upload a separate choice, and apply the release rules in [`docs/versioning.md`](../../../../docs/versioning.md).
