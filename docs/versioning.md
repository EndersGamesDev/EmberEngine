# Versioning

Ember, every game, and every lab use three-grade `MAJOR.MINOR.PATCH` versions. A version identifies shipped source; protocol, asset, loader, and directory-schema numbers remain separate compatibility mechanisms.

## Series and crates

Each independently released game or lab owns a series. Its application, core, server, and other dedicated crates carry the same explicit package version rather than inheriting the workspace version.

| Series | Crates | Initial three-grade version |
|---|---|---|
| `arena` | `arena`, `arena-bridge`, `arena-core`, `arena-server` | `31.0.0` |
| `fire` | `fire`, `fire-core`, `fire-server` | `1.0.0` |
| `kings` | `kings`, `kings-core`, `kings-server` | `1.0.0` |
| `league` | `league`, `league-bridge`, `league-core`, `league-server` | `2.0.0` |
| `end-game` | `end-game`, `end-game-core` | `12.0.0` |
| `what-is-this` | `what-is-this`, `what-is-this-boundary` | `1.0.0` |
| `julibrot` | `ember-julibrot-app`, `ember-julibrot-boundary`, `ember-julibrot-kernels`, `ember-julibrot-math`, `ember-julibrot-present`, `ember-julibrot-shader`, `ember-julibrot-worker` | `1.0.0` |
| `heap` | `ember-lab-heap`, `ember-lab-heap-boundary` | `0.1.0` |
| `layer` | `ember-lab-layer`, `ember-lab-layer-boundary` | `0.1.0` |

A lab with no historical release tag begins at `0.1.0`; a lab with a historical tag begins at that tag's major in `.0.0` form.

A lab with no launcher slot and no served page keeps its per-merge patch versions. Its first deliberate minor belongs to the change that first publishes a page players can reach, with the catalog entry and changelog-checker support for its tag in that change. A minor tag for an unserved lab would name no player release to publish.

The backticked crate list in this table is the complete manifest set for each dedicated series. Release validation reads that mapping and requires every named package manifest to declare the tag version, because checking only an application manifest can publish a series whose core, server, worker, presentation or shader crate still identifies different source.

Frozen game crates under `games/` carry the three-grade form of the major represented by their directory, such as `games/arena/v012` at `12.0.0`. They remain buildable history rather than inheriting a current series version.

