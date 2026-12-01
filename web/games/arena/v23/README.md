This directory holds the on-ice Killshot v23 weapon-grip, sleeve and arm-IK page source; [`web/games.json`](../../../games.json) preserves its protocol entry, the retained game is on ice under [`docs/versioning.md`](../../../../docs/versioning.md), and [`deploy/deploy-pages.sh`](../../../../deploy/deploy-pages.sh) checks the cared page against the archived publication.

Pages assembly cares for `index.html` only: it imports the shared typed download helper and passes a counted response to the original wasm glue. The archived page remains the byte-identical baseline for the exact-edits proof.
