This directory holds the on-ice Arena v0 page source for the local two-player Pong classic; [`web/games.json`](../../../games.json) exposes it as an archived choice, [`deploy/deploy-pages.sh`](../../../../deploy/deploy-pages.sh) applies its declared page care over the archived publication, and [`docs/versioning.md`](../../../../docs/versioning.md) governs compatibility.

The retained game bundle is unchanged. The page imports the shared download helper and passes a counted response to its original wasm glue. The archived publication remains the baseline for the exact-edits proof.
