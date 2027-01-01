#!/usr/bin/env bash
# Create or update GitHub releases from series-prefixed release tags.
# Dry-run by default. Bulk apply runs from clean main and may use the historical
# annotation and series-path fallback; --tag requires an exact CHANGELOG.md
# entry and applies one tag from a clean checkout at its target, which is the
# release workflow's path. Single-tag publication nominates its stable tag
# only when it points at origin/main; drafts nominate no latest release. Bulk
# apply requires one eligible tag there, or one eligible Ember tag among
# several, and places that tag last. Use
# --replace-drafts only in bulk mode for the
# superseded v20/v22 drafts.
#
#   bash deploy/github-releases.sh [--tag TAG] [--draft] [--replace-drafts]
#   bash deploy/github-releases.sh --apply [--tag TAG] [--draft] [--replace-drafts]
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DEFAULT_REPO="$(cd "$SCRIPT_DIR/.." && pwd)"
REPO="${GITHUB_RELEASES_REPO:-$DEFAULT_REPO}"
CHANGELOG="$REPO/CHANGELOG.md"
GAMES="$REPO/web/games.json"
GH_BIN="${GH:-gh}"
LATEST_TAG=""
GITHUB_RELEASES_WORK=""
RELEASE_WAS_PENDING=false

usage() {
    echo "usage: bash deploy/github-releases.sh [--apply] [--tag TAG] [--draft] [--replace-drafts]"
    echo "       --tag requires an exact CHANGELOG.md entry; only bulk backfill uses annotation and series-path fallback"
    echo "       --draft keeps the selected single-tag release unpublished until a later explicit edit"
    echo "       single-tag publication nominates its stable tag only at origin/main; bulk apply chooses one eligible tag or the unique Ember tag there"
}

die() {
    echo "github-releases: $*" >&2
    exit 1
}

timed() {
    local label="$1" began=$SECONDS status=0
    shift
    "$@" || status=$?
    printf 'github-releases: %s: %ss\n' "$label" "$((SECONDS - began))" >&2
    return "$status"
}

valid_tag() {
    [[ "$1" =~ ^[a-z0-9-]+-[0-9]+\.[0-9]+\.[0-9]+$ ]]
}

release_tags() {
    local tag
    while IFS= read -r tag; do
        valid_tag "$tag" && printf '%s\n' "$tag"
    done < <(git -C "$REPO" tag -l --sort=version:refname)
}

