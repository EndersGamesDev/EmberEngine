# League tools

This tree holds Ultimate League's reproducible art preparation, private browser and multiplayer evidence harnesses, landing and trailer assembly, host compatibility proofs, and retained historical Pages preparation tools. The preparation tools never publish remotely because release assets and Pages are owned by the tag workflows. Before running the emitted `publish-landing.cjs` or `prove-landing.cjs` from a clean source commit, follow the rendering and wasm staging instructions below, then compile `tsconfig.web.json`, `tsconfig.node.json` and `tsconfig.node-browser.json`; the publisher checks the emitted landing against that commit's rendered TypeScript.

The scripts consume committed game and web sources plus reviewed generator records, then produce artifacts or evidence used by `crates/league`, `crates/league-server`, and `web/games/league`; test-named scripts pin publisher scope, deployment isolation, and server compatibility without contacting public services.

The address-book publisher is maintained as `publish-host.cts.j2`. Before running any emitted League tool, install the pinned Node dependencies with `npm ci`, render the templates with `EMBER_SOURCE_SHA=$(git rev-parse HEAD) cargo run --locked -p ember-webgen -- --out target/web-generated/$(git rev-parse HEAD)`, stage wasm declarations with `bash deploy/stage-wasm-types.sh "$(git rev-parse HEAD)"`, then compile with `npx --no-install tsc -p tsconfig.node.json` and `npx --no-install tsc -p tsconfig.node-browser.json`. The general Node project checks League publishers, provers and offline tests without browser DOM declarations; the browser project checks the ten browser harnesses and their narrow Playwright declarations, including shared modules they import. Run `node target/web-generated/node-js/tools/league/publish-host.cjs` with the same arguments as the historical command. The Windows tunnel helper and offline deployment suite also use this emitted path; the helper requires the rendered source and emitted module for its commit to be present in its checkout.

The preview is maintained as `preview.cts.j2` and uses the same render and compile step. Run `node target/web-generated/node-js/tools/league/preview.cjs` to serve the disposable local preview; browser tools import this emitted module.

The historical publication and proof commands are maintained as `publish.cts.j2`, `prove-live.cts.j2`, `publish-landing.cts.j2`, and `prove-landing.cts.j2`. After the same render and compile step, run their `.cjs` files under `target/web-generated/node-js/tools/league/` with their documented arguments. The offline suites are maintained as `deployment.test.cts.j2`, `landing-publish.test.cts.j2`, and `server-compatibility.test.mts.j2`; run their emitted `.test.cjs` or `.test.mjs` files with `node --test` after compilation. The central TypeScript suite runs all three.

The landing browser smoke test is maintained as `landing-smoke.cts.j2` with narrow Playwright declarations in `browser-types.cts.j2`. Render and compile first, then run `node target/web-generated/node-js/tools/league/landing-smoke.cjs` with the same environment variables as before. Its browser and public network modes require the configured browser and are not part of the offline Node suite.

For every browser harness, a relative `EMBER_QA_PLAYWRIGHT` path resolves against the historical `tools/league` directory. A bare package name resolves through Node's search from the emitted `target/web-generated/node-js/tools/league` directory.

The V3 browser controls harness is maintained as `ui-v3-smoke.cts.j2` and uses League wasm declarations staged by `deploy/stage-wasm-types.sh`. Run the same render and compile step before `node target/web-generated/node-js/tools/league/ui-v3-smoke.cjs`; its browser run remains separate from the offline Node suites.

The private two-client draft race is maintained as `draft-race.cts.j2`. Render, stage the League wasm declarations and compile first, then run `node target/web-generated/node-js/tools/league/draft-race.cjs` with its original arguments and environment. It still requires a private browser and game server for its run.

The public browser release proof is maintained as `public-smoke.cts.j2`. Render, stage the League wasm declarations and compile first, then run `node target/web-generated/node-js/tools/league/public-smoke.cjs` with its original environment. The proof reaches the public site unless its existing loopback override is set; it is not part of the offline Node suite.

The V2 bindings browser harness is maintained as `bindings-smoke.cts.j2`. Render, stage the League wasm declarations and compile first, then run `node target/web-generated/node-js/tools/league/bindings-smoke.cjs` with its original environment. It runs the real V2 wasm in a local headless browser and remains outside the offline Node suite.

The V2 settings and HUD browser harness is maintained as `ui-v2-smoke.cts.j2`. Render, stage the League wasm declarations and compile first, then run `node target/web-generated/node-js/tools/league/ui-v2-smoke.cjs` with its original environment. Its headless browser run remains separate from the offline Node suites.

The V4 visual comparison harness is maintained as `visual-v4.cts.j2`. Render, stage the League wasm declarations and compile first, then run `node target/web-generated/node-js/tools/league/visual-v4.cjs` with its original flags and environment. Its browser and GPU run remains separate from the offline Node suites.

The raw V3 gameplay capture is maintained as `trailer-gameplay.cts.j2`. Render, stage the League wasm declarations and compile first, then run `node target/web-generated/node-js/tools/league/trailer-gameplay.cjs` with its original flags and environment. Its browser, GPU and optional FFmpeg run remains separate from the offline Node suites.

The renderer gallery is maintained as `combat-gallery.cts.j2`. Render, stage the League wasm declarations and compile first, then run `node target/web-generated/node-js/tools/league/combat-gallery.cjs` with its original `--protocol-only` flag if needed. It uses a local intercepted WebSocket and a headless browser, so its run remains separate from the offline Node suites.

The private server browser harness is maintained as `browser.cts.j2`. Render, stage the League wasm declarations and compile first, then run `node target/web-generated/node-js/tools/league/browser.cjs` with its original environment. It starts a private game server and browser and remains separate from the offline Node suites.

Release intent and acceptance criteria live in `docs/plans/ultimate-league.md` and its v2–v4 successors, launch media rules live in `docs/plans/league-launch-story.md`, and shared generated-asset constraints live in `docs/asset-pipeline.md`; each operational script's header states its own isolation and input limits.
