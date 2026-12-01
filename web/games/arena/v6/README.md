# Arena v6 retained page

This directory retains the on-ice Arena v6 browser page source. [`web/games.json`](../../../games.json) preserves its catalog entry, [`deploy/deploy-pages.sh`](../../../../deploy/deploy-pages.sh) assembles the retained game, and [`docs/versioning.md`](../../../../docs/versioning.md) governs care of versions on ice. The original published page remains readable in the archived branch.

The retained game bundle is unchanged. The page imports the shared download helper and passes a counted response to its original wasm glue. The archived publication remains the baseline for the exact-edits proof.
