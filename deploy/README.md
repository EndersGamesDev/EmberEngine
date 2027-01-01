# Deployment

This directory holds the scripts that build the Pages release asset, start or ship game hosts, maintain the multi-host address book, stamp releases and operate host watchdogs and timers.

The live launcher and game servers depend on these scripts for reproducible bundles, protocol-aware addresses and process ownership across Linux, Windows and WSL hosts.

Changes integrate through pull requests to `develop`; validated release tags advance the live `main` branch so Pages and hosts select the same source. The full branch and promotion contract lives in [`docs/branching.md`](../docs/branching.md).

Before a tag is cut, run `python3 deploy/check-retirement.py BASE_COMMIT CANDIDATE_COMMIT` with the full commit IDs of freshly fetched `main` and the proposed release commit. The release workflow repeats this check before building, then confirms that remote `main` still has the captured ID before promotion. It refuses any live catalog path that would disappear or become non-live, including a lab path; copying the previous release before retirement remains future work.

Use [`retag.sh`](retag.sh) for the completed historical tag migration and [`github-releases.sh`](github-releases.sh) to derive GitHub Releases from those tags and `CHANGELOG.md`. Single-tag publication gives Latest to a stable tag pointing at `origin/main`, regardless of series, and otherwise publishes with Latest false; a draft nominates none. Fetch `origin/main` before a bulk update: it nominates the one eligible annotated tag with an exact ledger entry there, or the unique eligible `ember-` tag among several, and processes that tag last; other cases refuse apply.

## Compiling and assembling Pages

Use the [pinned toolchain](../docs/plans/typed-web-study.md#generation-and-compilation) and run `npm ci` before assembly. [deploy-pages.sh](deploy-pages.sh) rejects tracked JavaScript twins or bare TypeScript for the four converted root modules (lines 80–85). It renders the source revision, stages wasm-bindgen declarations through [stage-wasm-types.sh](stage-wasm-types.sh) (lines 21–33,82–114) and compiles browser and worker projects. The [prebuilt path](../docs/hosts.md#prebuilt-assembly) still generates and compiles (lines 230–327). The declarations stay in staging.

The assembler takes tracked root and live runtime files, excluding README files, templates, package outputs and source version sidecars, plus mirror input and tests at the root. It takes League v2 art for v4. It then copies 21 named browser modules and the Julibrot worker, leaving other compiler output outside this list. It adds generated bundles and version metadata and records decoded game wasm sizes in the assembled catalog (lines 328–370,416–548). The [retained overlays](../docs/plans/typed-web-study.md#page-entry-and-retention) have separate archive comparisons, including companion HTML and the tracked art exception. Candidate graphics staging refuses a release archive (lines 86–117,556–584,640–701,1185–1437).

Only the assembled copies get cache stamps. The six game entry modules reference the shared loader. Arena also references settings and rumble. The four import-only bootstraps and League's loader preload get the same stamp. The retained helper keeps its stable API URL. Each top-level Julibrot HTML or JavaScript file needs a `?v=1` token, including the unlinked oracle. Its HTML, JSON and compressed fixture enter via the tracked tree (about 145 KB recorded without date or revision). The assembler compares module bytes with the expected transformations and checks local references including worker entries (lines 924–1184, `verify-emitted-modules.py:15–79`).

The [publication probe](check-hosts.mts.j2) uses `--hosts-js` first, then `hosts.js` under `--tree`, beside a local book or at the emitted `../js/hosts.js` for a remote book (lines 428–463). See [host selection and retries](../docs/hosts.md#11-pages-layout-and-release-assembly) for how Pages runs it against an extracted site.

[`../web/mirrors.json`](../web/mirrors.json) is the tracked list of mirror bindings that [`deploy-pages.sh`](deploy-pages.sh) merges into the assembled book, so a binding reaches players through the release rather than through the `hosts/book` branch, and [`republish-host.sh --per-host`](republish-host.sh) writes each host's mirror as `<host name>.json` so that one branch carries them all. [`ship-host.sh`](ship-host.sh) takes `EMBER_SHIP_REF` to build and stamp a named ref instead of the published commit, which is how a release puts its hosts in place before the tag is pushed.

Start with [`docs/hosts.md`](../docs/hosts.md) for the host model, use [`README-watchdog.md`](README-watchdog.md) for watchdog operation, and preserve the operational and verification constraints in [`CLAUDE.md`](../CLAUDE.md); shell behavior is pinned under [`tests/`](tests/).