launcher_title_for() {
    local series="$1"
    awk -v wanted="$series" '
        function value(line) {
            sub(/^[^:]+:[[:space:]]*"/, "", line)
            sub(/",?[[:space:]]*$/, "", line)
            return line
        }
        /^[[:space:]]*"id":[[:space:]]*/ { id = value($0) }
        id == wanted && /^[[:space:]]*"title":[[:space:]]*/ {
            print value($0)
            exit
        }
    ' "$GAMES"
}

launcher_path_for_slot() {
    local series="$1" slot="$2"
    awk -v wanted="$series" -v wanted_slot="$slot" '
        function value(line) {
            sub(/^[^:]+:[[:space:]]*"/, "", line)
            sub(/",?[[:space:]]*$/, "", line)
            return line
        }
        /^[[:space:]]*"id":[[:space:]]*/ {
            id = value($0)
            selected = 0
        }
        id == wanted && /^[[:space:]]*"v":[[:space:]]*/ {
            selected = value($0) == wanted_slot
        }
        id == wanted && selected && /^[[:space:]]*"path":[[:space:]]*/ {
            print value($0)
            exit
        }
    ' "$GAMES"
}

launcher_path_for_version() {
    local series="$1" version="$2"
    awk -v wanted="$series" -v wanted_version="$version" '
        function value(line) {
            sub(/^[^:]+:[[:space:]]*"/, "", line)
            sub(/",?[[:space:]]*$/, "", line)
            return line
        }
        /^[[:space:]]*"id":[[:space:]]*/ {
            id = value($0)
            selected = 0
        }
        id == wanted && /^[[:space:]]*"version":[[:space:]]*/ {
            selected = value($0) == wanted_version
        }
        id == wanted && selected && /^[[:space:]]*"path":[[:space:]]*/ {
            print value($0)
            exit
        }
    ' "$GAMES"
}

series_title_for() {
    local series="$1" title
    title="$(launcher_title_for "$series")"
    if [ -n "$title" ]; then
        printf '%s\n' "$title"
        return
    fi
    case "$series" in
        ember) printf 'Ember\n' ;;
        *)
            [ -d "$REPO/web/labs/$series" ] || return 0
            printf '%s Lab\n' "${series^}"
            ;;
    esac
}

series_path_for() {
    local series="$1"
    case "$series" in
        ember) printf './\n' ;;
        *) [ ! -d "$REPO/web/labs/$series" ] || printf 'labs/%s/\n' "$series" ;;
    esac
}

changelog_entry_for() {
    local tag="$1"
    awk -v wanted="$tag" '
        function tag_field_matches(line, fields, count, field, prefix, rest) {
            count = split(line, fields, " · ")
            if (count < 4) return 0
            field = fields[4]
            prefix = "tag `" wanted "`"
            if (field == prefix || field == prefix " (pending)") return 1
            rest = substr(field, length(prefix) + 1)
            return index(field, prefix) == 1 && rest ~ /^ \(points at `[0-9a-f]+`\)$/
        }
        function emit() {
            sub(/\n+$/, "", chosen)
            printf "%s\n", chosen
        }
        function finish_entry() {
            if (entry != "" && matched) {
                matches++
                chosen = entry
            }
        }
        /^## / || /^### / {
            finish_entry()
            entry = ""
            matched = 0
            saw_release = 0
            if ($0 ~ /^## /) {
                section = substr($0, 4)
                sub(/[[:space:]]+$/, "", section)
            }
            if ($0 ~ /^### / && section != "Pending") {
                entry = $0 ORS
            }
            next
        }
        entry != "" {
            entry = entry $0 ORS
            if (!saw_release && $0 !~ /^[[:space:]]*$/) {
                saw_release = 1
                matched = tag_field_matches($0)
            }
        }
        END {
            finish_entry()
            if (matches > 1) {
                print "github-releases: tag " wanted " has " matches \
                      " matching CHANGELOG.md entries, expected one" > "/dev/stderr"
                exit 2
            }
            if (matches == 1) {
                emit()
            }
        }
    ' "$CHANGELOG"
}

promoted_latest_tag() {
    local main_sha tag target entry
    local -a eligible=() ember_eligible=()
    main_sha="$(git -C "$REPO" rev-parse --verify 'refs/remotes/origin/main^{commit}' 2>/dev/null)" || {
        echo "github-releases: origin/main is missing or does not resolve to a commit" >&2
        return 1
    }
    while IFS= read -r tag; do
        [ "$(git -C "$REPO" cat-file -t "refs/tags/$tag" 2>/dev/null)" = tag ] || continue
        target="$(git -C "$REPO" rev-parse "refs/tags/$tag^{commit}" 2>/dev/null)" || continue
        [ "$target" = "$main_sha" ] || continue
        [[ "${tag##*-}" =~ ^0\. ]] && continue
        entry="$(changelog_entry_for "$tag" 2>/dev/null)" || continue
        [ -n "$entry" ] || continue
        eligible+=("$tag")
        [ "${tag%-*}" = ember ] && ember_eligible+=("$tag")
    done < <(release_tags)
    case "${#eligible[@]}" in
        1) printf '%s\n' "${eligible[0]}" ;;
        0) echo "github-releases: no eligible annotated stable release tag with an exact CHANGELOG.md entry points at origin/main $main_sha" >&2; return 1 ;;
        *)
            if [ "${#ember_eligible[@]}" -eq 1 ]; then
                printf '%s\n' "${ember_eligible[0]}"
            else
                echo "github-releases: several eligible release tags point at origin/main $main_sha without one unique Ember tag: ${eligible[*]}" >&2
                return 1
            fi ;;
    esac
}

