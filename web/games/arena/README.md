# Killshot and Arena pages

This directory holds the original local Pong page, the tracked Killshot page sources from v3 through the current release, and the game's landing page.

The landing page is [`index.html`](index.html) with [`landing.css`](landing.css), checked source [`landing.ts.j2`](landing.ts.j2), its emitted `landing.js` and [`media/`](media/): what Killshot is, its weapons, maps and rules, and the trailer. The launcher links to it from the game's card because [`../../games.json`](../../games.json) gives the arena entry a `landing` key; the card's link is generic and any game that grows a landing page gets one by adding that key. It is a separate page from the version directories below, which are the playable builds themselves.

**It is not published yet.** [`deploy/deploy-pages.sh`](../../../deploy/deploy-pages.sh) copies the live Arena shell and its named emitted modules, but not this landing directory, so these files reach nobody until a publisher ships them, the way the League [landing publisher](../../../tools/league/publish-landing.cts.j2) ships the league's. Follow the [League tool prerequisites](../../../tools/league/README.md) to render, stage wasm declarations and compile before running its emitted `target/web-generated/node-js/tools/league/publish-landing.cjs` file.

The launcher uses [`../../games.json`](../../games.json) to present their notes and protocol compatibility, while Pages deployment rebuilds the declared live Killshot directory and applies declared care to older pages against their archived publications.

Release ownership lives in [`docs/versioning.md`](../../../docs/versioning.md), the current assembly is defined by [`deploy/deploy-pages.sh`](../../../deploy/deploy-pages.sh), and gameplay history belongs in [`CHANGELOG.md`](../../../CHANGELOG.md).
