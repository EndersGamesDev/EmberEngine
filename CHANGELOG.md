# Changelog

Every version the launcher (`web/games.json`) lists, and every Ember whole-site release, in one place: what a player or a host operator would notice, and what changed the protocol. Game sections follow launcher order; the Ember section follows them, with newest releases first within each section.

**A release's source commit is the commit its build stamp names**, and each entry names the publication that establishes it, so the claim can be checked rather than taken. `deploy/deploy-pages.sh` runs `deploy/stamp-version.sh` before publishing, writing `web/version.json` — `rCOMMIT-COUNT`, the deploy's short sha and that commit's subject — and those bytes travel to the published branch with the build. A stamp reading `+dirty` means the published bytes correspond to no commit at all, and the entry says so.

**Which publication.** A frozen page is not frozen from its first publication: a hub deploy rebuilds every live page it carries, so one version can be published several times, from a different commit each time, and the first publication can even predate the protocol the launcher now records for it. The rule, applied to every row: **the source of a version is the newest publication of that version whose stamp names a commit on `main`.** A later publication from a commit `main` does not carry is recorded in the entry with its stamp and is not tagged, because a tag would pin history this repository cannot reach.

**Which stamp.** The hub stamp is one file at the root, so a publication that touches only one game leaves it reading the previous game's release. Two things outrank it, and an entry says which it used. A release that writes its own `version.json` inside its page tree is strongest: it names the full source sha and can carry the hash of the bundle beside it, which makes the claim checkable against the published bytes. Next is a targeted publication whose own commit message names the source it shipped. The root stamp is the fallback, and the rule above says which publication's root stamp counts.

**Tags.** Every release tag is annotated and signed and names its series and full three-grade version: `SERIES-MAJOR.MINOR.PATCH`, with `ember` as the engine and workspace series. Historical `vN` and `ID-vN` tags are re-issued at the same commits as `SERIES-N.0.0` by `deploy/retag.sh`; during that migration the verifier accepts either name, and the old names are then removed. A row authored in its release's own pull request uses ``tag `SERIES-MAJOR.MINOR.PATCH` (pending)``, records the authored version commit as its source and uses `stamp —` because GitHub has not created the merge commit or its build stamp yet. The missing tag is accepted before integration; once it exists, it must be annotated and target the two-parent merge commit that integrated the row, whose first parent lacks the exact release line, whose merged tree contains it and whose second parent contains the recorded source. Release tooling removes the pending marker from public notes, identifies the peeled tag commit as their source and renders `stamp rCOMMIT-COUNT` for that commit. After publication, a documentation change completes the row: `source` becomes the merge commit the tag points at, `stamp` becomes that deterministic `rCOMMIT-COUNT`, the tag field returns to plain ``tag `SERIES-MAJOR.MINOR.PATCH` `` and `published` remains absent because the publication is the GitHub release's archive rather than a `gh-pages` commit. The archive-root `version.json`, copied from source `web/version.json`, must name the same commit and version value. This retrospective change follows the ledger rule that a version's source is the commit its stamp names; neither that future merge commit nor its stamp can be named while the pull request is authored. `deploy/tests/test-changelog.sh` fully defines allowed line shapes 1–5, the heading-text rules, the positional release line, the ban on angle brackets everywhere and the ban on asterisk-only lines, so its line-oriented reader and GitHub's renderer agree which lines are entries. The `(points at …)` form remains for a tag whose target intentionally differs from a row's source. An existing tag is never moved. Releases without a tag state that directly.

For a row authored in its release's own pull request, the pending heading carries its UTC authoring date because the future publication date is unknown. The completion change that replaces its source and stamp also sets the heading to the UTC date of the tag's publication, so completed rows carry the release date.

The full evidence for every row, including the freeze commits and every publication considered, is the release ledger this file was built from.

## Pending

This is the repository's only ledger for finished work that has not yet been assigned to a launcher or Ember release; living plans keep their open work and replace completed-work narrative with a pointer here. An Ember entry takes the Pending paragraphs it releases. Entries are grouped by game or area, newest first within each subsection, and every paragraph names the merge or source commit that establishes the change.

### Typed web