tag_annotation_for() {
    local tag="$1"
    [ "$(git -C "$REPO" cat-file -t "refs/tags/$tag")" = "tag" ] || return 1
    git -C "$REPO" for-each-ref \
        --format='%(contents:subject)%0a%0a%(contents:body)' "refs/tags/$tag"
}

derive_release() {
    local tag="$1" notes="$2" require_entry="${3:-}"
    local series version entry slot source_commit annotation tag_commit title
    local recorded_line tag_field tag_stamp

    valid_tag "$tag" || die "tag '$tag' does not match the release tag grammar"
    series="${tag%-*}"
    version="${tag##*-}"

    title="$(series_title_for "$series")"
    [ -n "$title" ] || die "no release title for series '$series'"
    RELEASE_TITLE="$title $version"
    RELEASE_LATEST=false
    [ "$tag" = "$LATEST_TAG" ] && RELEASE_LATEST=true
    RELEASE_PRERELEASE=false
    [[ "$version" =~ ^0\. ]] && RELEASE_PRERELEASE=true

    if ! entry="$(changelog_entry_for "$tag")"; then
        die "$tag has ambiguous CHANGELOG.md entries"
    fi
    RELEASE_HAS_ENTRY=false
    RELEASE_WAS_PENDING=false
    RELEASE_LINE=""
    if [ -n "$entry" ]; then
        RELEASE_HAS_ENTRY=true
        recorded_line="$(printf '%s\n' "$entry" | awk 'NR > 1 && NF { print; exit }')"
        RELEASE_LINE="$recorded_line"
        slot="$(printf '%s\n' "$entry" | awk 'NR == 1 { print $2 }')"
        RELEASE_PATH="$(launcher_path_for_slot "$series" "$slot")"
        [ -n "$RELEASE_PATH" ] || RELEASE_PATH="$(series_path_for "$series")"
        [ -n "$RELEASE_PATH" ] || die "$tag entry uses slot '$slot', which has no release path"
        tag_field="$(printf '%s\n' "$recorded_line" | awk -F ' · ' '{ print $4 }')"
        if [ "$tag_field" = "tag \`$tag\` (pending)" ]; then
            RELEASE_WAS_PENDING=true
            tag_commit="$(git -C "$REPO" rev-parse "refs/tags/$tag^{commit}")"
            tag_stamp="r$(git -C "$REPO" rev-list --count "refs/tags/$tag^{commit}")"
            source_commit="$tag_commit"
            RELEASE_LINE="${recorded_line% (pending)}"
            RELEASE_LINE="$(printf '%s\n' "$RELEASE_LINE" | awk \
                -v commit="$tag_commit" -v stamp="$tag_stamp" '
                {
                    sub(/stamp —/, "stamp " stamp)
                    sub(/source `[0-9a-f]+`/, "source `" commit "`")
                    print
                }
            ')"
            entry="$(printf '%s\n' "$entry" | awk -v old="$recorded_line" -v new="$RELEASE_LINE" '
                !changed && $0 == old { print new; changed = 1; next }
                { print }
            ')"
        else
            source_commit="$(printf '%s\n' "$RELEASE_LINE" | sed -nE 's/.*source `([0-9a-f]{7,40})`.*/\1/p')"
            if [ -z "$source_commit" ]; then
                source_commit="$(git -C "$REPO" rev-parse "refs/tags/$tag^{commit}")"
            fi
        fi
        RELEASE_ENTRY="$entry"
        {
            printf 'Tag `%s` · source commit `%s`\n\n' "$tag" "$source_commit"
            printf '%s\n\n' "$entry"
            printf 'Launcher path: `%s`\n' "$RELEASE_PATH"
        } > "$notes"
    else
        RELEASE_ENTRY=""
        [ -z "$require_entry" ] || die "$tag has no matching CHANGELOG.md entry; single-tag mode refuses annotation and series-path fallback"
        tag_commit="$(git -C "$REPO" rev-parse "refs/tags/$tag^{commit}")"
        RELEASE_PATH="$(launcher_path_for_version "$series" "$version")"
        [ -n "$RELEASE_PATH" ] || RELEASE_PATH="$(series_path_for "$series")"
        [ -n "$RELEASE_PATH" ] || die "$tag has no changelog entry or release path"
        annotation="$(tag_annotation_for "$tag")" || die "$tag has no changelog entry and is not annotated"
        [ -n "$annotation" ] || die "$tag has no changelog entry or annotation message"
        {
            printf 'Tag `%s` · source commit `%s`\n\n' "$tag" "$tag_commit"
            printf 'No matching `CHANGELOG.md` entry exists for `%s`.\n\n' "$tag"
            printf 'Tag annotation message:\n\n%s\n\n' "$annotation"
            printf 'Launcher path: `%s`\n' "$RELEASE_PATH"
        } > "$notes"
    fi
}

