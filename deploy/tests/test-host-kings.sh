#!/usr/bin/env bash
# host.sh's whole-game wiring with fake build products: no compiler or network.
#
#   bash deploy/tests/test-host-kings.sh
#
# This pins the historical arena/fire argv beside the ports, explicit names and
# commit-aware probes of the two games that were born with `--name` — Kings and
# League — together with the pid/url files, the local host.json and the exact
# eight-process shutdown contract. The source fixture models CI's detached
# checkout before publishing the tested commit as a branch, because deployed
# hosts track a branch rather than a bare HEAD.
#
# The file keeps its Kings name because it is one fixture running one host
# lifecycle: a separate league suite would clone the same bare repository,
# stand up the same shims and repeat the same up/update/down to assert two
# more argv lines. Each game added here costs a handful of assertions inside
# a lifecycle that already runs.
set -euo pipefail

# A hook's GIT_DIR can override git -C and redirect fixture writes to the
# caller's repository. Clear Git's local settings before touching any repo.
git_vars="$(git rev-parse --local-env-vars)"
unset -v ${git_vars:?}

HERE="$(cd "$(dirname "$0")" && pwd)"
DEPLOY="$(cd "$HERE/.." && pwd)"
ROOT="$(cd "$DEPLOY/.." && pwd)"
# shellcheck source=deploy/tests/lib.sh
. "$HERE/lib.sh"