A version is on ice when it is no longer live: its game bundle, glue and wasm remain frozen while its page may receive declared care. See [checks for retained versions](#checks-for-retained-versions) when changing a shared dependency or a page.

A game version on ice retains its published game, engine bundle, wasm and protocol and receives no new gameplay. Apart from the browser GPU API restriction below, care may change what its page shows and how a player reaches the game, but must not change what the game bundle observes: the bytes it receives, calls into the game with their arguments and order, storage keys and network endpoints it uses, or input events it receives. Under the declared form in `deploy/cared-pages.txt`, the page's loading adapter may deliver the same engine bytes through a counted response to the unchanged glue; this changes transport presentation, not the game's callable interface. Care excludes changes to simulation, levels, balance, game assets, protocol, controls or saved-state meaning, and excludes rebuilding or replacing the retained glue or wasm. The original publication remains readable in history and the archived branch; a cared page is a later presentation, not a claim of whole-page byte identity.

Under the [browser substrate invariant](minimum-requirements.md), the browser product must depend on no WebGPU. Retained bundles may be brought onto their own compiled WebGL2 path once admitted to declared care: make `navigator.gpu` absent before evaluation in every realm that loads the bundle's glue or wasm. For other workers, admission evidence must establish that they load neither, by reading their scripts extracted from each wasm or by a startup trace covering worker creation and loading. This is a narrow exception for backend selection, not permission to change other browser capabilities or game observations. The engine bytes, assets, inputs, calls into the game, protocol and gameplay remain unchanged; choosing an already compiled backend brings the retained game onto the product's one browser GPU path without rebuilding it. Apply this care only after evidence shows the unchanged publication reaches its first frame on GL, reaches play and completes one transition with WebGPU offered, and records its refusal behavior with WebGL2 denied. A transition is a change to another scene or level where the release has one; for a release with a single place to play, it is a new match, round or respawn, or the end of its single chapter. A version for which that proof fails or is missing keeps its original behavior and its page says so. Record the exact care and preservation evidence in the existing declaration/proof owners; [the WebGL2 design](webgl2-design.md#retained-page-care) specifies ordering, realm coverage and the per-version checks. The rest of the ice test continues to apply.

This test permits a page-JavaScript security repair only if it preserves those game observations; otherwise release a new game version. It permits an external source/help link repair, including Pong v1's precedent, but not silently changing a game endpoint. It permits a pre-game reload/retry control that cannot send game input or invoke start twice, with a static check of both failure and retry paths; it does not permit a new in-game control. For a broken shared root dependency, prefer restoring the root's backward-compatible interface; a page repair qualifies only if the same game-observation test passes. The [address book](hosts.md#3-the-address-book) already preserves old keys. These cases need their own declared care form and evidence; the download check must not become a general exemption for arbitrary JavaScript changes.

A retained slot's `version.json`, where present, continues to describe the original publication and its original page hash. Page care is recorded by the later Git commit and pending changelog entry; it does not restamp the old record or change the slot's catalog version.

Every crate that is not dedicated to a game or lab remains an engine or shared crate and inherits the workspace version. That workspace version is the `ember` series. Its starting version is `1.0.0`: an engine already used to ship thirty-one Arena release lines is production software, so a pre-release workspace version would misstate its maturity.

## Grades

The major is the release line a player sees and the launcher retains. Historical directory slots such as `v31` remain stable locators even after the catalog gains a full version. A label may say `Version 31`, meaning the most recent minor and patch in major 31, but a build stamp, tooltip, settings page, release record, or other precise identity shows all three grades.

A minor bump is a deliberate release. It always receives an annotated, signed tag named `<series>-MAJOR.MINOR.PATCH`, where the series is the game or lab id, or `ember` for the engine and workspace. Examples are `arena-31.1.0`, `league-2.1.0`, `julibrot-1.3.0`, and `ember-1.1.0`. New tags never use a bare name or a `v` prefix.

When one pull request releases several series on one merge commit, create and sign each tag just before pushing it, with one tag per push. Begin with the series with the fewest dedicated crates, ties broken by ledger order, then use ledger order for the others and cut `ember-` last: the first release can expose a commit-wide failure at the cost of one smaller series name. Wait for that first tag's release run and Pages run to succeed. After that proof, the remaining series tags may be pushed one per push without waiting for each Pages run because the release workflow retains and runs queued tags serially under its `release` concurrency group with cancellation disabled and `queue: max`, as described in `docs/branching.md`. Confirm that each push created a release run before pushing the next tag. Pushing ahead saves the Pages wait and an operator turn per series, not release-run duration; it accepts that a later failure requiring a new merge can burn every already-pushed but unpublished name. Before pushing `ember-`, confirm that every other series tag's run has finished and no release run is waiting or running. Ember's run is then alone in the group: it publishes last and takes Latest without relying on the ordering of several pending runs, and no remaining run can burn its name. Require its release run and the final Pages run to succeed. Each single-tag publication at promoted `main` nominates itself for Latest. Pages selects the newest-created tag at `main` whose release is published with exactly one Pages asset; an intermediate pending Pages run need not execute for the final site to be correct, but the final run must select and deploy Ember's asset successfully. Its download step logs the selected tag. If another series later publishes and takes Latest, bulk reconciliation from `main` nominates the unique eligible Ember tag again. A failed host check does not undo publication or promotion: repair the host and repeat the final Pages run before declaring the sequence complete. Every tag points at the same two-parent merge commit and publishes the whole site.

After a failure that affects the whole commit, a fix pull request removes and records the burned row, gives that series its next version, and re-authors every remaining pending row against a source commit in the fix pull request so each exact release line changes; cut their tags on the new merge in the same order. A failure confined to one series burns only that tag; the other series continue on the original merge. A push of several tags at once is outside this rule because the workflow is triggered by tag pushes, while the repository does not establish how the forge delivers a multi-tag push.

A release row authored in the release's own pull request names the complete tag as pending with ``tag `<series>-MAJOR.MINOR.PATCH` (pending)``, records the authored version commit as its source and uses `stamp —`. Before integration the absent tag is valid; once the tag exists, it must be annotated and target the two-parent merge commit that integrated the row, with a first parent that lacks the exact release line, a merged tree that contains it and a second parent that contains the recorded source.

After baseline migration, each merge to `develop` advances the patch grade of every game, lab, or Ember workspace series it changes. The bump belongs to the merge itself and is not tagged.

The merge establishing these baseline versions is the one-time migration baseline; the per-merge patch rule begins with the next merge to `develop`.

The next deliberate release of every series is its first new three-grade minor tag. For example, the next Arena release is `arena-31.1.0`; patch-only work merged before it advances `31.0.1`, `31.0.2`, and so on without tags.

## Release migration

Historical tags are re-issued at the same commits: `vN` becomes `arena-N.0.0`, and `<series>-vN` becomes `<series>-N.0.0`. The replacement is annotated and signed, preserves the old tag message, and names the old tag it replaces. After every requested remote has the replacement, the old local and remote tag is removed. Directory slots and launcher paths retain their historical `vN` names.

`deploy/retag.sh` remains a dry-run-by-default historical reconciliation tool whose apply mode requires a clean checkout and an explicit remote list, because replacement tag provenance is unsafe when either the source tree or its destinations are implicit.

The tag migration is complete, and the changelog check accepts only series-prefixed tag names. A series prefix makes every release tag self-identifying in the shared repository.

For a pending release, the tag is cut on the GitHub-created merge commit after the release pull request lands, and release tooling renders the public notes without the pending marker, with that peeled tag commit as their source and with `stamp r<commit count>` from `git rev-list --count` of that commit. Once the release run has published, a later documentation pull request changes `source` to the merge commit the tag points at, changes `stamp` to that deterministic value and returns the tag field to plain ``tag `<series>-MAJOR.MINOR.PATCH` ``; `published` stays absent because the publication is the GitHub release's archive rather than a `gh-pages` commit. The archive-root `version.json`, copied from source `web/version.json`, must name the same commit and `r<commit count>` version. The pending row temporarily names the authored version commit because the ledger defines a version's source as the commit its stamp names, and neither the future merge commit nor its build stamp exists while the release pull request is authored.

Release tags are created only from a `develop` commit whose exact-SHA `push` run of `.github/workflows/ci.yml` concluded `success` with all four required jobs successful. Branch and merge work prepares versions, catalog data, documentation, and migration tooling, while that workflow evidence proves the integrated commit before its tag makes it releasable.

`main` is the fast-forward-only live sequence selected by release tags. Its one-time creation at the current `develop` tip is a migration anchor that prevents hosts from reverting to months-old source; after that anchor, every advance points at a validated release tag's commit, so `main` records what is live rather than accepting integration work.

## GitHub releases

Every major and minor tag has a GitHub release generated from its `CHANGELOG.md` entry by `deploy/github-releases.sh`; the release workflow runs the script for the validated tag, while bulk reconciliation can update historical releases after their entries change. The release page is where a player reads the shipped history, so the changelog remains its single source rather than asking an operator to maintain a second history. Single-tag publication nominates its stable tag for the forge's Latest label when it points at promoted `main`, regardless of series. Bulk reconciliation nominates the one eligible tag at `main` for Latest and places it last; when several eligible tags share that commit, it nominates the unique eligible `ember-` tag for Latest and places it last, refusing a missing or ambiguous Ember choice.

### Ember releases

Ember entries live under `## Ember` only, headed `### MAJOR.MINOR.PATCH — DATE`; their release line is exactly ``no proto · stamp S · source `SHA` · tag `ember-V` `` with an optional ` (pending)`, and an `ember-` tag anywhere else is refused. `V` equals the heading version and the root `[workspace.package].version` at `SHA`; this check replaces the launcher comparison for Ember rows only. Notes are prose under that one heading, with bold labels, because a further heading ends the entry the release publisher reads.

Games keep their own versions and launcher slots. An Ember release is titled `Ember MAJOR.MINOR.PATCH` and publishes the whole site at `./`; game and lab releases also build and promote that whole site. If a tag is burned after a failed release, remove its pending row, record the burned name under Pending's integration and release process notes, and use the next deliberate version, as with the Julibrot precedent in `CHANGELOG.md`.

## Display and catalog data

Rust code reads its full version from `env!("CARGO_PKG_VERSION")`. Launcher code reads it from the selected catalog entry's `version` field. Neither source hard-codes the current version in display logic.

Every launcher version entry keeps its historical `v` slot and adds a three-grade `version`. The slot selects the stable directory; the full version identifies the build. User-facing prose derives `Version MAJOR` from the full version and exposes the complete value beside the release note or in another precise version surface.

For pre-policy launcher slots without their own tag, `version` records the latest tagged series baseline and the source stamp remains the exact build identity.

## Checks for retained versions

The [catalog](../web/games.json) marks the live slot of each game with `"live": true`. Live versions keep their existing checks, including staged browser checks. A cached copy counts as live until its slot is retired.

For a version kept available beside the live one, routine checks on a change are static. Compile and type-check the retained sources where they exist. Check the [declared page edits](../deploy/cared-pages.txt), unchanged files and references, [release ledger](../CHANGELOG.md) and catalog. Keep the published glue and wasm intact. Do not launch the retained page or client for a play, browser or handover trial. This rule leaves the automated suites that already execute retained code unchanged.

The game bundle stays frozen. [Graphics admission](retained-webgl2-admissions.md) recorded play and a transition for 45 of the 46 retained pages. Repeating manual play and browser trials on every shared change costs more with each retained release and finds few new defects in unchanged games. Comparing the published inputs and the interfaces the page uses can catch a missing import, a changed endpoint or a mismatched package directly. These checks cannot show that the game still works in a browser. If a user reports a failure, repair it under the care rules above. You may launch that version to reproduce the failure and confirm the repair.

Use the admission evidence for the corresponding publication. Missing evidence still leaves the original behaviour and disclosure in place. No new graphics admission is required, but any new admission still needs the evidence specified above.

A retained page and a key in the [hosted manifest](../games/hosted.toml) are separate things. The [hosting design](one-server-evergreen.md#2-the-contract-boundary-frozen-behavior-evergreen-plumbing) still requires server fixtures, deterministic simulation traces and frozen-client transcripts for every key. Send test frames through the current server adapter without launching an old client.