assert_pending_notes() {
    local tag="$1" notes="$2" tag_commit expected_header expected_stamp
    local line_source line_stamp

    tag_commit="$(git -C "$REPO" rev-parse "refs/tags/$tag^{commit}")"
    expected_stamp="r$(git -C "$REPO" rev-list --count "refs/tags/$tag^{commit}")"
    if grep -Fq '(pending)' "$notes"; then
        echo "pending release notes for $tag still contain '(pending)'" >&2
        return 1
    fi
    expected_header="Tag \`$tag\` · source commit \`$tag_commit\`"
    if ! grep -Fqx "$expected_header" "$notes"; then
        echo "pending release notes for $tag do not identify peeled tag commit $tag_commit" >&2
        return 1
    fi
    line_stamp="$(printf '%s\n' "$RELEASE_LINE" | awk -F ' · ' \
        '{ sub(/^stamp /, "", $2); print $2 }')"
    if [ "$line_stamp" != "$expected_stamp" ]; then
        echo "pending release notes for $tag carry stamp $line_stamp instead of deterministic stamp $expected_stamp" >&2
        return 1
    fi
    line_source="$(printf '%s\n' "$RELEASE_LINE" | sed -nE 's/.*source `([0-9a-f]{7,40})`.*/\1/p')"
    if [ "$line_source" != "$tag_commit" ] || ! grep -Fqx "$RELEASE_LINE" "$notes"; then
        echo "pending release notes for $tag carry source $line_source instead of peeled tag commit $tag_commit" >&2
        return 1
    fi
}

print_command() {
    local label="$1"
    shift
    printf 'github-releases: %s:' "$label"
    printf ' %q' "$@"
    printf '\n'
}

release_exists() {
    "$GH_BIN" release view "$1" >/dev/null 2>&1
}

inspect_draft() {
    "$GH_BIN" release view "$1" --json name,tagName,isDraft \
        --jq '[.name, .tagName, .isDraft] | @tsv'
}

replace_stale_drafts() {
    local apply="$1" old_tag title details actual_title actual_tag is_draft
    local -a stale=(
        'v22|v22 - skies and weather'
        'v20|v20 - the realism pass'
    )
    RELEASE_DELETES=0

    for details in "${stale[@]}"; do
        old_tag="${details%%|*}"
        title="${details#*|}"
        if [ -z "$apply" ]; then
            echo "github-releases: plan delete draft '$title' only if its title and draft state match"
            print_command "inspect draft $title" "$GH_BIN" release view "$old_tag" \
                --json name,tagName,isDraft --jq '[.name, .tagName, .isDraft] | @tsv'
            print_command "delete confirmed draft $title" "$GH_BIN" release delete "$old_tag" --yes
            continue
        fi

        if ! details="$(timed "inspect draft $title" inspect_draft "$old_tag")"; then
            echo "github-releases: stale draft '$title' is absent; skipping"
            continue
        fi
        IFS=$'\t' read -r actual_title actual_tag is_draft <<< "$details"
        if [ "$actual_title" != "$title" ] || [ "$actual_tag" != "$old_tag" ] || [ "$is_draft" != "true" ]; then
            echo "github-releases: retained $old_tag: expected draft '$title', got title '$actual_title' and draft '$is_draft'" >&2
            continue
        fi
        timed "delete draft $title" "$GH_BIN" release delete "$old_tag" --yes
        RELEASE_DELETES=$((RELEASE_DELETES + 1))
    done
}

