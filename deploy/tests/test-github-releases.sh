#!/usr/bin/env bash
# Verify changelog-backed GitHub release derivation without invoking gh.
#
#   bash deploy/tests/test-github-releases.sh
#   bash deploy/tests/test-github-releases.sh --self-test
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
RELEASE_SCRIPT="$ROOT/deploy/github-releases.sh"
TEST_WORK=""
CHECKS=0
FAILURES=0

# shellcheck source=deploy/github-releases.sh
. "$RELEASE_SCRIPT"

cleanup() {
    [ -z "$TEST_WORK" ] || rm -r -- "$TEST_WORK"
}

trap cleanup EXIT

ok() {
    CHECKS=$((CHECKS + 1))
    echo "ok: $*"
}

bad() {
    CHECKS=$((CHECKS + 1))
    FAILURES=$((FAILURES + 1))
    echo "FAIL: $*" >&2
}

test_timed() {
    local label="$1" began=$SECONDS status=0
    shift
    "$@" || status=$?
    printf 'test-github-releases: %s: %ss\n' "$label" "$((SECONDS - began))" >&2
    return "$status"
}

write_forbidden_gh() {
    local path="$1"
    {
        echo '#!/usr/bin/env bash'
        echo 'echo "test-github-releases: gh must not be called during derivation" >&2'
        echo 'exit 99'
    } > "$path"
    chmod +x "$path"
}

capture_plan() {
    GH="$TEST_WORK/gh-forbidden" bash "$RELEASE_SCRIPT" \
        > "$TEST_WORK/plan.out" 2> "$TEST_WORK/plan.err"
}

capture_selected_plan() {
    local tag="$1"
    GH="$TEST_WORK/gh-forbidden" bash "$RELEASE_SCRIPT" --tag "$tag" \
        > "$TEST_WORK/selected-plan.out" 2> "$TEST_WORK/selected-plan.err"
}

capture_selected_draft_plan() {
    local tag="$1"
    GH="$TEST_WORK/gh-forbidden" bash "$RELEASE_SCRIPT" --tag "$tag" --draft \
        > "$TEST_WORK/selected-draft-plan.out" 2> "$TEST_WORK/selected-draft-plan.err"
}

derive_repository_releases() {
    local tag notes
    while IFS= read -r tag; do
        [ -n "$tag" ] || continue
        notes="$TEST_WORK/notes/$tag.md"
        derive_release "$tag" "$notes"
        DERIVED_COUNT=$((DERIVED_COUNT + 1))

        if [ -n "$RELEASE_TITLE" ]; then
            ok "$tag has title '$RELEASE_TITLE'"
        else
            bad "$tag has no title"
        fi
        if [ -s "$notes" ]; then
            ok "$tag has non-empty notes"
        else
            bad "$tag has empty notes"
        fi
        if [ "$RELEASE_HAS_ENTRY" = true ]; then
            if grep -Fqx "$RELEASE_LINE" "$notes"; then
                ok "$tag notes contain its release line verbatim"
            else
                bad "$tag notes do not contain its release line verbatim"
            fi
        fi
        if [ "$RELEASE_LATEST" = true ]; then
            LATEST_COUNT=$((LATEST_COUNT + 1))
        fi
    done < "$TEST_WORK/tags"
}

write_fixture_games() {
    local path="$1"
    while IFS= read -r line; do
        printf '%s\n' "$line"
    done > "$path" <<'JSON'
{
  "games": [
    {
      "id": "fixture",
      "title": "Fixture Game",
      "versions": [
        {
          "v": "v2",
          "version": "2.0.0",
          "path": "games/fixture/v2/"
        },
        {
          "v": "v1",
          "version": "1.0.0",
          "path": "games/fixture/v1/"
        },
        {
          "v": "v0",
          "version": "0.1.0",
          "path": "games/fixture/v0/"
        }
      ]
    }
  ]
}
JSON
}

