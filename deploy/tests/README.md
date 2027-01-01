# Deployment tests

This directory contains shell suites for Pages assembly, host lifecycle, publishing, shipping, watchdog decisions, syntax, changelog consistency, folder README coverage and repository shader-template enforcement.

Deployment scripts depend on these tests to prove behavior without contacting a real host or network; `run.sh` selects suites, `lib.sh` supplies assertions, and `shims/` replaces external programs where needed.

`ci_jobs.py` reads the CI job names shared by the workflow and ruleset suites. It compares its PyYAML and fallback readings when PyYAML is available, and otherwise uses the fallback alone; either route refuses job forms whose release evidence contract is undecided.

`test-workflows.sh` parses every tracked workflow with PyYAML when available and otherwise applies a strict shell fallback that normalizes quoted and unquoted keys. Its structural checks lock the exact-SHA CI triggers, retired job and reference exclusions, queued release concurrency, draft-to-publish dependencies, release-tag runtime regex and successful-release Pages handoff; quoted-job and permissive-regex fixtures prove the checks reject the false-positive forms they are meant to catch, while shared literals remain tied to [`../../docs/branching.md`](../../docs/branching.md).

`test-rulesets.sh` parses every tracked repository-ruleset payload with Python's standard JSON support, derives the required check contexts from the CI job names, and proves the branch, actor, integrity and coarse-tag-pattern boundaries documented in [`../../docs/branching.md`](../../docs/branching.md).

`deploy/tests/test-changelog.sh` fully defines allowed line shapes 1–5, the heading-text rules, the positional release line, the ban on angle brackets everywhere and the ban on asterisk-only lines, so its line-oriented reader and GitHub's renderer agree which lines are entries. Its `--tag TAG` mode runs the complete ledger validation and additionally requires exactly one accepted row in the tag series's section whose launcher slot carries the tag's three-grade version, while a pending row requires `stamp —` and permits the tag to be absent before integration, then requires an annotated tag on the exact two-parent merge that integrated the release line from a second parent containing its source, and a completed Actions-era row checks its deterministic commit-count stamp except for the eight named pre-stamp Arena tags.

Each suite documents its invocation and isolation contract in its header; follow the timing and verification rules in [`CLAUDE.md`](../../CLAUDE.md), and keep a changed deploy contract paired with the focused suite that demonstrates it.

`test-shaders.sh` checks the [Julibrot rows](../../docs/julibrot/shaders.md#migration-order) through `check_repo`, using `julibrot-shader-allowlist.txt` and `julibrot-shader-validation-tests.txt`. The fixture templates use `TEST_TEMPLATES` in `crates/labs/julibrot/shader/src/runtime.rs`.

The same entry point runs `repository_shader_check.py` for the other tracked packages, including `games/`. Its `check_static` compares the results of `scan_repository` with `shader-allowlist.txt` and pairs the production registry with `shader-validation-tests.txt`. The [repository inventory](../../docs/shaders.md#closed-migration-debt) explains what each record covers and how to retire it.

`check_compiled_validation_tests` in the shell script and `check_compiled` in Python verify the [production template and native validation test pairing](../../docs/shaders.md#accepting-a-port), including the compiled test and its diagnostic probe. See [browser validation](../../docs/shaders.md#browser-validation) for the different translation checks.