TMP="$(mktemp -d -t ember-kings-hosttest-XXXXXX)"
pidof_file() { cut -d' ' -f1 "$1"; }
cleanup() {
    for file in "$TMP"/home/run/*.pid; do
        [ -f "$file" ] || continue
        kill -9 "$(pidof_file "$file")" 2>/dev/null || true
    done
    rm -rf "$TMP"
}
trap cleanup EXIT

SOURCE_COMMIT="$(git -C "$ROOT" rev-parse 'HEAD^{commit}')"
git clone -q --bare "$ROOT" "$TMP/source.git"
# GitHub checkout and the detached pod gate can leave a bare clone's HEAD as
# an object id. Reproduce that shape on every Git version, then give the host
# fixture the real default branch that a deployment remote must publish.
git --git-dir="$TMP/source.git" update-ref --no-deref HEAD "$SOURCE_COMMIT"
git --git-dir="$TMP/source.git" update-ref refs/heads/main "$SOURCE_COMMIT"
git --git-dir="$TMP/source.git" symbolic-ref HEAD refs/heads/main
mkdir -p "$TMP/bin"
cp "$HERE/shims/cargo" "$TMP/bin/cargo"
cp "$HERE/shims/cloudflared-stub.sh" "$TMP/bin/cloudflared"
chmod +x "$TMP/bin/cargo" "$TMP/bin/cloudflared"
PAGES="$TMP/pages.git"
git init -q --bare "$PAGES"

export PATH="$TMP/bin:$PATH"
export SHIM_LOG="$TMP/wiring.log"
export EMBER_FAKE_CARGO_TARGET="$TMP/target"
export EMBER_FAKE_SERVER="$HERE/shims/host-server-stub.sh"
export EMBER_FAKE_PROBE="$HERE/shims/host-probe-stub.sh"
export CARGO_TARGET_DIR="$EMBER_FAKE_CARGO_TARGET"
export EMBER_CONF_DIR="$TMP/conf"
export EMBER_NAME_FILE="$TMP/conf/host-name"
export EMBER_HOST_NAME="quiet-egret"
export EMBER_HOME="$TMP/home"
export EMBER_REPO="$TMP/source.git"
export EMBER_REF=main
export EMBER_PUBLISH="$PAGES#host-book"
export EMBER_TUNNEL_BIN="$TMP/bin/cloudflared"
export EMBER_ARENA_PORT=17780
export EMBER_FIRE_PORT=17781
export EMBER_KINGS_PORT=17782
export EMBER_LEAGUE_PORT=17783

echo "== detached CI source becomes a tracked host branch =="
is "$(git --git-dir="$TMP/source.git" symbolic-ref HEAD)" "refs/heads/main" "source fixture publishes a default branch"
is "$(git --git-dir="$TMP/source.git" rev-parse 'refs/heads/main^{commit}')" "$SOURCE_COMMIT" "source branch points at the detached checkout commit"

echo "== no deployment recorded =="
bash "$DEPLOY/host.sh" status > "$TMP/status.log" 2>&1 || bad "status failed before the first deployment"
grep -E '^(ref|deployed):' "$TMP/status.log" || bad "status omitted the initial state"
contains "$(cat "$TMP/status.log")" "deployed:  none recorded" "no deployment before the first up"
contains "$(cat "$TMP/status.log")" "arena server: DOWN" "status still lists the servers"
if bash "$DEPLOY/host.sh" tunnels > "$TMP/tunnels.log" 2>&1; then
    bad "tunnels accepted a host that never deployed"
else
    contains "$(cat "$TMP/tunnels.log")" "nothing deployed yet; run host.sh up" "tunnels requires a deployment"
fi

echo "== fake host up =="
if bash "$DEPLOY/host.sh" up > "$TMP/up.log" 2>&1; then
    ok "host.sh up succeeded"
else
    bad "host.sh up failed"
    tail -60 "$TMP/up.log" >&2
    summary host-kings
    exit 1
fi
contains "$(cat "$EMBER_CONF_DIR/host.env")" "#EMBER_REF=main" "new host configuration follows the release line by default"

WIRE="$(cat "$SHIM_LOG")"
contains "$WIRE" "arena-server [--bind] [127.0.0.1:17780]" "arena launch argv is unchanged"
contains "$WIRE" "fire-server [127.0.0.1:17781]" "fire launch argv is unchanged"
contains "$WIRE" "kings-server [127.0.0.1:17782] [--name] [quiet-egret]" "Kings launches on 7782's override with its name"
contains "$WIRE" "league-server [127.0.0.1:17783] [--name] [quiet-egret]" "League launches on 7783's override with its name"
contains "$WIRE" "wsbot [ws://127.0.0.1:17780]" "arena keeps its wsbot probe"
contains "$WIRE" "fire-probe [ws://127.0.0.1:17781]" "fire keeps its own probe binary"
COMMIT="$(git --git-dir="$TMP/source.git" rev-parse --short HEAD)"
contains "$WIRE" "kings-probe [ws://127.0.0.1:17782] [--expect-commit] [$COMMIT]" "Kings loopback probe checks the deployed commit"
is "$(grep -c '^kings-probe .*--expect-commit' "$SHIM_LOG")" "2" "Kings checks the commit locally and publicly"
contains "$WIRE" "league-probe [ws://127.0.0.1:17783] [health-local] [--expect-commit] [$COMMIT]" "League loopback probe names its lobby and checks the deployed commit"
is "$(grep -c '^league-probe .*--expect-commit' "$SHIM_LOG")" "2" "League checks the commit locally and publicly"
is "$(grep -c '^league-probe \[ws://127.0.0.1:17783\] \[health-public\]' "$SHIM_LOG")" "1" "the public League probe uses a lobby name the loopback one is not holding"
contains "$WIRE" "cargo [build] [--release] [-p] [league-server] [--example] [wsprobe]" "League's probe is built from the example its own crate declares"

echo "== four pid/url pairs and the local entry =="
is "$(find "$EMBER_HOME/run" -name '*.pid' -type f | wc -l | tr -d ' ')" "8" "exactly four server/tunnel pid pairs exist"
is "$(find "$EMBER_HOME/run" -name '*.url' -type f | wc -l | tr -d ' ')" "4" "exactly four game URL files exist"
for game in arena fire kings league; do
    if [ -s "$EMBER_HOME/run/server-$game.pid" ]; then ok "$game server pid recorded"; else bad "$game server pid missing"; fi
    if [ -s "$EMBER_HOME/run/tunnel-$game.pid" ]; then ok "$game tunnel pid recorded"; else bad "$game tunnel pid missing"; fi
done
LOCAL="$EMBER_HOME/run/host.json"
is "$(jget "$LOCAL" 'd["name"]')" "quiet-egret" "local entry names the host"
is "$(jget "$LOCAL" 'd["kings_ws"]')" "ws://127.0.0.1:17782" "local entry carries Kings' address"
is "$(jget "$LOCAL" 'd["kings_proto"]')" "1" "local entry carries Kings' protocol"
is "$(jget "$LOCAL" 'd["kings_commit"]')" "$COMMIT" "local entry carries Kings' build stamp"
is "$(jget "$LOCAL" 'd["league_ws"]')" "ws://127.0.0.1:17783" "local entry carries League's address"
is "$(jget "$LOCAL" 'd["league_proto"]')" "2" "local entry carries League's protocol"
is "$(jget "$LOCAL" 'd["league_commit"]')" "$COMMIT" "local entry carries League's build stamp"

echo "== unchanged update preserves all four servers and refreshes host.json =="
BEFORE="$(pidof_file "$EMBER_HOME/run/server-kings.pid")"
LEAGUE_BEFORE="$(pidof_file "$EMBER_HOME/run/server-league.pid")"
bash "$DEPLOY/host.sh" update > "$TMP/update.log" 2>&1 || bad "unchanged update failed"
contains "$(cat "$TMP/update.log")" "all four servers are running" "update requires all four servers"
is "$(pidof_file "$EMBER_HOME/run/server-kings.pid")" "$BEFORE" "unchanged update did not restart Kings"
is "$(pidof_file "$EMBER_HOME/run/server-league.pid")" "$LEAGUE_BEFORE" "unchanged update did not restart League"
if [ -s "$LOCAL" ]; then ok "unchanged update left host.json current"; else bad "unchanged update lost host.json"; fi

RUN="$EMBER_HOME/run"
RELEASE="$EMBER_FAKE_CARGO_TARGET/release"
EXAMPLES="$RELEASE/examples"
mkdir "$TMP/before"

# Give each attempt a new commit with the same valid inputs, even if the
# previous attempt recorded its revision. Only the disposable origin moves.
advance_main() {
    local parent
    parent="$(git --git-dir="$EMBER_REPO" rev-parse refs/heads/main)"
    NEXT="$(git --git-dir="$EMBER_REPO" -c user.name=Fixture -c user.email=fixture@example.invalid \
        commit-tree "$parent^{tree}" -p "$parent" -m "Update for $1")"
    git --git-dir="$EMBER_REPO" update-ref refs/heads/main "$NEXT" "$parent"
}

# Simulate partial output with old Fire and three new products. Any launch
# would log a label. The stand-in probes cannot verify a compiled identity.
seed_mixed_target() {
    local game revision
    for game in arena fire kings league; do
        revision="$NEXT"
        if [ "$game" = fire ]; then revision="$(cat "$RUN/deployed")"; fi
        printf '#!/usr/bin/env bash\necho "%s build %s" >> "$SHIM_LOG"\n. "$EMBER_FAKE_SERVER"\n' \
            "$game" "$revision" > "$RELEASE/$game-server"
    done
}

check_surviving_server() {
    local game="$1" pid stamp
    read -r pid stamp < "$TMP/before/server-$game.pid"
    if ! cmp -s "$TMP/before/server-$game.pid" "$RUN/server-$game.pid"; then
        bad "$game changed its PID record"
    elif ! kill -0 "$pid" 2>/dev/null; then
        bad "$game lost the original process"
    elif [ -r "/proc/$$/stat" ]; then
        is "$(awk '$3 != "Z" {print $22}' "/proc/$pid/stat")" "$stamp" "$game kept its live PID and start time"
    else
        ok "$game kept its live PID (no /proc to verify start time)"
    fi
}

for fault in first all mixed copy; do
    # Both entry points must let the build stop on its first failure.
    action=update
    if [ "$fault" = all ]; then action=up; fi
    echo "== failed source build: $action ($fault) =="
    advance_main "$fault"
    cp "$RUN"/server-*.pid "$RUN/deployed" "$LOCAL" "$TMP/before/"
    book_before="$(git --git-dir="$PAGES" rev-parse refs/heads/host-book)"
    case "$fault" in
        first) refuse=arena-server ;;
        all) refuse="arena-server fire-server kings-server league-server" ;;
        mixed)
            seed_mixed_target
            refuse=fire-server
            ;;
        copy)
            # Fire's cp must reject two names for the same file. League's
            # final copy uses the independent wsprobe and league-probe paths.
            ln -f "$EXAMPLES/probe" "$EXAMPLES/fire-probe"
            refuse=""
            ;;
    esac

    : > "$SHIM_LOG"
    rc=0
    EMBER_FAKE_CARGO_FAIL_PACKAGES="$refuse" bash "$DEPLOY/host.sh" "$action" > "$TMP/build.log" 2>&1 || rc=$?
    output="$(cat "$TMP/build.log")"
    is "$(git -C "$EMBER_HOME/src" rev-parse HEAD)" "$NEXT" "$action checked out the new revision"
    is "$(head -n 1 "$SHIM_LOG")" "cargo [build] [--release] [-p] [arena-server] [-p] [fire-server] [-p] [kings-server] [-p] [league-server]" "the first build selected all four servers"
    if [ "$fault" = copy ]; then
        contains "$output" "fire-probe" "the intermediate copy failed at Fire"
        contains "$(cat "$SHIM_LOG")" "[-p] [fire-server] [--example] [probe]" "the Fire probe was built"
        is "$(grep -c '^cargo ' "$SHIM_LOG")" 3 "no build followed the failed copy"
        rm "$EXAMPLES/fire-probe"
    else
        contains "$output" "cargo shim: refused build for ${refuse%% *}" "Cargo refused the selected package"
        is "$(grep -c '^cargo ' "$SHIM_LOG")" 1 "no build followed the first failure"
    fi

    is "$rc" 1 "$action failed"
    contains "$output" "host.sh: build failed" "$action identified the build failure"
    is "$(grep -vc '^cargo ' "$SHIM_LOG")" 0 "the failed $action launched no server or probe"
    case "$output" in
        *"stopping the servers"*|*"publishing"*) bad "the failed $action reached shutdown or publication" ;;
        *) ok "$action stopped before shutdown and publication" ;;
    esac
    for game in arena fire kings league; do
        check_surviving_server "$game"
    done
    if cmp -s "$TMP/before/deployed" "$RUN/deployed" && cmp -s "$TMP/before/host.json" "$LOCAL"; then
        ok "the deployed record and local entry are byte-identical"
    else
        bad "the failed $action changed the deployed record or local entry"
    fi
    is "$(git --git-dir="$PAGES" rev-parse refs/heads/host-book)" "$book_before" "the published book did not move"
done

echo "== retry the last revision with the fault cleared =="
if bash "$DEPLOY/host.sh" update > "$TMP/retry.log" 2>&1; then
    ok "retry succeeded"
else
    bad "retry failed"
    tail -60 "$TMP/retry.log" >&2
fi
is "$(cat "$RUN/deployed")" "$NEXT" "retry recorded the requested revision"
git --git-dir="$PAGES" show refs/heads/host-book:host.json > "$TMP/published.json"
is "$(jget "$TMP/published.json" 'd["commit"]')" "$(git -C "$EMBER_HOME/src" rev-parse --short "$NEXT")" "retry published the requested commit"

echo "== a missing remote main never falls back to stale local main =="
DEPLOYED_BEFORE="$(cat "$EMBER_HOME/run/deployed")"
SERVER_BEFORE="$(pidof_file "$EMBER_HOME/run/server-kings.pid")"
STALE="$(git -C "$EMBER_HOME/src" rev-parse HEAD^)"
git -C "$EMBER_HOME/src" branch -f main "$STALE"
git --git-dir="$TMP/source.git" update-ref -d refs/heads/main
export EMBER_REF=main
if bash "$DEPLOY/host.sh" update > "$TMP/stale-main.log" 2>&1; then
    bad "update accepted stale local main after origin/main disappeared"
else
    ok "update fails when origin/main is absent"
fi
contains "$(cat "$TMP/stale-main.log")" "EMBER_REF='main' names no commit" "the missing remote branch is named"
is "$(cat "$EMBER_HOME/run/deployed")" "$DEPLOYED_BEFORE" "the deployed marker is untouched after ref resolution fails"
is "$(pidof_file "$EMBER_HOME/run/server-kings.pid")" "$SERVER_BEFORE" "the last server remains live after ref resolution fails"
export EMBER_REF=main

# A small source tree is enough for the fake compiler. Cross the rename in
# both directions so the checkout cannot even supply the right crate name.
protocol_commit() {
    local parent="$1" arena="$2" game blob tree
    shift 2
    git -C "$EMBER_REPO" read-tree --empty
    for game in "$arena" fire kings league; do
        if [ "$1" = missing ]; then shift; continue; fi
        blob="$(printf 'pub const PROTO_VERSION: u16 = %s;\n' "$1" |
            git -C "$EMBER_REPO" hash-object -w --stdin)"
        git -C "$EMBER_REPO" update-index --add --cacheinfo "100644,$blob,crates/$game-core/src/proto.rs"
        shift
    done
    tree="$(git -C "$EMBER_REPO" write-tree)"
    git -C "$EMBER_REPO" -c user.name=Fixture -c user.email=fixture@example.invalid \
        commit-tree "$tree" -p "$parent" -m "Change protocols with $arena"
}

protocols() {
    jget "$1" '[d["proto"], d.get("fire_proto"), d["kings_proto"], d["league_proto"]]'
}

check_entry() {
    local file="$1" label="$2" address="$3" expected="$4" revision="$5" actual short version
    local prefixes='("", "fire_", "kings_", "league_")'
    if [ "${6:-}" = without-fire ]; then
        prefixes='("", "kings_", "league_")'
        is "$(jget "$file" 'sorted(k for k in d if k.startswith("fire_"))')" '[]' "$label dropped Fire completely"
    fi
    actual="$(protocols "$file")"
    short="$(git -C "$EMBER_HOME/src" rev-parse --short "$revision")"
    version="r$(git -C "$EMBER_HOME/src" rev-list --count "$revision")"
    echo "    $label protocols=$actual commit=$(jget "$file" 'd["commit"]') version=$(jget "$file" 'd["version"]')"
    is "$(jget "$file" 'd["ws"]')" "$address" "$label carries the new address"
    is "$actual" "$expected" "$label has the expected protocols"
    is "$(jget "$file" "sorted(set(d[p+'commit'] for p in $prefixes))")" "['$short']" "$label identifies the deployed commit for every listed game"
    is "$(jget "$file" "sorted(set(d[p+'version'] for p in $prefixes))")" "['$version']" "$label identifies the deployed version for every listed game"
}

check_protocol_change() {
    local game="$1" expected deployed failed short address book rc=0 id
    shift
    expected="$(protocols "$LOCAL")"
    deployed="$(cat "$RUN/deployed")"
    failed="$(protocol_commit "$deployed" "$game" "$@")"
    git -C "$EMBER_REPO" update-ref refs/heads/main "$failed"
    cp "$RUN"/server-*.pid "$TMP/before/"
    echo "== failed $game build, deployed protocols=$expected =="
    EMBER_FAKE_CARGO_FAIL_PACKAGES="$game-server" bash "$DEPLOY/host.sh" update > "$TMP/build.log" 2>&1 || rc=$?
    is "$rc" 1 "the protocol-changing build failed"
    contains "$(cat "$TMP/build.log")" "cargo shim: refused build for $game-server" "the checkout selected $game-server"
    is "$(git -C "$EMBER_HOME/src" rev-parse HEAD)" "$failed" "checked out the changed protocols"
    short="$(git -C "$EMBER_HOME/src" rev-parse --short "$failed")"
    bash "$DEPLOY/host.sh" status > "$TMP/status.log" 2>&1 || bad "status failed"
    grep -E '^(ref|deployed):' "$TMP/status.log" || bad "status omitted the checkout"
    contains "$(cat "$TMP/status.log")" "ref:       main -> $short " "status shows the failed checkout"
    is "$(grep '^deployed:' "$TMP/status.log")" "deployed:  $deployed" "status separates the deployed revision"

    # Change a fixture address so a no-op cannot pass by leaving old data.
    address="ws://127.0.0.1:17780/$game"
    echo "$address" > "$RUN/arena.url"
    : > "$SHIM_LOG"
    bash "$DEPLOY/host.sh" tunnels > "$TMP/tunnels.log" 2>&1 || bad "tunnels failed"
    git -C "$PAGES" show refs/heads/host-book:host.json > "$TMP/published.json"
    check_entry "$LOCAL" "tunnels local" "$address" "$expected" "$deployed"
    check_entry "$TMP/published.json" "tunnels mirror" "$address" "$expected" "$deployed"

    book="$(git -C "$PAGES" rev-parse refs/heads/host-book)"
    git -C "$EMBER_REPO" update-ref refs/heads/main "$deployed" "$failed"
    mv "$LOCAL" "$TMP/before/host.json"
    bash "$DEPLOY/host.sh" update > "$TMP/update.log" 2>&1 || bad "rollback update failed"
    contains "$(cat "$TMP/update.log")" "all four servers are running" "rollback refreshed only the local entry"
    check_entry "$LOCAL" "rollback local" "$address" "$expected" "$deployed"
    is "$(git -C "$PAGES" rev-parse refs/heads/host-book)" "$book" "rollback did not republish"
    is "$(git -C "$EMBER_HOME/src" rev-parse HEAD)" "$failed" "rollback left the failed checkout in place"
    is "$(cat "$RUN/deployed")" "$deployed" "the deployed revision stayed put"
    is "$(grep -c '^cargo ' "$SHIM_LOG")" 0 "neither entry refresh rebuilt the servers"
    for id in arena fire kings league; do check_surviving_server "$id"; done
    FAILED_REV="$failed"
}

# Omit the branch from a disposable mirror destination. A fresh address
# proves the local write happened before the destination was rejected.
check_bad_destination() {
    local action="$1" coverage="$2" rc=0 book address output
    address="ws://127.0.0.1:17780/bad-destination-$action-$coverage"
    echo "$address" > "$RUN/arena.url"
    book="$(git -C "$PAGES" rev-parse refs/heads/host-book)"
    EMBER_NO_MINT=1 EMBER_PUBLISH="$PAGES" bash "$DEPLOY/host.sh" "$action" > "$TMP/destination.log" 2>&1 || rc=$?
    output="$(cat "$TMP/destination.log")"
    echo "    $action $coverage malformed destination status=$rc"
    contains "$output" "host.sh: EMBER_PUBLISH='$PAGES' is not none or <git url>#<branch>" "$action identified the missing branch"
    if [ "$coverage" = partial ]; then
        contains "$output" "dropping: fire" "$action still lacks a Fire tunnel"
        is "$rc" 3 "$action kept the timer's backoff signal despite the malformed destination"
        if [ "$action" = up ]; then
            contains "$output" "'host.sh tunnels' finishes the job" "partial up retained the retry hint"
        fi
    else
        is "$rc" 1 "$action reported the malformed destination with all tunnels proven"
        contains "$output" "but publishing FAILED" "up reported the failed publication"
    fi
    is "$(jget "$LOCAL" 'd["ws"]')" "$address" "$action wrote the local address"
    is "$(git -C "$PAGES" rev-parse refs/heads/host-book)" "$book" "$action left the mirror unchanged"
}

check_partial() {
    local action="$1" expected="$2" revision="$3" address="ws://127.0.0.1:17780/partial-$1" rc=0
    echo "$address" > "$RUN/arena.url"
    EMBER_NO_MINT=1 bash "$DEPLOY/host.sh" "$action" > "$TMP/partial.log" 2>&1 || rc=$?
    is "$rc" 3 "$action returned 3 with Fire missing"
    contains "$(cat "$TMP/partial.log")" "publishing the proven games only (dropping: fire)" "$action names the missing tunnel"
    if [ "$action" = up ]; then
        contains "$(cat "$TMP/partial.log")" "'host.sh tunnels' finishes the job" "up explains how to retry"
    fi
    git -C "$PAGES" show refs/heads/host-book:host.json > "$TMP/published.json"
    check_entry "$LOCAL" "$action partial local" "$address" "$expected" "$revision" without-fire
    check_entry "$TMP/published.json" "$action partial mirror" "$address" "$expected" "$revision" without-fire
}

without_fire="$(jget "$LOCAL" '[d["proto"], None, d["kings_proto"], d["league_proto"]]')"
check_protocol_change pong 41 42 43 44
echo "== missing Fire tunnel after a failed Pong build =="
kill -9 "$(pidof_file "$RUN/tunnel-fire.pid")"
check_partial tunnels "$without_fire" "$DEPLOYED_BEFORE"
# Deploy Pong with Fire still missing, then restore all four tunnels.
git -C "$EMBER_REPO" update-ref refs/heads/main "$FAILED_REV" "$DEPLOYED_BEFORE"
check_partial up '[41, None, 43, 44]' "$FAILED_REV"
check_bad_destination tunnels partial
check_bad_destination up partial
bash "$DEPLOY/host.sh" tunnels > "$TMP/pong.log" 2>&1 || bad "restoring Fire failed"
check_bad_destination up full
is "$(cat "$RUN/deployed")" "$FAILED_REV" "the synthetic Pong revision was deployed"
is "$(protocols "$LOCAL")" '[41, 42, 43, 44]' "Pong supplied its own protocols"
check_protocol_change arena 51 52 53 54

echo "== refuse unavailable deployed sources without replacing either entry =="
# Keep the good Arena sources in the checkout. Point only the fixture's
# record at unavailable data so any fallback to those sources would succeed.
GOOD="$(cat "$RUN/deployed")"
cp "$LOCAL" "$TMP/before/host.json"
book_before="$(git -C "$PAGES" rev-parse refs/heads/host-book)"
check_refusal() {
    local action="$1" diagnostic="$2" expected_rc="${3:-1}" rc=0
    bash "$DEPLOY/host.sh" "$action" > "$TMP/refusal.log" 2>&1 || rc=$?
    echo "    $action status=$rc"
    grep -E '^host.sh:|^== publishing the proven|players will not find|Correct the error' "$TMP/refusal.log" || bad "missing refusal diagnostic"
    is "$rc" "$expected_rc" "$action refused publication with status $expected_rc"
    contains "$(cat "$TMP/refusal.log")" "host.sh: $diagnostic" "$action reported $diagnostic"
    if cmp -s "$LOCAL" "$TMP/before/host.json"; then ok "$action preserved the local entry"; else bad "$action overwrote the local entry"; fi
    is "$(git -C "$PAGES" rev-parse refs/heads/host-book)" "$book_before" "$action preserved the mirror"
}

echo "== status survives an empty record and an unborn checkout =="
: > "$RUN/deployed"
checkout="$(git -C "$EMBER_HOME/src" rev-parse HEAD)"
git -C "$EMBER_HOME/src" symbolic-ref HEAD refs/heads/unborn
bash "$DEPLOY/host.sh" status > "$TMP/status.log" 2>&1 || bad "status failed on missing revisions"
contains "$(cat "$TMP/status.log")" "deployed:  empty or unreadable record" "status names the empty record"
contains "$(cat "$TMP/status.log")" "ref:       main (checkout revision unavailable)" "status handles unborn HEAD"
contains "$(cat "$TMP/status.log")" "league server: running, pid $(pidof_file "$RUN/server-league.pid")," "status still lists the live processes"
git -C "$EMBER_HOME/src" update-ref --no-deref HEAD "$checkout"

# Make an object only in the origin, without publishing it to any branch.
UNAVAILABLE="$(protocol_commit "$GOOD" pong 61 62 63 64)"
echo "$UNAVAILABLE" > "$RUN/deployed"
bash "$DEPLOY/host.sh" status > "$TMP/status.log" 2>&1 || bad "status failed with an unavailable object"
is "$(grep '^deployed:' "$TMP/status.log")" "deployed:  $UNAVAILABLE (object unavailable)" "status identifies the unavailable object"
for game in arena fire kings league; do
    contains "$(cat "$TMP/status.log")" "$game server: running, pid $(pidof_file "$RUN/server-$game.pid")," "$game status survives an unavailable revision"
done
check_refusal tunnels "deployed revision $UNAVAILABLE is unavailable"

# A missing historical source and a malformed last declaration must both
# stop the local refresh and the combined local and remote publication.
for game in arena league; do
    if [ "$game" = arena ]; then
        rev="$(protocol_commit "$GOOD" pong missing 42 43 44)"
    else
        rev="$(protocol_commit "$GOOD" pong 41 42 43 invalid)"
    fi
    git -C "$EMBER_REPO" update-ref refs/heads/main "$rev"
    echo "$rev" > "$RUN/deployed"
    check_refusal update "cannot read $game protocol from proto.rs at deployed revision $rev"
    check_refusal tunnels "cannot read $game protocol from proto.rs at deployed revision $rev"
done
echo "== missing Fire tunnel and unreadable League protocol =="
kill -9 "$(pidof_file "$RUN/tunnel-fire.pid")"
EMBER_NO_MINT=1 check_refusal tunnels "cannot read league protocol from proto.rs at deployed revision $rev" 3
echo "$GOOD" > "$RUN/deployed"

echo "== build succeeds but a candidate protocol cannot be read =="
# Fire still lacks a tunnel. Even that game must pass before any stop.
games=(arena fire kings league)
for i in "${!games[@]}"; do
    values=(41 42 43 44)
    values[i]=invalid
    rev="$(protocol_commit "$GOOD" pong "${values[@]}")"
    git -C "$EMBER_REPO" update-ref refs/heads/main "$rev"
    EMBER_NO_MINT=1 check_refusal update "cannot read ${games[i]} protocol from proto.rs at candidate revision $rev"
    contains "$(cat "$TMP/refusal.log")" "built in " "preflight ran after the build"
    is "$(cat "$RUN/deployed")" "$GOOD" "preflight kept the deployed revision"
    for game in "${games[@]}"; do check_surviving_server "$game"; done
done
git -C "$EMBER_REPO" update-ref refs/heads/main "$GOOD"

echo "== source lost after loopback, before publication =="
# Only the League probe receives health-public as its second argument.
# Hide the disposable checkout after preflight to reach both late refusals.
cat > "$TMP/late-probe" <<'PROBE'
#!/usr/bin/env bash
if [ "${2:-}" = health-public ]; then mv "$EMBER_HOME/src" "$EMBER_HOME/hidden"; fi
PROBE
for missing in 1 ""; do
    expected_rc=1
    if [ -n "$missing" ]; then expected_rc=3; fi
    EMBER_FAKE_PROBE="$TMP/late-probe" EMBER_NO_MINT="$missing" \
        check_refusal up "cannot read arena protocol from proto.rs at deployed revision $GOOD" "$expected_rc"
    mv "$EMBER_HOME/hidden" "$EMBER_HOME/src"
    if [ -n "$missing" ]; then
        contains "$(cat "$TMP/refusal.log")" "'host.sh tunnels' finishes the job" "partial up still explains the retry"
    else
        contains "$(cat "$TMP/refusal.log")" "but publishing FAILED" "up reports that servers started without publication"
    fi
done

echo "== down stops exactly the four pairs =="
PIDS=()
for game in arena fire kings league; do
    PIDS+=("$(pidof_file "$EMBER_HOME/run/server-$game.pid")")
    PIDS+=("$(pidof_file "$EMBER_HOME/run/tunnel-$game.pid")")
done
bash "$DEPLOY/host.sh" down > "$TMP/down.log" 2>&1 || bad "down failed"
for pid in "${PIDS[@]}"; do
    if kill -0 "$pid" 2>/dev/null; then bad "pid $pid survived down"; else ok "pid $pid stopped"; fi
done
is "$(find "$EMBER_HOME/run" -name '*.pid' -type f | wc -l | tr -d ' ')" "0" "all eight pid files were removed"

summary host-kings
