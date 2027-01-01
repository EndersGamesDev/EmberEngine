# Killshot and Arena pages

This directory holds the original local Pong page, the tracked Killshot page sources from v3 through the current release, and the game's landing page.

The [landing page](index.html) presents the weapons, maps, rules and trailer with [styles](landing.css), [media](media/) and `landing.js` compiled from [landing.ts.j2](landing.ts.j2). The launcher builds a card link from the catalog (`web/games.json:6`, `web/hub.ts.j2:288–297`). The playable builds live in version directories.

[Full assembly](../../../deploy/deploy-pages.sh) selects the live Arena version and its emitted modules, excluding this landing directory (lines 328–350,465–486). A catalog link alone cannot publish the page. See the [surface table](../../../docs/plans/typed-web-study.md#current-surfaces) for the separate League landing path.

The launcher uses [`../../games.json`](../../games.json) to present their notes and protocol compatibility, while Pages deployment rebuilds the declared live Killshot directory and applies declared care to older pages against their archived publications.

Release ownership lives in [`docs/versioning.md`](../../../docs/versioning.md), the current assembly is defined by [`deploy/deploy-pages.sh`](../../../deploy/deploy-pages.sh), and gameplay history belongs in [`CHANGELOG.md`](../../../CHANGELOG.md).
