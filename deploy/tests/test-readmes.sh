#!/usr/bin/env bash
# Every directory containing a tracked file has a tracked README.md.
#
#   bash deploy/tests/test-readmes.sh
#   bash deploy/tests/test-readmes.sh --self-test
set -uo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"

check_repo() {
    local repo="$1"
    local dir file readme
    local missing=0
    declare -A tracked=()

    while IFS= read -r file; do
        tracked["$file"]=1
    done < <(git -C "$repo" ls-files)

    while IFS= read -r dir; do
        [ -n "$dir" ] || continue
        if [ "$dir" = "." ]; then
            readme="README.md"
        # GitHub renders .github/README.md in place of the root README on the repository landing page.
        elif [ "$dir" = ".github" ]; then
            readme=".github/CONTENTS.md"
        else
            readme="$dir/README.md"
        fi
        if [ -z "${tracked[$readme]+tracked}" ]; then
            echo "missing README.md: $dir" >&2
            missing=1
        fi
    done < <(git -C "$repo" ls-files | xargs -n1 dirname | sort -u)

    [ "$missing" -eq 0 ]
}

self_test() {
    local started allocated git_vars first github_missing
    started="$(date +%s)"
    if ! allocated="$(mktemp -d -t ember-readmetest-XXXXXX)" || [ ! -d "$allocated" ]; then
        echo "test-readmes: cannot create fixture directory" >&2
        return 1
    fi
    local -r tmp="${allocated:?}"
    README_TEST_TMP="$tmp"
    trap 'rm -rf -- "${README_TEST_TMP:?}"' EXIT

    # A hook's GIT_DIR can override the fixture directory even with git -C.
    git_vars="$(git rev-parse --local-env-vars)" || return 1
    unset -v ${git_vars:?} || return 1
    git -C "$tmp" init -q || return 1
    mkdir -p "$tmp/.github" "$tmp/documented" "$tmp/generated" "$tmp/undocumented"
    printf '# Fixture\n' > "$tmp/README.md"
    printf '# GitHub fixture\n' > "$tmp/.github/CONTENTS.md"
    printf '# Documented\n' > "$tmp/documented/README.md"
    printf 'tracked\n' > "$tmp/documented/file.txt"
    printf 'Generated from fixture-source.\n' > "$tmp/generated/README.md"
    printf 'tracked\n' > "$tmp/generated/artifact.txt"
    printf 'tracked\n' > "$tmp/undocumented/file.txt"
    git -C "$tmp" add .

    if first="$(check_repo "$tmp" 2>&1)"; then
        echo "SELF-TEST FAIL: a missing README.md was accepted" >&2
        return 1
    fi
    if [ "$first" != "missing README.md: undocumented" ]; then
        echo "SELF-TEST FAIL: wrong missing-directory report: $first" >&2
        return 1
    fi

    printf '# Undocumented no longer\n' > "$tmp/undocumented/README.md"
    git -C "$tmp" add undocumented/README.md
    if ! check_repo "$tmp"; then
        echo "SELF-TEST FAIL: a complete fixture was rejected" >&2
        return 1
    fi

    git -C "$tmp" rm -q -f .github/CONTENTS.md
    mkdir -p "$tmp/.github"
    printf 'tracked\n' > "$tmp/.github/fixture.yml"
    git -C "$tmp" add .github/fixture.yml
    if github_missing="$(check_repo "$tmp" 2>&1)"; then
        echo "SELF-TEST FAIL: .github without CONTENTS.md was accepted" >&2
        return 1
    fi
    if [ "$github_missing" != "missing README.md: .github" ]; then
        echo "SELF-TEST FAIL: wrong .github report: $github_missing" >&2
        return 1
    fi

    echo "SELF-TEST PASS: missing, complete, and .github exception fixtures, $(( $(date +%s) - started ))s"
}

if [ "${1:-}" = "--self-test" ]; then
    [ "$#" -eq 1 ] || { echo "usage: bash deploy/tests/test-readmes.sh [--self-test]" >&2; exit 2; }
    self_test
    exit $?
fi
[ "$#" -eq 0 ] || { echo "usage: bash deploy/tests/test-readmes.sh [--self-test]" >&2; exit 2; }

started="$(date +%s)"
if check_repo "$ROOT"; then
    echo "README CHECK PASS: every tracked directory is documented, $(( $(date +%s) - started ))s"
else
    status=$?
    echo "README CHECK FAIL: missing folder READMEs, $(( $(date +%s) - started ))s" >&2
    exit "$status"
fi
