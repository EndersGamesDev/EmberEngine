# Arena v28 verification

These scripts served Arena v28's protocol-21 combat-controls release by checking the actual page and WASM controls, the pure settings and startup contract, and the deployed public bytes while preserving v27.

From the repository root, render the checked sources and compile the Node tools before running an emitted file:

```sh
SOURCE_SHA=$(git rev-parse HEAD)
cargo run --locked -p ember-webgen -- --out "target/web-generated/$SOURCE_SHA"
npx --no-install tsc -p tsconfig.node.json
```

For `browser-controls.cjs`, also compile the browser-driver project. Its wasm declarations must already exist in `web/pkg` from the intended release build; `--prebuilt` copies them into generated output and fails if they are missing, without rebuilding or overwriting the release bundle:

```sh
bash deploy/stage-wasm-types.sh --prebuilt "$SOURCE_SHA"
npx --no-install tsc -p tsconfig.node-browser.json
```

Each command must succeed before the emitted file is used. Run the emitted files at `target/web-generated/node-js/tools/v28/`: `browser-controls.cjs` confines synthetic DOM events to an owned headless page and loopback server, `settings.test.cjs` pins the action table and persistence without a browser or GPU, and `public-release.cjs` compares the published catalog, settings, packages, and frozen predecessor to locally tested artifacts. Run `node --experimental-vm-modules target/web-generated/node-js/tools/v28/settings.test.cjs`, `node target/web-generated/node-js/tools/v28/browser-controls.cjs`, or `node target/web-generated/node-js/tools/v28/public-release.cjs` as appropriate.

The control semantics, isolation limits, evidence paths, and release results are recorded in `docs/plans/arena-v28-combat-controls.md`; generated proof remains outside source control.
