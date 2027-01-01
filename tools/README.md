# Repository tools

This directory collects offline asset preparation, release-specific validation, publishing automation, and the Rust helper crates used to maintain Ember; the top-level Python programs inspect or convert source meshes and assemble arena level, operator, hand, and viewmodel artifacts.

Game crates and the web release trees consume the generated GLB, JSON sidecar, texture, and publication outputs, while each named or versioned subdirectory records the narrower workflow that produced or proved a particular result.

Asset provenance, source retention, coordinate conversion, and sidecar requirements live in `docs/asset-pipeline.md`; command-line helper behavior lives in `tools/cli-common/README.md`, and release-specific constraints stay with the corresponding version directory.

## Running the typed tools

Edit the tracked templates. Run the emitted `.cjs` or `.mjs` file under `target/web-generated/node-js/tools/`. The [surface table](../docs/plans/typed-web-study.md#current-surfaces) explains why old commands remain and where their protocol descriptions are partial.

Publishing automation can carry credentials or publish externally. Verification must use existing dry-run and fixture modes and must never turn a type check into a publication. The League landing suite uses local Git fixtures (`league/landing-publish.test.cts.j2:1,29–32,210–217`). Even a preparation command can contact live services. The v30 publisher refuses `--push` but fetches from the remote and probes a host (`v30/publish-arena.cts.j2:22,43–50,101–109`).

From the repository root with the [pinned tools](../docs/plans/typed-web-study.md#generation-and-compilation), run `npm ci`. For a build with offline tests, use `EMBER_TYPED_WEB_REQUIRED=1 bash deploy/tests/test-typescript.sh`. Required mode makes missing prerequisites fatal. The suite stages wasm declarations, compiles all four projects and runs explicit Node suites. Its source ID is `typescript-test` (`deploy/tests/test-typescript.sh:438–473,1157–1158,1620–1623,1801–1850`).

For a tool that needs a specific commit, start from that clean checkout. Stop on any failure. A stale executable can survive a failed rebuild.

```sh
SOURCE_SHA=$(git rev-parse HEAD)
EMBER_SOURCE_SHA="$SOURCE_SHA" cargo run --locked -p ember-webgen -- --out "target/web-generated/$SOURCE_SHA"
bash deploy/stage-wasm-types.sh "$SOURCE_SHA"
npx --no-install tsc -p tsconfig.web.json
npx --no-install tsc -p tsconfig.node.json
npx --no-install tsc -p tsconfig.node-browser.json
```

To preserve existing release bundles, replace the staging command with `bash deploy/stage-wasm-types.sh --prebuilt "$SOURCE_SHA"` after rendering. It needs both declaration files for each of the six games under `web/pkg` and for Julibrot, Heap and Layer in their respective `web/labs/<lab>/pkg` directories. The [package list and staging loop](../deploy/stage-wasm-types.sh) (lines 21–33,82–114) govern these inputs. The generator matches the output directory name to the supplied source ID (`crates/ember-webgen/src/main.rs:14–21,48–67`). An ID alone cannot establish the provenance of the packages.
