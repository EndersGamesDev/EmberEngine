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

# Simulate partial build output on disk. The launchers report their own
# labels so we can distinguish old Fire from the three new products. The
# logging probes accept every build and cannot verify a compiled identity.
seed_mixed_target() {
    local game revision
    for game in arena fire kings league; do
        revision="$NEXT"
        if [ "$game" = fire ]; then revision="$(cat "$RUN/deployed")"; fi
        printf '#!/usr/bin/env bash\necho "%s build %s" >> "$SHIM_LOG"\n. "$EMBER_FAKE_SERVER"\n' \
            "$game" "$revision" > "$RELEASE/$game-server"
    done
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
        rm "$EXAMPLES/fire-probe"
    else
        contains "$output" "cargo shim: refused build for ${refuse%% *}" "Cargo refused the selected package"
    fi

    # Characterize the fault: the successful final copy hides each failure.
    # Real Kings rejects a stale commit. The stand-in accepts it, so here
    # even a completely stale target reaches publication.
    if [ "$fault" = all ]; then
        is "$(grep -c 'cargo shim: refused build' "$TMP/build.log")" 5 "all five builds failed"
    fi
    is "$(grep -c '^cargo ' "$SHIM_LOG")" 5 "the build continued through League"
    contains "$output" "stopping the servers" "shutdown was reached after a build failure"
    for game in arena fire kings league; do
        if cmp -s "$TMP/before/server-$game.pid" "$RUN/server-$game.pid"; then
            bad "$game was not restarted"
        else
            ok "$game was restarted"
        fi
        if [ "$fault" = mixed ]; then
            expected="$NEXT"
            if [ "$game" = fire ]; then expected="$(cat "$TMP/before/deployed")"; fi
            contains "$(cat "$SHIM_LOG")" "$game build $expected" "$game started from its seeded product"
        fi
    done
    is "$rc" 0 "the stand-in probes let $action report success"
    is "$(cat "$RUN/deployed")" "$NEXT" "the failed revision was recorded"
    if [ "$(git --git-dir="$PAGES" rev-parse refs/heads/host-book)" = "$book_before" ]; then
        bad "the book did not move"
    else
        ok "the failed revision reached the fixture book"
    fi
done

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