write_fixture_changelog() {
    local path="$1" commit="$2"
    {
        printf '# Fixture changelog\n\n'
        printf '## Fixture Game\n\n'
        printf '### v2 — 2026-09-10\n\n'
        printf 'no proto · stamp — · source `%s` · tag `fixture-2.1.0`\n\n' "$commit"
        printf 'Earlier entry prose mentions tag `fixture-1.1.0` but does not own it.\n\n'
        printf '### v1 — 2026-09-09\n\n'
        printf 'no proto · stamp — · source `%s` · tag `fixture-1.1.0` (pending)\n\n' "$commit"
        printf 'Pending release prose, selected from its release line.\n\n'
        printf '### v1 — 2026-09-08\n\n'
        printf 'no proto · stamp — · source `%s` · tag `fixture-1.0.0`\n\n' "$commit"
        printf 'Fixture release prose, retained verbatim.\n'
        printf '\n## Ember\n\n### 1.0.0 — 2026-09-11\n\n'
        printf 'no proto · stamp — · source `%s` · tag `ember-1.0.0` (pending)\n\n' "$commit"
        printf '**Shared engine.** One site archive carries the release.\n\n'
        printf '**Fixture Game.** Its own version remains independent.\n'
    } > "$path"
}

self_test() {
    local started=$SECONDS fixture commit pending_commit notes release_line
    local pending_line pending_stamp expected_header output
    fixture="$(mktemp -d -t ember-github-release-fixture-XXXXXX)" || {
        echo "test-github-releases: unable to create self-test fixture directory" >&2
        exit 1
    }
    TEST_WORK="$fixture"
    mkdir -p "$fixture/web" "$fixture/notes"
    write_forbidden_gh "$fixture/gh-forbidden"

    git -C "$fixture" init -q
    git -C "$fixture" config user.name Fixture
    git -C "$fixture" config user.email fixture@example.invalid
    git -C "$fixture" config commit.gpgsign false
    git -C "$fixture" config tag.gpgsign false
    git -C "$fixture" commit --allow-empty -qm 'fixture source'
    commit="$(git -C "$fixture" rev-parse HEAD)"
    git -C "$fixture" tag -a fixture-1.0.0 -m 'fixture annotation with changelog' "$commit"
    git -C "$fixture" tag -a fixture-2.0.0 -m 'fixture annotation without changelog' "$commit"
    git -C "$fixture" tag -a fixture-0.1.0 -m 'fixture pre-release annotation' "$commit"
    git -C "$fixture" tag -a ember-1.0.0 -m 'fixture Ember annotation' "$commit"
    git -C "$fixture" tag -a heap-0.1.0 -m 'fixture lab annotation' "$commit"
    git -C "$fixture" tag -a arena-1.0.0 -m 'fixture latest-selection annotation' "$commit"
    mkdir -p "$fixture/web/labs/heap"
    write_fixture_games "$fixture/web/games.json"
    write_fixture_changelog "$fixture/CHANGELOG.md" "$commit"
    git -C "$fixture" add CHANGELOG.md web/games.json
    git -C "$fixture" commit -qm 'fixture pending release'
    pending_commit="$(git -C "$fixture" rev-parse HEAD)"
    git -C "$fixture" tag -a fixture-1.1.0 -m 'fixture pending annotation' "$pending_commit"

    REPO="$fixture"
    CHANGELOG="$fixture/CHANGELOG.md"
    GAMES="$fixture/web/games.json"
    LATEST_TAG=""

    notes="$fixture/notes/fixture-1.0.0.md"
    derive_release fixture-1.0.0 "$notes"
    release_line="no proto · stamp — · source \`$commit\` · tag \`fixture-1.0.0\`"
    [ "$RELEASE_TITLE" = "Fixture Game 1.0.0" ] && ok "fixture title derives from launcher" || bad "fixture title is '$RELEASE_TITLE'"
    [ "$RELEASE_PATH" = "games/fixture/v1/" ] && ok "fixture entry selects its launcher slot" || bad "fixture path is '$RELEASE_PATH'"
    grep -Fqx "$release_line" "$notes" && ok "fixture release line is verbatim" || bad "fixture release line changed"
    grep -Fqx 'Fixture release prose, retained verbatim.' "$notes" && ok "fixture prose is verbatim" || bad "fixture prose changed"

    notes="$fixture/notes/fixture-1.1.0.md"
    derive_release fixture-1.1.0 "$notes" required
    pending_stamp="r$(git -C "$fixture" rev-list --count "$pending_commit")"
    pending_line="no proto · stamp $pending_stamp · source \`$pending_commit\` · tag \`fixture-1.1.0\`"
    expected_header="Tag \`fixture-1.1.0\` · source commit \`$pending_commit\`"
    grep -Fqx "$expected_header" "$notes" && ok "pending fixture header uses the peeled tag commit" || bad "pending fixture header does not use the peeled tag commit"
    grep -Fqx "$pending_line" "$notes" && ok "pending fixture release line uses the peeled tag commit without the marker" || bad "pending fixture release line was not normalized"
    if grep -Fq '(pending)' "$notes"; then bad "pending fixture notes retain the marker"; else ok "pending fixture notes omit the marker"; fi
    grep -Fqx 'Pending release prose, selected from its release line.' "$notes" && ok "pending fixture selects its owning entry" || bad "pending fixture omitted its owning prose"
    if grep -Fq 'Earlier entry prose mentions tag `fixture-1.1.0`' "$notes"; then bad "a prose tag mention selected the earlier entry"; else ok "a prose tag mention does not select the earlier entry"; fi
    assert_pending_notes fixture-1.1.0 "$notes" && ok "pending fixture passes the deterministic notes assertion" || bad "pending fixture fails the deterministic notes assertion"

    cp "$fixture/CHANGELOG.md" "$fixture/CHANGELOG.saved"
    sed -i 's/Pending release prose, selected/Pending release prose (pending), selected/' \
        "$fixture/CHANGELOG.md"
    if output="$(GITHUB_RELEASES_REPO="$fixture" GH="$fixture/gh-forbidden" \
            bash "$RELEASE_SCRIPT" --tag fixture-1.1.0 2>&1)"; then
        bad "dry-run main entry point accepted a pending marker in the release body"
    elif [[ "$output" == *"still contain '(pending)'"* \
            && "$output" == *"refusing to publish inconsistent pending release notes"* ]]; then
        ok "dry-run main entry point rejects a pending marker in the release body"
    else
        bad "dry-run pending-body assertion returned the wrong error: $output"
    fi
    mv "$fixture/CHANGELOG.saved" "$fixture/CHANGELOG.md"

    cp "$fixture/CHANGELOG.md" "$fixture/CHANGELOG.saved"
    {
        printf '\n## Pending\n\n### Release preparation\n\n'
        printf 'no proto · stamp — · source `%s` · tag `fixture-1.0.0`\n\n' "$commit"
        printf 'A note mentions tag `fixture-1.1.0` without owning it.\n\n'
        printf '### Malformed apparent release\n\n'
        printf 'no proto · stamp — · source missing · tag `fixture-2.0.0`\n\n'
        printf '### Six-field apparent release\n\n'
        printf 'no proto · stamp — · source `%s` · tag `fixture-2.0.0` · extra · extra\n' "$commit"
    } >> "$fixture/CHANGELOG.md"
    if output="$(changelog_entry_for fixture-1.0.0)" \
            && [[ "$output" == *'Fixture release prose, retained verbatim.'* ]]; then
        ok "Pending release line does not duplicate a real entry"
    else
        bad "Pending release line displaced or duplicated the real entry: $output"
    fi
    if output="$(changelog_entry_for fixture-2.0.0)" && [ -z "$output" ]; then
        ok "malformed and six-field Pending lines cannot supply an entry"
    else
        bad "Pending apparent release supplied an entry: $output"
    fi
    {
        printf '\n## Pending   \n\n### Trailing spaces\n\n'
        printf 'no proto · stamp — · source `%s` · tag `fixture-2.2.0`\n' "$commit"
    } >> "$fixture/CHANGELOG.md"
    if output="$(changelog_entry_for fixture-2.2.0)" && [ -z "$output" ]; then
        ok "Pending heading with trailing blanks supplies no entry"
    else
        bad "Pending heading with trailing blanks supplied an entry: $output"
    fi
    mv "$fixture/CHANGELOG.saved" "$fixture/CHANGELOG.md"

    cp "$fixture/CHANGELOG.md" "$fixture/CHANGELOG.saved"
    {
        printf '\n### v1 — 2026-09-07\n\n'
        printf 'no proto · stamp — · source `%s` · tag `fixture-1.1.0` (pending)\n' "$commit"
    } >> "$fixture/CHANGELOG.md"
    if output="$(derive_release fixture-1.1.0 "$notes" required 2>&1)"; then
        bad "duplicate matching changelog entries were accepted"
    elif [[ "$output" == *"has ambiguous CHANGELOG.md entries"* ]]; then
        ok "duplicate matching changelog entries are rejected"
    else
        bad "duplicate matching entries returned the wrong error: $output"
    fi
    mv "$fixture/CHANGELOG.saved" "$fixture/CHANGELOG.md"

    notes="$fixture/notes/fixture-2.0.0.md"
    derive_release fixture-2.0.0 "$notes"
    grep -Fqx 'No matching `CHANGELOG.md` entry exists for `fixture-2.0.0`.' "$notes" && ok "missing fixture entry is stated" || bad "missing fixture entry is not stated"
    grep -Fqx 'fixture annotation without changelog' "$notes" && ok "missing fixture entry names its tag annotation" || bad "missing fixture annotation is absent"
    [ "$RELEASE_PATH" = "games/fixture/v2/" ] && ok "missing fixture entry selects its version path" || bad "missing fixture path is '$RELEASE_PATH'"

    if output="$(derive_release fixture-2.0.0 "$notes" required 2>&1)"; then
        bad "single-tag derivation accepted a missing changelog entry"
    elif [[ "$output" == *"fixture-2.0.0 has no matching CHANGELOG.md entry"* ]]; then
        ok "single-tag derivation rejects a missing changelog entry by name"
    else
        bad "single-tag derivation returned the wrong missing-entry error: $output"
    fi

    if output="$(GITHUB_RELEASES_REPO="$fixture" GH="$fixture/gh-forbidden" bash "$RELEASE_SCRIPT" --apply --tag fixture-2.0.0 2>&1)"; then
        bad "--apply --tag accepted a missing changelog entry"
    elif [[ "$output" == *"fixture-2.0.0 has no matching CHANGELOG.md entry"* ]]; then
        ok "--apply --tag rejects a missing changelog entry before publication"
    else
        bad "--apply --tag returned the wrong missing-entry error: $output"
    fi

    notes="$fixture/notes/fixture-0.1.0.md"
    derive_release fixture-0.1.0 "$notes"
    [ "$RELEASE_PRERELEASE" = true ] && ok "fixture 0.x tag is a pre-release" || bad "fixture 0.x tag is not a pre-release"

    notes="$fixture/notes/ember-1.0.0.md"
    derive_release ember-1.0.0 "$notes"
    [ "$RELEASE_TITLE" = "Ember 1.0.0" ] && ok "Ember title derives without a launcher row" || bad "Ember title is '$RELEASE_TITLE'"
    [ "$RELEASE_PATH" = "./" ] && ok "Ember release points at the hub" || bad "Ember path is '$RELEASE_PATH'"
    grep -Fqx '**Shared engine.** One site archive carries the release.' "$notes" && ok "Ember entry carries shared notes" || bad "Ember shared notes are absent"
    grep -Fqx '**Fixture Game.** Its own version remains independent.' "$notes" && ok "Ember entry carries game notes" || bad "Ember game notes are absent"
    if grep -Fq 'Fixture release prose, retained verbatim.' "$notes"; then bad "Ember notes selected another entry"; else ok "Ember notes select only their entry"; fi
    assert_pending_notes ember-1.0.0 "$notes" && ok "Ember pending provenance is normalized" || bad "Ember pending provenance is not normalized"

    notes="$fixture/notes/heap-0.1.0.md"
    derive_release heap-0.1.0 "$notes"
    [ "$RELEASE_TITLE" = "Heap Lab 0.1.0" ] && ok "lab title derives from its id" || bad "lab title is '$RELEASE_TITLE'"
    [ "$RELEASE_PATH" = "labs/heap/" ] && ok "lab release path derives from its directory" || bad "lab path is '$RELEASE_PATH'"

    if [ "$FAILURES" -eq 0 ]; then
        echo "SELF-TEST PASS: $CHECKS checks, 7 tags, 0 failures, $((SECONDS - started))s wall"
        return 0
    fi
    echo "SELF-TEST FAIL: $CHECKS checks, 7 tags, $FAILURES failure(s), $((SECONDS - started))s wall" >&2
    return 1
}

