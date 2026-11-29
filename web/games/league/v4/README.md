# Live UltimateLegue page

This directory holds the live v4 page and UI for the Crystalforge environment pass and clearer combat, spell and order feedback.

[`web/games.json`](../../../games.json) sends UltimateLegue traffic here. [`deploy/deploy-pages.sh`](../../../../deploy/deploy-pages.sh) copies its version-local assets, then adds the generated League wasm bundle and compiler-emitted `ui.js` from the checked `ui.ts.j2` template. The page shell keeps the stamped module bootstrap and preloads the shared loader.

Release, protocol and series-prefixed three-grade tag rules live in [`docs/versioning.md`](../../../../docs/versioning.md), with shipped changes recorded in [`CHANGELOG.md`](../../../../CHANGELOG.md).
