This directory holds the on-ice Killshot v10 SWAT-operator and jumping page source; [`web/games.json`](../../../games.json) preserves its catalogue entry, the retained game bundle stays unchanged, and page care follows [`docs/versioning.md`](../../../../docs/versioning.md).

Pages assembly cares for `index.html` only: it imports the shared typed download helper and passes a counted response to the original wasm glue. The archived publication remains the baseline for the exact-edits proof in [`deploy/deploy-pages.sh`](../../../../deploy/deploy-pages.sh).
