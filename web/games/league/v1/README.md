This directory holds the on-ice first UltimateLegue page for its one-lane, five-champion draft, courts, cores, shop and bots; [`web/games.json`](../../../games.json) preserves the launcher entry, the retained game bundle stays unchanged, the archived publication remains readable in history, and page care follows [`docs/versioning.md`](../../../../docs/versioning.md).

Pages assembly cares for `index.html` only: it imports the shared typed download helper and passes a counted response to the original wasm glue. The archived page unit remains the baseline for the exact-edits proof.
