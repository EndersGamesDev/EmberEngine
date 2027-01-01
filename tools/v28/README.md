# Arena v28 verification

These scripts served Arena v28's protocol-21 combat-controls release by checking the actual page and WASM controls, the pure settings and startup contract, and the deployed public bytes while preserving v27.

Use the [typed tool recipe](../README.md#running-the-typed-tools) with prebuilt declarations to keep release packages intact. `browser-controls.cjs` uses the DOM-enabled Node project (`tsconfig.node-browser.json:7`). The settings suite loads the historical page and settings directly and needs VM modules (`settings.test.cts.j2:10–14`).

Each command must succeed before the emitted file is used. Run the emitted files at `target/web-generated/node-js/tools/v28/`: `browser-controls.cjs` confines synthetic DOM events to an owned headless page and loopback server, `settings.test.cjs` pins the action table and persistence without a browser or GPU, and `public-release.cjs` compares the published catalog, settings, packages, and frozen predecessor to locally tested artifacts. Run `node --experimental-vm-modules target/web-generated/node-js/tools/v28/settings.test.cjs`, `node target/web-generated/node-js/tools/v28/browser-controls.cjs`, or `node target/web-generated/node-js/tools/v28/public-release.cjs` as appropriate.

The control semantics, isolation limits, evidence paths, and release results are recorded in `docs/plans/arena-v28-combat-controls.md`; generated proof remains outside source control.