if [ "${1:-}" = "--self-test" ]; then
    [ "$#" -eq 1 ] || { echo "usage: bash deploy/tests/test-github-releases.sh [--self-test]" >&2; exit 2; }
    self_test
    exit $?
fi
[ "$#" -eq 0 ] || { echo "usage: bash deploy/tests/test-github-releases.sh [--self-test]" >&2; exit 2; }

started=$SECONDS
TEST_WORK="$(mktemp -d -t ember-github-release-test-XXXXXX)" || {
    echo "test-github-releases: unable to create fixture directory" >&2
    exit 1
}
mkdir -p "$TEST_WORK/notes"
write_forbidden_gh "$TEST_WORK/gh-forbidden"

REPO="$ROOT"
CHANGELOG="$ROOT/CHANGELOG.md"
GAMES="$ROOT/web/games.json"
LATEST_TAG="$(latest_arena_tag)"
release_tags > "$TEST_WORK/tags"
tag_count="$(wc -l < "$TEST_WORK/tags")"
DERIVED_COUNT=0
LATEST_COUNT=0

if test_timed "dry-run plan" capture_plan; then
    ok "dry-run completed without invoking gh"
else
    bad "dry-run failed or invoked gh"
    sed -n '1,20p' "$TEST_WORK/plan.err" >&2
