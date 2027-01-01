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

write_recording_gh() {
    local path="$1"
    cat > "$path" <<'SH'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "$GH_LOG"
if [ "$1" = release ] && [ "$2" = view ]; then
    [ "${GH_VIEW_EXISTS:-}" = 1 ]
    exit $?
fi
exit 0
SH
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

check_bulk_refusal() {
    local needle="$1" label="$2" output
    : > "$TEST_WORK/gh.log"
    if output="$(GITHUB_RELEASES_REPO="$REPO" GH="$TEST_WORK/gh-record" \
            GH_LOG="$TEST_WORK/gh.log" bash "$RELEASE_SCRIPT" \
            --apply 2>&1)"; then
        bad "$label was accepted"
    elif [[ "$output" == *"$needle"* ]] && [ ! -s "$TEST_WORK/gh.log" ]; then
        ok "$label refuses before any release command"
    else
        bad "$label returned the wrong result or invoked the release command: $output"
    fi
}

check_single_publish() {
    local tag="$1" latest="$2" label="$3" existing="${4:-}" output
    : > "$TEST_WORK/gh.log"
    if output="$(GITHUB_RELEASES_REPO="$REPO" GH="$TEST_WORK/gh-record" \
            GH_LOG="$TEST_WORK/gh.log" GH_VIEW_EXISTS="$existing" \
            bash "$RELEASE_SCRIPT" --apply --tag "$tag" 2>&1)" \
            && awk -v tag="$tag" -v latest="$latest" '
                $1 == "release" && ($2 == "create" || $2 == "edit") {
                    count++
                    if ($3 != tag || $0 !~ "--latest=" latest || $0 ~ "--latest=" (latest == "true" ? "false" : "true")) bad++
                }
                END { exit !(count == 1 && bad == 0) }
            ' "$TEST_WORK/gh.log"; then
        ok "$label publishes with latest=$latest"
    else
        bad "$label failed or recorded the wrong latest value: $output"
    fi
}

check_dry_without_latest() {
    local label="$1"
    if GITHUB_RELEASES_REPO="$REPO" GH="$TEST_WORK/gh-forbidden" \
            bash "$RELEASE_SCRIPT" > "$TEST_WORK/dry.out" 2> "$TEST_WORK/dry.err" \
            && grep -Fq 'dry-run has no latest nomination' "$TEST_WORK/dry.err" \
            && awk '
                /^github-releases: plan release / {
                    count++
                    if ($0 !~ / latest=false /) bad++
                }
                END { exit !(count > 0 && bad == 0) }
            ' "$TEST_WORK/dry.out"; then
        ok "$label keeps dry-run usable and nominates none"
    else
        bad "$label failed its dry-run or nominated a release"
    fi
}

check_recorded_latest() {
    local kind="$1" selected="$2" label="$3"
    if awk -v kind="$kind" -v wanted="$selected" '
        $1 == "release" && $2 == kind {
            count++
            if ($0 !~ /--latest=(true|false)/) missing++
            if ($0 ~ /--latest=true/) { true_count++; true_tag=$3 }
            last_tag=$3
        }
        END { exit !(count > 0 && missing == 0 && true_count == 1 &&
                     true_tag == wanted && last_tag == wanted) }
    ' "$TEST_WORK/gh.log"; then
        ok "$label gives only its final release explicit latest=true"
    else
        bad "$label did not record explicit flags and final nomination"
    fi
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
    },
    {
      "id": "arena",
      "title": "Killshot",
      "versions": [
        {
          "v": "v31",
          "version": "31.0.0",
          "path": "games/arena/v31/"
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
    local arena_commit lab_commit ember_commit game_commit untagged_commit selected
    local fixture_tag_count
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

    write_recording_gh "$fixture/gh-record"
    git -C "$fixture" config status.showUntrackedFiles no
    git -C "$fixture" tag -d ember-1.0.0 arena-1.0.0 >/dev/null
    mkdir -p "$fixture/web/labs/julibrot"
    {
        printf '\n## Killshot (arena)\n\n### v31 — 2026-09-11\n\n'
        printf 'no proto · stamp — · source `%s` · tag `arena-31.0.0`\n\n' "$commit"
        printf '### v32 — 2026-09-12\n\n'
        printf 'no proto · stamp — · source `%s` · tag `arena-32.0.0`\n\n' "$commit"
        printf '## Julibrot Lab\n\n### v1 — 2026-09-11\n\n'
        printf 'no proto · stamp — · source `%s` · tag `julibrot-1.3.0`\n\n' "$commit"
        printf '## Ember\n\n### 1.1.0 — 2026-09-12\n\n'
        printf 'no proto · stamp — · source `%s` · tag `ember-1.1.0`\n\n' "$commit"
        printf '### 1.2.0 — 2026-09-13\n\n'
        printf 'no proto · stamp — · source `%s` · tag `ember-1.2.0`\n\n' "$commit"
        printf '## Fixture Game\n\n### v2 — 2026-09-13\n\n'
        printf 'no proto · stamp — · source `%s` · tag `fixture-2.2.0`\n\n' "$commit"
        printf '### v2 — 2026-09-14\n\n'
        printf 'no proto · stamp — · source `%s` · tag `fixture-2.3.0`\n\n' "$commit"
        printf '### v0 — 2026-09-14\n\n'
        printf 'no proto · stamp — · source `%s` · tag `fixture-0.2.0`\n' "$commit"
        printf '\n### v3 — 2026-09-15\n\n'
        printf 'no proto · stamp — · source `%s` · tag `fixture-3.0.0`\n' "$commit"
    } >> "$fixture/CHANGELOG.md"
    git -C "$fixture" add CHANGELOG.md
    git -C "$fixture" commit -qm 'fixture latest entries'
    arena_commit="$(git -C "$fixture" rev-parse HEAD)"
    git -C "$fixture" tag -a arena-31.0.0 -m 'fixture higher Arena tag' "$arena_commit"
    git -C "$fixture" commit --allow-empty -qm 'fixture lab promotion'
    lab_commit="$(git -C "$fixture" rev-parse HEAD)"
    git -C "$fixture" tag -a julibrot-1.3.0 -m 'fixture lab tag' "$lab_commit"
    git -C "$fixture" update-ref refs/remotes/origin/main "$lab_commit"
    if selected="$(promoted_latest_tag)" && [ "$selected" = julibrot-1.3.0 ]; then
        ok "lab at main wins without an Ember tag despite higher Arena version"
    else
        bad "lab at main was not selected: $selected"
    fi

    git -C "$fixture" commit --allow-empty -qm 'fixture Ember ahead of main'
    ember_commit="$(git -C "$fixture" rev-parse HEAD)"
    git -C "$fixture" tag -a ember-1.1.0 -m 'fixture unpromoted Ember tag' "$ember_commit"
    if selected="$(promoted_latest_tag)" && [ "$selected" = julibrot-1.3.0 ]; then
        ok "Ember tag ahead of main cannot displace the promoted lab"
    else
        bad "unpromoted Ember displaced the lab: $selected"
    fi
    if output="$(GITHUB_RELEASES_REPO="$fixture" GH="$fixture/gh-forbidden" \
            bash "$RELEASE_SCRIPT" --tag ember-1.1.0 --draft 2>&1)" \
            && [[ "$output" == *'plan release ember-1.1.0'* \
            && "$output" == *'--draft=true'* && "$output" == *'--latest=false'* ]]; then
        ok "unpromoted Ember draft nominates no latest release"
    else
        bad "unpromoted Ember draft planned a latest nomination or failed: $output"
    fi

    git -C "$fixture" commit --allow-empty -qm 'fixture later game promotion'
    game_commit="$(git -C "$fixture" rev-parse HEAD)"
    git -C "$fixture" tag -a fixture-2.2.0 -m 'fixture later game tag' "$game_commit"
    git -C "$fixture" branch -M main
    git -C "$fixture" update-ref refs/remotes/origin/main "$game_commit"
    if selected="$(promoted_latest_tag)" && [ "$selected" = fixture-2.2.0 ]; then
        ok "later game promotion replaces Ember as latest"
    else
        bad "later game was not selected: $selected"
    fi
    git -C "$fixture" update-ref refs/remotes/origin/main "$lab_commit"
    check_bulk_refusal "bulk --apply requires HEAD at refreshed origin/main" "bulk HEAD outside promoted main"
    git -C "$fixture" update-ref refs/remotes/origin/main "$game_commit"
    if GITHUB_RELEASES_REPO="$fixture" GH="$fixture/gh-forbidden" \
            bash "$RELEASE_SCRIPT" > "$fixture/plan.out" 2> "$fixture/plan.err" \
            && awk '
                /^github-releases: plan release / {
                    count++
                    if ($0 !~ / latest=(true|false) /) missing++
                    if ($0 ~ / latest=true /) { true_count++; true_tag=$4 }
                    last_tag=$4
                }
                END { exit !(count > 1 && missing == 0 && true_count == 1 &&
                             true_tag == "fixture-2.2.0" && last_tag == true_tag) }
            ' "$fixture/plan.out"; then
        ok "bulk dry-run places the promoted game last with one latest nomination"
    else
        bad "bulk dry-run order or latest flags differ"
    fi

    : > "$fixture/gh.log"
    if GITHUB_RELEASES_REPO="$fixture" GH="$fixture/gh-record" \
            GH_LOG="$fixture/gh.log" bash "$RELEASE_SCRIPT" --apply \
            > "$fixture/apply.out" 2> "$fixture/apply.err"; then
        check_recorded_latest create fixture-2.2.0 "bulk create"
    else
        bad "bulk create with recording release command failed"
    fi
    : > "$fixture/gh.log"
    if GITHUB_RELEASES_REPO="$fixture" GH="$fixture/gh-record" \
            GH_LOG="$fixture/gh.log" GH_VIEW_EXISTS=1 bash "$RELEASE_SCRIPT" --apply \
            > "$fixture/apply.out" 2> "$fixture/apply.err"; then
        check_recorded_latest edit fixture-2.2.0 "bulk edit"
    else
        bad "bulk edit with recording release command failed"
    fi
    check_single_publish fixture-2.2.0 true "single-tag promoted game"
    git -C "$fixture" checkout -q --detach "$arena_commit"
    check_single_publish arena-31.0.0 false "older single-tag release"
    git -C "$fixture" checkout -q --detach "$ember_commit"
    check_single_publish ember-1.1.0 false "unpromoted Ember release"
    git -C "$fixture" switch -q main

    git -C "$fixture" update-ref -d refs/remotes/origin/main
    : > "$fixture/gh.log"
    if GITHUB_RELEASES_REPO="$fixture" GH="$fixture/gh-record" \
            GH_LOG="$fixture/gh.log" bash "$RELEASE_SCRIPT" --apply --tag fixture-2.2.0 --draft \
            > "$fixture/apply.out" 2> "$fixture/apply.err" \
            && grep -Fq -- '--draft=true' "$fixture/gh.log" \
            && grep -Fq -- '--latest=false' "$fixture/gh.log" \
            && ! grep -Fq -- '--latest=true' "$fixture/gh.log"; then
        ok "draft needs no main identity and nominates none"
    else
        bad "draft required main or nominated latest"
    fi
    check_single_publish fixture-2.2.0 false "missing main ref"
    check_bulk_refusal "origin/main is missing" "bulk missing main ref"
    check_dry_without_latest "missing main ref"

    git -C "$fixture" commit --allow-empty -qm 'fixture untagged tip'
    untagged_commit="$(git -C "$fixture" rev-parse HEAD)"
    git -C "$fixture" reset -q --hard "$game_commit"
    git -C "$fixture" update-ref refs/remotes/origin/main "$untagged_commit"
    check_single_publish fixture-2.2.0 false "rerun after main moved" 1
    check_bulk_refusal "no eligible annotated stable release tag" "bulk main without a release tag"
    check_dry_without_latest "main without a release tag"
    git -C "$fixture" tag -a fixture-0.2.0 -m 'fixture prerelease only' "$untagged_commit"
    git -C "$fixture" checkout -q --detach "$untagged_commit"
    check_single_publish fixture-0.2.0 false "prerelease at main"
    git -C "$fixture" switch -q main
    check_bulk_refusal "no eligible annotated stable release tag" "bulk prerelease-only main tip"
    git -C "$fixture" tag -d fixture-0.2.0 >/dev/null
    git -C "$fixture" tag fixture-3.0.0 "$untagged_commit"
    check_bulk_refusal "no eligible annotated stable release tag" "bulk lightweight-only main tip"
    git -C "$fixture" tag -d fixture-3.0.0 >/dev/null
    git -C "$fixture" tag -a fixture-3.1.0 -m 'fixture without ledger entry' "$untagged_commit"
    check_bulk_refusal "no eligible annotated stable release tag" "bulk tag without exact ledger entry"
    git -C "$fixture" tag -d fixture-3.1.0 >/dev/null

    git -C "$fixture" update-ref refs/remotes/origin/main "$game_commit"
    git -C "$fixture" tag -d ember-1.1.0 >/dev/null
    git -C "$fixture" tag -a ember-1.1.0 -m 'fixture second eligible tag' "$game_commit"
    check_single_publish fixture-2.2.0 true "first tag at shared promoted commit"
    check_single_publish ember-1.1.0 true "second tag at shared promoted commit"
    if selected="$(promoted_latest_tag)" && [ "$selected" = ember-1.1.0 ]; then
        ok "bulk chooses the unique eligible Ember tag at main"
    else
        bad "bulk did not choose the unique Ember tag: $selected"
    fi
    : > "$fixture/gh.log"
    if GITHUB_RELEASES_REPO="$fixture" GH="$fixture/gh-record" \
            GH_LOG="$fixture/gh.log" bash "$RELEASE_SCRIPT" --apply \
            > "$fixture/apply.out" 2> "$fixture/apply.err"; then
        check_recorded_latest create ember-1.1.0 "bulk shared-commit create"
    else
        bad "bulk shared-commit publication failed"
    fi
    git -C "$fixture" tag -d ember-1.1.0 >/dev/null
    git -C "$fixture" tag -a fixture-2.3.0 -m 'fixture second game tag' "$game_commit"
    check_bulk_refusal "without one unique Ember tag" "bulk two games at main without Ember"
    git -C "$fixture" tag ember-1.1.0 "$game_commit"
    check_bulk_refusal "without one unique Ember tag" "bulk ignores a lightweight Ember tag beside two games"
    git -C "$fixture" tag -d ember-1.1.0 >/dev/null
    git -C "$fixture" tag -d fixture-2.3.0 >/dev/null
    git -C "$fixture" tag -a ember-1.1.0 -m 'fixture first Ember tag' "$game_commit"
    git -C "$fixture" tag -a ember-1.2.0 -m 'fixture second Ember tag' "$game_commit"
    check_bulk_refusal "without one unique Ember tag" "bulk two Ember tags at main"
    git -C "$fixture" tag -d ember-1.1.0 ember-1.2.0 >/dev/null

    fixture_tag_count="$(git -C "$fixture" tag -l | wc -l)"
    if [ "$FAILURES" -eq 0 ]; then
        echo "SELF-TEST PASS: $CHECKS checks, $fixture_tag_count tags, 0 failures, $((SECONDS - started))s wall"
        return 0
    fi
    echo "SELF-TEST FAIL: $CHECKS checks, $fixture_tag_count tags, $FAILURES failure(s), $((SECONDS - started))s wall" >&2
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
LATEST_TAG=""
if LATEST_TAG="$(promoted_latest_tag 2> "$TEST_WORK/selection.err")"; then
    SELECTED_AT_MAIN=true
else
    LATEST_TAG=""
    SELECTED_AT_MAIN=false
fi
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

if test_timed "selected-tag draft plan" capture_selected_draft_plan "$selected_tag"; then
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
if [ "$SELECTED_AT_MAIN" = true ] && [ "$LATEST_COUNT" -eq 1 ] \
        && awk -v wanted="$LATEST_TAG" '
            /^github-releases: plan release / {
                if ($0 !~ / latest=(true|false) /) missing++
                if ($0 ~ / latest=true /) { true_count++; true_tag=$4 }
                last_tag=$4
            }
            END { exit !(missing == 0 && true_count == 1 &&
                         true_tag == wanted && last_tag == wanted) }
        ' "$TEST_WORK/plan.out"; then
    ok "promoted $LATEST_TAG is the final planned latest release"
elif [ "$SELECTED_AT_MAIN" = false ] && [ "$LATEST_COUNT" -eq 0 ] \
        && grep -Eq 'origin/main is missing|no eligible annotated stable release tag|several eligible release tags' "$TEST_WORK/selection.err" \
        && awk '
            /^github-releases: plan release / {
                if ($0 !~ / latest=false /) bad++
            }
            END { exit bad != 0 }
        ' "$TEST_WORK/plan.out"; then
    ok "repository dry-run stays usable without an eligible origin/main and nominates none"
else
    bad "repository dry-run nomination does not match origin/main: $LATEST_COUNT marked latest"
fi

if [ "$FAILURES" -eq 0 ]; then
    echo "github-releases: $CHECKS checks, 0 failures, $tag_count tags, $plan_count plans, $LATEST_COUNT latest, $((SECONDS - started))s wall"
    exit 0
fi
echo "github-releases: $CHECKS checks, $FAILURES failure(s), $tag_count tags, $plan_count plans, $LATEST_COUNT latest, $((SECONDS - started))s wall" >&2
exit 1