main() {
    local started=$SECONDS apply="" draft="" replace_drafts="" selected_tag="" tag notes target
    local draft_state=false release_latest
    local creates=0 updates=0 release_count=0
    local work selected_entry main_sha
    local -a tags ordered create_args edit_args

    while [ "$#" -gt 0 ]; do
        case "$1" in
            --apply) apply=1 ;;
            --draft) draft=1 ;;
            --replace-drafts) replace_drafts=1 ;;
            --tag)
                shift
                [ "$#" -gt 0 ] || die "--tag requires a tag name"
                [ -z "$selected_tag" ] || die "--tag may be supplied only once"
                selected_tag="$1"
                ;;
            --help|-h) usage; exit 0 ;;
            --*) die "unknown option: $1" ;;
            *) die "unexpected argument: $1" ;;
        esac
        shift
    done

    git -C "$REPO" rev-parse --git-dir >/dev/null 2>&1 || die "$REPO is not a git checkout"
    [ -f "$CHANGELOG" ] || die "no CHANGELOG.md at $CHANGELOG"
    [ -f "$GAMES" ] || die "no web/games.json at $GAMES"
    [ -z "$selected_tag" ] || [ -z "$replace_drafts" ] || die "--replace-drafts is available only in bulk mode"
    [ -z "$draft" ] || [ -n "$selected_tag" ] || die "--draft requires --tag"
    [ -z "$draft" ] || draft_state=true
    if [ -n "$selected_tag" ]; then
        valid_tag "$selected_tag" || die "tag '$selected_tag' does not match the release tag grammar"
        git -C "$REPO" rev-parse -q --verify "refs/tags/$selected_tag" >/dev/null \
            || die "tag '$selected_tag' does not exist"
        selected_entry="$(changelog_entry_for "$selected_tag")" \
            || die "$selected_tag has ambiguous CHANGELOG.md entries"
        [ -n "$selected_entry" ] \
            || die "$selected_tag has no matching CHANGELOG.md entry; single-tag mode refuses annotation and series-path fallback"
    fi
    if [ -n "$apply" ]; then
        [ -z "$(git -C "$REPO" status --porcelain)" ] || die "--apply requires a clean checkout"
        if [ -n "$selected_tag" ]; then
            target="$(git -C "$REPO" rev-parse "refs/tags/$selected_tag^{commit}" 2>/dev/null)" \
                || die "tag '$selected_tag' does not resolve to a commit"
            [ "$(git -C "$REPO" rev-parse HEAD)" = "$target" ] || die "--apply --tag requires HEAD at $selected_tag's target"
        else
            [ "$(git -C "$REPO" symbolic-ref --quiet --short HEAD)" = "main" ] || die "bulk --apply must run from main"
        fi
    fi

    LATEST_TAG=""
    if [ "$draft_state" = false ]; then
        if [ -n "$selected_tag" ]; then
            main_sha="$(git -C "$REPO" rev-parse --verify 'refs/remotes/origin/main^{commit}' 2>/dev/null || true)"
            target="$(git -C "$REPO" rev-parse "refs/tags/$selected_tag^{commit}" 2>/dev/null || true)"
            if [ -n "$main_sha" ] && [ "$target" = "$main_sha" ] \
                    && [[ ! "${selected_tag##*-}" =~ ^0\. ]]; then
                LATEST_TAG="$selected_tag"
            fi
        elif ! LATEST_TAG="$(promoted_latest_tag)"; then
            [ -z "$apply" ] || die "cannot publish without a unique eligible release at origin/main"
            echo "github-releases: dry-run has no latest nomination" >&2
        fi
    fi
    if [ -n "$apply" ] && [ -z "$selected_tag" ]; then
        main_sha="$(git -C "$REPO" rev-parse --verify 'refs/remotes/origin/main^{commit}')"
        [ "$(git -C "$REPO" rev-parse HEAD)" = "$main_sha" ] \
            || die "bulk --apply requires HEAD at refreshed origin/main $main_sha"
    fi

    if [ -n "$selected_tag" ]; then
        tags=("$selected_tag")
    else
        mapfile -t tags < <(release_tags)
        if [ -n "$LATEST_TAG" ]; then
            ordered=()
            for tag in "${tags[@]}"; do
                [ "$tag" = "$LATEST_TAG" ] || ordered+=("$tag")
            done
            tags=("${ordered[@]}" "$LATEST_TAG")
        fi
    fi
    [ "${#tags[@]}" -gt 0 ] || die "no series-prefixed release tags found"

    work="$(mktemp -d -t ember-github-releases-XXXXXX)" \
        || die "unable to create temporary directory"
    GITHUB_RELEASES_WORK="$work"
    trap '[ -z "$GITHUB_RELEASES_WORK" ] || rm -r -- "$GITHUB_RELEASES_WORK"' EXIT

    if [ -n "$replace_drafts" ]; then
        replace_stale_drafts "$apply"
    else
        RELEASE_DELETES=0
    fi

    for tag in "${tags[@]}"; do
        notes="$work/$tag.md"
        timed "derive $tag" derive_release "$tag" "$notes" "$selected_tag"
        release_count=$((release_count + 1))
        release_latest="$RELEASE_LATEST"
        [ "$draft_state" = false ] || release_latest=false
        if [ "$RELEASE_WAS_PENDING" = true ]; then
            assert_pending_notes "$tag" "$notes" \
                || die "refusing to publish inconsistent pending release notes for $tag"
        fi
        create_args=(release create "$tag" --verify-tag --title "$RELEASE_TITLE" \
            --notes-file "$notes" --draft="$draft_state" --prerelease="$RELEASE_PRERELEASE" \
            --latest="$release_latest")
        edit_args=(release edit "$tag" --title "$RELEASE_TITLE" --notes-file "$notes" \
            --draft="$draft_state" --prerelease="$RELEASE_PRERELEASE" --latest="$release_latest")

        if [ -z "$apply" ]; then
            echo "github-releases: plan release $tag title='$RELEASE_TITLE' draft=$draft_state latest=$release_latest prerelease=$RELEASE_PRERELEASE"
            print_command "inspect $tag" "$GH_BIN" release view "$tag"
            print_command "create $tag if absent" "$GH_BIN" "${create_args[@]}"
            print_command "update $tag if present" "$GH_BIN" "${edit_args[@]}"
        elif timed "inspect $tag" release_exists "$tag"; then
            timed "update $tag" "$GH_BIN" "${edit_args[@]}"
            updates=$((updates + 1))
        else
            timed "create $tag" "$GH_BIN" "${create_args[@]}"
            creates=$((creates + 1))
        fi
    done

    if [ -n "$apply" ]; then
        echo "github-releases: applied $release_count release(s): $creates created, $updates updated, $RELEASE_DELETES stale draft(s) deleted in $((SECONDS - started))s"
    else
        echo "github-releases: dry-run; $release_count release(s), $RELEASE_DELETES confirmed deletion(s), $((SECONDS - started))s"
    fi
}

if [[ "${BASH_SOURCE[0]}" = "$0" ]]; then
    main "$@"
fi