fi

selected_tag="$(head -n 1 "$TEST_WORK/tags")"
if test_timed "single-tag dry-run plan" capture_selected_plan "$selected_tag"; then
    selected_plan="$(awk '$1 == "github-releases:" && $2 == "plan" && $3 == "release" { print $4 }' "$TEST_WORK/selected-plan.out")"
    if [ "$selected_plan" = "$selected_tag" ]; then
        ok "--tag plans exactly the selected release"
    else
        bad "--tag planned '$selected_plan' instead of '$selected_tag'"
    fi
else
    bad "single-tag dry-run failed or invoked gh"
    sed -n '1,20p' "$TEST_WORK/selected-plan.err" >&2
fi

if test_timed "latest-tag draft plan" capture_selected_draft_plan "$LATEST_TAG"; then
    if grep -Fq -- '--draft=true' "$TEST_WORK/selected-draft-plan.out" \
        && grep -Fq -- '--latest=false' "$TEST_WORK/selected-draft-plan.out"; then
        ok "--draft keeps the selected release unpublished and not latest"
    else
        bad "--draft did not force unpublished and not-latest create and edit commands"
    fi
else
    bad "single-tag draft plan failed or invoked gh"
    sed -n '1,20p' "$TEST_WORK/selected-draft-plan.err" >&2