The [typed web design](docs/plans/typed-web-study.md) now distinguishes generated declarations, independent exhaustive consumers and runtime input checks for each surface. It separates historical measurements from the current inventory, links the [integer rule](crates/ember-boundary/README.md#wide-integers) to the JSON choices and records the remaining coverage gaps and the admission bar for moving behaviour into Rust. The page, delivery and tool guides now distinguish editable templates from emitted modules and retained artifacts (`eb792ea5bac11e29ad1095f59c5b72e4c6aacb65`, `e224603ad8dd7edc58140bac553637d41f4549c5`, `ba4f78c625ac18bd8abc9a8ebad431d17f3aeb73`, `2a9e9dae7b367ef35da0990ca4b56903136e07be`, `e72ea2d848418c16ceded5a37e2aee54765546fd`, `24953bc40c1a9ca669899c8e59a18fde7870ec4e`).

Thirteen Arena v31 tool files and the castle voice table moved to checked templates (`5a6be807eb053fbd7a7812ad982e7d6893370718`, `crates/ember-webgen/src/lib.rs:1476–1643`). The browser drivers use DOM types and a numeric JSON view. The match driver exercises Escape and external fullscreen exit before and during a match. Its fullscreen timing assertion requires two frames after confirmation and less than 500 ms from both click and fullscreen entry before the held press (`tools/v31/browser-killshot.cts.j2:370–373,424–439,465–516`). Preparation stamps emitted modules while the historical verifier checks inline HTML, settings and the wasm package (`tools/v31/publish-arena.cts.j2:77–89`, `tools/v31/release-scope.cts.j2:13–26`). The conversion recorded matching voice data and shotgun assets and passing local suites (`deploy/tests/test-typescript.sh:1628–1642,1831–1852`). That evidence excludes real browser, network and publication runs.

The trailer and Arena v22–v25 tools moved to eleven emitted Node modules and seven browser callback modules (`22cefcdcec841409b60da0b10f58559d213045c4`, `crates/ember-webgen/src/lib.rs:1262–1474`). They retained arguments and file roles, selected live Arena types and local protocol 17, 19, 20 and 21 descriptions. The capture and look scripts handle the first press for lock after Resume (`tools/trailer/capture-gameplay.cts.j2:377–389`, `tools/trailer/probe-look.cts.j2:88–94`). Six browser callback suites and local network and media fixtures (`deploy/tests/test-typescript.sh:1823–1830`) leave real captures and public networking unverified.

League's nineteen scripts, including tests, moved to emitted Node modules (`69431544a3699865075bed692fe4b7f97fb90337`, `crates/ember-webgen/src/lib.rs:1054–1260`). Ten browser roots and a type helper use DOM libraries (`tsconfig.node-browser.json:10–20`). Nine other roots use the general Node project (`tsconfig.node.json:2–28`). The gallery uses generated online configuration while the client can still accept looser JSON (`crates/league-bridge/src/lib.rs:3–20`, `tools/league/combat-gallery.cts.j2:206`). The reported offline test results exclude browsers, private servers, public networking, GPU, FFmpeg and Windows helpers.

Four Heap and Layer pages gained checked modules and light Rust boundary crates (`08c8c738f70a7fdab5e0cf0902a194d4df635108`, `crates/ember-webgen/src/lib.rs:1005–1052`). Assembly needs the package declarations for compilation and omits the pages and bundles from its copy set (`deploy/deploy-pages.sh:230–253,328–370,473–518`).

The hub and Arena and League landings moved to checked templates (`d7fdd0ffb531faf86adfbc2fbc4902f9238e4f56`, `crates/ember-webgen/src/lib.rs:232–277`). Full assembly selects the hub and omits both landings (`deploy/deploy-pages.sh:328–370,473–486`). Separate League preparation compares the emitted landing with compiler input and refuses a direct push. Its verifier handles the emitted hub link (`tools/league/publish-landing.cts.j2:40–58,135–161`, `tools/league/prove-landing.cts.j2:178–188`). This establishes neither browser behaviour nor public delivery.

Eleven Arena v28 and v29 files moved to checked templates with selected catalog, book, wire and configuration types (`14d32c48c7e70f5f6883372a0465baf9deb56673`, `crates/ember-webgen/src/lib.rs:850–1003`). The browser project isolates DOM dependencies (`tsconfig.node-browser.json:7–9`). The conversion recorded successful syntax checks for all eleven outputs and passing book and settings fixtures. It supplied no browser, public-network or publisher preparation results.

The ten Killshot v30 files moved to emitted CommonJS with generated catalog, book and supply types and local protocol 23 descriptions (`1060432b71e7c2ac13338cec678d240fa82c6367`, `crates/ember-webgen/src/lib.rs:701–797`). The shared host declaration describes two JavaScript exports checked against their implementation (`web/hosts.contract.d.ts.j2:1–10`, `web/hosts.ts.j2:614–620`). The offline publisher and settings cases (`deploy/tests/test-typescript.sh:1818–1819,1840–1849`) leave browser, public-network and publication behaviour unverified.

The generator introduced a pinned compiler toolchain (`package.json:4–16`), separate wasm declaration staging (`deploy/stage-wasm-types.sh:21–33,91–114`) and Rust-driven declarations, schemas and a generated consumer (`crates/ember-webgen/src/lib.rs:1784–1866`). The initial implementation converted no scripts (`0fc21b6a6b41fd03211f3039acdf7a605a4296c7`, `a9464c1b94a45bfcb1c9b4d7a8ef4751b9be7d4e`, `264273a3ae511518329463876e46f6fb41971884`, `240554ab3e65fd40ca48e32b4bbc1a7f17a3552b`). The [current assembly](docs/plans/typed-web-study.md#generation-and-compilation) ships selected compiler outputs and leaves the declarations in staging.

The Rust boundary introduced directional descriptions of registered protocol, loader, catalog and book types, covering omission, nullability, Serde tags and casing and League's intersected command payload (`a9a30aca45e56b0f237c78cbd345ffab1479eafc`, `0868bd837df483c9a97a2f9a46176248d1a144a7`, `crates/ember-webgen/src/lib.rs:2056–2107,2275–2363`). The catalog test validates the real data against the generated schema (`crates/ember-webgen/tests/generation.rs:131–146`).

The original [survey](docs/plans/typed-web-study.md#scale-of-the-original-problem) counted 127 external scripts and 37 pages with inline scripts at `0cc4387ba2b77123f675ced7b83774e54cfe81a4`, plus a separate loader snapshot at `d19f70c951118d74445c42e7521363b1bb76c930`. No measurement date was recorded. The study proposed strict templates with generated types before selective Rust ownership and distinguished editable scripts from published artifacts (`6872c75c450dd9700b3f290f7d9f40ed0f30529d`).

### Integration and release process

Local checks now cover the final candidate series tip on current `develop`, replacing the per-commit runs adopted at `7f3283fd`; affected checks rerun and unchanged results retain their tested tree and reason, while checks that read history rerun on a new tip id. Selection follows files read by crates and suites, wherever those files live; uncertain mappings run that suite, and GitHub still checks the proposed merge tree. Focused commits and honest messages remain, while independent reading examines intermediate commits: without per-commit checks, a build or test failure can make bisection ambiguous or point it at the wrong commit, though first-parent bisection under the landing contract still visits only merge trees that passed the required checks. The file readers, merge rule and policy suite ownership were checked by reading; `git diff --check`, the README check, the done-list check (452 files, 0 findings) and the commit-message check (1 subject, 0 rejected) passed on the rule commit. Intermediate builds, browser behavior and CI were not verified (`878537f44969c29e4388a9e43530d8ddc08df4b5`).

The changelog, README and shader fixtures now clear inherited repository-local Git settings and stop if temporary directory creation or Git initialization fails. They could otherwise stage or commit work, change the local Git identity, disable signing, delete release tags or create a nested repository in the caller's checkout. The publisher also stops before staging if it cannot enter its working directory (`116e2c617014950fa978264c5547a29b237b0004`).

After the first tag on a shared release commit has successful release and Pages runs, the remaining series tags may be pushed one per push while the release queue runs them serially, saving Pages waits and operator turns; the Ember tag waits until all other release runs finish so it publishes last and keeps Latest. The archive comparison rule no longer claims separate builds are byte-identical merely because they share a source commit. The workflow paths, queue setting and archive command were checked by reading; cross-run archive contents and replacement of a pending Pages run were not verified (`f1dda3080eb0cfb1dff350edb71eb331db5ef41b`).

Bulk reconciliation now nominates the unique eligible `ember-` tag for Latest and processes it last when several eligible tags share `main`; among several tags, no eligible Ember or more than one makes it refuse apply. The versioning rule cuts several releases on one merge one signed tag per push, with a repair path after a burned name, and keeps unserved labs on patch versions until their first public page. The publisher's repository checks and 58-check self-test passed on the node; no release was published (`71e2ffbc128fec9aaa3a35c28a34f979c382adcc`).

The earlier release publisher change kept Pending prose out of release-entry lookup. Single-tag publication gives Latest to a stable tag at `origin/main` and otherwise publishes with Latest false; bulk apply then required one eligible annotated tag there and processed it last. Drafts nominate none. The changelog checker uses temporary files under `${TMPDIR:-/tmp}`. Node documentation, changelog, workflow, syntax and publisher suites passed; no live forge call or release occurred (`207d722fc1a06ef6df2bd300836a39c7497e50ef`, `68f48919218488b02bb71ed4a42bf49a8458e27d`, `535b451094c707d803a6bb2be3eac7ccc9ea3561`).

The changelog checker now accepts a whole-site Ember release only when its `## Ember` heading, exact four-field line, `ember-` tag and workspace version at the recorded source agree. Ordinary ledger checks refuse duplicate tag names and release lines hidden under Pending; unique temporary files keep concurrent runs separate. Existing game-slot coverage stays in place. The versioning, branching and ledger introductions describe the same entry, and the release publisher fixture reads Ember notes from a real entry without changing publication or Latest selection. Pending citations from rebased Fire Racer, Four Kings and End Game work name their integrated commits after eleven matching stable patch identities; the different pointer-release patch is named as a revised study. The node changelog, publisher, workflow and documentation suites passed on the source commits; no release tag, archive or forge publication was attempted (`262833e9`, `088564fd`).

Release preparation now extracts the assembled archive into a fresh directory, checks the served `version.json` after Pages with a guarded command chain, and defines a load, start and hosted-play walkthrough with outcomes recorded in the later ledger-completion pull request. The procedure distinguishes protocol changes and re-minted addresses from mere commit changes, states when the protocol window closes, and records the present supervision limits. The seven node documentation suites passed: README; done-lists with 0 findings; changelog 410/410; commit-messages; rulesets 9/9; workflows 47/47 through the strict shell YAML fallback; and syntax 148/148. No release, forge request, artifact download, live-host check or browser run occurred (`acf889a6`).

Release validation now refuses a candidate unless every path live in the captured `main` catalog is still marked `live: true` in its catalog, including labs. The pre-tag procedure runs the same check, and promotion refuses a remote `main` that moved after validation. The node workflow suite passed 47/47 in default and forced fallback modes, including direct catalog fixtures and an executed promotion comparison against a bare repository; the other applicable shell suites passed. PyYAML was unavailable on the node, and no release workflow run or archive-copy proof was performed. Tags on commits before this guard still run their own earlier workflow (`a28975cd82c30d303d18dc81b579536cf8fbe65a`).

The retirement design recommends one catalog-comparison script for pre-tag checks and release validation, with promotion refusing if main moved after validation. It identifies the previous archive candidate and the conditions for later copying, including retained shared art, earlier-recorded digests, transfer cost and first-retirement startup evidence. The retained-progress plan now points completed proof work to its changelog record and removes an unsupported browser observation; missing timer, archived-glue and broader browser checks are recorded in the backlog. This is documentation only. The readmes, done-lists, changelog, commit-messages, rulesets, workflows and shell-syntax suites passed on the source trees; changelog checks skipped unavailable publication history and two absent off-main source objects. No implementation, artifact validation or browser verification is claimed (`e382c463`, `1a9b73f8`).

The release validator now requires the exact jobs named by the CI workflow and rejects missing, extra, duplicate, renamed, failed, skipped, cancelled, neutral and unfinished jobs. A shared job reader binds the workflow and ruleset tests to the same names, compares its PyYAML and fallback routes when both are available, counts an unnamed job by its key, and refuses matrix, reusable-workflow and job-level conditional jobs until their release evidence is decided (`c0f4e587`).

The tracked `develop` ruleset now states the three pull-request parameters present in the live rule as read on 2026-11-29, so a replacement body does not leave them to service defaults. The merge guidance distinguishes the zero baseline review count from extra approval for unattributed changes (`0c67741a`).

The GitHub collaboration policy links the candidate-to-publication path to its owning runbooks. The pull-request contract records an independent reader and different author and reader models for agent-written work, and the policy identifies the loop account as integrator for agent-written work (`641610be`).

The pointer-release study recorded Escape's fullscreen/release/menu ladder, browser-owned combined exits, the then-proposed minimum native menu, and the then-open free-pointer control policy. Its capture inventory and live-versus-archived rollout analysis remain. At study authoring, code and platform specifications were reviewed by reading; the study claimed no implementation, build or runtime verification. Revised study: `93d20c92`; companion specification: `docs(docs): specify the escape fullscreen release and menu ladder`.

The release workflow now force-fetches the triggering tag object after checkout so annotated-tag and signature validation sees the signed annotation rather than the peeled commit materialised by the checkout action; workflow policy tests enforce the immediate step order, exact refspec and object-type proof in both parser modes, which reject missing-fetch, extra-environment and duplicate-key fixtures while accepting checkout key reordering (`21881b2c`); the policy suites now allocate fixtures through the system temporary-directory fallback, stop on allocation or empty fixture output, and give the release publisher and retag apply path the same fallback because GitHub's draft and publish jobs do not provide `TMPDIR`, preventing vacuous fixture rejections and the publisher's later draft-job abort (`6ff7e144`).

The `julibrot-1.2.0` tag was cut on `dadf381b` and published nothing. Its release run reached the release-asset build and stopped there: `deploy/deploy-pages.sh` refuses to assemble a site whose Fire source is older than the live published Fire release, and develop declared Fire protocol 1 at the time while the site served protocol 2, so the one artifact the release exists to produce could not be built from the commit the tag named. Release tags are immutable, so that name stays retired rather than being moved to a commit that can build, and the corrected release is `julibrot-1.3.0`. What makes it producible is the Fire Racer V2 integration since: develop now carries the protocol 2 source the site was already serving, so the assembly has nothing left to refuse.

The `julibrot-1.1.0` tag was cut on `0999fae7` and `9fa9b2bb` and validated by neither: the first workflow saw a peeled tag, while the second run failed the ledger's first-parent rule because `0999fae7` had already integrated the exact release line. Nothing was published under the name, and release tags are immutable, so the correction chosen then was `julibrot-1.2.0` with source `ed1c07a9`.

The release ledger now accepts a pending tag before its GitHub merge commit exists, then requires an existing annotated tag to target the exact two-parent merge that introduced the release line from a second parent containing its authored source. `deploy/tests/test-changelog.sh` is the full definition of the closed positional ledger syntax that keeps the line-oriented checker and GitHub renderer from disagreeing about hidden entries; completed Actions-era rows require their deterministic commit-count stamp except for the eight named pre-stamp Arena tags. Tag-specific validation binds the row to its series section and launcher version, and GitHub release notes select only the release line while replacing pending provenance with the peeled tag commit and deterministic stamp; the later ledger update records that stamped merge commit as the plain tag's source (`6e6fffac`). The Julibrot Lab v1 row is now completed from the publication that establishes it: its source is the merge commit its annotated tag points at, its stamp the deterministic `r2304` that the published archive's own `version.json` carries, and it keeps no published field because the GitHub release archive rather than a `gh-pages` commit is the publication (`100f43ab`).

The pull-request runbook now makes per-commit gates and wall times, pre-opening adversarial review, the fixed six-section body, strict rebase-and-recheck handling, GitHub-created merge commits, quarantined post-merge inspection, branch cleanup and pull-request participation one landing contract (`7f3283fd`); the tracked no-bypass freeze payload preserves the `gh-pages` publication record against update and deletion (`dd8a5d37`); the accompanying cross-references record the replay baseline, the live branch and tag rulesets, the `main` migration anchor, the deleted `ci-passed` ref whose replayed content remains in `develop`, the registered release credential, the frozen `gh-pages` publication-record decision and the first conforming release tag as the remaining step (`3d928323`); the changelog policy suite decides raw object presence before its unavailable off-main name fallback, rejects ambiguous or non-commit names, retains object comparison for resolvable commits and pins those paths with deterministic fixtures (`879d9cd9`). The Pages environment description now matches the deployment record: a `workflow_run` job evaluates on the default branch whatever ref its steps check out, so `develop` is the only ref a deployment can carry; admitting it is now part of the one-time environment setup, and a `main` entry nothing can match is removed beside the legacy `gh-pages` one, while the workflow's `main` checkout and its release-tag requirement remain what bind the published bytes; the migration record now reads that the first conforming release tag proved that contract rather than standing as the step still ahead (`0743989a`).

The workspace CI job now installs Mesa's lavapipe software Vulkan adapter so Ember's GPU readback tests can run on GitHub-hosted runners without a hardware GPU, and workflow policy tests require the package in both parser modes while rejecting an adapter-free fixture (`9d66b0c6`). Those readback tests now take one adapter and device per test binary instead of creating a device inside every test after concurrent device creation stalled the harness on the NVIDIA and lavapipe drivers; which lock held the threads was not established. The workspace sweep covers `ember-julibrot-present` beside every other crate under the harness's own thread count rather than splitting it into a single-threaded step (`cc119422`, `479cbc59`).

Branch integrity now leaves commit signatures optional on `develop` and `main` while the release workflow keeps allowed-key tag verification, and tracked live ruleset `22770318` permits new `develop`, `main`, `feature/**` and `lane/**` names without a bypass; branch records use the completed `feature/*` renames (`4a78db6d`).

The workspace CI job now installs `pkg-config`, `libudev-dev` and `libasound2-dev` before Rust setup so a clean Ubuntu runner can compile Ember's Linux gamepad and audio backends, the release asset job uses the same setup before compiling its native wasm-bindgen CLI, and workflow policy tests prove the workspace order and package set in both parser modes while rejecting a one-package-short fixture (`c3dc7b1e`).

Integration now lands on `develop` through pull requests whose required CI checks include the complete workspace and deployment policy suites; required approvals start at zero because CI is the merge gate and review is recorded in the pull-request body. Tracked active ruleset payloads bind those literal CI jobs to `develop`, separate immutable `main` and release-tag integrity from narrow creation and update bypasses, and block all other tags. Every `develop` push runs the complete CI workflow, including documentation-only merges, so the release gate can select the successful push run at the exact tagged SHA rather than relying on a pull request's synthetic merge SHA. Signed, annotated release tags select green `develop` commits, and the queued release workflow validates their shape, series, signature, ancestry, every dedicated manifest version, exact accepted changelog entry and the newest successful completed `.github/workflows/ci.yml` run with exactly the four successful required jobs before building the whole Pages site as one release archive, attaching it to an unpublished draft, fast-forwarding the tagged commit onto `main` and only then publishing the release; `queue: max` retains later tag runs for sequential execution, Ember tags additionally prove every shared crate inherits the checked workspace version, a failed promotion deletes its draft, and single-tag publication fails closed rather than deriving public notes from an annotation fallback. Draft creation explicitly suppresses latest-release selection, while post-promotion publication recomputes the tag's prerelease and latest metadata before making the release public. Pages waits for the release workflow to succeed and deploys that published archive at `main` HEAD; its tag lookup uses the same coarse numeric release namespace as the repository rulesets, and secondary host and design descriptions name this workflow-success trigger. Hosts follow only the fetched remote `main`; a missing remote release branch fails before the deployed marker or live servers change, and the timer preserves that failure status. Host test remotes reproduce CI's detached source shape before publishing the tested commit as a real `main` branch, so every Git version exercises the branch-shaped deployment contract. Workflow policy tests inspect parsed triggers, job keys and release dependencies, exercise the runtime tag regex against accepted and rejected tags, and prove quoted-job and permissive-regex fixtures fail even on the normalized shell fallback. The written contract now records End Game's actual `12.0.0` baseline, the historical retag tool's standing safety rule, prospective signature enforcement, the single present armored release key and its signing-subkey fingerprint, the second-key prerequisite, the external credential boundary, and ruleset activation before the first governed pull request. Legacy Pages publishers are preparation-only, trusted signing keys live in `deploy/keys`, and the hourly repository heartbeat is retired because pull requests and CI now record integration health; every repository description now treats its workflow and committed log as retired or closed rather than promising new hourly markers (`ed152c7c`, `2f3e3423`, `b76f9177`, `a8032fd6`, `86e4954d`, `0fce9805`, `6e9de077`, `7841b85e`, `0c2e54c3`, `936f9557`, `47f06884`, `832c612d`, `99cb9dd8`, `f52142ae`, `e21cf621`, `7ad7f820`, `c6971bcf`, `7ac533a9`, `62d057f0`, `e3c22108`, `4bb23da5`, `9ee338ed`, `ce764420`, `87acb1eb`, `b1cb82c5`, `573734e2`, `38001427`, `fce0c508`, `9438e0d7`, `2c6e2a89`, `76e5ac31`, `2524477e`, `5d28367c`, `6cc6260c`, `682fc471`, `1a189e46`, `b05530e7`, `01aaa5c1`, `4607565c`, `9466dd56`, `3d22eec5`).

### Julibrot projection

The [2D projection guide](docs/julibrot-lab.md) now distinguishes the running whole-grid renderer from the retained-view design. It explains when a moving picture can misplace a surface, how to tell a completed scene from a displayed one and what browser measurements would establish useful coverage. The component documents and [backlog](docs/plans/backlog.md#julibrot-math-kernels) carry the numerical evidence and remaining questions (`f0cd2fe51485e4af680f3521f502e9885cb77ff0`, `845a418d1196953d905e9995b3fea5c619f5551a`, `24e48cb8d09e6f84e5f77846e93c3b16d036e1dd`, `e74a78d96438b644b9df3f4ebba49a2787d424e9`, `74d6cb7578b28824cb26bdfce4a5bf9137f94db4`, `377788ede908935c67df368242834a54bca8d8d2`, `86bcc5d36113dc7ea5cf98972a5453fee7babf37`, `94570c9e8bd45fe1913d0e2922d3e513e87f6fef`).

The [navigation inventory](docs/julibrot/navigation-calculations.md) follows the lab’s adoption of the exact camera after the shared crate’s introduction. The app selects a base-plane pixel through a binary64 observer before updating the fixed-width view (`crates/labs/julibrot/app/src/state.rs:675–713,1547–1560`, `7604760df2b393b002d2a5f5d35906e2031b497b`, `dd47cc261ab417158e3d00bd7d1f1aa90f5a0792`).

### Exact camera

The new dependency-free `ember-camera` shared engine crate is part of the `ember` workspace series and owns checked 512-bit-ready fixed arithmetic, integer camera records, deterministic basis and scale rebuilds, all nine exact navigation and projection calculations, reversible-history invariants, transport bytes, and a release timing ceiling without adopting it into an existing game or lab (`65c8383a`, `abfd9f99`, `f77fa0ac`, `2da1c287`, `2835291f`, `dd13ac7a`, `52d7b675`, `fd519a60`, `50c319b6`, `2598d3df`, `64037571`, `7a5ccf12`, `2343336e`). Across five fixed-evaluation samples, edit measured 28,149–42,129 ns, reference displacement 355,220–435,949 ns, and combined 383,369–478,078 ns. Earlier floating-evaluation samples measured 3,580–7,960 ns for reference displacement and 24,920–63,170 ns combined; the roughly 47-fold row-9 regression remains within the 1,000,000 ns release ceiling.

### End Game v12

End Game 12.1.1 shows “Cut turned aside” on a deflection and drops the extra wound sound. With the Castellan in focus, the warning identifies his unblockable slam as he lifts the maul. As it falls, the warning calls for a sideways dodge if one is available. Combat timing and costs are unchanged. Ember 1.3.4 embeds the revised templates. The full-sweep regression reproduced the false head hit and passed after the fix. A staged Chromium run with synthetic input on the same gameplay and page code showed wounds, ordinary attack cues and blocks. It captured neither a deflection nor a slam, and audio was simulated. Both changes still need a browser check with sound (`d9ebfb60be0ce9edfe3f6464e7a78709db4c7f42`).

### End Game v11

Weight and Impact connects an upper-right-to-lower-left cut, horizontal backhand and steeper finishing diagonal through shared edge-leading sword poses. Sixteen subdivisions per 60 Hz contact tick sweep the blade and player frame against five anatomical zones and castle surfaces. Actual contact drives directional reactions, hitstop and rebound; missed cuts create no impact. Separate heavy input selects an overhead strike on the ground or a downward airborne cut that holds through landing without extra landing damage. The projected aim marker and confirmed hit label distinguish intent from contact (`9ab4fcec`).

Bounded structural scratches sit on the rendered surfaces; armor scratches follow their rigid body parts. Material-specific dust, sparks and authored sound cues distinguish stone, timber, iron and body contact. Moving gates and generated-prop proxy bounds produce transient feedback. Existing textures and generated assets are reused; target volumes remain anatomical proxies, marks are cosmetic and weapon motion is authored rather than a solved mass-and-muscle simulation (`9ab4fcec`).

All 116 core and 66 client tests, 36 JavaScript tests, 126 Pages fixtures, scoped publication preservation, README coverage and done-list checks pass. Tests include continuous two-hand reach, moving-frame blade collision, all five actual hit zones, jump-heavy timing and interruption, wall rebound, repeated reactions and the complete V10 escape route. Twenty-seven passive native views plus two focused floor-mark recaptures were inspected in 53.70 seconds of capture wall time. The final Idle browser helper takes 6.04 seconds and the native build 3.78 seconds. The WASM is 34,763,523 bytes; the worst sampled view including the bounded mark history has 270,892 submitted triangles, with 157,714,026 estimated resident texture bytes including mipmaps. Browser gameplay, physical controls, audible output, vibration and measured 5K frame pacing remain unverified (`9ab4fcec`).

### End Game v10

The Last Seal adds eight armed soldiers and hollow knights plus the two-phase One-Eyed Castellan. Timed weapon contacts, per-attack guard costs, a single committed attacker and an unblockable slam warning create recovery openings. Castle inscriptions, an ordered Sun-Wolf-Bell puzzle, the Castellan's crown and a rising west gate lead to a physical escape ending. A discovered-clue journal, persistent castle checkpoint and three finite healing shrines support the route (`2b6a5b24`).

Three SDXL/TRELLIS body bases become 18-part articulated rigs with compact RGB8 atlases; separate measured sword, spear, axe and maul models share registered mesh IDs. Bodies and weapons total 38,308 triangles, 5,159,880 GLB bytes and 18,699,288 texture bytes including mipmaps. Five cached Kokoro voice clips and an authored ambient loop add 2,816,792 audio bytes. Provenance, closed retopology limitations and portable reproduction tools accompany the assets. The final WASM is 34,721,738 bytes; 330 sampled frames peak at 270,300 submitted triangles with 157,714,026 estimated resident texture bytes including mipmaps (`2b6a5b24`).

All 102 core and 52 client tests, 29 JavaScript tests, 126 Pages fixtures, scoped publication preservation, decoded asset checks, README coverage and done-list checks pass. Actual rig, socket, weapon, gait and collapse geometry is checked at 120 Hz, and a movement-driven test completes the ordered castle route and crosses the final gate. Twenty-seven passive native pose views plus three focused reframings were inspected in 31.72 seconds of capture wall time. The final Idle browser helper takes 6.37 seconds; the native build takes 4.483 seconds. Browser gameplay, physical controls, audible output, vibration and measured 5K frame pacing remain unverified (`2b6a5b24`).

### End Game v9

Beyond the Dungeon continues after the greatsword, warden fight and broken exit chain. A rising portcullis opens the lower passage, monumental great hall, grand stair, backyard garden, castle walls and tower summit. Shared measured geometry supplies 451 solids, 88 stair treads and eight prop placements; grounded movement, jumping, guard, footsteps and discovery work across elevations. Separate portal jambs, protected outer rails, swept support and ceiling checks, and out-of-world recovery keep the connected route traversable in both directions (`47e98a90`).

Three SDXL/TRELLIS generated props add carved supports, a dry fountain and a tower entrance: 32,929 triangles, 4,601,616 GLB bytes and 9,437,160 texture bytes including mipmaps. Instanced masonry, physical surface coordinates, blended entry lighting and visibility selection accompany them. Shared PNG storage removes 6,887,552 duplicate download bytes; the final WASM is 29,442,625 bytes. Across 208 representative views the maximum is 255,264 submitted triangles, with 139,014,421 resident texture bytes including mipmaps (`47e98a90`).

All 82 core and 42 client tests, 21 JavaScript tests, 126 Pages fixtures, scoped publication preservation, asset export checks, README coverage and done-list checks pass. An independent audit passes nine offset routes, five perimeter loops and repeated standing/crouched boundary jumps. Twenty-three final passive native frames were inspected in 25.39 seconds; the passage remains byte-identical after PNG deduplication. The Idle browser helper takes 6.89 seconds and the final native build takes 3.91 seconds. Browser gameplay, physical devices, audible output and 5K frame pacing remain unverified. The castle is prepared for later inhabitants and encounters (`47e98a90`).

### End Game v8

Edge and Guard rotates the cutting edge into each descending, rising and crosswise strike, with accelerating contact and connected recoveries for all three existing input rhythms. Late buffered presses retain their partial chamber pose, both gauntlets remain on the hilt, and a held directional guard receives frontal knife hits on the strong of the sword. Blocking costs 28 stamina; a depleted guard breaks, while hits from behind and unfinished raises remain vulnerable. Mouse, keyboard, gamepad and touch share held guard, release and pause handling, with steel sparks, recoil, sound events and rumble (`9aeca184`).

All 67 core and 35 client tests, 20 JavaScript tests, 126 Pages fixtures, scoped publication preservation, README coverage and done-list checks pass. Forty-eight passive native strike, transition and guard frames were inspected in 41.49 seconds. The Idle browser helper builds the 27,832,573-byte WASM in 3.45 seconds; the native build takes 1.59 seconds. Browser gameplay, physical devices, audible output and 5K frame pacing remain unverified. Contact still uses the game's timed range and facing checks; full swept blade collision remains in the backlog (`9aeca184`).

### End Game v7

The Dread Warden replaces the primitive jailer with an SDXL/TRELLIS generated scarred character, worn leather coat, straps, pouches and boots. Conversion cleans the sculpt, repairs closed lower legs and hidden thigh coverage, removes detached fragments and fits the existing twenty-part rig. The 4,138,652-byte GLB has 20,780 triangles and 20,097,700 cloned texture bytes including mipmaps; source jobs, hashes and seven reproduction scripts accompany it (`d792d205`).

The warden shifts his weight forward before rising, plants his feet during straight full-speed pursuit, counter-rotates his upper body and braces into knife attacks. Existing contact timing, interrupted poses, controls and all four V6 voice reactions remain. Fifty-seven core tests, twenty-six client tests, fourteen JavaScript tests, shell syntax, exported-asset checks, scoped publication preservation, all 126 Pages fixtures, README coverage and done-list checks pass. Thirty-nine final passive native poses were inspected in 35.58 seconds; the Idle browser helper takes 6.37 seconds and produces a 27,821,775-byte WASM. The complete scene stays within its existing limits at 217,128 triangles and 122,499,349 estimated texture bytes. Browser gameplay, audible output, physical devices and 5K frame pacing remain unverified. The generated fingers remain partly fused, clothing uses rigid articulation and turning blends foot poses (`d792d205`).

### End Game v6

The Warden’s Voice adds four prerecorded reactions: audible cell footsteps, unlocking the gate, claiming the greatsword and the warden’s death. A twelve-second movement cooldown, once-per-life story events and a bounded event history prevent repetition and lost reactions. One-speaker playback gives story lines priority over barks and death priority over live speech; subtitles, ambience ducking, saved pause offsets, background-resume handling and respawn resets accompany the voice (`e8a7a6f7`).

Four cached CPU Kokoro clips total 404,288 bytes, with exact source transcripts, phonemes, provenance and unclipped mono PCM waveforms. Fifty-seven core tests, twenty-one client tests, eleven dialogue tests, three resolution tests, JavaScript syntax, audio waveform/hash checks, scoped publication preservation, all 126 Pages fixtures, README coverage and done-list checks pass. The Idle-priority browser helper takes 7.69 seconds and produces a 24,167,561-byte WASM. Offline dictation recovers the first two lines exactly and the remaining clauses with documented word substitutions; this is not listening. Browser playback, physical devices, audible output, vibration and 5K frame pacing remain unverified (`e8a7a6f7`).

### End Game v5

The Warden’s Knife replaces proximity damage with an enemy who wakes, stands, draws a knife, pursues around the corridor plinth and commits to a visible windup, contact and recovery. A knife strike deals 15 damage once when range, facing, height, walls, the sliding gate and dodge timing allow it. Heavy greatsword hits interrupt upright attacks; feet settle when movement stops, the chair stays behind, and death preserves a partial rise (`7d4dae50`).

The deterministic 20-part warden and knife use 11,830 triangles and a 486,824-byte GLB, with measured grips, planted-foot rise and authored gait, draw, strike, stagger and death poses. Enemy health, attack status, hit sound, camera movement and rumble accompany the fight. Forty-five core tests, eighteen client/geometry/IK/input tests, three resolution tests, JavaScript syntax, scoped publication preservation, all 126 Pages fixtures, README coverage and done-list checks pass. Eighteen passive native pose captures were inspected. The final Idle-priority release build takes 7.08 seconds and produces a 24,166,325-byte WASM. Browser gameplay, physical DualSense/mobile controls, audible output, device vibration and 5K frame pacing remain unverified; direction-specific enemy hit reactions remain in the backlog (`7d4dae50`).

Knife interruptions now retain the struck pose before blending into stagger or collapse, including a fatal hit during an earlier stagger. Flinch starts continuously, the collapsing elbow avoids a pole flip, and saved poses clear before the next attack. All forty-eight core and twenty client tests pass, including exact joint continuity at windup and contact, and twelve additional passive native interruption captures were inspected. The final Idle-priority browser build takes 7.83 seconds and produces a 24,167,864-byte WASM; browser and physical-device verification remain outstanding (`a873c796`).

### End Game v4

Weight of the Blade adds Cut, Backhand, Finisher, Overhead and Rising arcs. One tap strikes once; three quick taps select Wolf's Fang, tap-pause-tap selects Gravebreaker, and tap-tap-pause-tap selects Rising Wolf. Counted input preserves rapid mouse/touch taps, held buttons do not repeat, and valid follow-ups buffer through recovery. Damage occurs at contact, with a short impact freeze, sparks, camera movement, sound and rumble; final gate recovery completes before the chapter overlay. Both V3 gauntlets retain their hilt grips throughout the authored arcs (`d550af5a`).

Twenty-eight core tests, fifteen client/geometry/IK/input tests, three resolution tests, JavaScript syntax, scoped publication preservation, all 126 Pages fixtures, all 222 changelog checks, README coverage and done-list checks pass. Fifteen passive native strike-phase captures and one staged heavy-impact frame were inspected; real contact behavior is covered by simulation tests. The final release helper builds the 24,773,487-byte WASM in 7.64 seconds at Idle priority. Browser gameplay, physical DualSense/mobile controls, audible output, device vibration and 5K frame pacing remain unverified. Swept weapon collision and rigged enemy reactions remain in the backlog (`d550af5a`).

Sword audio consumes event counters on each animation frame before the slower HUD refresh, preserving short windup-to-contact timing. Syntax and event ordering were checked; audible output remains unverified (`7a463b2c`).

### End Game v3

Hands of the Wolf replaces the box gauntlets with 34 articulated parts, finger curl, thumb opposition and measured key/sword grips. Grounded, collision-checked approaches lead into contact, grasp, lift, stow and recovery; the key follows its ring socket, the gate waits for key withdrawal, and the greatsword lifts its shallow-seated tip clear before rotating. The generated three-asset kit is 644,048 bytes. Fourteen core tests, eight client/geometry/IK/input tests, three resolution tests, exported GLB checks, native contact captures and scoped publication preservation pass; the browser bundle is 24,757,936 bytes. Browser gameplay, physical DualSense/mobile devices and 5K frame pacing remain unverified (`21c289ef`).

### End Game v2

The Living Cell replaces the first chapter's blockout architecture with smaller beveled and chipped masonry, generated limestone and oak surfaces, recessed mortar and barred window, fitted roof timbers, layered cage ironwork, and a fully lined barrel vault. The gate and loose floorboard animate; the gate's physical aperture follows its opening. The launcher and both publishers select v2 while retaining the original v1 page and bundle (`1ca5514a`).

Seven generated furnishings add a stitched straw cot, iron-hooped bucket, shackles, torn cloth, drain, candle stool and scattered straw in a 2.22 MB / 26,308-triangle kit. Cloth, chains, flame and gravity-timed drips animate around the same traversable escape route. Six simulation tests, five client/geometry/asset-budget tests, three resolution tests, native visual captures, scoped publication preservation and all 126 deployment fixtures pass; the final 24,818,334-byte WASM builds in 6.2 seconds through the Idle-priority helper. Browser gameplay, physical controllers/mobile devices and 5K frame rates remain unverified, and cloth/chain motion remains authored animation (`cc11b1af`).

### End Game v1

The first End Game chapter runs on Ember: awaken in a wooden-floored dungeon cell, recover a key, evade or fight the sleeping warden, claim the greatsword and break the exit chain. Wolf and werewolf armor forms, a prerecorded prologue, material densities and gravity, individually varied surfaces, local torch lighting and adaptive resolution up to a 5120-pixel width accompany keyboard/mouse, standard gamepad and touch controls. The launcher entry and scoped publisher preserve the other live games; each targeted release records its source and file hashes in the game's own `version.json` (`9e664ac0`).

Validation covered six simulation tests, three client input tests, three resolution tests, 53 engine tests, 12 GPU tests, 125 deployment fixtures, offline publication preservation, sibling-client compilation and passive native visual inspection. Release WASM builds successfully. Physical controllers, mobile devices, browser gameplay and 5K frame rates remain unverified; the unrigged armor swap and supplied dragon film establish a v1 prototype, with continuous animation and photorealistic material simulation left in the backlog (`9e664ac0`).

### Killshot engineering

Killshot has a landing page at `web/games/arena/`: what the game is, its eight weapons, its three maps and its rules, and a trailer that plays real gameplay recorded from the shipped client alongside generated cinematic shots, a generated score and a spoken narration. The hub reads the catalog `landing` key for the story link and keeps a separate League link for compatibility with the earlier publisher (`web/hub.ts.j2:243–248,288–298`). The page's copy was written against `crates/arena-core` rather than the launcher's marketing line, which corrected three claims a reader could otherwise draw from it: there are eight weapons in total and the Breach-12 is the eighth rather than a ninth, slot 9 is permanently empty, and wall kicks chain between opposing walls rather than up one. The landing is outside the live version directory copied by assembly (`b85ac8d9627073ed3cff38901196a1c2425c7f0a`, `deploy/deploy-pages.sh:328–370,473–486`).

The server bot and client transport now share the network predicate that treats an interrupted read as transient, Arena's remaining core lint suppressions carry reasons or disappeared where forced lint proved them stale, and frozen protocol fixtures retain their bytes (`9918e39c`).

Arena client and server networking gained the shared interrupted-read behavior, test-only sound helpers stopped entering production builds, and the removed unreferenced backdrop and basalt files leave checked-in shipped bundle hashes unchanged (`9501ec2b`).

Stale Arena lint suppressions were removed where native and wasm forced-lint runs proved the scopes clean, with no gameplay or wire change (`49b6518f`).

The completed Trench City roadmap item is already recorded under the existing v13 release entry from source `2d521397`; its design plan now points to that released record instead of maintaining a second completion list.

### UltimateLegue engineering

League's protocol sanitizer now uses the shared network implementation while preserving its game-specific fallback word and wire behavior (`9501ec2b`).

The League server now has a positional oracle for the exact roster, live-phase and state start-message sequence, and stale League client and core lint suppressions were removed (`49b6518f`).

League's V4-touched scene and core files now match the formatter of record, every server target passes the pedantic lint gate, and its browser-only dependency is scoped to wasm without changing play (`9324f9af`).

### Fire Racer engineering

Fire Racer 1.2.1 lets the creator wait for friends in their chosen cars and press **Ready to start** as soon as the grid appears, even alone. Joiners vote automatically. If the creator leaves, the countdown starts when all remaining drivers have voted. The roster, countdown, lamps and sound follow the server on protocol 2. A fresh race snapshot can restore driving after a missed start without replaying GO. As in 1.2.0, other cars still move between snapshots after your own finish. Ember 1.3.1 includes the updated page templates. Two loopback races checked the vote and car selections. Two staged tabs confirmed the hold, matching rosters, the countdown on creator departure and focus returning to the canvas. Audible cues, the finish and hidden tabs remain unverified in a browser (`9ecc10ede919fe394cb8e87e161775e59cd582c1`).

The Fire Racer page now serves its own type. Its stylesheet opened with an `@import` of `fonts.googleapis.com`, which made it the one page on this site that asks another operator for part of itself on every load, against a deploy that otherwise assembles one tree and ships it. Seven `@font-face` rules load woff2 files placed beside the page, keeping the `font-display` and `unicode-range` the imported sheet declared so nothing about the rendering changes but the origin. Seven, not the nine the import fetched: the stylesheet selects Barlow at 400, 500, 600 and 700 and Barlow Condensed at 600, 700 and 800, and never selects the Condensed 500 and 900 that every player was downloading. The faces are Google's latin-subset builds of upstream Barlow, 156,980 bytes, deployed with the 4,377-byte SIL Open Font License 1.1 the fonts are released under, because that licence requires its notice to travel with them — 161,357 bytes added to the published tree. `deploy/deploy-pages.sh` places the directory and `deploy/tests/test-pages.sh` pins it in both its fixture and its expected tree, since a face the assembly leaves behind is a silent fallback to system type rather than an error anyone sees. `.gitattributes` marks the faces binary, so no Windows checkout can rewrite a font into something that will not load, and exempts the licence from the whitespace check, because one line of upstream's text ends in a space and a licence is reproduced rather than reformatted (`76cc7fce`).

The page's static title read "Fire Racer V2 · GT Circuit", which matched no other page; Arena's reads "Killshot · Ember" and League's "UltimateLegue · Ember". It now reads "Fire Racer · Ember". That tag is visible only until the bundle loads, after which `race.js` sets the same "name · Version N · Ember" title the other four live pages set, so the static tag was the only part out of line and the only part changed. The header is unchanged: the `V2` badge is the directory slot that `docs/versioning.md:31` keeps stable, and the `#release-version` label beside it is the version surface `docs/versioning.md:63-66` asks every page to derive from its package version, which every live page carries (`4a3fd09e`).

The fire series advances to 1.0.2. A version identifies shipped source and each merge advances the patch grade of every series it changes, and this merge changes what the Fire release ships even though no crate source moved: a player served 1.0.1 and a player served this receive different bytes. `fire`, `fire-core` and `fire-server` move together, `Cargo.lock` mirrors those three stanzas, and the launcher's live v2 slot follows, because `deploy/deploy-pages.sh` binds that entry to the package version and cannot be moved on its own. `cargo build --locked` proves the manifests and the lock agree (`99240988`).

Verification: all six shell suites pass at each of the three commits, including the changelog suite at 538/538 with the published branch present, and the one cargo gate the version bump needs reports exit 0 in 7.7 s. The page itself was proven outside this lane, by driving the assembled tree in a browser: the tab reads "Fire Racer · Ember", all seven woff2 files are served from the site with 200, no request reaches `googleapis` or `gstatic`, and the page renders in Barlow.

Fire Racer V2 is the source develop builds. The live site has served protocol 2 since `86086a2`, a commit on a branch 1030 commits behind develop, while develop still declared protocol 1 and a launcher entry to match; `deploy/deploy-pages.sh` refuses to assemble a site whose Fire source is older than the published release, so the full build could not run and the `julibrot-1.2.0` release run stopped at its release asset. The port brings distinct GT vehicle profiles, deterministic five-item combat with authoritative pickups, projectiles and hazards, contact physics, drift-charge rewards, recovery, protocol 2 snapshots and vehicle selection, and rebuilds the garage, HUD, results screen, car and circuit presentation, camera and browser audio. `web/games.json` now advertises the protocol and the GT Circuit note its own published catalogue already carried, the release entry above drops the qualifier that recorded their disagreement, and the fire series advances to 1.0.1 (`963ec8d8`, `4e8b9154`). The Pages assembly copied only `index.html` from the Fire page directory, which was the whole page before V2 split it; it now ships the stylesheet and both modules, because a static import is resolved before the importing module runs and the assembly guard against a missing module reads only the assembled Julibrot lab (`e5186e21`).

The V2 branch's other two commits are deliberately not integrated: `86086a2` adds a second, Windows-host deploy path and `f7195c0b` is its publication receipt, and the repository admits one engine and one deploy path. Leaving that path behind removed the only substituter of the page's `__FIRE_BUILD__` build stamp, so the page returns to the address book's deploy stamp and to the plain sibling-asset references the other live pages use, and it regains the `#release-version` label every live page carries. The branch's two plan documents are not integrated either, because finished work is recorded here.

All 130 Fire tests pass — 61 fire-core unit, 45 fire unit, 12 fire-server unit, 4 fire online end-to-end and 8 fire-server WebSocket end-to-end — alongside the workspace build, the workspace test sweep, all-target Clippy, the formatter check and the release wasm build. The page itself is not proven by any of that: `index.html`, `race.js` and `garage.js` have no test in this repository, and the branch's own headless-browser smoke scripts were not integrated with the deploy path they belonged to.

Fire's protocol sanitizer now uses the shared network implementation with the same fallback and bytes as before (`9501ec2b`).

Fire client and server integration tests now wait for the exact racing, readiness and disconnect states they read instead of relying on fixed startup delays (`49b6518f`).

The first bounded cross-client waits removed scheduler races from Fire's online test without weakening its assertions (`9324f9af`).

### Four Kings engineering

Four Kings 1.1.1 groups the board, turn clock and directions for the active seat. Selection, legal actions and the last move have distinct marks. A refused or cancelled entry returns to the tables with a lasting explanation. The list warns when it moves to another server and returns to the requested server when it answers again. Connection loss disables seat controls and preserves a confirmed result. Protocol 1 is unchanged. Ember 1.3.2 embeds the updated page templates. A staged Chromium check of the same Kings sources showed seven marked Hero swaps, a persistent wrong-password message, a successful retry and canvas focus in both tabs after Start. The guest played a turn with synthetic key events. Cancellation, connection loss and switching servers still need browser checks (`9e1530782af1e760db208ecb709495af4cddc380`).

Kings now uses the shared protocol sanitizer without changing its fallback or wire bytes, and its online creator waits for the two-seat waiting board before reading it, closing the observed roster/state race (`9501ec2b`).

Kings client and server integration tests now synchronize readiness and disconnect reads against the exact state transition instead of a fixed delay (`49b6518f`).

The first bounded cross-client waits removed scheduler races from the Kings online test while retaining its board assertions (`9324f9af`).

### what is this engineering

The frozen diagnostic source keeps its historical behavior while its lint annotation now states why plumbing may change without changing the hosted contract (`9918e39c`).

The diagnostic crate's client-network dependency is now wasm-only, matching its sole caller and removing it from native builds (`9324f9af`).

### Engine and workspace debt cleanup

Ember 1.3.3 adds native tests for the shared client's handling of an orderly close. The tests drain the inbox before or after closure and distinguish a refusal, an admission and a disconnect without a reply. The caller still receives a queued reply even when the progress snapshot shows only `Closed`. Connection behaviour is unchanged (`90cb6706a044cca9873c7defd84e95800bb2d553`).

The Heap and Layer lab browser builds resolve wgpu without WebGPU; their GL selection and backend check are unchanged, and browser execution was not exercised (`38828c23`, `0c16d67a`).

The engine moved scene and presentation to shared runtime templates with Rust-owned layouts, point-light arrays, bindings and constants. It retired native raw-file reload because edited WGSL could bypass the layout check (`crates/ember-engine/src/renderer.rs:405–431,763–764,983–984,2468` at `bd0e13ee969278ce9cbf62e7a77bcf09cd24fafc`). The earlier size comparison covered Arena alone, before the point-light arrays. Its configurations and limits are in `docs/shaders.md` (measurement record `2560a8957fcccb9546915b125ea0bb42a287fee4`).

The final inline transient-read copies moved onto the shared network predicate, the never-run 9 mm converter was removed, stale lint suppressions disappeared and the workspace gate remained green, closing the planned cleanup slices while leaving the two explicitly ranked follow-ups open (`9918e39c`).

Three unreferenced assets totaling 5,397,461 bytes were removed without changing shipped bundle hashes; network sanitization, digest framing and transient-read handling gained shared implementations with game-specific fallbacks and failure behavior preserved (`9501ec2b`).

Twenty-eight stale lint suppressions were removed across eleven crates and tools, each only after its applicable configurations produced no diagnostic, while helper and fixture suppressions that still carry a real reason remained (`49b6518f`).

The workspace returned to a green gate after League formatting and lint repairs, bounded online-test waits and correct target scoping for four browser-only dependencies (`9324f9af`).

The retired multiplayer prototype established the authoritative-server and client-snapshot boundary now used by the online games (`9484b7dd`).

Per-mesh textures and UVs, glTF texture coordinates, Blinn-Phong lighting, fog, the native diagnostic overlay, scene-rate controls and the now-retired native raw-file shader reload formed the completed early rendering layer at that revision (`6cbb4612`).

The offline Blender-to-glTF path established multi-mesh instancing and the first authored Arena viewmodel (`b4ccb6ac`).

The initial workspace, offscreen scene/presenter split and local Pong wasm page established the engine and its first browser game (`01d913da`).

### Servers and hosting

On 2026-09-11, three of the four live server games went a day without compatible hosts. Publication now tests reachability and exact protocol agreement for each live server game. The probe merges bound mirrors, probes candidates and ranks with the requested protocol so a live Welcome can supersede stale book data (`deploy/check-hosts.mts.j2:202–222,261–276,323–338`). Pages compiles the Node probe and runs `target/web-generated/node-js/check-hosts.mjs` on the extracted site before deployment (`.github/workflows/pages.yml:95–108`, `fa62fe63393c7bf8a8df43d1620983438d9c796b`, `6f51e38cfb0713fb2e2abb3d78d9306989952e46`, `1e289ef6b64f040d4bfa26cdb570bb2cf31b887a`). Workflow fixtures cover order and failure propagation (`deploy/tests/test-workflows.sh:1269–1283`). The probe shares the assembled host functions (`web/hosts.ts.j2:205,304,342,450`, `deploy/check-hosts.mts.j2:453,468–481,506–515`, `056f495146abbe9f2917b94648f74a4f39177b5e`), and the launcher-version test it sits beside no longer asserts a hand-maintained list of release numbers that had been failing since Julibrot 1.2.0 (`9322f99e564e39ff7960d1cb01a6bb61148bb38f`). The gate can trust the catalog because `deploy/deploy-pages.sh` now refuses a live `proto` that differs from its game's protocol crate, one that no crate defines, and one on a lab, deriving both sides from the tree so a fifth server game cannot be gated by nothing (`860209da24e9b217e1ef40706f72be407d6f3c0f`). Mirror bindings moved to a tracked `web/mirrors.json` merged into the assembled book, which also drops the stale `hosts[]` entry of every bound name — without that the book's own entry outranks the mirror and the binding changes nothing — and `deploy/republish-host.sh --per-host` writes each host's mirror as its own file on the `hosts/book` branch, refusing the one name that would write the address book itself (`20c41f38dd8a96773a7da934e35e7e1589405add`); that namespace is recorded in the branch table, the ruleset prose and the tracked request body together so the tree matches the live ruleset once the ruleset includes it (`73557cba1f89b43d16c0fdeb9f2b319ec8097ab3`). `deploy/ship-host.sh` takes `EMBER_SHIP_REF` to build and stamp a named ref instead of the published commit, validating it as a ref name before it reaches the builder as shell, resolving it once there and checking out that resolution because an ambiguous ref makes two lookups disagree silently, and comparing the stamp against it whether or not a ref was named; `check` resolves the same ref on the same freshly fetched builder, the window in which the host runs ahead of the site is printed with both commits named rather than discovered by a player, and `docs/branching.md` places that step before the tag push and proves the assembled release tree rather than the already-published site (`19e77a876f677e0f268da53cf501a5632ec23d67`, `c2e25de3397757d6c30c144f727dc3ae114b55b1`). Tracked JavaScript and JSON are pinned to LF, which the release archive's byte comparison depends on and no rule covered (`ccced801259d94828e406511389acbe181ee892b`). A silent host no longer makes the release-tree check report a game hostless on one socket: a host that stays silent is asked again, three attempts at most with pauses of 1 s and 2 s before the second and third, because the Julibrot 1.3.0 pre-tag release-tree check saw every Four Kings host time out inside a single window and every one answered on a rerun 1.3 s later, so a blip shorter than a probe reported that a site whose hosts were working had none; the pauses outlast that blip because a retry inside the window that failed would only sample it twice, a host that answers on another protocol is taken at its word the first time, and the reported line names the attempt that carried a host or, where none did, what each attempt reported (`d9ed49e18bf980162020b5783e78692a07116ad9`, `deploy/check-hosts.mts.j2:180–195,319–320,346–349`).
The dedicated public node can now receive prebuilt artifacts from the build server, start the exact server commit named by the published pages and verify the shipped set through isolated host fixtures (`1106e450`).

The Linux host tooling now runs League as a fourth managed game rather than leaving it to be started by hand: `deploy/host.sh` carries it through the same table the other three go through, on `EMBER_LEAGUE_PORT` (7783), with `league-server` and `league-probe` joining the prebuilt product set and `league_proto` joining the stamp a node with no checkout answers from, and `deploy/ship-host.sh` builds, stages and probes both so a shipper and the host it ships to agree on what a complete directory is. `deploy/host-tick.sh` enumerates the fourth game too: a dead league server was already caught through `update`'s own loop, but a dead league tunnel was repaired by nothing and the host went on republishing an address that had stopped answering. League is started with `--name` like Kings, its bind address is positional, and its probe is built from the `wsprobe` example its own crate declares and renamed to the per-game name; the loopback, public and `check` probes take distinct lobby names because the public probe retries one name for up to two minutes and a run killed mid-lobby would otherwise refuse the next attempt. The host suites cover the fourth game the way they cover Kings, including the real loopback run that builds and probes every server, the prebuilt stamp-field refusal that gates the upgrade path and a timer case that fails if the tick stops enumerating a game, and `docs/hosts.md` records the four-game host beside the 2026-09-11 hand recovery that made the gap visible (`14b37860`, `120007a6`, `9f7b7a9b`, `8a428059`, `97104139`).

### Tooling

The level editor once again constructs current `Level` values after supplies became part of the shared Arena type, restoring editor builds without changing a game release (`b252e35a`).

### Documentation and marketing

The repository shader policy now distinguishes current renderers, hosted game contracts and preserved browser publications. It documents the evidence for a port and the remaining dependencies between Heap, Layer and Julibrot. The lab note distinguishes the ported shade pass from the remaining presentation and kernel sources (`9a5ae0127b0c6425fdce92e71a98026bf972fddc`, `ac33e760920a03ca9fdb312ec9cb1c7b651546d8`, `0217fc13dd87172ab56603b9c17df446c0e41741`, `6098aa319be8b1496ad3e68ae465dec3066e9258`, `b9d00dfde4a88c897f04882b969b5e2d3817ebd4`).

The repository now has an authority-to-surface engine design reference tying simulation ownership, rendering, reprojection and presentation contracts together, with Julibrot named as the executable miniature (`4855f249`).

The backlog was rebuilt from a four-way audit so closed and obsolete rows left the living plan and every retained row names a concrete remaining gap (`7369cb54`).

The public-presence pass established the developer landing page, contribution and issue routes, heartbeat record, launch drafts, neutral article, repository metadata and the first public release; distribution that needs a human account remains open in the marketing plan (`527c2ca3`).

## Killshot (arena)

### v31 — 2027-01-01

proto 24 · stamp r2531 · source `3afa557f17b355630ccab5472b0253421c6c29d7` · tag `arena-31.1.0`

Killshot now uses WebGL2 only. If that browser floor is unavailable, the page shows a startup refusal instead of leaving a game waiting. The v31 maps, controls, Breach-12 shotgun and protocol 24 remain (`38828c23`, `0c16d67a`). In a Chromium desktop smoke on 2026-12-31, a match reached its first GL frame with WebGPU offered and absent, and the denied-WebGL2 case showed the refusal. Play beyond start, connection close during play and other browsers were not checked against the release source. This smoke used the tree merged as `924d84d2`.

### v31 — 2026-09-06

proto 24 · stamp r1511 · source `05aeea2b` · tag `arena-31.0.0` · published `0b33872b` (message)

Breach-12 shotgun: eight pellets per shell, a six-shell magazine, pump action and its own reload; slot 8 pickups and a custom starting loadout, with the existing Killshot HUD and controls preserved.

The shotgun is weapon 8. One shell launches eight server-authoritative deterministic pellets, each worth one HP, with a hard 25 m horizontal travel limit; effective damage falls off through dispersion rather than a damage curve, and an isolated pellet does not inherit the other weapons' instant headshot kill. Intrinsic spread stays nonzero while aiming down the sights and crouching still tighten it. Weapon 8 joins loot, per-life retained inventory, resupply and custom loadouts; slot 9 stays reserved. **Protocol 24** rejects a v30 client cleanly.

The page was frozen at `faa5ba09`. Between that freeze and the final tested runtime `a33c5ce4`, client audio and cache fixes and a shotgun reload-pose correction landed — near-miss cues restored on reflected and piercing segments, lobby-local projectile identity caches reset, and a magazine exchange that stays inside the first-person view. From `a33c5ce4` to the stamped source `05aeea2b`, gameplay and the tested wasm were unchanged: those two commits touch only documentation, the release verification tooling and the pinned server-only launcher, and no crate. `docs/plans/killshot-v31.md` names `a33c5ce4` (r1509) as the final runtime source; the stamp that shipped reads r1511.

Verified at the source: 434 native tests across core, server and client; strict Clippy and format; 115 checks in a real private browser; an eight-peer free-for-all, team-deathmatch and hill gate over 6,127 states with eight identical pellet endpoints on every peer. Not verified: trusted fullscreen and pointer lock, physical controller input, production load or human playtesting. Design and gate record: `docs/plans/killshot-v31.md`.

### v30 — 2026-09-06

proto 23 · stamp r1500 · source `374a8548` · tag `arena-30.0.0` · published `1a1347d9` (message)

Killshot: a LIFE and ammunition HUD, health and ammo boxes, per-weapon reload animations with a circular timer, weapon slots 1–9 retained until death, and a Classic or custom starting loadout.

Weapon ids 1–7 occupy fixed matching slots and slots 8–9 are reserved and visibly empty. Collected weapons and their remaining ammunition persist for the current life only, and everyone always keeps a safety pistol. Health boxes restore two health capped at five; ammo boxes refill only the equipped finite weapon's reserve, never its magazine; both are authoritative and respawn after thirty seconds, and no benefit means no consumption. Reload progress comes from server countdowns — the client may interpolate between snapshots but cannot grant ammunition, and switching a weapon consumes an input edge rather than generating rounds. **Protocol 23** carries the inventory, the reload remainder, the supplies and the loadout choice.

The page was frozen at `b51d3d5b`; the published bytes are `374a8548`, which aligned the deploy's live slot to v30 without weakening its guards. The reload motions animate the existing weapon meshes; no detachable magazine assets were authored for them.

Verified: 415 native tests, strict Clippy, 100 browser checks including all seven reloads, an eight-peer three-mode gate over 5,240 states with no errors, and four real WebGL2 supply captures. Design and gate record: `docs/plans/killshot-v30.md`.

### v29 — 2026-09-06

proto 22 · stamp r1490 · source `129bcac4` · tag `arena-29.0.0` · published `28d1b074` (message)

Vertical Breakwater Harbor: enterable port buildings, rooftop routes and wall-jump lanes, with sprint-crouch sliding, momentum-preserving slide jumps and chained wall kicks.

The 96 × 96 m terminal keeps its eight screened spawn pockets, three ground-route families, central hill, cargo stacks, warehouse, quay, cranes and moored ship, and gains three enterable service buildings, three stairways, two warehouse roof bridges and three four-metre wall-jump lanes. The spawn screens rise from 2.8 m to 3.4 m so the newly reachable roof edges do not expose a spawn centre; their footprints and rear exits are unchanged. Nothing is randomly placed and no rendering feature was added. **Protocol 22** carries the parkour state; the movement rules live in the shared simulation, so client prediction and the server agree on a slide and a wall kick.

The page was frozen at `67869ea5`; the published bytes are `129bcac4`, which made the protocol and client publication atomic through bound host mirrors rather than leaving a window where the book and the page disagree. Map design: `docs/harbor-v29.md`; plan and gates: `docs/plans/arena-v29-parkour.md`.

### v28 — 2026-09-06

proto 21 · stamp r1469 · source `e0c1dab0` · tag `arena-28.0.0` · published `0803a462` (message)

Personal controls: saved key bindings and mouse sensitivity, five HP with no floating health bars, head-sized headshot detection, and a three-second shield with a firing recovery and a reuse cooldown.

The combat rules are shared, so a client's prediction and the server resolve a headshot and a shield the same way. **Protocol 21.**

Published twice. The hub deploy that first carried the page was stamped r1469 `f28a145f`; the release was then re-cut on its own at `0803a462`, whose message names `e0c1dab0` — the fullscreen showcase in the v28 settings menu. That publication did not rewrite the root stamp, so the root still reads `f28a145f`, which is an ancestor of `e0c1dab0`: the message is the evidence and `e0c1dab0` is the source of the bytes now serving. That commit's verification covers 69 pure checks and 42 headless page, wasm and private-server checks; trusted fullscreen and pointer-lock permission are stubbed and are not claimed. Design and gates: `docs/plans/arena-v28-combat-controls.md`.

### v27 — 2026-09-05

proto 20 · stamp r1405 · source `256b40f8` · tag `arena-27.0.0` · published `e8a9e179`

Grounded environments: local contact shading at cover bases, warehouse corners and raised roof junctions across all three maps, with the existing sun, weather and gameplay preserved.

Presentation only — no movement, simulation, map geometry or protocol change, and no server restart. The shading is baked on the CPU and applied statically; normal maps and dynamic contact are deliberately deferred.

Verified: 717 native tests, 11 GPU regressions, strict Clippy, five wasm bundles, 41 of 41 Pages fixtures and 91 of 91 syntax checks; the shipping hash was rerun across all fifteen Harbor viewpoints and both older maps. The measured cost, including a residual 0.2-second Harbor join bake, is recorded in `docs/plans/arena-v27-contact.md` alongside `docs/environment-weather.md`.

### v26 — 2026-09-05

proto 20 · stamp r1401 · source `dae87d12` · tag `arena-26.0.0` · published `8f9f507a`

First material polish: view-dependent metal and paint highlights, matte concrete, a dry-weather sky reflection on harbor water, consistent crane paint and linear-light texture filtering.

The opt-in scalar `with_surface(roughness, metallic)` response arrives here: painted steel is dielectric, not bare metal, and neither the scalar surface nor the wetness reflection reflects scene geometry. Protocol 20 is unchanged and the running v25 server stays compatible.

Verified: 704 native tests, five GPU pixel tests, strict Clippy, all five wasm bundles, three maps in WebGL2, 41 Pages fixtures and 91 syntax checks. Design and limits: `docs/plans/arena-v26-materials.md`, `docs/environment-weather.md`.

### v25 — 2026-09-05

proto 20 · stamp r1397 · source `00982ed6` · tag `arena-25.0.0` · published `db30ce5e`

Breakwater Harbor: a hand-authored 96 × 96 m tactical port for eight players, with a moored ship, cranes, container routes, collision that holds at that size, and 4 m/s walking.

The map is built from real port references rather than generated layout: metric containers, a feeder ship, gantry cranes, warehouse openings, a secured quay, horizon scenery and map-specific daylight. Per-map prediction bounds are selected so the larger map does not inherit the small maps' limits; Trench City and Freight Yard, v24 weapon handling and the existing jump arc are all kept. The existing stance multipliers make the new walk 6.4 m/s sprinting and 2.2 m/s crouched. **Protocol 20.**

Verified: 695 integrated native tests, strict Clippy, two GPU suites, an eight-socket three-mode functional smoke, fifteen real wasm shadow views at 101 draws with no errors, and both older maps rejoined and rendered. Not verified: eight-player human balance. Design: `docs/plans/arena-v25-harbor.md`.

### v24 — 2026-09-05

proto 19 · stamp r1393 · source `1e2ec48d` · tag `arena-24.0.0` · published `f26bceb9`

Aim, settle, fire: individual weapon zoom and sight animations, aim-down-sights plus crouch accuracy, movement penalties, recovering spread, a weaker starter sidearm and slower ground movement with the jumps preserved.

**Protocol 19** carries the handling state and the recovered ground slowdown, so a peer that cannot read it would disagree about where a round goes.

Verified: 508 native tests, strict Clippy, release wasm and native builds, 35 reviewed headless rendering and input cases, and a real loopback handling and movement smoke.

### v23 — 2026-09-05

proto 17 · stamp r1293 · source `d045403d` · tag `arena-23.0.0` · published `4fba0df3`

Hands on the weapon: per-gun posed gloves and fingers, textured sleeves, and arm IK that keeps other players holding their weapons while aiming and crouching.

Presentation only — protocol 17 is unchanged, so the existing host stayed compatible and v22 stayed playable. Grip conventions: `docs/weapon-grips.md`.

### v22 — 2026-09-04

proto 17 · stamp r1270 · source `1c755fda` · tag `arena-22.0.0` (points at `d85a40fc`) · published `b52f81fb`

Skies and weather: a directional sun, cast shadows, drifting clouds, sheltered rain, fading smoke and wet-surface sky reflections.

These are shared engine features enabled through `Frame.environment`, so existing games keep their default lighting and weather stays presentation-only. Protocol 17 is unchanged; v21 stayed archived and v22 became the current protocol-17 client.

Published twice while it was the live release. The first publication was stamped r1265 `d85a40fc`, the release commit itself, and that is where the pre-existing `v22` tag sits; the second, at r1270 `1c755fda`, rebuilt the bundle, and those are the bytes the branch serves. The entry names the later one because that is what a player downloads, and records the tag's target because a tag here is never moved.

Verified at `d85a40fc`: 91 of 91 deploy syntax checks, 41 of 41 Pages fixtures, five wasm bundles rebuilt. Native and real WebGL2 validation is recorded in `docs/environment-weather.md`.

### v21 — 2026-09-04

proto 17 · stamp r1251+dirty · source `b595d60c` · tag `arena-21.0.0` · published `bc2ebdc3`

Boots: a footstep on every plant of the walk animation, a heavier and louder one at a sprint, silence while crouched at any speed, all panned and delayed by distance like the guns.

A step fires on a foot plant rather than a timer, so the cadence is the legs you can see; a crouching player makes no sound at all on every peer that could have heard them, and your own steps play quieter than a stranger's. Nothing new goes on the wire — crouch, position and feet height are already there and a walk is told from a sprint by measured speed — so **the protocol stays 17** and a v20 page still joins a v21 host.

This release's stamp reads `+dirty`: the published bytes do not correspond to any commit. `b595d60c` is the commit the deploy ran from, and the tag marks it with that caveat rather than implying a clean tree. The page was frozen at `483fc1c7`.

### v20 — 2026-09-04

proto 17 · stamp r1249 · source `46ed42bb` · tag `arena-20.0.0` · published `0c651391`

The realism pass: rounds at real muzzle velocity stopped by the first thing on their path, tracers and impacts by material driven from shot events, layered gunshots panned and delayed by distance, and the supersonic crack of a near miss.

Cover and head tests became exact on the segment rather than sampled at the tick's end point, which is what makes a 900 m/s round possible at all: at 15 m per tick the old sweep tunnelled through a 0.4 m wall. Speeds are the real muzzle velocities, with gravity on the revolver and the sniper and a sustainer on the rocket. A round now rarely survives a state, so the simulation records a shot event the tick it ends — owner, weapon, segment, what stopped it, which material, which victim, the surface normal — and the client draws from those events instead of from states. Sound is a deterministic synthesis kit with near, mid and far layers per gun, delayed by distance over 343 m/s and panned by bearing. **Protocol 17**: a v16 client draws rounds from bullet state alone and would see almost nothing fly, and it drops the shot event outright, so the frozen v19 page goes list-only against a v17 host.

Published five times while it was live, from r590 `5563d80a`, the commit that staged the page, through to r1249 `46ed42bb`, each rebuilding the bundle. The pre-existing `v20` tag sits on `46ed42bb`, which under the rule above is exactly the source: the tag agrees with the evidence, and its apparent divergence was an artefact of reading the first publication instead of the last. Design: `docs/plans/arena-v20-realism.md`.

### v19 — 2026-09-04

proto 16 · stamp r585 · source `f23ebc4e` · tag `arena-19.0.0` · published `59fccd8d`

Modes: free for all to 20 frags, team deathmatch to 30 with blue and red, king of the hill to 60 on the dock and the plinth; rounds end and restart after a ten-second pause.

The mode is chosen at lobby creation beside the map and travels by name, exactly as the map does, so the next mode is additive. Team deathmatch puts a joiner on the smaller team, spawns each side through `Level::spawns_for`, and spares a teammate from rounds, splash and blade alike. King of the hill uses the footprint the king block already hangs over. Every mode is a round: at the limit the simulation records the winner, the server announces it once, and after the pause every score, frag, death, bullet and loot block resets. All of it is stepped in the simulation, so a replay agrees on the second a round ends. **Protocol 16**: the new fields decode on a v15 peer, but that peer shoots teammates and watches rounds vanish, so the frozen v18 page goes list-only.

Published twice on the same day, first under r587 `b4df161f` and then under r585 `f23ebc4e` — a lower count, because the second deploy ran from an earlier commit, the one that staged the modes page. The second publication rebuilt the bundle, so it is the source. Design: `docs/plans/arena-v19-modes.md`.

### v18 — 2026-09-03

proto 15 · stamp r581 · source `d3e85297` · tag `arena-18.0.0` · published `9b38eb66`

Freight Yard: seven guns looted by bonking `?` blocks from below on both maps (Trench City's pads are gone), finite ammunition, a map per lobby, gamepads and rumble.

Each gun has its own speed, range, deterministic spread cone with bloom, and gravity where it applies; the sniper pierces one body and the rocket detonates on contact with a line-of-sight splash that hurts the shooter too. You spawn with the sidearm and everything better hangs in a block you have to jump into head-first — the ceiling clamp already stopped a jumping head at a box's bottom and now reports which box, and the server hands out a pool gun from a stateless hash of level seed, tick and player, so there is still no per-tick RNG state. A looted gun carries one magazine and one reserve, and death or an empty reserve returns the sidearm. Freight Yard is the second authored map, chosen per lobby. **Protocol 15, two bumps in one release**: 14 because `PState.weapon` now carries an id 1..7 where a v13 client reads a level 1..3, and 15 because Trench City itself changed under a name that did not, and a name can gate a new map but not a changed one.

This row is why the newest-on-main-publication rule is stated at the top. v18 was published three times. The first, `b1eb02f3` under r575 `bfbf6fff`, was a **protocol-14** build: `bfbf6fff` declares `PROTO_VERSION = 14` and that publication's own catalogue says 14, so it cannot be the source of the protocol-15 row the launcher lists. `d3e85297` is the first tree published as v18 that declares 15, under r581 at `9b38eb66`. A third publication, `070e4cd9`, rewrote the JS and wasm again under r583 `b9ae7bb1`; that commit is on no ref this repository can reach, so it is recorded here and not tagged, and it is the artefact the published branch serves today. The page was frozen on `main` at `3edcc1bc`, and `bfbf6fff` is the review-fix commit that followed it, applying nineteen confirmed defects — a per-player bloom counter instead of `mag - ammo`, a debounced predicted bonk, an audio backlog gate that counts state frames only, and the yard sightline driver's reach. Design: `docs/plans/arena-v18-freight-yard.md`.

### v17 — 2026-09-02

proto 13 · stamp r563 · source `9fc13db5` · tag `arena-17.0.0` · published `6735807f`

The scutum on Q, first person and on every player who raises one; the Murasama on E, a real cut.

Q raises a Roman scutum in place of the box plate, visible on every remote player whose state says shield because the protocol already carries that. E draws the sword in the operator's right fist and cuts diagonally while the rifle drops out of frame — first person only, because the protocol carries no melee state. No protocol change.

### v16 — 2026-09-02

proto 13 · stamp r561 · source `50c7c44c` · tag `arena-16.0.0` · published `5dc7e303`

One operator: the rifle the character carries, in its own gloved hands; E strikes with the butt.

Before this the player's revolver in bare hands did not match the character, who visibly carried a rifle and wore gloves, and remote players showed both weapons. The viewmodel is now built from the operator's own source: its armature carries the grip pose, so the rifle and the gloved fists come out already holding each other. Remote players hold that same rifle at the hand. No protocol change — the melee is first person only because the protocol carries no melee state.

### v15 — 2026-09-02

proto 13 · stamp r559 · source `4efe9571` · tag `arena-15.0.0` · published `599e345d`

The heavy revolver and real hands: the cylinder, hammer and trigger move.

The cylinder advances one chamber per confirmed round, the hammer cocks and falls, the trigger pulls, and the muzzle flash sits on the real muzzle, all driven from the viewmodel rig sidecar. Remote players carry the same revolver. No protocol change.

### v14 — 2026-09-02

proto 13 · stamp r556 · source `bb09f793` · tag `arena-14.0.0` · published `c03022a2`

Fullscreen: F11 on the native client, F or the button on the page.

The engine owns the window, so every ember game gets the native key; on the page F or the button fullscreens the stage and the canvas fills the screen at the screen's own aspect. No protocol change, so a v14 page plays on the same protocol-13 hosts as v13 and the v13 page stays playable.

The page was frozen at `5e56d155`; the deploy ran from `bb09f793`, which made the workstation host restart at logon.

### v13 — 2026-09-02

proto 13 · stamp r450 · source `a39481f7` · tag `arena-13.0.0` · published `f382a83a`

Trench City map and graphics update.

One authored map replaces the seeded box field, and every peer builds it identically: the server names it and `Level::named` resolves it, so the next map is an additive string rather than another bump. This is where an obstacle first gets a bottom — `Obstacle.base` makes a roof a walkable slab with a tunnel under it, and four rules read it. The city around the square is client-only decor listed in the level, so every client draws it and none of it is a collision volume. **Protocol 13**: a v12 client would predict against the seeded boxes while the server resolved against the trench city, so every wall would be either invisible or imaginary. The frozen v7–v11 pages read only the legacy address key and go list-only.

The page was frozen at `2d521397`; the deploy ran from `a39481f7`, which brought up the Windows workstation host that carried the release. Design: `docs/plans/arena-v13-trench-city.md`.

### v12 — 2026-09-02

proto 12 · stamp r439 · source `12193548` · tag `arena-12.0.0` · published `c79e1fc3`

E melee through shields, and headshots.

**Protocol 12.** The page was frozen at `8fc7800a` on 2026-09-01 and reached the published branch in the next hub deploy, stamped r437 `f9c40d62`, which also carried the renamed v0 page. It was published once more the same day under r439 `12193548`; that second publication changed only `index.html` and left the bundle byte-identical, so the code a player runs is still the r437 build while the page around it is the later one. The entry names the later publication because that is the rule every row follows, and says here exactly what it did and did not change.

### v11 — 2026-08-30

proto 11 · stamp r121 · source `671d187c` · tag `arena-11.0.0` · published `15b066e9`

Q shield: blocks and reflects.

**Protocol 11.** Published five times while it was the live release, from r99 `a0d27b26`, the commit that staged the page, through to r121 `671d187c`, each rebuilding the bundle from that day's `main`. The last one is the source: the bytes at `games/arena/v11/` were compiled from `671d187c`, whose own subject is about line endings, because a hub deploy rebuilds the live page from whatever `HEAD` it is run at.

### v10 — 2026-08-29

no proto · stamp — · source `2afec7a7` · tag `arena-10.0.0`

The SWAT operator and jumping.

Published before the build ticker existed, so no publication of this version names a commit and the source is the commit that froze the page: `2afec7a7`, "arena v10: the SWAT operator and jumping go live on the web". It was published twice; neither publication carries a stamp. The launcher records no protocol for this release or any earlier one.

### v9 — 2026-08-29

no proto · stamp — · source `3481a0fe` · tag `arena-9.0.0`

AI-built articulated characters.

Source is the freeze commit, "arena v9: articulated AI characters in the web build". Published three times, none of them stamped.

### v8 — 2026-08-29

no proto · stamp — · source `7867cabc` · tag `arena-8.0.0`

Textured graphics update.

Source is the freeze commit, "arena v8: textured graphics update for the web build". No stamp existed yet.

### v7 — 2026-08-29

no proto · stamp — · source `b4ccb6ac` · tag `arena-7.0.0`

Live server.

The commit that froze the page is "Arena v7: Blender asset pipeline, hands, ADS zoom, reloads, weapon upgrades" — the release that established the offline glTF pipeline this repository still uses. Published twice, neither stamped.

### v6 — 2026-08-28

no proto · stamp — · source `6c95cee4` · tag `arena-6.0.0`

Live server.

"Arena v6: lag-compensated hits, synthesized sound effects, Tab scoreboard". In this era the page tree was a single live pointer page: the commit for each version added its own directory and deleted its predecessor's, so the freeze commit and the release commit are one commit, and only the published branch keeps the older pages.

### v5 — 2026-08-28

no proto · stamp — · source `06201db3` · tag `arena-5.0.0`

No lag compensation, silent — archived.

"Arena v5: client-side movement prediction with server reconciliation".

### v4 — 2026-08-28

no proto · stamp — · source `9798cc58` · tag `arena-4.0.0`

No prediction — archived.

"Arena v4: first-person view, mouse look, sprint and crouch".

### v3 — 2026-08-28

no proto · stamp — · source `b4a9ad1e` · tag `arena-3.0.0`

Top-down — archived.

The first arena page, published with the games hub itself ("Games hub: version catalog, live-lobby showcase, auto-created accounts"). The shooter it points at is the drop-in arena that replaced online pong, on protocol 3.

### v1 — 2026-08-28

no proto · stamp — · source not recorded · no tag

The first web build, archived under its original path.

The launcher points this entry at `games/pong/v1/`, a directory that exists only on the published branch: `deploy/deploy-pages.sh` carries `V1_COMMIT="e7b85e8"` and materialises it from that published commit on every deploy. That is a publication commit — its tree holds only `.nojekyll`, `index.html` and `pkg` — not a source commit, and the build ticker did not exist yet, so nothing in this repository names the commit these bytes were compiled from. No tag, for that reason.

### v0 — 2026-09-06

no proto · stamp r1469 · source `f28a145f` · tag `arena-0.0.0` · published `92320cb1`

The original local game — the pong classic. Two players, one keyboard, first to 7; the paddle simulation runs entirely in the client and there is no online pong.

The page itself is older than its arena path: it entered as `web/games/pong/v2/index.html` with the games hub at `b4a9ad1e` and was renamed under `web/games/arena/v0/` at `11d6ab2d`, "rename: move pong lineage under arena paths". That rename is also why the launcher has no arena v2: the number belonged to the pong lineage and was not re-used. v0 is not frozen — the paddle simulation ships inside the arena bundle, so every hub deploy rebuilds this page too. Twenty-five publications, the newest with an on-`main` stamp being r1469 `f28a145f`, which is what serves.

## End Game

### v12 — 2027-01-01

no proto · stamp r2531 · source `3afa557f17b355630ccab5472b0253421c6c29d7` · tag `end-game-12.1.0`

End Game now uses WebGL2 only and keeps a visible startup refusal when that floor is unavailable. The v12 parry and castle chapter remain (`38828c23`, `0c16d67a`). In a Chromium desktop smoke on 2026-12-31, Begin reached GL drawing with WebGPU offered and absent; denied WebGL2 showed the refusal and its capability. Play beyond start and other browsers were not checked against the release source. This smoke used the tree merged as `924d84d2`.

### v12 — 2026-09-09

no proto · stamp — · source `e8af2e30809053f1d67f0d57476cde5969c34f24` (not on main) · no tag · published `bce6ca2b6850ec82bf769f2845fc6ab69223997a` (release stamp)

Parry and Impact gives the guard a timed answer. Pressing guard opens a 120 ms window, tap or hold; a strike arriving inside it is deflected rather than blocked, costs 22 stamina instead of the weapon's 22–38, wounds nothing and staggers the attacker. A guard already raised when the blade lands still blocks at the weapon's own cost, so holding and tapping are different answers to the same strike. A deflection locks the guard for 500 ms, which is what stops the parry from replacing the block. The warden's knife and every castle weapon route through the same window.

Sword soldiers and the One-Eyed Castellan turn a player's cut aside while their own blade is winding up, once every 1.2 seconds; spear soldiers and hollow axe knights cannot. A deflected cut draws no blood and spends the swing the attacker was winding up. The HUD names the open window, the deflection and the remaining cooldown beside the existing guard state, with a brighter ring than a block, and the shortcut line teaches tap-to-parry. The castle collision layout gains rotated cover bounds and box-to-box overlap as available primitives.

The parry is wired into play and covered by tests on both halves of the exchange: 126 core, 67 client and 38 JavaScript tests pass, up from 119, 66 and 36. The published WASM is 35,565,943 bytes. What the v12 commit's own message claimed but this release does not carry: there are no ceramic or bone impact materials and no new particle effects, because those names appear nowhere in the engine, and the rotated cover bounds are defined but called from nowhere, so no castle geometry uses them yet. Browser gameplay, physical controls, audible playback, vibration and measured frame pacing remain unverified.

### v11 — 2026-09-08

no proto · stamp — · source `2dae79206c564b91837473c65c039c7d21472827` · no tag · published `e0a4a7b74d8456f3696356a36cd84493a0ab6a2c` (release stamp)

Weight and Impact focuses the greatsword combo, aimed body zones, a separate jumping heavy attack and visible hit reactions.

### v10 — 2026-09-08

no proto · stamp — · source `ffe576b58c333517f8c5ff3e9f24483b00b0c507` · no tag · published `43d5d806c439f2b1e01a486c89df0f0fbf6122fa` (release stamp)

The Last Seal populates the castle with armed enemies and a cyclops Castellan, and connects its clues to a final escape.

### v9 — 2026-09-08

no proto · stamp — · source `6cf7e07aa0acdce01e7e1a1953a130c61967e1b4` · no tag · published `f7aa1a7f625c31b7e60de6b62a907b31897dc8a5` (release stamp)

Beyond the Dungeon opens a connected castle route through a basement hall, great hall, garden, battlements and climbable tower. V8 sword combat and blocking remain.

### v8 — 2026-09-08

no proto · stamp — · source `47c944f9773a7a30cd0525db0d9eb87c0d8f1f1a` · no tag · published `0d37d956a9913735fd14a3b4a7bcdf1d245a76da` (release stamp)

Edge and Guard aligns sword cuts with the sharp edge, connects combo transitions and adds directional blocking. The generated V7 warden and V6 voices remain.

### v7 — 2026-09-08

no proto · stamp — · source `2f199f71f8210138b0047ca16dc5123ef81c89a6` · no tag · published `890dd6c62eac9cd4caba2aa0df4467deb70515e4` (release stamp)

The Dread Warden redesigns the jailer with a generated textured character and more grounded rise, pursuit and knife animations. V6 voice reactions and V1–V6 releases remain available.

### v6 — 2026-09-08

no proto · stamp — · source `b7a6b00c09bd36e7122b8f5ff90b9b9a8f27a343` · no tag · published `67025a3a608ce49a4e1a3e42572c9b891c56c13f` (release stamp)

The Warden’s Voice adds spoken reactions to noisy movement, the unlocked cell, claiming the greatsword and the warden’s death. Subtitles accompany the four lines, movement barks have a cooldown, and V1–V5 remain available.

### v5 — 2026-09-08

no proto · stamp — · source `c79a32cd7706a141d5fff6d3dcb9ed29e4298a1d` · no tag · published `1a1080695f9f9f0d35bff2477843a57ce1e5fb69` (release stamp)

The Warden’s Knife replaces the seated guard with an articulated enemy who rises, draws a knife and pursues the player. Telegraphed knife attacks resolve damage at contact and recover before repeating; V4 sword combos and the complete V1–V4 releases remain available.

### v4 — 2026-09-08

no proto · stamp — · source `f6fd41399a943c6dd91e9e4689f6ff1d377c5d44` · no tag · published `f562dc067175ed5f22b357ab9439c589307fad74` (release stamp)

Weight of the Blade adds five directional greatsword arcs, single strikes and three buffered rhythm combos, with contact-timed damage, impact pauses, sparks, sound and controller feedback. Both articulated gauntlets stay attached to the shared hilt; V1, V2 and V3 retain their published pages and bundles.

### v3 — 2026-09-08

no proto · stamp — · source `91e5f93a7d28fa0e25e19ab30a56161034e45816` · no tag · published `bd21d0f45100d1f33195c9ebead0c41843270477` (release stamp)

Hands of the Wolf adds articulated gauntlets and contact-timed floorboard, key, lock and two-hand greatsword interactions. The launcher retains V1 and V2 alongside the new release.

### v2 — 2026-09-08

no proto · stamp — · source `48a37a7115b5cab12f6162752f711d59edc6df89` · no tag · published `e36d50bede1d46a543199c61cfd32cc45a6bafdb` (release stamp)

The Living Cell adds generated stone and timber surfaces, fitted masonry, detailed furnishings, and animated chains, cloth, gate and water. The release-local stamp and hashes identify the preserved 2.0.0 bundle.

### v1 — 2026-09-08

no proto · stamp — · source `9f4acfbf96484714efd06f47e784e96a110f8879` · no tag · published `d5710a94593320494f7e07342932118c22d55523` (release stamp)

The Awakening introduces the first Ember dungeon chapter, wolf armor, greatsword, material physics, torch lighting, and keyboard/mouse, gamepad and touch controls. The release-local stamp and hashes identify the preserved 1.0.0 bundle.

## UltimateLegue (league)

### v4 — 2027-01-01

proto 2 · stamp r2531 · source `3afa557f17b355630ccab5472b0253421c6c29d7` · tag `league-2.1.0`

League now uses WebGL2 only. A missing floor shows a startup refusal with a Return to lobby control; the Crystalforge lane and protocol 2 remain (`38828c23`, `0c16d67a`). In a Chromium desktop smoke on 2026-12-31, practice reached GL drawing with WebGPU offered and absent, and denied WebGL2 showed the refusal. Play beyond start, connection close during play and other browsers were not checked against the release source. This smoke used the tree merged as `924d84d2`.

### v4 — 2026-09-07

proto 2 · stamp r1799 · source `bc7baa80` · no tag · published `68b6eea8` (release stamp)

Crystalforge readability pass for lane and goal silhouettes, V4 feedback overlay and authoring polish built from existing gameplay.

This release is protocol-preserving and does not change movement, damage, healing, cooldown, economy or match mode rules.

Released 2026-09-07 from main `bc7baa80` (r1799), which completed the V4 ground treatment, feedback overlay, keyboard navigation and release integration after the visual groundwork at `70d4263f` and the Clippy cleanup at `38e58be2`. The V3 server on port 7784 is reused unchanged (league-core and league-server byte-identical to `cf4a95f0`, proven by the publisher's compatibility guard); the client bundle is `league_bg.wasm` sha256 `0e31cf22e8bd7990…`. Second ground pass: the lane paving is a seamless non-mirrored tile (its cross seam regenerated by one SDXL inpaint job), the garden is a darker jade block with periodic mottling, the sun is cooler and the hearth and Court spires taller with unchanged footprints. Feedback module clippy-clean; the Escape menu's Tab cycle reaches the sound inputs. Main CI 34126155702 and Pages deployment 34126489361 passed. The separate landing publication is `b11fdf73`. Proof: prove-live passed (11 public files byte-identical, 30 frozen files unchanged, real public 1v1 and 3v3 through wsprobe healthy on protocol 2 in 0.58 s and 0.42 s, 14.1 s total); prove-landing passed (CDN bytes of the landing match the source, 4 s); Pages deployment 34126489361 succeeded at 13:19:04Z. Known limits: a faint soft band recurs along the lane every 5.4 units; the heal cue never fires for the healed player because heal events carry unit 0; the bottom bar overflows below about 410 px as in V3.

### v3 — 2026-09-07

proto 2 · stamp — · source not recorded · no tag

Right-click movement and attacks, bindable attack-move, ability animation takeover, saved bindings, fullscreen controls and a complete new-player guide made this the first protocol 2 League build.

The repository records the V3 page tree at `1c8dde39`, its authoritative attack-move foundation at `3381e495` and its launcher promotion at `82c960bd`, while the release plan records the locally tested bundle hash. Those sources establish what was prepared, but not what reached Pages: the repository carries only the `league-v1` and `league-v2` tags, and its fetched `refs/remotes/pages/gh-pages` tip `b01bd38d` has no `games/league/v3/` tree. No published source stamp or V3 tag can therefore be evidenced from the repository, so this entry records neither rather than inventing them.

### v2 — 2026-09-06

proto 1 · stamp r1592 · source `2bc7dc98` · tag `league-2.0.0` · published `b01bd38d` (release stamp)

Crystalforge: five fleet-created champions, a textured garden arena, distinct combat animations, a redesigned HUD and saved keybindings.

A visual overhaul, not a rules change. The five champions are generated, reviewed and textured models; the arena is an elevated garden in weathered ivory, aged bronze, luminous turquoise and amber crystal, with three ground surfaces and three props, about 7.2 MB converted. Forty-two original emblems cover abilities, spells and items, and the art manifest keeps each generator prompt, seed and hash. Combat gains twenty individual Q/W/E/R cast designs and five projectile, strike and impact families, drawn from the engine's existing meshes and alpha particles; champion bodies recoil, lunge or hover on authoritative attack-start events, and that displacement never moves a health bar, a selection ring, collision or the authoritative unit position.

**Protocol 1 is retained**, deliberately. The new wire fields are presentation metadata — `ProjSnap.champ`, `Fx.champ` and `Fx.ability`, absent defaulting to the generic value, an effect kind announcing an accepted cast, and one spare bit in the auto-attack field beside the existing crit and spell bits. A v1 peer ignores all of it and applies the same gameplay rules, which is the test this repository applies to a bump: an old peer that plays a *different* game needs one, and an old peer that merely draws less does not. Cooldowns, damage, mana, hit tests, RNG and movement are unchanged and still authoritative.

The release carries its own stamp beside its page: `games/league/v2/version.json` names r1592, the full source sha and the SHA-256 of the bundle, and the published `league_bg.wasm` — 13,380,924 bytes — hashes to exactly that value. The publication's own message agrees, and as with v1 the root ticker does not: it still reads r1511 `05aeea2b`, because a targeted publication does not rewrite it. `2bc7dc98` is the commit that fixed the last thing standing in the way: the shared Pages assembler was hardcoded to League v1, so it now selects the validated live catalogue path and copies that version's complete UI and art tree while retaining the other League versions.

Verified at the source: 54 core presentation tests and core Clippy; 31 integrated client tests covering all twenty cast designs, five attack families, body poses, finite transforms and mesh validity; 8 server checks; and the actual wasm passing 104 gameplay and lobby checks, 46 interface checks and 42 binding checks across five champions, 1v1 and 3v3 practice, two-player online play, inventory, abilities, persistence, invalid saves, nested menus, Tab navigation and a narrow screen. Renderer-heavy suites must run sequentially — a concurrent run failed a fixed-delay keyboard assertion. A draft defect was found and fixed: a rejected or unconfirmed pick now resets card and detail together and keeps its feedback visible until a fresh choice is sent or acknowledged, proven by a controlled first-pick-drop test with no automatic resend. The combat gallery's eleven renderer checks use authored mocked fixtures and are visual evidence, not gameplay tests. `docs/plans/ultimate-league-v2.md` ends at a candidate checkpoint saying v2 is not yet live; the launcher and the published branch both now carry it as the live version, so that checkpoint is behind its own release. Design and gate record: `docs/plans/ultimate-league-v2.md`.

### v1 — 2026-09-06

proto 1 · stamp r1554 · source `4e069d5a` · tag `league-1.0.0` · published `468eb61d` (release stamp)

First build: one lane, five champions, a draft with rune pages and summoner spells, courts, cores, a shop, and bots. 1v1 and 3v3, online or against bots.

One lane along X with a core at each end; killing the enemy core wins. Two courts, one on each side of the lane, are the objective: the team that lands the killing blow takes gold and a timed boon — damage from the north, ability haste and gold from the south. Minion waves march every thirty seconds, champions level to twelve on last hits and passive experience, and eighteen shop items across three tiers fill six slots. A rune page is any three of eight, saved per browser and chosen in champion select; two summoner spells are picked at the same time. Five champions, three of them with authored kits, and picks are unique within a team but may be mirrored across teams, so all six seats draft from a roster of five. An unfilled or disconnected seat becomes a deterministic bot. **Protocol 1**, the join gate being exact equality as everywhere else in this repository, on its own port and its own address-book keys.

Everything is server-authoritative — the client never simulates an ability — which is why the `f32` transcendentals in movement and aim cannot desync a peer: only one peer simulates. The only randomness is `hash(tick, who, salt)`, so there is no per-tick RNG state. The client is a top-down camera and procedural meshes; every piece of text — HUD, shop, champion select, rune pages, scoreboard, minimap — is the page's, because the scene pass draws none.

The title ships spelled *UltimateLegue*; that is the product name under game id `league`, not a typo awaiting a fix.

This is the first release in this repository to carry its own stamp inside its page tree: `games/league/v1/version.json` names r1554, the full source sha and the SHA-256 of the shipped bundle, and the published `league_bg.wasm` hashes to exactly that value. The publication's own message agrees. The root stamp at that publication does not: it still reads r1511 `05aeea2b`, the Killshot v31 release, because a targeted publication does not rewrite it — which is precisely why a per-release stamp outranks the hub's. The page tree entered the repository earlier, at `7ef5bf53`, as an unfinished import; `4e069d5a` is what was built and served.

Verified at the source: 47 core tests and all-target core Clippy, all twenty abilities, economy and assists, revival and buff timing, projectile and zone serialisation, real two- and six-player WebSocket matches, and ten complete deterministic bot matches, all finishing. A regression fixture pins the core's retaliation: three level-one champions lose an unescorted assault at 17.3 s leaving the core at 325.7 HP, and win in 12.4 s with one minion wave escorting — which shows the escort changes the outcome, not that no early dive can succeed. Deliberately absent in v1: wards and vision, towers beyond the core, client-side prediction or rollback, item recipes, rune trees, spectators, and mid-match disconnect restore. Design and release record: `docs/plans/ultimate-league.md`.

## Fire Racer

### v2 — 2027-01-02

proto 2 · stamp r2614 · source `388c7cedc7b407fa97281b7d8b65187d3dc288ed` · tag `fire-1.2.0`

Steering in the chase view now follows the requested direction: while driving forward, A or Left turns the nose left and D or Right turns it right; in reverse the tail follows the steering direction. The fix is in the page's key and stick mapping; the car simulation, AI, server and protocol 2 are unchanged, so an open 1.1.0 page keeps its old steering until it is reloaded (`b034da998459b05075857f2273aaed0cfc569cea`). A staged build of `73041b56b14e5cee3612d5baab8146d7301af7b6` checked in Chromium Practice on 2027-01-01 saw synthetic A turn left and D turn right, where the published build turned right for A. Stick input, reverse, a physical keyboard, online play and other browsers were not checked in that browser run.

### v2 — 2027-01-01

proto 2 · stamp r2531 · source `3afa557f17b355630ccab5472b0253421c6c29d7` · tag `fire-1.1.0`

Fire Racer now uses WebGL2 only and shows a startup refusal when it is unavailable. The GT Circuit garage, rematches and protocol 2 remain (`38828c23`, `0c16d67a`). In a Chromium desktop smoke on 2026-12-31, a practice race reached GL drawing with WebGPU offered and absent, and denied WebGL2 showed the refusal. Play beyond start, connection close during play and other browsers were not checked against the release source. This smoke used the tree merged as `924d84d2`.

### v2 — 2026-09-05

proto 2 · stamp — · source `86086a2` (not on main) · no tag · published `80cf00ef` (message)

GT Circuit V2: three vehicles, tactical items, contact physics, garage and rematches.

That is the release the published branch serves, and the note its own published catalogue carries. It was cut at `80cf00ef`, whose message names `86086a2` — a commit present in this object store but outside the integration history — so the bytes now serving can be tied to their source without making that source eligible for a release tag. There is no `fire-v2` tag because the integration line cannot reach its target. Two later publications, `917847ce` and `708d7265`, preserved those bytes rather than rebuilding them: a peer-preservation fix and an exact-LF retention fix, each carrying the root stamp of the hub deploy beside it.

**The launcher has caught up with the published release.** `web/games.json` described fire v2 as protocol 1, "castle circuit, drift + boost, online lobbies" — the earlier v2, first published on 2026-08-31 at `15b066e9` from r121 `671d187c`, with the 920 m gothic-bailey circuit, the handbrake that breaks traction to drift and three boost charges. The published catalogue at `80cf00ef` moved the entry to protocol 2 with the GT Circuit note and the launcher did not follow, so the release line above carried both values side by side for as long as they differed. They no longer differ: the V2 source is integrated and `web/games.json` advertises protocol 2 with that note, which is why that line now states one protocol. `main` keeps the older entry until this work reaches it.

### v1 — 2026-08-30

no proto · stamp r109+dirty · source `ebe380e0` · tag `fire-1.0.0` · published `ca84aa83`

Archived — the first build, before the castle circuit.

The page was frozen at `5e240574`, "Add fire racer game — 8-player car racing". Published once, from a dirty tree, so as with arena v21 the published bytes correspond to no commit exactly; the tag marks the commit the deploy ran from and this entry records the caveat.

## Four Kings

### v1 — 2027-01-01

proto 1 · stamp r2531 · source `3afa557f17b355630ccab5472b0253421c6c29d7` · tag `kings-1.1.0`

Four Kings now uses WebGL2 only and shows a startup refusal when it is unavailable. The four-corner board and protocol 1 remain (`38828c23`, `0c16d67a`). In a Chromium desktop smoke on 2026-12-31, hotseat reached GL drawing with WebGPU offered and absent, and denied WebGL2 showed the refusal. Play beyond start, connection close during play and other browsers were not checked against the release source. This smoke used the tree merged as `924d84d2`.

### v1 — 2026-09-02

proto 1 · stamp r1469 · source `f28a145f` · tag `kings-1.0.0` · published `92320cb1`

First build: within-class card swap, 15-second turns.

Four-corner chess on a 10 × 10 board — king, queen, two rooks, two bishops, a knight and seven pawns per corner, plus two legends. The Joker teleports between mirror tiles, is re-placed anywhere every fifth turn and captures on exactly one tile, its front-left. The Hero sleeps in the corner until it trades places with one of your pawns and wakes as a rook-plus-knight. Pawns march forward or left and capture on three diagonals, so a corner formation is never a wall. One action per turn, three timeouts and you are out, last king standing wins.

The page was frozen at `1c07df06` and first published at `fef6d6ff` from r383 `2268ba18`, "Deploy the Four Kings page and the hub catalogue" — the release event, and the date this entry carries. Because the page is live it has been rebuilt by every hub deploy since; the newest, r1469 `f28a145f`, is the source of the bytes now serving. Rules and architecture: `docs/kings-design.md`, `docs/kings-rules.md`.

## what is this?

### v1 — 2027-01-01

no proto · stamp r2531 · source `3afa557f17b355630ccab5472b0253421c6c29d7` · tag `what-is-this-1.1.0`

What Is This now draws its 3D progress bar through the shared WebGL2 renderer without WebGPU compute. Its eight stages report CPU, presentation and Julibrot measurements inside schema 1; the page offers a report and submission remains optional. A missing WebGL2 floor is reported plainly while the other stages continue (`c56d6c05`, `71e097f9`). In Chromium 156 on 2026-12-14, a build of `71e097f9` showed the loss text when context was lost during rendering, between runs or during initialization; the other stages and download remained available, and a fresh canvas completed a later run with 20 frames. Narrow windows were not checked in that observation. In a Chromium desktop smoke on 2026-12-31 of the tree merged as `924d84d2`, with WebGPU offered the run completed every stage; with WebGPU absent its WebGL2 stage completed; with WebGL2 denied the other stages completed and the report was offered. The download was not exercised, Submit was not pressed, the embedded Julibrot frame was not denied WebGL2, and other browsers were not checked against the release source.

### v1 — 2026-09-04

no proto · stamp r1469 · source `f28a145f` · tag `what-is-this-1.0.0` · published `92320cb1`

Nine-stage diagnostic suite, now with a Julibrot fast-slide test; report submission remains optional.

Fixed wasm CPU and timing kernels, floating-point and feature fingerprints, and a run that continues when a probe is unavailable. The complete report can stay on the device; sending it to the server is a separate, explicit choice.

The first publication, `070e4cd9`, was stamped r583 `b9ae7bb1` — a commit that is in this repository's object store but reachable from no ref, the deploy having been run from a working branch whose change reached `main` as a different commit with a different tree. Nine publications later the page has been rebuilt from `main` proper, and the newest with an on-`main` stamp, r1469 `f28a145f`, is what serves and what the note above describes. That is what the tag marks; the dangling first stamp is recorded here and is not tagged.

## Julibrot Lab

### v1 — 2027-01-02

no proto · stamp r2614 · source `388c7cedc7b407fa97281b7d8b65187d3dc288ed` · tag `julibrot-1.5.0`

The status names the picture actually displayed, including a held scene or a clear view. Perspective dragging keeps a grabbed point under the pointer and retains a readable horizon refusal until the next successful edit. Presentation and frame copies now bind to the warp actually drawn; the control page and driver refuse an older lab module before startup; and page faults or wasm traps reach the failure status. The worker and page use module and wire ABI 4 together; only the version number changes on the worker wire (`3a5ff5f948b4b3523726bc662d7ace6f7b6aadf8`, `979c9e3a1ba80972ff6867e226d7d6a5be25d646`, `711f1fe830e88eb93ddbeaab77c33a292852569e`, `008ec204223942dd61513ee39bb891a33c09868c`). Staged Chromium checks on 2027-01-01 saw the displayed-picture status, a real perspective drag ending about 0.15 CSS pixel from the pointer after beginning about 0.16 from the grabbed point, and the later build's horizon explanation persisting through scene replacement. Other browsers, touch, device loss and direct surface copying were not checked.

Covered-relief measurements expose a misplaced retained surface, a hole when that surface is rejected, and an age-marked held view that clears before recovery; they do not change the renderer or page interface (`33639e8dc5a16ad3a229daaff90e7089ceaad9b7`, `8d34beb04c7d5b5dcf7a5c2f2c67d861da459b88`). A staged Chromium run on 2027-01-01 reproduced the probe's colour change and visible hold marker, but its animation callbacks later starved, so the recorded waits are not display timing. Other browsers and a healthy-foreground repeat were not checked.

### v1 — 2027-01-01

no proto · stamp r2531 · source `3afa557f17b355630ccab5472b0253421c6c29d7` · tag `julibrot-1.4.0`

Julibrot's browser build now excludes WebGPU while keeping its existing WebGL2 selection and floor check. The slice viewer, deep navigation and relief zoom remain (`38828c23`, `0c16d67a`). In a Chromium desktop smoke on 2026-12-31, the page requested WebGL2 contexts with WebGPU offered and absent and showed its floor refusal when WebGL2 was denied. It logged no backend line; navigation beyond start and other browsers were not checked against the release source. This smoke used the tree merged as `924d84d2`.

### v1 — 2026-09-11

no proto · stamp r2304 · source `a322c11f` · tag `julibrot-1.3.0`

Deep navigation keeps retained and pending views anchored as sampled-reference frames arrive, while relief zoom transitions preserve covering imagery and GPU scene completion remains reliable on slower software adapters.

Native Julibrot GPU scene waits now use a 120-second wall deadline with one-millisecond cooperative sleeps, allowing shared software Vulkan adapters time to complete while preserving scene assertions and reporting scene, poll and elapsed-time diagnostics; poisoned GPU test mutexes recover so an earlier failure cannot mask a later test's result (`d5503c16`, `5f23617f`).

Accepted references now carry their own generation identity through presentation, so retained and pending poses consume each reference shift exactly once even when navigation published the centre revision first; the rebase converts from the accepted view's pixel scale before reprojection, preventing deep cursor anchors from stepping as fast, sampled-reference and deterministic frames arrive. Exact-camera reversibility remains open: after sampled-reference acceptance, the deep-shallow-deep round trip pins a 1224.86-pixel residual at exponent 54 without blaming centre narrowing—the controller starts at 1,024 bits and only widens—until `ember-camera` replaces the F32 plane-and-scale edit ceiling (`a2522738`, `50147fa1`).

Julibrot now renders its first production WGSL template while creating the shade pipeline, deriving the real palette layout, enum values, binding slots, status sentinels and diagnostic colours from CPU-side Rust metadata and validating the result with Naga (`a5d81b2a`).

Round three opened with one engine-neutral vocabulary for tile content, render and source identities, signed source rectangles, mesh handles, paired value and reconstruction spans, residency, quality, invalidation and a versioned 512-byte pose-header ABI. Kernels now own those records and Present re-exports adapters without changing the live rendering path or any frozen whole-grid oracle (`a8c1fdbd`).

Round two closed by replaying all four oracle classes together, removing the unreferenced Present-facts clone, completing worker-service replay coverage and proving the release wasm byte-identical to the baseline while the served bundle remained at deterministic parity (`6e940937`).

Retired main-grid ownership is now an explicit absent state, including restoration and failure paths, and the short, zoom, height, capture and finished-picture scenarios share one trace fixture without changing their frame or browser-action records (`2e864405`).

Presentation polling now consumes its fixed event set without allocating a vector, reprojection no longer accepts unread precision and validation parameters, and static versus HOT uniform construction makes dynamic offsets structural; the planner, trace and pixel corpora stayed unchanged (`84e8d4f8`).

Surface acquisition, warp submission, receipt validation, retention and presentation now pass through a replayable surface-resolution owner whose ordered record preserves failed turns and distinguishes present, drop and ignore outcomes (`0c746bf3`).

Scene and warp completion, refusal, retained-source bookkeeping and stable facts now pass through a replayable Present-event owner, with poll-before-apply-before-finish ordering and failure chronology pinned (`4a376831`).

Kernel planning, allocation, retirement, encoding and publication now pass through a replayable submission owner whose whole-grid job carries every semantic input by value, including the complete perturbation reference identity (`fb3cc50c`).

Worker submission, arrival processing, reference disposition, facts and channel-only reads now pass through a replayable worker-service owner with a chronological turn record (`a9f3c778`).

The browser and native Julibrot drivers now use one ordered refresh executor with typed stage tokens, replacing marker-only ordering and pinning scene-before-warp and fence-observation order (`e77ddad4`).

The same-thread and browser transports now share one ownership core while retaining ABI-3 bytes, four buffers and their measured transport differences, and app callers reach the viewer through narrowed pan, zoom, precision and navigation entries instead of the mutable owner (`807aa546`, integrating source merges `61acab7b` and `fd96a4de`).

Warm-up measurements now select the newest completed submission by a shared completion sequence instead of mistaking the longest wall duration for recency (`3f885813`).

Round two began with frozen worker-event and app-frame traces, a paired planner corpus, native whole-grid pixels and a served raw-RGBA artifact whose load-dependent facts are explicitly excluded from stable comparison (`e53da1bb`, integrating source merge `148c828f`).

The refactor survey classified the Julibrot ownership seams, measured its debt and established the round-two and round-three oracle contract without changing runtime behavior (`8734d336`).

Relief-aware zoom now reprojects the retained source through the requested view, applies palette only during presentation and holds a covering source instead of clearing it during the transition (`430a56ad`).

A relief zoom that cannot be represented now reports the refusal, retains partial-error evidence and records where each held, redrawn, warped or cleared picture placed the requested view (`b0422875`).

### v1 — 2026-09-04

no proto · stamp r1469 · source `f28a145f` · tag `julibrot-1.0.0` · published `92320cb1`

Updated slice viewer: saved-view application, retained frames across partition changes, and visible limits and measurements. A four-dimensional slice viewer that leaves every delivered limit and measurement on screen; WebGL2 with `EXT_color_buffer_float` is required.

The launcher lists the lab as a game, but it is a lab and its page is live, so every hub deploy rebuilds it. Its first publication, `d4966d3f`, was stamped r1239 `e409e6e1`, "merge lane/pages-julibrot: publish the Julibrot lab on GitHub Pages" — a commit `main` does not carry, though `main` carries the same publication as `4d7e0d28` with a different tree. Ten publications later the newest with an on-`main` stamp is r1469 `f28a145f`, which is what serves and what the note above describes. Charter: `docs/julibrot-lab.md`.

## Ember

### 1.3.0 — 2027-01-02

no proto · stamp r2614 · source `388c7cedc7b407fa97281b7d8b65187d3dc288ed` · tag `ember-1.3.0`

Ember 1.3.0 publishes the whole site with Fire Racer's corrected steering and Julibrot's displayed-picture status, pointer-following drag and covered-relief measurements. The Fire and Julibrot pages retain their v2 and v1 slots, and all four online games retain their protocols (`b034da998459b05075857f2273aaed0cfc569cea`, `008ec204223942dd61513ee39bb891a33c09868c`, `8d34beb04c7d5b5dcf7a5c2f2c67d861da459b88`). The staged browser evidence above covers Fire Practice and Julibrot in one Chromium environment; no other live page was loaded from this source, and an online Fire race and other browsers were not checked.

For source hosts, a failed build now stops before disconnecting players, and the deployed marker and tunnel publication take their protocol numbers from the recorded deployment rather than from a newer checkout. Status reports the published book as unreachable if temporary setup fails, instead of adding a remote or shortening the visible history. A failed build can still leave an advanced checkout and partial build products (`0d5047510b7352d6479cf33e6622544c50658b46`, `5ebbe13718659e2982c5d5b302f146f8c70295e3`, `116e2c617014950fa978264c5547a29b237b0004`). A source host crosses to this release while its previous update script is running; these repairs protect updates after that first crossing. The source fixtures checked these paths; a live host update was not verified here.

After the Fire 1.2.0 publication, a check of the published r2614 `388c7ced` Fire page at about 10:23Z on 2027-01-02 used one Chromium 156 browser in Practice with synthetic keys, a timer-backed animation callback and doubles for pointer lock, fullscreen and audio. With W held the car reached 57 km/h; holding A for 1.2 seconds turned it left into the fence, where the previous published build had turned right by the same procedure. No page error or unhandled rejection was seen. WebSocket construction was blocked after load; no lobby was listed, created or joined. D, stick, reverse, a physical keyboard, online play, every other live or retained page and other browsers were not checked. The final Ember release's Pages run succeeded and the live stamp remained r2614, but page interactions were not repeated after it.

### 1.2.0 — 2027-01-01

no proto · stamp r2531 · source `3afa557f17b355630ccab5472b0253421c6c29d7` · tag `ember-1.2.0`

Ember 1.2.0 publishes one whole-site WebGL2 release. The five live games select the GL backend, refuse a missing browser floor with visible messages and compile without WebGPU; the diagnostic uses the same renderer for its progress bar and replaces its compute stage with WebGL2 adapter facts and render cadence. The live hub says what graphics path games use. The locked feature graph, direct browser API check and shader translation gate cover current browser sources through their declared owners; browser pipeline creation, not the source gate, checks WebGL2 resource limits. Every connection drop now detaches handlers and closes its socket, including ordinary handover and game end; that behavior is unverified in play (`38828c23`, `0c16d67a`, `c56d6c05`, `0e44aa90`, `4adfc43e`, `a3441037`).

Forty-five retained slots use their unchanged bundles on an admitted WebGL2 path, with a record and notice for each; Fire v1 keeps the original-graphics disclosure because its car cannot be driven on either backend. The care assembly pins the bootstrap, page edits and unchanged glue, wasm and sibling bytes. The browser play, transition and refusal evidence is in `docs/retained-webgl2-admissions.md`; the final declaration itself was not run in a browser (`52f563b9`, `84c91338`, `d7963149`, `666eb36c`). The migration design and its later corrections established the scope and limits of this care (`a2c054b5`, `387c0bad`, `f27cb639`, `5417449d`).

On 2026-12-31, a private assembly of the source merged as `924d84d2` was checked in Chromium on desktop Linux with WebGPU offered, absent and WebGL2 denied. The seven live pages reached their named startup paths, and the diagnostic completed with WebGPU offered and with WebGL2 denied; the page realm requested no WebGPU adapter or context. This was a smoke of one browser and one machine. Play beyond start, connection close during play, other browsers, diagnostic download and submission, and a WebGL2-denied embedded Julibrot frame remain unverified for this release source.

After the first 1.2.0 tag's Pages run, a published-site check on 2027-01-01 from 08:03Z to 08:09Z used one Chromium browser on desktop with WebGPU offered at stamp r2531 `3afa557f`. The hub rendered its catalog and build stamp; its known trailer poster request returned 404. End Game, League practice, Fire practice, Four Kings practice and Julibrot reached WebGL2 drawing, with first counted draws 10.8, 3.8, 4.1, 3.5 and 3.4 seconds after navigation respectively. Arena loaded its menu and reached a server, but no lobby was created on the live server and no game frame was seen. What Is This finished seven measured stages and showed its verdict; engine calibration was unavailable by design. Counters were installed after page load, so adapter and draw counts and first-draw times cover only what followed; the five drawing pages made no adapter request in that time. This check did not cover play beyond start, connection close during play, diagnostic download or submission, other browsers, or the later tag assets. The final Ember release's Pages run succeeded and the live stamp remained r2531; its page interactions were not separately repeated.

### 1.1.0 — 2026-12-13

no proto · stamp r2492 · source `9c5414bd` · tag `ember-1.1.0`

Ember 1.1.0 published the whole site from one archive. Shared loading reports counted wasm downloads across live and cared retained pages, while late host discovery can refresh launch and protocol state after the first book read. Host selection, the shared loader and the Pages host gate use checked emitted templates; the root `hosts.js` and `loader.js` ship in the archive (`7d5b4692`, `45e0a3ff`, `1e289ef6`, `9ab9cb91`). Retained-page assembly checks compare declared edits with archived bytes; those fixtures do not establish browser behavior for every retained page (`633f42af`, `8c85007b`, `633bf191`, `fd9b84c4`, `e2ca6c3a`).

The Pages assembler derives root and live-page source copies from tracked runtime files, checks their dependencies and keeps frozen Arena v0 byte-for-byte (`0b1f8c2f`, `dd1b19f3`, `18da3229`). Compiler-described 64-bit script-boundary fields declare their precision contract; the loader treats an advertised length above JavaScript's safe-integer range as unknown instead of reporting a rounded percentage or ETA (`495160dd`, `7f296932`).

**Killshot.** Arena v31 keeps its own 31.0.3 integration version. Its live page improves Escape, fullscreen and mouse-capture recovery, including cancellation of late grants, and uses checked emitted modules on the shared loading path. Twenty-nine retained Arena page units gain counted wasm download progress. Handler and assembly fixtures passed; the live game worked in the hosted play check, while native-window, focus and screen-reader transitions have no separate result here (`5e85a81f`, `957f98b9`, `e1ff8ae5`, `cd8dea4f`, `e9093e6c`, `7bc56355`, `92ec1dc6`, `db2d061b`, `e2ca6c3a`).

**End Game.** The live v12 page makes fullscreen entry and capture guidance recover from refusals and late answers; its Escape ladder allows keyboard play while free, gates mouse gameplay until lock and pauses on blur, a hidden page or an unfocused start. Its six browser modules are emitted from checked templates, and download and start progress is reported without waiting for host discovery. Retained End Game pages gain counted downloads without changing their archived initialization. Emitted fixtures and assembly checks passed; hybrid-device, screen-reader and broader browser behavior remain unverified (`45d1e54f`, `bf8529ea`, `becdc381`, `db4edd64`, `1193b2c4`, `e86d7328`, `1c19d6e2`, `35379a44`, `61b90509`, `46ce3b36`, `962f41c0`, `fd9b84c4`, `e2ca6c3a`).

**UltimateLegue.** The live v4 UI uses checked emitted code, defaults malformed saved rune pages and omits malformed lobby rows. Late discovery refreshes online entry, and three retained page units gain counted downloads. The staging browser covered selected lobby and match paths; the live game worked in the hosted play check, which did not cover retained pages (`bd92e153`, `9674cc28`, `633f42af`, `8c85007b`, `29b5f60b`, `e2ca6c3a`).

**Fire Racer.** The live race and garage modules are emitted from checked templates, and late discovery keeps host and launch state current. The retained v1 page gains counted downloads. Emitted smoke, Pages and README checks passed; the live game worked in the hosted play check, which did not cover retained v1 (`08c8f5fa`, `320f99a5`, `0e6a3514`, `11250cc7`, `e3ae7cb9`, `633f42af`, `8c85007b`, `28bee3c8`, `e2ca6c3a`).

**Four Kings.** The live page emits its module from checked templates, follows the shared host rule and handles generated server variants exhaustively; late discovery refreshes protocol and launch state. The rendered page smoke and Pages fixture passed, and the live game worked in the hosted play check; broader public-network failure paths have no result here (`d71a56aa`, `ae1782ef`, `4df497f6`, `633f42af`, `8c85007b`).

**what is this?** The live diagnostic now boots an emitted module while retaining independent stage outcomes, including partial Julibrot facts and optional submission; it reports download and start progress without waiting for host discovery. Emitted smoke and Pages checks passed; the hosted play check found its progress bar still needed WebGPU in this release (`ef41b9dc`, `61b90509`).

**Julibrot Lab.** Its live page, worker and drive use emitted modules checked against generated boundary declarations. A portable interval-hypot regression changes test expectations without changing production arithmetic. The control page, diagnostic embedding and drive still need served browser proof (`70533b1a`, `587f1d73`).

**Pong.** Retained v1 and v2 pages gain counted downloads with no independent Pong package version. Pages and README checks passed; those pages were not individually browser checked (`28bee3c8`, `e2ca6c3a`). The local native game uses window-close to quit and reserves F11 from gameplay; these input changes act only in native windows, and real window transitions remain unverified (`db4edd64`, `72bbc1e8`, `e786124c`).

**Shared native play.** Captured native games use Escape to leave fullscreen, release capture and reach a minimum menu, and F11 can request borderless fullscreen as play intent. These changes act only in native windows; physical window, compositor and accessibility behavior remain unverified (`db4edd64`, `72bbc1e8`, `e786124c`, `bac650d6`, `507cc8ac`).

**Hub.** The root hub uses a compiler-emitted module with generated catalog and host-book declarations. Neither the Arena nor League landing ships in this archive. Heap and Layer have compiler-checked lab modules but are outside this Pages archive; no playable release of those two labs is claimed. Emitted-byte and catalog fixtures passed; browser and public-network behavior remain open (`d7fdd0ff`, `08c8c738`).

A person played every live game on the published site after this release. All worked, including the four online games, except What Is This's progress bar, which still needed WebGPU. The WebGL2-only diagnostic source change `c56d6c05` came after this release. This hosted check did not cover retained pages, Julibrot Lab or the hub.
