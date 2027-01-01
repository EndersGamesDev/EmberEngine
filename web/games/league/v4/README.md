# Live UltimateLegue page

This directory holds the live v4 page and UI for the Crystalforge environment pass and clearer combat, spell and order feedback.

Edit [ui.ts.j2](ui.ts.j2) for this version. The shell preloads the shared loader and imports the emitted `ui.js` (`index.html:9,189`). [Assembly](../../../../deploy/deploy-pages.sh) includes the version's assets, v2 art and League bundle (lines 328–350,465–518). The [HTML handlers](../../../../docs/plans/typed-web-study.md#page-entry-and-retention) still run outside the template type check. The [typed boundaries](../../../../docs/plans/typed-web-study.md#current-surfaces) explain which records still have local descriptions. The emitted UI suite exercises Rust JSON fixtures and simulated startup (`deploy/tests/test-typescript.sh:1797–1800`, `ui.test.mts.j2:135–180,222–224`).

Release, protocol and series-prefixed three-grade tag rules live in [`docs/versioning.md`](../../../../docs/versioning.md), with shipped changes recorded in [`CHANGELOG.md`](../../../../CHANGELOG.md).