fi

if output="$(GH="$TEST_WORK/gh-forbidden" bash "$RELEASE_SCRIPT" --draft 2>&1)"; then
    bad "--draft without --tag was accepted"
elif [[ "$output" == *"--draft requires --tag"* ]]; then
    ok "--draft is confined to single-tag publication"
else
    bad "--draft without --tag returned the wrong error: $output"
fi

awk '$1 == "github-releases:" && $2 == "plan" && $3 == "release" { print $4 }' \
    "$TEST_WORK/plan.out" > "$TEST_WORK/planned"
LC_ALL=C sort "$TEST_WORK/tags" > "$TEST_WORK/tags.sorted"
LC_ALL=C sort "$TEST_WORK/planned" > "$TEST_WORK/planned.sorted"
plan_count="$(wc -l < "$TEST_WORK/planned")"
if cmp -s "$TEST_WORK/tags.sorted" "$TEST_WORK/planned.sorted"; then
    ok "planned set equals the $tag_count-tag repository set"
else
    bad "planned set differs from the repository tag set"
    diff -u "$TEST_WORK/tags.sorted" "$TEST_WORK/planned.sorted" >&2 || true
fi

test_timed "derive repository releases" derive_repository_releases

if [ "$DERIVED_COUNT" -eq "$tag_count" ]; then
    ok "derived all $tag_count repository tags"
else
    bad "derived $DERIVED_COUNT of $tag_count repository tags"
fi
if [ "$LATEST_COUNT" -eq 1 ]; then
    ok "exactly one release is latest ($LATEST_TAG)"
else
    bad "$LATEST_COUNT releases are latest, expected one"
fi

if [ "$FAILURES" -eq 0 ]; then
    echo "github-releases: $CHECKS checks, 0 failures, $tag_count tags, $plan_count plans, $LATEST_COUNT latest, $((SECONDS - started))s wall"
    exit 0
fi
echo "github-releases: $CHECKS checks, $FAILURES failure(s), $tag_count tags, $plan_count plans, $LATEST_COUNT latest, $((SECONDS - started))s wall" >&2
exit 1
