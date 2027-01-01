# League tools

These tools prepare art, trailers and historical publication files, exercise the game and check the host and landing page. Use the [typed tool recipe](../README.md#running-the-typed-tools) and run `node target/web-generated/node-js/tools/league/<name>.cjs` with the arguments and environment in the corresponding `.cts.j2` source. For the landing tools use the clean commit recipe including the web project. The preparation tool compares the manifest, rendered source, emitted module and committed assets. Both Pages preparation tools refuse direct push (`publish-landing.cts.j2:124–164`, `publish.cts.j2:166`).

The Node project covers `publish`, `prove-live`, `publish-landing`, `prove-landing`, `preview` and `publish-host`. The Windows tunnel helper expects the rendered and emitted host publisher (`deploy/league-tunnel-windows.ps1:100–106`). Run the emitted `deployment.test.cjs`, `landing-publish.test.cjs` and `server-compatibility.test.mjs` with `node --test`. The [TypeScript suite](../../deploy/tests/test-typescript.sh) includes all three (lines 1820–1822,1835–1839).

The DOM-enabled Node project covers ten harnesses and `browser-types.cts.j2` (`tsconfig.node-browser.json:10–20`). These runs need a browser separately. A dot-relative `EMBER_QA_PLAYWRIGHT` resolves from `tools/league`, a package name from the emitted directory. `preview` can serve loopback pages with a private server (`preview.cts.j2:11–18,54–63`).

The local servers need additional inputs for converted pages. `browser.cts.j2:28–31,281–297` defaults to v1 and reads source files. `preview.cts.j2:11–14,25–32` can select a UI and package directory but still resolves shared modules from `web`. The v4 comparison and local landing smoke use that preview (`visual-v4.cts.j2:274–281`, `landing-smoke.cts.j2:148–154`). Compilation alone leaves `ui.js`, `hosts.js`, `loader.js` and `landing.js` outside those default locations (`web/games/league/v4/index.html:189`, `web/games/league/v4/ui.ts.j2:1,242`, `web/games/league/index.html:273`). See the [delivery gap](../../docs/plans/typed-web-study.md#limits-of-source-checks).

The historical game preparation copies committed page sources and adds a package (`publish.cts.j2:88–105,143–152,166–178`). Selecting v4 would collect its template without substituting emitted `ui.js`. Use the [site assembly](../../deploy/deploy-pages.sh) for the live page (lines 328–370,446–449,473–486).

|Harness|Scope and source lines in its template|
|---|---|
|`browser`, `draft-race`|Private server and two-client draft evidence (29,298–299 and 1–2,24,251).|
|`bindings-smoke`, `ui-v2-smoke`, `ui-v3-smoke`|v2 bindings without settings, v2 settings and HUD, v3 controls (1–2,283–284 and 1–2,370–371 and 1–2,16,97).|
|`landing-smoke`, `public-smoke`|Landing preview or configured public URL (11–19,148–153). Public game by default, loopback override only (18–27,114).|
|`visual-v4`, `trailer-gameplay`|Practice comparison and v3 capture, with optional FFmpeg decoding for the capture (1–2,271–280 and 1–2,240–242,348–349).|
|`combat-gallery`|Intercepted socket fixture with `--protocol-only` mode (1–3,28,147–162).|

See the [League plan](../../docs/plans/ultimate-league.md) and its version successors, [launch story](../../docs/plans/league-launch-story.md) and [asset pipeline](../../docs/asset-pipeline.md) for acceptance and generation rules.
