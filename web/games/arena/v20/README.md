This directory holds the on-ice Killshot v20 ballistics, tracers, impacts and spatial-sound page source; [`web/games.json`](../../../games.json) preserves its protocol entry, the retained game and archived publication remain unchanged under [`deploy/deploy-pages.sh`](../../../../deploy/deploy-pages.sh), and page care follows [`docs/versioning.md`](../../../../docs/versioning.md).

Pages assembly cares for `index.html` only: it imports the shared typed download helper and passes a counted response to the original wasm glue. The archived page remains the baseline for the exact-edits proof.
