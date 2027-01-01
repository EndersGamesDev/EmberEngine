# Pull requests into `develop`

This runbook is the landing contract for every change integrated on `develop`. It keeps the authored commits, mechanical evidence, review conclusions and GitHub-created integration commit connected in one pull request while `main` remains reserved for release promotion.

## Prepare the candidate

A candidate lives on a `feature/**` or `lane/**` branch. Those patterns are the only creatable branch names apart from `develop` and `main`, so each candidate has a bounded purpose without creating another integration or release line.

Each commit contains one topic and follows [`commit-messages.md`](commit-messages.md). A focused history makes every change independently reviewable. Local checks on the final candidate tip no longer mechanically find an intermediate commit that fails to build, fails tests or fails a policy suite. The independent reader examines code-series commits for a signature, field, manifest, lock or included-path change whose users appear only later, and for a test whose helper arrives in a later commit; in a document series the reader looks for a link, citation or README supplied only by a later commit. The reader may build a doubtful commit and record that result. Rewriting an intermediate commit returns it to the reader even if the tip's tree and messages stay identical. A non-building intermediate commit must be skipped during bisection and can leave an ambiguous range; a test-failing one can be named as the wrong culprit. Under this landing contract, each later first-parent commit on `develop` is a merge whose tree passed the required checks, so first-parent bisection still identifies the pull request, while the search inside it is exposed; new release tags target such merge commits. Earlier history does not have that guarantee. This deliberately departs from [worker coordination's gate-first advice](worker-protocol.md#4-verification-honesty) for intermediate trees because the proposed merge tree is checked and repeated suites on unlanded trees cost time. The unmeasured compile-only alternative is recorded in [the backlog](plans/backlog.md#docs-process).

The candidate branch is pushed early, while it is still in progress, so its existence and current source are visible before integration begins. Candidate branches are temporary integration inputs rather than permanent history, so amended or rebased commits are pushed with force-with-lease and an explicit expected remote commit (`--force-with-lease=refs/heads/BRANCH:EXPECTED_OID`) when their identities change.

When candidates overlap, the pull requests state their landing order in **What changed and why** before either is integrated; the second candidate is rebased and checked against the first one's landed tree.

Before the pull request opens, check the candidate series once at its final tip based on current `develop`. Select checks from the paths changed across the series, adding the suites for every changed surface; when a path-to-suite mapping is uncertain, run that suite. A suite reads a path when its script or helper names it: search `deploy/tests` for the changed file's name, not only its full path, because scripts construct paths from variables, and inspect the hits. A changed suite or helper runs itself. Today `test-workflows.sh` and `test-rulesets.sh` read `docs/branching.md`, `test-pages.sh` reads `docs/retained-webgl2-admissions.md`, and `test-shaders.sh` and its helper read `docs/julibrot/shaders.md` and `docs/shaders.md`. A document-only series runs the document and repository-policy suites that read its changes, including `test-changelog.sh` for ledger edits. Every series runs `test-commit-messages.sh`; any changed Markdown file runs `test-done-lists.sh`, while adding, moving or removing a directory or a `README.md` runs `test-readmes.sh`. A changed web template runs `bash deploy/tests/run.sh typescript`. Changes to deploy scripts, workflows or files those suites read run their applicable suites, including `test-rulesets.sh`, `test-workflows.sh` and `bash deploy/tests/run.sh syntax` where those surfaces are changed.

Code changes also pass the workspace formatting, lint and test suites represented by `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked` and `cargo test --workspace --locked --exclude linter`. A file a crate compiles in or its tests read counts as code for check selection, wherever it lives. Present examples include packages and fixtures under `games/`, web templates and pages, `web/games.json`, host-check templates and `deploy/tests/fixtures/julibrot-main-boot.mts.j2`, `games/hosted.toml`, assets, root manifests, `docs/gpu-heap-lattice.md` and `tools/cli-common/README.md`. Search Rust sources for the changed path's repository-relative tail and, for a file inside a workspace package, search that package's Rust sources for its file name too; an include written relative to its crate may omit the repository path. Uncertain cases take the workspace checks. Checking the final tree avoids repeating suites on intermediate trees that will not land; GitHub still runs its four required checks on the proposed merge tree.

Every local check record names the command, the tip and tree it ran on, its pass and fail counts, and its wall time. A check that reads only the tree and messages need not rerun after re-signing or re-parenting that leaves both identical. A check that reads commit identity, ancestry, tags or other refs reruns on every new tip id and whenever those inputs change; `test-changelog.sh`, `test-github-releases.sh` and `test-commit-messages.sh` are present instances. A check not rerun on the final tip states why none of its inputs changed since its recorded run. The pull request lists each run and each omitted or unavailable applicable suite with its reason, and states which intermediate commits, if any, were checked and that the others were not. An omitted check remains unverified rather than being inferred from inspection or from a different suite.

Adversarial review happens after the initial tip checks and before the pull request opens, because mechanical checks and hostile reading cover different failure classes. A reader who did not write the series reviews it; a series written by an automated agent is read by a reviewer using a different model from its author. Every finding is resolved on the candidate branch, and affected checks run again on its changed tip while unchanged checks retain their recorded tree and reason before the branch becomes the proposed integration tree.

## Open the pull request

The pull request targets `develop` and is opened with `gh pr create`; the explicit base keeps the integration destination visible in the command and in GitHub's record.

```bash
gh pr create --base develop --head BRANCH --title 'TYPE(SCOPE): SUMMARY' --body-file BODY_FILE
```

The title follows the merge-subject rules in [`commit-messages.md`](commit-messages.md) because GitHub uses it as the default merge subject. It is a Conventional Commit subject for the integrated change as a whole, not a `merge`-typed subject.

The body contains exactly the following headed sections in this order:

```markdown
## What changed and why

SUMMARY_AND_REASONING

## What was verified

SUITES_COUNTS_AND_WALL_TIMES

## What was not verified

OMISSIONS_AND_REASONS

## Adversarial review record

FINDINGS_AND_RESOLUTIONS_OR_NO_FINDINGS

## What was deliberately not done

EXPLICIT_BOUNDARIES

## Pending changelog source commit

SOURCE_COMMIT_CITED_BY_THE_PENDING_PARAGRAPH
```

“What changed and why” describes the observable or contractual result and the reason for its shape. “What was verified” lists each suite, its tested tip and tree, pass and fail counts, and wall time, with the reason an unchanged result was not rerun on the final tip. “What was not verified” separately names every omitted applicable suite or environment and its reason, and which intermediate commits were not checked.

“Adversarial review record” names the reader, states how the reader is independent of the author, and lists each finding with the branch change or evidence that resolved it. For agent-written work it names the author and reader models and records that they differ. A completed review with no findings states `NO FINDINGS` as the reader's outcome, preserving an explicit non-mechanical review record for every candidate.

“What was deliberately not done” fixes the boundary between the proposed change and adjacent work. “Pending changelog source commit” names the authored commit cited by the pending changelog paragraph, because that source exists before the eventual integration merge commit.

## Pass the required checks

The live `develop` ruleset requires the four strict GitHub Actions contexts `cores + servers`, `deploy scripts`, `typed web` and `workspace`, all bound to integration id `15368`. No bypass actor exists, so a candidate reaches integration only through the same recorded checks as every other pull request. Its tracked payload records the same contexts.

Every CI check job is a required context or has its exclusion and release effect explained before it is added; the current tracked payload requires every job in `ci.yml`.

`cores + servers` tests the four shared game cores and four server packages, then builds the host probe examples. `deploy scripts` runs the deployment syntax, workflow, ruleset, host, Pages, SSH-deploy and watchdog contract suites and, on pull requests, the repository README, done-list, changelog and commit-message policy suites.

`typed web` generates and compiles the web declarations, then runs the TypeScript fixtures. `workspace` checks formatting, runs locked all-target workspace Clippy, and tests the workspace with `linter` excluded. Its complete runner setup and gate have a roughly twenty-minute budget, so a pending result is expected evidence in progress rather than a reason to bypass the check.

Strict up-to-date checking means the candidate is based on current `develop`, with each check result bound to its recorded tip and tree. When `develop` moves, the candidate is rebased onto its new tip and force-pushed with force-with-lease and an explicit expected remote commit to its own feature or lane branch; affected checks run again, while an unchanged result names why no path it reads changed. GitHub then runs all four required contexts on the new proposed merge tree.

The pending changelog paragraph lives in its own later commit because a rebase changes every rewritten source identity. After every rebase, that later commit replaces the cited id with the rebased source commit's id, an open pull-request body receives the same correction through `gh pr edit NUMBER --body-file BODY_FILE`, affected checks run again on the corrected tip and unchanged results retain their recorded tree and reason, and the stack is force-pushed with force-with-lease and an explicit expected remote commit; the cited source commit remains untouched by the citation repair.

A reconciliation merge from `develop` into the candidate branch is not part of this process. Rebasing preserves the authored topic commits, while the GitHub-created merge commit remains the single record that integrates the candidate with `develop`.

## Merge the pull request

After all four required contexts are green on an up-to-date candidate, the pull request is merged with the merge-commit method and an explicit subject and body.

After the final candidate push, the reviewed head identity is recorded locally and compared with GitHub's current pull-request head. Equality proves that the gated and reviewed local commit is still the proposed head before the merge attempt begins.

```bash
REVIEWED_HEAD="$(git rev-parse HEAD)"
test "$REVIEWED_HEAD" = "$(gh pr view NUMBER --json headRefOid --jq .headRefOid)"
```

The merge request carries the reviewed identity through `--match-head-commit`, so GitHub refuses a head moved by any push between the comparison and the server-side merge.

```bash
gh pr merge NUMBER --merge --match-head-commit "$REVIEWED_HEAD" --author-email AUTHOR_EMAIL --subject 'TYPE(SCOPE): SUMMARY' --body-file MERGE_BODY_FILE
```

The merge subject follows [`commit-messages.md`](commit-messages.md), and the merge body describes the integrated change as a whole, explains why it has that shape, and states explicitly what was and was not verified. The baseline required approving-review count is zero because CI is the mechanical merge gate and the adversarial reasoning is recorded in the pull-request body; the live rule separately enables extra approval for unattributed changes.

Administrative override is not part of the merge path. GitHub creates the merge commit with the selected author identity after the ruleset accepts it; that server-created commit is not signed by the integrator's key, and release provenance instead rests on the signed annotated tag that later selects an integrated commit.

A refused merge is resolved by its recorded cause. An out-of-date candidate returns to the rebase and affected checks on its new tip with reasons for unchanged results, a red check returns to a fix on the candidate branch and a fresh affected check, a moved head returns to identity recording, affected checks and review, and a missing-approval refusal waits for a person whom the service permits to grant that approval; a repository rule remains enabled because removing the evidence boundary would not resolve the candidate defect.

## Inspect and clean up after the merge

The hosted `develop` is fetched only into a quarantine ref before it is used for local integration, release work or any downstream action. Suppressing tag following and `FETCH_HEAD` writes confines the fetch to that ref, while querying the merged pull request identifies its own merge commit even when a later pull request has already advanced `develop`.

```bash
git fetch --no-tags --no-write-fetch-head origin refs/heads/develop:refs/quarantine/develop
MERGE_OID="$(gh pr view NUMBER --json mergeCommit --jq .mergeCommit.oid)"
git merge-base --is-ancestor "$MERGE_OID" refs/quarantine/develop
test "$(git rev-parse "$MERGE_OID^2")" = "$REVIEWED_HEAD"
git merge-base --is-ancestor "$REVIEWED_HEAD" "$MERGE_OID"
git show --no-patch --format=fuller "$MERGE_OID"
git diff --stat "$MERGE_OID^1" "$MERGE_OID"
git diff --check "$MERGE_OID^1" "$MERGE_OID"
git diff "$MERGE_OID^1" "$MERGE_OID"
```

The first containment test proves that the selected merge commit is present in quarantined `develop`, the second-parent equality binds that merge to the reviewed head, and the reviewed-head containment test guards cleanup. Every subsequent inspection names `MERGE_OID`, so a newer `develop` tip cannot substitute another pull request's merge record.

Cleanup covers every remote to which the candidate branch was pushed, including its GitHub remote and each mirror, because those are the complete locations where its rewritable ref can remain. The remote deletion line repeats for each such remote after containment succeeds; a linked worktree is removed before its local branch ref because Git protects a checked-out branch from deletion.

```bash
git merge-base --is-ancestor "$REVIEWED_HEAD" "$MERGE_OID"
git push REMOTE --delete BRANCH
git worktree remove WORKTREE
git branch -D BRANCH
```

Removing the contained candidate from every target prevents stale refs from being mistaken for continuing work while the permanent authored commits remain beneath the merge on `develop`.

Local `main` does not move with the integration merge. It follows hosted `main`, which advances only when the release workflow promotes the commit selected by a conforming release tag.

The pending changelog paragraph cites the final rebased source commit named in the pull-request body. Its separate later commit lets every rebase replace the citation without touching the cited source, so the recorded identity remains beneath GitHub's eventual integration merge.

## Keep participation on the pull request

Review comments, findings, resolutions and hand-offs live on the pull request because it is the shared coordination record for the candidate. [`worker-protocol.md`](worker-protocol.md#2-branch-and-pr-shape) records the environment boundary: where `gh` is unavailable to a worker, including the named Windows case, posting the comment remains a human action and the worker states that limitation explicitly.

## Pre-merge checklist

- [ ] The candidate uses a `feature/**` or `lane/**` branch, contains one topic per conforming commit, and was pushed early.
- [ ] Each selected check passed on its recorded tip and tree with counts and wall times; results not rerun on the final tip give a path-based reason, omitted checks and any intermediate commits checked or unchecked are recorded, and code changes also passed the workspace suites.
- [ ] Adversarial review completed before the pull request; its record names an independent reader, names different author and reader models for agent-written work, and lists every resolved finding or states `NO FINDINGS` as the reader's outcome.
- [ ] The pull request targets `develop`, its title is a valid merge subject, and its body contains all six contract sections in order.
- [ ] The branch is based on the current `develop`, with no reconciliation merge; any rebase repaired the later changelog citation and pull-request body before affected checks ran again on the corrected tip or retained an unchanged result with its reason.
- [ ] `cores + servers`, `deploy scripts`, `typed web` and `workspace` are green on the current tree, and `REVIEWED_HEAD` equals GitHub's `headRefOid` after the final push.
- [ ] GitHub shows every required approval for this pull request as satisfied; the merge uses `gh pr merge --merge --match-head-commit`, a conforming merge subject and body, the selected author identity and no administrative override.
- [ ] After merging, the exact `MERGE_OID` is contained in quarantined `develop`, its second parent is `REVIEWED_HEAD`, the contained candidate is removed from every pushed remote and its local worktree and branch, and local `main` remains aligned with hosted `main`.
- [ ] Review comments and hand-offs are present on the pull request, or a worker without `gh` has identified the required human action.
