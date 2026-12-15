#!/usr/bin/env bash
# Build and verify the wasm bundle and games hub without publishing a branch.
# Run from anywhere (git-bash): bash deploy/deploy-pages.sh
#
# GitHub Actions deploys Pages from the release asset selected by main;
# this script remains the local dry-run and byte-identity path for that asset.
# Set SOURCE_DATE_EPOCH to the release commit time for a reproducible stamp,
# EMBER_PAGES_ARCHIVE to write the assembled tree, and EMBER_PAGES_COMPARE to
# fail unless the assembled files are byte-identical to an existing archive.
#
# Server-build/workstation dry-run recipe:
#   npm ci
#   Build each wasm package separately, as stage-wasm-types.sh does below.
#   A combined build with what-is-this would unify its temporary WebGPU
#   feature into the engine games and labs.
#   CARGO_WASM_RELEASE="${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release"
#   wasm-bindgen --target web --out-dir web/pkg "$CARGO_WASM_RELEASE/fire.wasm"
#   wasm-bindgen --target web --out-dir web/pkg "$CARGO_WASM_RELEASE/arena.wasm"
#   wasm-bindgen --target web --out-dir web/pkg "$CARGO_WASM_RELEASE/kings.wasm"
#   wasm-bindgen --target web --out-dir web/pkg "$CARGO_WASM_RELEASE/league.wasm"
#   wasm-bindgen --target web --out-dir web/pkg "$CARGO_WASM_RELEASE/what_is_this.wasm"
#   wasm-bindgen --target web --out-dir web/pkg "$CARGO_WASM_RELEASE/end_game.wasm"
#   wasm-bindgen --target web --out-dir web/pkg "$CARGO_WASM_RELEASE/ember_loader.wasm"
#   wasm-bindgen --target web --out-dir web/labs/julibrot/pkg "$CARGO_WASM_RELEASE/ember_lab_julibrot.wasm"
#   wasm-bindgen --target web --out-dir web/labs/heap/pkg "$CARGO_WASM_RELEASE/ember_lab_heap.wasm"
#   wasm-bindgen --target web --out-dir web/labs/layer/pkg "$CARGO_WASM_RELEASE/ember_lab_layer.wasm"
# Copy web/pkg from the server into this checkout, then assemble without builds:
#   EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh
# Assemble the same tree as a release archive without committing or pushing:
#   EMBER_PAGES_ARCHIVE=ember-pages.tar.gz bash deploy/deploy-pages.sh
# Compare a clean rebuild with a downloaded release asset:
#   SOURCE_DATE_EPOCH=... EMBER_PAGES_COMPARE=ember-pages.tar.gz bash deploy/deploy-pages.sh
#
# Layout in the Pages release archive:
#   index.html            games hub (lobby showcase + catalog)
#   games.json            catalog — the newest version of each game is "live"
#   server.json           {ws, v} — current tunnel domain + deploy stamp
#   games/arena/v31/      live Killshot build — Breach-12 shotgun (page + package)
#   games/arena/v0/       on-ice arena v0 pong classic, retained from the seed
#   games/fire/v2/        live fire racer build (castle circuit, online)
#   games/kings/v1/       live four kings build (2D page board + 3D wasm view, online)
#   games/league/v4/      live UltimateLegue build (selected from games.json)
#   games/league/v1/      on-ice first UltimateLegue build
#   games/what-is-this/v1/ live browser and hardware diagnostic
#   labs/julibrot/        live four-dimensional slice viewer lab
#   games/pong/v1/        archived first web build (materialized from history)
#   games/fire/v1/        on-ice first fire build; its declared page care is
#                         overlaid while the archived bundle stays unchanged
#   loader.js             the shared loader every live page imports first
#   pkg/                  legacy root bundle plus the shared loader bundle,
#                         kept fresh for old cached pages
set -euo pipefail

die() { echo "deploy-pages: $*" >&2; exit 1; }
# Windows puts an App Execution Alias stub named python3 on PATH: it prints
# "Python was not found" and exits without running anything, so `command -v`
# alone picks an interpreter that cannot execute a line. A candidate counts
# only once it has run one.
PY=""
for cand in python3 python; do
    c="$(command -v "$cand" 2>/dev/null)" || continue
    "$c" -c "pass" >/dev/null 2>&1 || continue
    PY="$c"
    break
done
[ -n "$PY" ] || die "need a working python3 or python on PATH"

timed_step() {
    local label="$1" start end status wall
    shift
    start="$("$PY" -c 'import time; print(time.monotonic_ns())')"
    if "$@"; then status=0; else status=$?; fi
    end="$("$PY" -c 'import time; print(time.monotonic_ns())')"
    wall="$("$PY" -c 'import sys; print("%.3f" % ((int(sys.argv[2]) - int(sys.argv[1])) / 1_000_000_000))' "$start" "$end")"
    printf 'TIMING %s wall=%ss exit=%s\n' "$label" "$wall" "$status"
    return "$status"
}

REPO_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$REPO_DIR"
for module in hosts loader wasm-progress hub; do
    if git ls-files -z -- "web/$module.js" | grep -q .; then
        die "web/$module.js is tracked; converted browser modules must come from TypeScript emission"
    fi
    [ ! -e "web/$module.ts" ] || die "web/$module.ts is a bare compiler input; use web/$module.ts.j2"
done
"$PY" - deploy/cared-pages.txt "${EMBER_RETAINED_STAGE_DIR:-}" "${EMBER_PAGES_ARCHIVE:-}" "${EMBER_PAGES_COMPARE:-}" <<'PY'
import pathlib, re, sys

declaration, stage, archive, compare = sys.argv[1:]
states = []
slots = {}
for line in pathlib.Path(declaration).read_text(encoding="utf-8").splitlines():
    fields = line.split("|")
    if len(fields) not in (7, 8):
        raise SystemExit("FAILED: every cared slot needs one graphics state")
    slot = fields[0].rsplit("/", 1)[0]
    if not re.fullmatch(r"D|F|C|A@[0-9a-f]{40}@[0-9a-f]{64}", fields[6]) or (slot in slots and slots[slot] != fields[6]):
        raise SystemExit(f"FAILED: invalid or conflicting graphics state for {slot}")
    slots[slot] = fields[6]
    states.append(fields[6])
if "C" in states and (not stage or archive or compare):
    raise SystemExit("FAILED: candidate care requires a staging directory and cannot publish an archive")
if stage and (archive or compare):
    raise SystemExit("FAILED: staging output cannot publish or compare a release archive")
PY
SOURCE_SHA="${EMBER_SOURCE_SHA:-$(git rev-parse HEAD)}"
[ -n "$SOURCE_SHA" ] || die "source SHA is empty"
case "$SOURCE_SHA" in
    *[!0-9A-Za-z._-]*) die "source SHA contains an unsafe path character" ;;
esac
PKG_TYPES_DIR="$REPO_DIR/target/web-generated/$SOURCE_SHA/pkg-types"
# gh-pages commit holding the original first web build (auto-run pong).
V1_COMMIT="e7b85e8"

# Release versions come from the packages being shipped. Validate every
# catalog entry before a build or archive, then use Arena's release major to
# select its stable vN directory. Other legacy slots remain explicit locators.
IFS=$'\t' read -r ARENA_LIVE LEAGUE_LIVE END_GAME_LIVE < <("$PY" - web/games.json <<'PY'
import json, pathlib, re, sys

catalog_path = pathlib.Path(sys.argv[1])
catalog = json.loads(catalog_path.read_text(encoding="utf-8"))
semantic = re.compile(r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)")
manifests = {
    "arena": "crates/arena/Cargo.toml",
    "fire": "crates/fire/Cargo.toml",
    "kings": "crates/kings/Cargo.toml",
    "league": "crates/league/Cargo.toml",
    "what-is-this": "crates/what-is-this/Cargo.toml",
    "end-game": "crates/end-game/Cargo.toml",
    "julibrot": "crates/labs/julibrot/app/Cargo.toml",
}


def package_version(manifest):
    text = pathlib.Path(manifest).read_text(encoding="utf-8")
    found = re.findall(r'^version\s*=\s*"([^"]+)"\s*$', text, re.MULTILINE)
    if len(found) != 1 or semantic.fullmatch(found[0]) is None:
        raise SystemExit("FAILED: %s must declare one three-grade package version" % manifest)
    return found[0]


games = {game.get("id"): game for game in catalog.get("games", [])}
if len(games) != len(catalog.get("games", [])):
    raise SystemExit("FAILED: catalog game ids must be unique")
for game in catalog.get("games", []):
    for release in game.get("versions", []):
        if semantic.fullmatch(str(release.get("version", ""))) is None:
            raise SystemExit("FAILED: every catalog entry must carry a three-grade version")
for game_id, manifest in manifests.items():
    versions = games.get(game_id, {}).get("versions", [])
    live = [release for release in versions if release.get("live") is True]
    if len(live) != 1:
        raise SystemExit("FAILED: %s must select exactly one live release" % game_id)
    expected = package_version(manifest)
    if live[0]["version"] != expected:
        raise SystemExit("FAILED: %s live version must equal package version %s" % (game_id, expected))

# The catalog's `proto` is what the deploy-time host gate trusts, and what the
# hub reads to decide which page may receive a handed-over lobby. Nothing kept
# it honest: it is hand-edited beside a crate constant it must equal, and a
# catalog that says 1 while the crate says 2 sends a player to a page that
# cannot join and tells the gate the wrong protocol to look for. Both numbers
# answer the same question, so they are compared before anything is fetched or
# built.
#
# Both directions, and both derived from the tree rather than from a list kept
# here. A hardcoded tuple of game ids would leave a fifth server game gated by
# nothing at all — the gate skips any live entry with no `proto`, so a missing
# key would be silence on both sides rather than a failure.
proto_re = re.compile(r"PROTO_VERSION: u16 = (\d+)")
cores = {}
for source in sorted(pathlib.Path("crates").glob("*-core/src/proto.rs")):
    game_id = source.parent.parent.name[: -len("-core")]
    found = proto_re.search(source.read_text(encoding="utf-8"))
    if found is None:
        raise SystemExit("FAILED: %s declares no PROTO_VERSION" % source)
    cores[game_id] = int(found.group(1))

for game in catalog.get("games", []):
    game_id = game.get("id")
    if game.get("kind") == "lab":
        # A lab has no host, no protocol and no handover (docs/hosts.md §11).
        # Both readers ignore a `proto` here — the gate skips labs outright and
        # the hub never routes a lobby to one — so a number written here is
        # silently inert, which is the state a catalog edit is most likely to
        # leave behind and least likely to reveal.
        for release in game.get("versions", []):
            if release.get("proto") is not None:
                raise SystemExit("FAILED: %s is a lab and must declare no proto" % game_id)
        continue
    for release in game.get("versions", []):
        if release.get("live") is not True:
            continue
        declared = release.get("proto")
        if game_id in cores:
            # A live entry for a game with a protocol crate must carry that
            # crate's number — including when it carries none at all.
            if declared != cores[game_id]:
                raise SystemExit(
                    "FAILED: %s live catalog proto is %r but crates/%s-core/src/proto.rs declares %d"
                    % (game_id, declared, game_id, cores[game_id])
                )
        elif declared is not None:
            # And a number nothing in the tree can confirm is worse than none:
            # the gate would look for hosts on a protocol no crate defines.
            raise SystemExit(
                "FAILED: %s live catalog declares proto %r but there is no crates/%s-core/src/proto.rs to check it against"
                % (game_id, declared, game_id)
            )

arena = next(release for release in games["arena"]["versions"] if release.get("live") is True)
arena_major = arena["version"].split(".", 1)[0]
arena_path = "games/arena/v%s/" % arena_major
if arena.get("v") != "v%s" % arena_major or arena.get("path") != arena_path:
    raise SystemExit("FAILED: Arena release major must select its vN slot")
league = next(release for release in games["league"]["versions"] if release.get("live") is True)
if re.fullmatch(r"games/league/v[1-9][0-9]*/", league.get("path", "")) is None:
    raise SystemExit("FAILED: League catalog must select exactly one safe live version path")
end_game = next(release for release in games["end-game"]["versions"] if release.get("live") is True)
if re.fullmatch(r"games/end-game/v[1-9][0-9]*/", end_game.get("path", "")) is None:
    raise SystemExit("FAILED: End Game catalog must select exactly one safe live version path")
print(arena_path.rstrip("/") + "\t" + league["path"].rstrip("/") + "\t" + end_game["path"].rstrip("/"))
PY
)
ARENA_LIVE="${ARENA_LIVE//$'\r'/}"
LEAGUE_LIVE="${LEAGUE_LIVE//$'\r'/}"
END_GAME_LIVE="${END_GAME_LIVE//$'\r'/}"

if [ "${EMBER_PAGES_PREBUILT:-}" = 1 ]; then
    missing=()
    # The loader is not a game bundle: it is the one shared bundle every live
    # page imports before its own, so a prebuilt tree without it assembles
    # pages whose first import is not there.
    for bundle in fire arena kings league what_is_this end_game ember_loader; do
        for artifact in "$bundle.js" "${bundle}_bg.wasm" "$bundle.d.ts" "${bundle}_bg.wasm.d.ts"; do
            [ -f "web/pkg/$artifact" ] || missing+=("web/pkg/$artifact")
        done
    done
    for artifact in ember_lab_julibrot.js ember_lab_julibrot_bg.wasm ember_lab_julibrot.d.ts ember_lab_julibrot_bg.wasm.d.ts; do
        [ -f "web/labs/julibrot/pkg/$artifact" ] || missing+=("web/labs/julibrot/pkg/$artifact")
    done
    for lab in heap layer; do
        bundle="ember_lab_$lab"
        for artifact in "$bundle.js" "${bundle}_bg.wasm" "$bundle.d.ts" "${bundle}_bg.wasm.d.ts"; do
            [ -f "web/labs/$lab/pkg/$artifact" ] || missing+=("web/labs/$lab/pkg/$artifact")
        done
    done
    if [ "${#missing[@]}" -ne 0 ]; then
        echo "FAILED: EMBER_PAGES_PREBUILT=1 requires six game bundles, the shared loader and Julibrot, Heap and Layer lab bundles; missing:" >&2
        printf '  %s\n' "${missing[@]}" >&2
        exit 1
    fi
fi

echo "== stamping the build ticker =="
bash deploy/stamp-version.sh
CARGO_WASM_RELEASE="${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release"

if [ "${EMBER_PAGES_PREBUILT:-}" = 1 ]; then
    echo "== using six prebuilt game bundles, the shared loader and three lab bundles =="
else
    echo "== building wasm =="
    cargo build --target wasm32-unknown-unknown --release -p arena --lib
    cargo build --target wasm32-unknown-unknown --release -p end-game --lib
    cargo build --target wasm32-unknown-unknown --release -p ember-loader --lib
    cargo build --target wasm32-unknown-unknown --release -p ember-julibrot-app --lib
    wasm-bindgen --target web --out-dir web/pkg \
        "$CARGO_WASM_RELEASE/arena.wasm"
    wasm-bindgen --target web --out-dir web/pkg \
        "$CARGO_WASM_RELEASE/end_game.wasm"
    wasm-bindgen --target web --out-dir web/pkg \
        "$CARGO_WASM_RELEASE/ember_loader.wasm"
    wasm-bindgen --target web --out-dir web/labs/julibrot/pkg \
        "$CARGO_WASM_RELEASE/ember_lab_julibrot.wasm"
fi

stage_pkg_types() {
    # $1 = wasm-bindgen output directory, $2... = crate output stems
    local source="$1"
    shift
    for crate in "$@"; do
        mkdir -p "$PKG_TYPES_DIR/$crate"
        cp "$source/$crate.d.ts" "$source/${crate}_bg.wasm.d.ts" "$PKG_TYPES_DIR/$crate/"
    done
}

rm -rf "$PKG_TYPES_DIR"
stage_pkg_types web/pkg arena end_game ember_loader
stage_pkg_types web/labs/julibrot/pkg ember_lab_julibrot

echo "== generating and compiling Rust-owned web declarations =="
EMBER_SOURCE_SHA="$SOURCE_SHA" timed_step ember-webgen \
    cargo run --locked -p ember-webgen --release -- --out "target/web-generated/$SOURCE_SHA"
if [ "${EMBER_PAGES_PREBUILT:-}" = 1 ]; then
    bash deploy/stage-wasm-types.sh --prebuilt "$SOURCE_SHA"
else
    bash deploy/stage-wasm-types.sh "$SOURCE_SHA"
fi
for crate in arena end_game ember_loader ember_lab_julibrot; do
    for destination in \
        "$REPO_DIR/target/web-generated/$SOURCE_SHA/ts/wasm/$crate" \
        "$REPO_DIR/target/web-generated/ts/wasm/$crate"
    do
        mkdir -p "$destination"
        cp "$PKG_TYPES_DIR/$crate/$crate.d.ts" \
            "$PKG_TYPES_DIR/$crate/${crate}_bg.wasm.d.ts" \
            "$destination/"
    done
done
diff -qr "$REPO_DIR/target/web-generated/$SOURCE_SHA/ts" \
    "$REPO_DIR/target/web-generated/ts" >/dev/null \
    || die "fixed TypeScript inputs differ from the source-scoped tree"
diff -qr "$REPO_DIR/target/web-generated/$SOURCE_SHA/node-ts" \
    "$REPO_DIR/target/web-generated/node-ts" >/dev/null \
    || die "fixed Node TypeScript inputs differ from the source-scoped tree"
diff -qr "$REPO_DIR/target/web-generated/$SOURCE_SHA/worker-ts" \
    "$REPO_DIR/target/web-generated/worker-ts" >/dev/null \
    || die "fixed worker TypeScript inputs differ from the source-scoped tree"
bash deploy/check-toolchain.sh
WEBGEN_BIN="${CARGO_TARGET_DIR:-target}/release/ember-webgen"
[ -x "$WEBGEN_BIN" ] || die "the diagnostic mapper binary was not built: $WEBGEN_BIN"
mapped_tsc() {
    npx --no-install tsc "$@" 2>&1 | "$WEBGEN_BIN" --map-diagnostics >&2
}
timed_step typescript mapped_tsc -p tsconfig.web.json
timed_step typescript-worker mapped_tsc -p tsconfig.worker.json
EMITTED_WEB_MODULES=(
    hosts.js
    loader.js
    wasm-progress.js
    hub.js
    games/arena/v31/settings.js
    games/arena/v31/rumble.js
    games/arena/v31/main.js
    games/fire/v2/race.js
    games/fire/v2/garage.js
    games/kings/v1/main.js
    games/what-is-this/v1/main.js
    games/league/v4/ui.js
    games/end-game/v12/main.js
    games/end-game/v12/dialogue.js
    games/end-game/v12/castle-audio.js
    games/end-game/v12/castle-ui.js
    games/end-game/v12/quality.js
    games/end-game/v12/voice-lines.js
    labs/julibrot/lab.js
    labs/julibrot/main.js
    labs/julibrot/drive.js
)
EMITTED_WORKER_MODULES=(
    labs/julibrot/worker.js
)
STAMPED_WEB_MODULES=(
    games/arena/v31/main.js
    games/fire/v2/race.js
    games/kings/v1/main.js
    games/what-is-this/v1/main.js
    games/league/v4/ui.js
    games/end-game/v12/main.js
)
for module in "${EMITTED_WEB_MODULES[@]}"; do
    [ -f "target/web-generated/js/$module" ] \
        || die "TypeScript did not emit target/web-generated/js/$module"
done
[ -f target/web-generated/js/retained-webgl2.js ] \
    || die "TypeScript did not emit the inline retained bootstrap"
for module in "${EMITTED_WORKER_MODULES[@]}"; do
    [ -f "target/web-generated/worker-js/$module" ] \
        || die "TypeScript did not emit target/web-generated/worker-js/$module"
done

echo "== assembling the Pages release tree =="
# The retired gh-pages branch remains a read-only seed for frozen historical
# bundles that are not stored in source. The detached worktree makes it
# impossible for this local build path to move the branch it reads.
git fetch -q origin gh-pages \
    || { echo "FAILED: cannot fetch the legacy origin/gh-pages seed" >&2; exit 1; }
SEED_COMMIT="$(git rev-parse FETCH_HEAD)"
PAGES_DIR="$(mktemp -d -t ember-pages-XXXX)"
PLACED_PATHS="$(mktemp -t ember-pages-placed-XXXX)"
COMPARE_DIR=""
# Armed BEFORE the add, so neither a failing add nor anything after it can
# leave the directory registered as a worktree. Without this, one failed push
# left gh-pages checked out under /tmp and every later deploy — of the pages
# and of either game — died at its own `worktree add` until a human ran
# `git worktree remove`. The status is preserved: the trap reports the failure
# that caused it, not the cleanup's own.
# shellcheck disable=SC2154
trap 'st=$?; git worktree remove --force "$PAGES_DIR" >/dev/null 2>&1 || true; rm -rf "$PAGES_DIR"; rm -f "$PLACED_PATHS"; [ -z "$COMPARE_DIR" ] || rm -rf "$COMPARE_DIR"; exit $st' EXIT
git worktree add -q --detach "$PAGES_DIR" "$SEED_COMMIT"

# The legacy seed can contain an independently versioned Fire release. Never
# downgrade it while assembling a full site from older Fire source.
"$PY" - "$PAGES_DIR/games/fire/v2/release.json" "$REPO_DIR/crates/fire-core/src/proto.rs" <<'PY'
import json, pathlib, re, sys
release, source = map(pathlib.Path, sys.argv[1:])
if release.exists():
    shipped = json.loads(release.read_text(encoding="utf-8"))["protocol"]
    local = int(re.search(r"PROTO_VERSION: u16 = (\d+)", source.read_text(encoding="utf-8")).group(1))
    if shipped > local:
        raise SystemExit("FAILED: live Fire is newer than this source; preserve its release or integrate its source before a full Pages build")
PY

# Live version dirs; retained page care is applied by the declared overlay below.
FIRE_LIVE="games/fire/v2"
KINGS_LIVE="games/kings/v1"
WHAT_LIVE="games/what-is-this/v1"
LAB_JULIBROT_LIVE="labs/julibrot"

rm -rf "${PAGES_DIR:?}"/index.html "${PAGES_DIR:?}"/pkg \
    "${PAGES_DIR:?}/$ARENA_LIVE" "${PAGES_DIR:?}/$FIRE_LIVE" "${PAGES_DIR:?}/$KINGS_LIVE" "${PAGES_DIR:?}/$LEAGUE_LIVE" "${PAGES_DIR:?}/$WHAT_LIVE" "${PAGES_DIR:?}/$END_GAME_LIVE" \
    "${PAGES_DIR:?}/$LAB_JULIBROT_LIVE" \
    "${PAGES_DIR:?}"/games.json
mkdir -p "$PAGES_DIR/$ARENA_LIVE" "$PAGES_DIR/$FIRE_LIVE" "$PAGES_DIR/$KINGS_LIVE" "$PAGES_DIR/$LEAGUE_LIVE" "$PAGES_DIR/$WHAT_LIVE" "$PAGES_DIR/$END_GAME_LIVE" "$PAGES_DIR/$LAB_JULIBROT_LIVE/pkg"
# A live page is a tracked runtime tree, not a hand-maintained basename list.
# That makes a newly imported module and a newly added sound or image part of
# the same reviewed source change that starts using it. README files stay in
# the repository, generated pkg directories come from the verified build below
# and version sidecars come from the one build stamp shared by this assembly.
copy_live_source() {
    # $1 = source dir, $2 = destination dir, $3 = root, page or assets
    "$PY" - "$1" "$2" "$3" "$PAGES_DIR" "$PLACED_PATHS" <<'PY'
import pathlib, shutil, subprocess, sys

repo = pathlib.Path.cwd()
source = repo / sys.argv[1]
dest = pathlib.Path(sys.argv[2])
root_only = sys.argv[3] == "root"
require_page = sys.argv[3] != "assets"
pages_root = pathlib.Path(sys.argv[4])
manifest = pathlib.Path(sys.argv[5])
listed = subprocess.check_output(["git", "ls-files", "-z", "--", sys.argv[1]])
tracked = [repo / pathlib.Path(item.decode("utf-8")) for item in listed.split(b"\0") if item]
copied = []
placed = []
for path in sorted(tracked):
    try:
        relative = path.relative_to(source)
    except ValueError:
        raise SystemExit(f"FAILED: tracked live asset escapes {source}: {path}")
    if root_only and len(relative.parts) != 1:
        continue
    if relative.name == "README.md":
        continue
    if relative.name.endswith((".ts.j2", ".mts.j2", ".cts.j2")):
        continue
    if relative.parts[0] == "pkg" or relative.as_posix() == "version.json":
        continue
    if root_only and (relative.name == "mirrors.json" or relative.name.endswith(".test.mjs")):
        continue
    for parent in [path, *path.parents]:
        if parent.is_symlink():
            raise SystemExit(f"FAILED: live source contains a symlink: {parent.relative_to(repo)}")
        if parent == repo:
            break
    if not path.is_file():
        raise SystemExit(f"FAILED: tracked live asset is not a regular file: {path}")
    target = dest / relative
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(path, target)
    copied.append(relative.as_posix())
    placed.append(target.relative_to(pages_root).as_posix())
if require_page and "index.html" not in copied:
    raise SystemExit(f"FAILED: missing tracked live page: {(source / 'index.html').as_posix()}")
with manifest.open("a", encoding="utf-8", newline="") as handle:
    for path in placed:
        handle.write(path + "\n")
print("   copy set %s: %s" % (dest.as_posix(), " ".join(copied)))
PY
}

copy_live_source web "$PAGES_DIR" root
cp web/version.json "$PAGES_DIR/"
for live in "$ARENA_LIVE" "$FIRE_LIVE" "$KINGS_LIVE" "$LEAGUE_LIVE" "$WHAT_LIVE" "$END_GAME_LIVE" "$LAB_JULIBROT_LIVE"; do
    copy_live_source "web/$live" "$PAGES_DIR/$live" page
done
# League v4 deliberately shares the complete tracked v2 art vocabulary. Copy
# that source tree even though v2 itself is frozen, so v4 never depends on
# whatever an older Pages seed happens to contain.
copy_live_source web/games/league/v2/art "$PAGES_DIR/games/league/v2/art" assets
for module in "${EMITTED_WEB_MODULES[@]}"; do
    cp "target/web-generated/js/$module" "$PAGES_DIR/$module"
done
cp "target/web-generated/worker-js/labs/julibrot/worker.js" \
    "$PAGES_DIR/labs/julibrot/worker.js"
# League and End Game publish the source build stamp beside their page.
cp web/version.json "$PAGES_DIR/$LEAGUE_LIVE/"
cp web/version.json "$PAGES_DIR/$END_GAME_LIVE/"

# Generated Julibrot runtime bindings stay beside the lab. Its declarations
# are staged only for the compiler and never enter the Pages tree.
cp "web/$LAB_JULIBROT_LIVE/pkg/ember_lab_julibrot.js" \
    "web/$LAB_JULIBROT_LIVE/pkg/ember_lab_julibrot_bg.wasm" \
    "$PAGES_DIR/$LAB_JULIBROT_LIVE/pkg/"
# Each game gets ONLY its own bundle. Copying the whole of web/pkg into every
# game directory shipped arena's 18 MB wasm to fire players and fire's to arena
# players — a fire player was downloading ~23 MB to run a ~6 MB game. The
# root pkg/ still carries everything, because old cached pages resolve their
# imports against it.
copy_pkg() {
    # $1 = destination dir, $2... = crate names whose bundle belongs there
    local dest="$1"; shift
    mkdir -p "$dest"
    for crate in "$@"; do
        cp "web/pkg/$crate.js" "web/pkg/${crate}_bg.wasm" "$dest/"
    done
}
copy_pkg "$PAGES_DIR/$ARENA_LIVE/pkg" arena
copy_pkg "$PAGES_DIR/$FIRE_LIVE/pkg" fire
copy_pkg "$PAGES_DIR/$KINGS_LIVE/pkg" kings
copy_pkg "$PAGES_DIR/$LEAGUE_LIVE/pkg" league
copy_pkg "$PAGES_DIR/$WHAT_LIVE/pkg" what_is_this
copy_pkg "$PAGES_DIR/$END_GAME_LIVE/pkg" end_game

# Fetch reports decoded wasm chunks, while Pages may transfer those bytes
# compressed. Stamp the decoded file size into the SERVED catalog after every
# live bundle has been copied; the tracked catalog remains release metadata
# only, and a stale hand-written size can never enter source.
"$PY" - "$PAGES_DIR" <<'PY'
import json, pathlib, sys

root = pathlib.Path(sys.argv[1])
catalog_path = root / "games.json"
catalog = json.loads(catalog_path.read_text(encoding="utf-8"))
for game in catalog.get("games", []):
    if game.get("kind") == "lab":
        continue
    live = [release for release in game.get("versions", []) if release.get("live") is True]
    if len(live) != 1:
        raise SystemExit("FAILED: %s must have one live release before its bundle size is stamped" % game.get("id"))
    release = live[0]
    bundle_dir = root / release["path"] / "pkg"
    bundles = sorted(bundle_dir.glob("*_bg.wasm"))
    if len(bundles) != 1:
        raise SystemExit("FAILED: %s must contain one live wasm bundle, found %d" % (release["path"], len(bundles)))
    release["bytes"] = bundles[0].stat().st_size
catalog_path.write_text(json.dumps(catalog, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="")
PY

copy_pkg "$PAGES_DIR/pkg" fire arena kings league what_is_this end_game ember_loader
# Compatibility shim for cached pre-rename pages that import from root pkg/.
cp "$PAGES_DIR/pkg/arena.js" "$PAGES_DIR/pkg/pong.js"
cp "$PAGES_DIR/pkg/arena_bg.wasm" "$PAGES_DIR/pkg/pong_bg.wasm"
touch "$PAGES_DIR"/.nojekyll

# Archived first web build: materialize once from gh-pages history.
if [ ! -f "$PAGES_DIR/games/pong/v1/index.html" ]; then
    echo "== materializing archived pong v1 from $V1_COMMIT =="
    mkdir -p "$PAGES_DIR"/games/pong/v1/pkg
    git show "$V1_COMMIT:index.html" > "$PAGES_DIR"/games/pong/v1/index.html
    git show "$V1_COMMIT:pkg/pong.js" > "$PAGES_DIR"/games/pong/v1/pkg/pong.js
    git show "$V1_COMMIT:pkg/pong_bg.wasm" > "$PAGES_DIR"/games/pong/v1/pkg/pong_bg.wasm
fi

# Overlay only declared historical units after every seed materialization and
# retained shared-art copy. Paths are checked before a source can be copied.
while IFS='|' read -r unit baseline wasm bytes before after graphics declared_companion; do
    [ -n "$unit" ] || continue
    [[ "$unit" =~ ^games/[a-z-]+/v[0-9]+/[^/]+\.(js|html)$ ]] || die "invalid cared unit path: $unit"
    slot="${unit%/*}"
    case "$slot" in
        "$ARENA_LIVE"|"$FIRE_LIVE"|"$KINGS_LIVE"|"$LEAGUE_LIVE"|"$WHAT_LIVE"|"$END_GAME_LIVE") die "cared unit is live: $unit" ;;
    esac
    [ -f "web/$unit" ] || die "missing cared source: web/$unit"
    [ -f "$PAGES_DIR/$unit" ] || die "missing cared archive unit: $unit"
    cp "web/$unit" "$PAGES_DIR/$unit"
    printf '%s\n' "$unit" >> "$PLACED_PATHS"
    if [[ "$unit" == *.js ]]; then
        [ "$declared_companion" = "$slot/index.html" ] || die "cared companion declaration differs: $unit"
        companion="$declared_companion"
        [ -f "$PAGES_DIR/$companion" ] || die "missing cared archive companion: $companion"
        if [[ "$unit" == games/league/v2/ui.js || "$unit" == games/league/v3/ui.js ]]; then
            [ -f "web/$companion" ] || die "missing cared companion: web/$companion"
            cp "web/$companion" "$PAGES_DIR/$companion"
        fi
        printf '%s\n' "$companion" >> "$PLACED_PATHS"
    fi
done < deploy/cared-pages.txt

# Graphics care changes only declared HTML and, for End Game, its declared
# script. Candidate output has the admission edits; only the link commit differs.
# An ordinary release archive refuses a candidate.
"$PY" - "$PAGES_DIR" deploy/cared-pages.txt target/web-generated/js/retained-webgl2.js "$SOURCE_SHA" <<'PY'
import pathlib, re, sys
from html.parser import HTMLParser

served, declaration, bootstrap_path = map(pathlib.Path, sys.argv[1:4])
source_sha = sys.argv[4]
bootstrap = bootstrap_path.read_bytes()
notices = {
    "D": "This archived version keeps its original graphics behavior; WebGL2-only play has not been verified.",
    "F": "This archived version keeps its original graphics behavior; the WebGL2-only play check did not pass.",
    "A": "The original game bundle has been checked on WebGL2 through play and one transition named in the linked record.",
}

class AnchorClose(HTMLParser):
    void = {"area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"}

    def __init__(self, markup, target):
        super().__init__()
        self.markup = markup
        self.starts = [0]
        self.starts.extend(match.end() for match in re.finditer("\n", markup))
        self.target = target
        self.stack = []
        self.matches = []

    def position(self):
        line, column = self.getpos()
        return self.starts[line - 1] + column

    def handle_starttag(self, tag, attrs):
        fields = dict(attrs)
        name = fields.get("id")
        if "title-art" in (fields.get("class") or "").split():
            name = "title-art"
        if tag not in self.void:
            self.stack.append((tag, name))

    def handle_endtag(self, tag):
        for index in range(len(self.stack) - 1, -1, -1):
            if self.stack[index][0] == tag:
                if self.stack[index][1] == self.target:
                    close = self.markup.find(">", self.position())
                    if close < 0:
                        raise SystemExit(f"FAILED: notice anchor {self.target} does not close")
                    self.matches.append(close + 1)
                del self.stack[index:]
                return

def after_element(markup, target):
    parser = AnchorClose(markup, target)
    parser.feed(markup)
    if len(parser.matches) != 1:
        raise SystemExit(f"FAILED: notice anchor {target} differs")
    return parser.matches[0]

seen = set()
for line in declaration.read_text(encoding="utf-8").splitlines():
    fields = line.split("|")
    unit, state = fields[0], fields[6]
    slot = unit.rsplit("/", 1)[0]
    if slot in seen:
        continue
    seen.add(slot)
    game, version = slot.split("/")[1:]
    page = served / slot / "index.html"
    markup = page.read_text(encoding="utf-8")
    target = "title-art" if game == "end-game" else "download-progress" if game == "league" or (game == "arena" and version != "v0") else "ember-root"
    at = after_element(markup, target)
    text = notices["A" if state == "C" or state.startswith("A@") else state]
    if state == "C" or state.startswith("A@"):
        anchor = f"{game}-{version}"
        commit = source_sha if state == "C" else state.split("@")[1]
        href = f"https://github.com/EndersGamesDev/EmberEngine/blob/{commit}/docs/retained-webgl2-admissions.md#{anchor}"
        content = f'<a href="{href}" style="color:inherit">{text}</a>'
    else:
        content = text
    style = "display:block;margin:3.75rem 9% 0;isolation:isolate;color:inherit;font:12px/1.35 sans-serif" if game == "end-game" else "display:block;margin:.4rem 0;color:inherit;font:12px/1.35 sans-serif"
    note = f'<aside id="retained-graphics-notice" role="note" style="{style}">' + content + '</aside>'
    newline = '\r\n' if '\r\n' in markup else '\n'
    markup = markup[:at] + newline + note + markup[at:]
    if state == "C" or state.startswith("A@"):
        head = re.search(r'<head(?:\s[^>]*)?>', markup, re.I)
        if head is None:
            raise SystemExit(f"FAILED: {slot} has no head for the bootstrap")
        end = re.search(r'</head\s*>', markup[head.end():], re.I)
        if end is None:
            raise SystemExit(f"FAILED: {slot} has no closing head")
        head_end = head.end() + end.start()
        charset = re.search(r'<meta\b[^>]*\bcharset\s*=\s*["\']?utf-8["\']?[^>]*>', markup[head.end():head_end], re.I)
        insert = head.end() + charset.end() if charset else head.end()
        if re.search(r'<script\b', markup[:insert], re.I):
            raise SystemExit(f"FAILED: {slot} has a script before the bootstrap")
        markup = markup[:insert] + newline + '<script>\n' + bootstrap.decode() + '</script>' + markup[insert:]
    if (state == "C" or state.startswith("A@")) and slot == "games/pong/v1":
        old = 'needs WebGPU or WebGL2'
        if markup.count(old) != 1:
            raise SystemExit("FAILED: admitted Pong v1 has no pinned graphics sentence")
        markup = markup.replace(old, 'Uses the original game bundle on WebGL2.', 1)
    page.write_bytes(markup.encode("utf-8"))
    if (state == "C" or state.startswith("A@")) and game == "end-game":
        script = served / unit
        old = b'The renderer has not started. Try a browser with WebGPU or WebGL 2 and hardware acceleration enabled.'
        code = script.read_bytes()
        if code.count(old) != 1:
            raise SystemExit(f"FAILED: admitted {slot} has no pinned renderer warning")
        script.write_bytes(code.replace(old, b'The renderer has not started. Check that WebGL2 and hardware acceleration are available.', 1))
PY

# The catalog is the hub's promise. Refuse to archive a live link unless this
# assembly actually produced its page, so games.json and this script cannot
# silently drift apart again.
# Piped through tr: Python's stdout is a text stream, so on Windows every
# newline it prints leaves the pipe as CR LF and `read -r` keeps the CR in
# the value, which made this check reject a path it had just assembled.
LIVE_PATHS="$("$PY" -c 'import json, sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print("\n".join(v["path"] for g in d["games"] for v in g["versions"] if v.get("live") is True))' web/games.json | tr -d '\r')"
while IFS= read -r live_path; do
    [ -n "$live_path" ] || continue
    if [ ! -f "$PAGES_DIR/${live_path%/}/index.html" ]; then
        echo "FAILED: live catalog path was not assembled: $live_path" >&2
        exit 1
    fi
done <<< "$LIVE_PATHS"

# Bump the deploy stamp in server.json (preserving the ws url): the pages
# use it to cache-bust the wasm bundles once per deploy. The stamp also
# records the protocol version this bundle speaks, so a bump is caught
# HERE — the moment it ships — rather than at the first failed join.
PROTO="$(grep -oE 'PROTO_VERSION: u16 = [0-9]+' crates/arena-core/src/proto.rs | grep -oE '[0-9]+$')"
# Fire carries its own version in its own crate, on purpose: bumping one game's
# protocol must never gate the other's join.
FIRE_PROTO="$(grep -oE 'PROTO_VERSION: u16 = [0-9]+' crates/fire-core/src/proto.rs | grep -oE '[0-9]+$')"
# Four Kings likewise: its own crate, its own number, its own server.json key.
KINGS_PROTO="$(grep -oE 'PROTO_VERSION: u16 = [0-9]+' crates/kings-core/src/proto.rs | grep -oE '[0-9]+$')"
LEAGUE_PROTO="$(grep -oE 'PROTO_VERSION: u16 = [0-9]+' crates/league-core/src/proto.rs | grep -oE '[0-9]+$')"
echo "== shipping arena protocol v$PROTO, fire protocol v$FIRE_PROTO, kings protocol v$KINGS_PROTO, league protocol v$LEAGUE_PROTO =="
"$PY" - "$PAGES_DIR/server.json" "$PROTO" "$FIRE_PROTO" "$KINGS_PROTO" "$LEAGUE_PROTO" <<'EOF'
import json, os, sys, time
p = sys.argv[1]
proto, fire_proto, kings_proto, league_proto = map(int, sys.argv[2:6])


def die(msg):
    sys.stderr.write("deploy-pages: %s\n" % msg)
    raise SystemExit(1)


# FAIL CLOSED, the same rule publish-host.sh states: a book that will not parse
# is never overwritten. This used to start from `{}` on a parse error and push
# the result, which turns one bad byte in the legacy seed into the
# silent loss of every host entry and every mirror. An empty file is the one
# legitimate `{}` start.
d = {}
if os.path.exists(p):
    with open(p, encoding="utf-8") as fh:
        text = fh.read().strip()
    if text:
        try:
            d = json.loads(text)
        except ValueError as e:
            die("%s exists but is not JSON (%s); refusing to overwrite it" % (p, e))
        if not isinstance(d, dict):
            die("%s is not a JSON object; refusing to overwrite it" % p)
was = d.get("proto")
was_fire = d.get("fire_proto")
was_kings = d.get("kings_proto")
was_league = d.get("league_proto")
d["v"] = str(int(time.time()))
d["proto"] = proto
d["fire_proto"] = fire_proto
d["kings_proto"] = kings_proto
d["league_proto"] = league_proto
# Temp file plus rename, so an interrupted write cannot leave a truncated book
# behind — which is one of the ways the unparseable book above gets made.
tmp = p + ".tmp"
with open(tmp, "w", encoding="utf-8") as fh:
    json.dump(d, fh)
os.replace(tmp, p)
if was_league is not None and was_league != league_proto:
    print(f"""
!! LEAGUE PROTOCOL BUMP: v{was_league} -> v{league_proto}
!! league-server must be rebuilt and restarted with the same protocol before
!! players can create or join a match. The lobby listing stays available to
!! older browsers, but the game join gate requires exact equality.
""")
if was_kings is not None and was_kings != kings_proto:
    print(f"""
!! KINGS PROTOCOL BUMP: v{was_kings} -> v{kings_proto}
!! kings-server speaks the OLD version until it is redeployed, and the join
!! gate is exact equality, so from now until `bash deploy/deploy-kings-online.sh`
!! runs (on the developer's PC, inside the claude-sdk WSL distro), players get:
!!     "this build speaks kings protocol v{kings_proto}, the live game is v{was_kings}"
!! The lobby LISTING keeps working at any version by design, so the browser
!! will show lobbies nobody can enter until the server catches up.
""")
if was_fire is not None and was_fire != fire_proto:
    print(f"""
!! FIRE PROTOCOL BUMP: v{was_fire} -> v{fire_proto}
!! fire-server speaks the OLD version until it is redeployed, and the join
!! gate is exact equality, so from now until `bash deploy/deploy-fire-online.sh`
!! runs, players get:
!!     "this build speaks fire protocol v{fire_proto}, the live game is v{was_fire}"
!! The lobby LISTING keeps working at any version by design, so the browser
!! will show lobbies nobody can enter until the server catches up.
""")
if was is None:
    print(f"""
!! NO PREVIOUS PROTOCOL RECORDED in the Pages seed, so this build
!! cannot be compared against the last one. It ships v{proto}. If the
!! running arena-server was built before v{proto}, players will be told
!! "this build speaks protocol v{proto}, the live game is v<older>" and
!! cannot create or join. Check the server's build before announcing.
!! (A freshly seeded release archive lands here once; the next build has
!! a baseline and compares normally.)
""")
elif was != proto:
    print(f"""
!! PROTOCOL BUMP: v{was} -> v{proto}
!! The game server speaks the OLD version until it is redeployed, and the
!! server only lets a client create or join a lobby on an exact match. So
!! from the moment this page is live until arena-server is rebuilt from the
!! same commit, players get:
!!     "this build speaks protocol v{proto}, the live game is v{was}"
!! Redeploy arena-server in the SAME window. Archived pages stay frozen on
!! v{was} and will refuse to join once the server moves - expected, and
!! they already say "archived" in the hub.
""")
EOF

# Mirror bindings come from SOURCE, not from the frozen seed. The served book
# is frozen between releases and no workflow deploys on a push to gh-pages, so
# a binding that exists only on that branch reaches no player; meanwhile a
# quick tunnel rotates on a running host and takes its game offline until the
# next release. The bound mirror is the documented answer to exactly that
# (docs/hosts.md §3) and it is useless if the binding itself cannot be changed
# through the publication path.
#
# A name this file declares wins, because otherwise a wrong URL frozen into the
# seed could never be corrected from source, which is the whole point. A name
# only the seed carries is kept, because dropping a binding nobody asked about
# would silently unpublish a host.
MIRRORS_SRC="$REPO_DIR/web/mirrors.json"
if [ -f "$MIRRORS_SRC" ]; then
    "$PY" - "$PAGES_DIR/server.json" "$MIRRORS_SRC" <<'PY'
import json, os, re, sys

book_path, src_path = sys.argv[1], sys.argv[2]
NAME = re.compile(r"^[a-z0-9-]{3,32}$")


def die(msg):
    sys.stderr.write("deploy-pages: %s\n" % msg)
    raise SystemExit(1)


with open(src_path, encoding="utf-8") as fh:
    text = fh.read().strip()
# An empty list is a legitimate "this release binds no mirror". Anything that
# is not a list of valid bindings is a typo in the one file that decides which
# third-party URLs the pages will fetch, and is refused rather than skipped.
try:
    source = json.loads(text) if text else []
except ValueError as e:
    die("%s is not JSON (%s)" % (src_path, e))
if not isinstance(source, list):
    die("%s must be a list of {name, url} bindings" % src_path)
bindings = []
seen = set()
for item in source:
    if not isinstance(item, dict):
        die("%s has an entry that is not an object" % src_path)
    name, url = item.get("name"), item.get("url")
    if not isinstance(name, str) or NAME.match(name) is None:
        die("%s binds a mirror to %r, which is not a host name" % (src_path, name))
    if not isinstance(url, str) or not url.startswith(("https://", "http://")):
        die("%s binds %s to %r, which is not a URL" % (src_path, name, url))
    # One name, one binding. Two entries for a name mean the writer meant one
    # of them, and publishing both would have every page fetch a URL nobody
    # chose — the merge below would keep whichever it saw last.
    if name in seen:
        die("%s binds %s twice; a host has one mirror" % (src_path, name))
    seen.add(name)
    bindings.append({"url": url, "name": name})

with open(book_path, encoding="utf-8") as fh:
    book = json.load(fh)
listed = book.get("mirrors")
merged = [m for m in listed if isinstance(m, dict)] if isinstance(listed, list) else []
by_name = {}
for index, entry in enumerate(merged):
    if isinstance(entry.get("name"), str):
        by_name[entry["name"]] = index
for binding in bindings:
    if binding["name"] in by_name:
        merged[by_name[binding["name"]]] = binding
    else:
        by_name[binding["name"]] = len(merged)
        merged.append(binding)
book["mirrors"] = merged

# A bound name is served from its mirror, so the book's own copy of that
# entry has to go. `mergeBook` gives `hosts[]` precedence over any mirror of
# the same name, and the assembled book inherits `hosts[]` from the frozen
# seed untouched — so leaving the entry in place makes the binding a no-op,
# and the mirror that exists precisely to carry a rotated address is never
# read. That was the whole failure this file was added to fix.
#
# The drop set comes from the MERGED list, not from this file's own bindings.
# A binding the seed already carries is the previous release's declaration
# that the same host is served from a mirror, made through this same path and
# reviewed the same way; it is not weaker evidence for being a release older.
# Taking only the new bindings would leave every previously bound host
# shadowed by its own stale entry, which is the same bug one release removed.
hosts = book.get("hosts")
if isinstance(hosts, list) and merged:
    bound = {m["name"] for m in merged if isinstance(m.get("name"), str)}
    kept = [h for h in hosts if not (isinstance(h, dict) and h.get("name") in bound)]
    dropped = len(hosts) - len(kept)
    if dropped:
        book["hosts"] = kept
        print("   dropped %d seed host entry(s) now served from a mirror" % dropped)

tmp = book_path + ".tmp"
with open(tmp, "w", encoding="utf-8") as fh:
    json.dump(book, fh)
os.replace(tmp, book_path)
print("   bound mirrors: " + (", ".join(m["name"] for m in merged) or "none"))
PY
else
    echo "   note: web/mirrors.json does not exist in this checkout; the seed's bindings stand"
fi

# The top-level protocol keys just moved, and the legacy top-level ADDRESS
# keys are defined against them: `ws` must name a host that speaks the
# protocol the pages now ship. Recompute them from the host list immediately,
# so a bump re-points `ws` at a host that already speaks the new version
# instead of leaving every frozen and live page on a host they can no longer
# join until somebody redeploys a server.
bash "$REPO_DIR/deploy/publish-host.sh" --book "$PAGES_DIR/server.json" --recompute

# The checked-in lab loader stays pinned at v=1 for its page contract. Only
# assembled copies receive the final deployment stamp after address recompute.
DEPLOY_STAMP="$("$PY" -c 'import json,sys; print(json.load(open(sys.argv[1], encoding="utf-8"))["v"])' "$PAGES_DIR/server.json")"
# Arena's modules share the page's deploy stamp, never mutate archived releases.
"$PY" - "$PAGES_DIR/$ARENA_LIVE/main.js" "$DEPLOY_STAMP" <<'PY'
import pathlib, re, sys
p = pathlib.Path(sys.argv[1])
text = p.read_text(encoding="utf-8")
for module in ("settings", "rumble"):
    token = re.compile(r"\./" + module + r"\.js\?v=1(?=[\"'])")
    if len(token.findall(text)) != 1:
        raise SystemExit("FAILED: Arena " + module + " cache key must occur exactly once")
    text = token.sub(lambda _: './' + module + '.js?v=' + sys.argv[2], text)
with open(p, "w", encoding="utf-8", newline="") as fh:
    fh.write(text)
PY
"$PY" - "$PAGES_DIR/$LAB_JULIBROT_LIVE" "$DEPLOY_STAMP" <<'PY'
import pathlib, re, sys

root = pathlib.Path(sys.argv[1])
token = re.compile(r"\?v=1(?![0-9])")
paths = sorted(path for path in root.iterdir() if path.suffix in {".html", ".js"})
for path in paths:
    text = path.read_text(encoding="utf-8")
    if token.search(text) is None:
        raise SystemExit("FAILED: Julibrot cache key rewrite matched no ?v=1 token in %s" % path.name)
    stamped = token.sub("?v=" + sys.argv[2], text)
    if token.search(stamped) is not None:
        raise SystemExit("FAILED: Julibrot cache key rewrite left ?v=1 in %s" % path.name)
    with open(path, "w", encoding="utf-8", newline="") as handle:
        handle.write(stamped)
print("   stamped %d Julibrot HTML and JavaScript file(s)" % len(paths))
PY

# The shared loader is one file at the pages root, and a page that imports it
# carries exactly one cache token: the `?v=` on that import. The deploy owns
# that token the way it owns Arena's settings key, so a page and the bundle it
# loads can only ever come from the same build — stricter than reading the
# stamp out of the address book at runtime, which the next deploy rewrites and
# which would let a cached page ask for a bundle newer than itself.
#
# The same pass proves the reference resolves. A static import the assembly
# does not place is not an error anyone sees: it is a blank page with a console
# entry nobody is watching, and this is the FIRST import on a live page.
"$PY" - "$PAGES_DIR" "$DEPLOY_STAMP" "$REPO_DIR/web/games.json" <<'LOADER'
import json, pathlib, re, sys

root = pathlib.Path(sys.argv[1])
stamp = sys.argv[2]
catalog = json.loads(pathlib.Path(sys.argv[3]).read_text(encoding="utf-8"))
live = [
    release["path"].rstrip("/")
    for game in catalog.get("games", [])
    for release in game.get("versions", [])
    if release.get("live") is True
]
game_live = {
    release["path"].rstrip("/")
    for game in catalog.get("games", [])
    for release in game.get("versions", [])
    if game.get("kind") != "lab" and release.get("live") is True
}
page_modules = (
    ("games/arena/v31", "main.js"),
    ("games/kings/v1", "main.js"),
    ("games/what-is-this/v1", "main.js"),
    ("games/league/v4", "ui.js"),
)

for path, module in page_modules:
    page = root / path / "index.html"
    text = page.read_text(encoding="utf-8")
    module_token = re.compile(r"(" + re.escape(module) + r")\?v=1(?![0-9])")
    fixed, count = module_token.subn(lambda found: "%s?v=%s" % (found.group(1), stamp), text)
    if count != 1:
        raise SystemExit("FAILED: %s cache key must occur exactly once in %s" % (module, page))
    with open(page, "w", encoding="utf-8", newline="") as handle:
        handle.write(fixed)

token = re.compile(r"(loader\.js)\?v=1(?![0-9])")
reference = re.compile(r"""["']([^"']*loader\.js)(\?[^"']*)?["']""")
stamped_pages = set()
problems = []
for path in live:
    base = root / path
    for page in sorted(base.rglob("*")):
        if not page.is_file() or page.suffix not in {".js", ".html"}:
            continue
        text = page.read_text(encoding="utf-8")
        if "loader.js" not in text:
            continue
        fixed = token.sub(lambda found: "%s?v=%s" % (found.group(1), stamp), text)
        if fixed != text:
            with open(page, "w", encoding="utf-8", newline="") as handle:
                handle.write(fixed)
            text = fixed
        if path in game_live and "loader.js?v=%s" % stamp in text:
            stamped_pages.add(path)
        where = page.relative_to(root).as_posix()
        for target, query in reference.findall(text):
            if not (page.parent / target).is_file():
                problems.append("%s imports %s, which this deploy did not place" % (where, target))
            if not query.startswith("?v=") or query == "?v=1":
                problems.append("%s imports %s with no deploy stamp" % (where, target))
if problems:
    print("FAILED: the assembled pages cannot load the shared loader:", file=sys.stderr)
    for line in problems:
        print("  " + line, file=sys.stderr)
    raise SystemExit(1)
for needed in ("loader.js", "pkg/ember_loader.js", "pkg/ember_loader_bg.wasm"):
    if not (root / needed).is_file():
        raise SystemExit("FAILED: the release tree is missing the shared loader: %s" % needed)
if stamped_pages != game_live:
    missing = ", ".join(sorted(game_live - stamped_pages)) or "(none)"
    unexpected = ", ".join(sorted(stamped_pages - game_live)) or "(none)"
    raise SystemExit(
        "FAILED: stamped the shared loader into %d of %d live game page(s); "
        "missing: %s; unexpected: %s"
        % (len(stamped_pages), len(game_live), missing, unexpected)
    )
print("   stamped the shared loader into %d live game page(s)" % len(stamped_pages))
LOADER

module_args=()
for module in "${EMITTED_WEB_MODULES[@]}"; do
    module_args+=(--module "$module")
done
for module in "${STAMPED_WEB_MODULES[@]}"; do
    module_args+=(--stamped "$module")
done
for module in lab main drive; do
    module_args+=(--stamp-all "labs/julibrot/$module.js")
done
"$PY" deploy/verify-emitted-modules.py \
    --emitted-root target/web-generated/js \
    --assembled-root "$PAGES_DIR" \
    --stamp "$DEPLOY_STAMP" \
    "${module_args[@]}"
"$PY" deploy/verify-emitted-modules.py \
    --emitted-root target/web-generated/worker-js \
    --assembled-root "$PAGES_DIR" \
    --stamp "$DEPLOY_STAMP" \
    --module labs/julibrot/worker.js \
    --stamp-all labs/julibrot/worker.js

# Record outputs that do not come through the tracked-source copy above. The
# reference proof consumes this manifest rather than trusting files inherited
# from the seed worktree.
"$PY" - "$PAGES_DIR" "$PLACED_PATHS" \
    version.json games.json server.json .nojekyll \
    "$LEAGUE_LIVE/version.json" "$END_GAME_LIVE/version.json" \
    pkg "$ARENA_LIVE/pkg" "$FIRE_LIVE/pkg" \
    "$KINGS_LIVE/pkg" "$LEAGUE_LIVE/pkg" "$WHAT_LIVE/pkg" \
    "$END_GAME_LIVE/pkg" "$LAB_JULIBROT_LIVE/pkg" \
    "${EMITTED_WEB_MODULES[@]}" "${EMITTED_WORKER_MODULES[@]}" <<'PY'
import pathlib, sys

root = pathlib.Path(sys.argv[1])
manifest = pathlib.Path(sys.argv[2])
placed = []
for relative in map(pathlib.Path, sys.argv[3:]):
    path = root / relative
    if path.is_file():
        placed.append(relative.as_posix())
    elif path.is_dir():
        placed.extend(item.relative_to(root).as_posix() for item in sorted(path.rglob("*")) if item.is_file())
    else:
        raise SystemExit("FAILED: assembly output is missing before reference validation: %s" % relative)
with manifest.open("a", encoding="utf-8", newline="") as handle:
    for path in placed:
        handle.write(path + "\n")
PY

# A module the assembly does not place is a page that never runs. Inspect every
# HTML, JavaScript and module-JavaScript file at the root and in each live tree,
# then require relative static imports, dynamic imports, worker entries and
# local runtime assets to belong to this assembly while its tree is inspectable.
"$PY" - "$PAGES_DIR" "$PLACED_PATHS" . "$ARENA_LIVE" "$FIRE_LIVE" "$KINGS_LIVE" "$LEAGUE_LIVE" "$WHAT_LIVE" "$END_GAME_LIVE" "$LAB_JULIBROT_LIVE" <<'PY'
import pathlib, re, sys

root = pathlib.Path(sys.argv[1]).resolve()
placed = set(pathlib.Path(sys.argv[2]).read_text(encoding="utf-8").splitlines())
page_roots = [root / path for path in sys.argv[3:]]
static_import = re.compile(
    r"""\b(?:import|export)\s+(?:(?:[^;"']*?)\s+from\s+)?["'](\.{1,2}/[^"']+)["']"""
)
dynamic_import = re.compile(r"""\bimport\s*\(\s*["'](\.{1,2}/[^"']+)["']\s*\)""")
worker_entry = re.compile(r"""\bnew\s+Worker\s*\(\s*["'](\.{1,2}/[^"']+)["']""")
module_script = re.compile(
    r"""<script\b(?=[^>]*\btype=["']module["'])[^>]*\bsrc=["'](\.{1,2}/[^"']+)["']""",
    re.IGNORECASE,
)
page_asset = re.compile(r"""\b(?:src|href|poster)=["'](\.{1,2}/[^"']+)["']""", re.IGNORECASE)
runtime_asset = re.compile(
    r"""["'`](\.{1,2}/[^"'`]+\.(?:avif|css|gif|ico|jpe?g|json|mp3|mp4|ogg|png|svg|wav|wasm|webm|webp|woff2?)(?:[?#][^"'`]*)?)["'`]""",
    re.IGNORECASE,
)
queue = sorted(
    {
        page
        for base in page_roots
        for page in (base.glob("*") if base == root else base.rglob("*"))
        if page.is_file() and page.suffix in {".html", ".js", ".mjs"}
    }
)
seen = set()
problems = []
references = 0


def resolve(source, specifier, kind):
    global references
    references += 1
    bare = specifier.split("#", 1)[0].split("?", 1)[0]
    target = (source.parent / bare).resolve()
    try:
        target.relative_to(root)
    except ValueError:
        problems.append(f"{source.relative_to(root)} {kind} {specifier}, which escapes the release tree")
        return None
    exists = target.is_dir() if bare.endswith("/") else target.is_file()
    relative = target.relative_to(root).as_posix()
    if bare.endswith("/"):
        prefix = "" if relative == "." else relative.rstrip("/") + "/"
        assembled = relative == "." or any(path.startswith(prefix) for path in placed)
    else:
        assembled = relative in placed
    if not exists or not assembled:
        problems.append(f"{source.relative_to(root)} references {specifier}, which this assembly did not place")
        return None
    return target


while queue:
    page = queue.pop(0)
    if page in seen:
        continue
    seen.add(page)
    text = page.read_text(encoding="utf-8")
    imports = list(static_import.findall(text))
    imports.extend(dynamic_import.findall(text))
    imports.extend(worker_entry.findall(text))
    if page.suffix == ".html":
        imports.extend(module_script.findall(text))
        for specifier in page_asset.findall(text):
            resolve(page, specifier, "references")
    for specifier in runtime_asset.findall(text):
        resolve(page, specifier, "references")
    for specifier in imports:
        target = resolve(page, specifier, "imports")
        if target is not None and target.suffix in {".html", ".js", ".mjs"}:
            queue.append(target)
if problems:
    print("FAILED: the assembled live pages reference files the deploy does not ship:", file=sys.stderr)
    for entry in problems:
        print("  " + entry, file=sys.stderr)
    raise SystemExit(1)
print("   resolved %d relative live-page reference(s) across %d root(s)" % (references, len(page_roots)))
PY

# Check archived objects, not a mutable worktree snapshot. One slot may have
# several cared units; compare its complete served tree after all overlays.
timed_step care-proof "$PY" - "$PAGES_DIR" deploy/cared-pages.txt "$PLACED_PATHS" "$SEED_COMMIT" \
    "$ARENA_LIVE" "$FIRE_LIVE" "$KINGS_LIVE" "$LEAGUE_LIVE" "$WHAT_LIVE" "$END_GAME_LIVE" \
    target/web-generated/js/retained-webgl2.js "$SOURCE_SHA" <<'PY'
import hashlib, pathlib, re, subprocess, sys
from html.parser import HTMLParser

served, data, placed_file = map(pathlib.Path, sys.argv[1:4])
archive_ref = sys.argv[4]
live = set(sys.argv[5:11])
bootstrap = pathlib.Path(sys.argv[11]).read_bytes()
source_sha = sys.argv[12]
import_line = b"import { emberWasm } from '../../../wasm-progress.js?api=1';\n"
reservation = b'<div id="download-progress" style="height:5em;min-height:5em;max-height:5em;min-width:0;max-width:100%;overflow:auto;overflow-wrap:anywhere;box-sizing:border-box"></div>'
unit_pattern = re.compile(r"games/[a-z-]+/v[0-9]+/[^/]+\.(?:js|html)")
size_pattern = re.compile(r"[1-9][0-9]*")
bundle_pattern = re.compile(r"[a-z0-9_]+\.wasm")
path_call = re.compile(r"(await init|let ready = init)\(\{ module_or_path: `\./pkg/(arena|pong|fire)_bg\.wasm\?v=\$\{([vV])\}` \}\)(;?)")

class WaitIds(HTMLParser):
    void = {"area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"}

    def __init__(self, markup=None, anchor=None):
        super().__init__()
        self.ids = []
        self.stack = []
        self.reservation_places = []
        self.markup = markup
        self.anchor = anchor
        self.lines = [0]
        if markup is not None:
            self.lines.extend(match.end() for match in re.finditer("\n", markup))
        self.ends = []
        self.notes = []

    def position(self):
        line, column = self.getpos()
        return self.lines[line - 1] + column

    def handle_starttag(self, tag, attrs):
        fields = dict(attrs)
        self.ids.extend(value for name, value in attrs if name == "id")
        if self.markup is not None and fields.get("id") == "retained-graphics-notice":
            self.notes.append((self.position(), tag, fields))
        if fields.get("id") == "download-progress":
            in_menu = any(parent.get("id") == "menu" for parent in self.stack)
            in_live = any(parent.get("role") in ("status", "alert", "log") or parent.get("aria-live") not in (None, "off") for parent in self.stack)
            self.reservation_places.append(tag == "div" and in_menu and not in_live and "role" not in fields and "aria-live" not in fields)
        if tag not in self.void:
            found = self.anchor is not None and (fields.get("id") == self.anchor or (self.anchor == "title-art" and "title-art" in (fields.get("class") or "").split()))
            self.stack.append(fields | {"_tag": tag, "_anchor": found})

    def handle_endtag(self, tag):
        for index in range(len(self.stack) - 1, -1, -1):
            if self.stack[index]["_tag"] == tag:
                if self.markup is not None and self.stack[index]["_anchor"]:
                    close = self.markup.find(">", self.position())
                    if close < 0:
                        raise SystemExit("FAILED: notice anchor does not close")
                    self.ends.append(close + 1)
                del self.stack[index:]
                return

    def handle_startendtag(self, tag, attrs):
        self.handle_starttag(tag, attrs)
        self.handle_endtag(tag)

def reserved_markup(slot, original):
    anchor = b'lobby-rows' if slot.startswith('games/arena/') else b'engine-note'
    if b'id="download-progress"' in original:
        raise SystemExit(f"FAILED: {slot} archive already has a reservation ID")
    matches = [line for line in original.splitlines(keepends=True) if b'id="' + anchor + b'"' in line]
    if len(matches) != 1:
        raise SystemExit(f"FAILED: {slot} reservation anchor differs")
    line = matches[0]
    body = line.rstrip(b'\r\n')
    if not line.endswith(b'\n') or not body.lstrip().startswith(b'<div id="' + anchor + b'"') or not body.endswith(b'</div>'):
        raise SystemExit(f"FAILED: {slot} reservation anchor is not a complete line")
    indent = body[:len(body) - len(body.lstrip(b' \t'))]
    newline = b'\r\n' if line.endswith(b'\r\n') else b'\n'
    return original.replace(line, line + indent + reservation + newline, 1)

def check_reservation(unit, actual, expected):
    if reservation not in actual:
        if b'height:5em;min-height:5em' in actual:
            raise SystemExit(f"FAILED: {unit} reservation ID or markup differs")
        raise SystemExit(f"FAILED: {unit} reservation is missing")
    if actual.count(reservation) != 1:
        raise SystemExit(f"FAILED: {unit} reservation is duplicated")
    if actual.index(reservation) != expected.index(reservation):
        raise SystemExit(f"FAILED: {unit} reservation is misplaced")
    expected_line = next(line for line in expected.splitlines(keepends=True) if reservation in line)
    if expected_line not in actual:
        raise SystemExit(f"FAILED: {unit} reservation markup differs")

def blob_id(path):
    digest = hashlib.sha1()
    digest.update(b"blob " + str(path.stat().st_size).encode() + b"\0")
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()

def checked_graphics(slot, state, actual, source_markup):
    game, version = slot.split("/")[1:]
    target = "title-art" if game == "end-game" else "download-progress" if game == "league" or (game == "arena" and version != "v0") else "ember-root"
    text = {
        "D": b"This archived version keeps its original graphics behavior; WebGL2-only play has not been verified.",
        "F": b"This archived version keeps its original graphics behavior; the WebGL2-only play check did not pass.",
        "A": b"The original game bundle has been checked on WebGL2 through play and one transition named in the linked record.",
    }["A" if state == "C" or state.startswith("A@") else state]
    decoded = actual.decode("utf-8")
    positions = WaitIds(decoded, target)
    positions.feed(decoded)
    if len(positions.notes) != 1:
        raise SystemExit(f"FAILED: {slot} notice differs")
    start_char, tag, attrs = positions.notes[0]
    note_newline = b"\r\n" if b"\r\n" in source_markup else b"\n"
    anchor_ok = len(positions.ends) == 1 and start_char == positions.ends[0] + len(note_newline)
    if tag != "aside" or attrs.get("role") != "note":
        raise SystemExit(f"FAILED: {slot} notice semantics differ")
    start = len(decoded[:start_char].encode())
    end = actual.find(b"</aside>", start)
    if end < 0:
        raise SystemExit(f"FAILED: {slot} notice does not close")
    end += len(b"</aside>")
    if state == "C" or state.startswith("A@"):
        commit = source_sha if state == "C" else state.split("@")[1]
        href = f"https://github.com/EndersGamesDev/EmberEngine/blob/{commit}/docs/retained-webgl2-admissions.md#{game}-{version}".encode()
        content = b'<a href="' + href + b'" style="color:inherit">' + text + b'</a>'
    else:
        content = text
    style = b"display:block;margin:3.75rem 9% 0;isolation:isolate;color:inherit;font:12px/1.35 sans-serif" if game == "end-game" else b"display:block;margin:.4rem 0;color:inherit;font:12px/1.35 sans-serif"
    expected_note = b'<aside id="retained-graphics-notice" role="note" style="' + style + b'">' + content + b'</aside>'
    if start < len(note_newline) or actual[start - len(note_newline):end] != note_newline + expected_note:
        raise SystemExit(f"FAILED: {slot} notice bytes differ")
    plain = actual[:start - len(note_newline)] + actual[end:]
    if state == "C" or state.startswith("A@"):
        inline = b"<script>\n" + bootstrap + b"</script>"
        if plain.count(inline) != 1:
            raise SystemExit(f"FAILED: {slot} inline bootstrap bytes differ")
        at = plain.index(inline)
        head = re.search(rb'<head(?:\s[^>]*)?>', plain, re.I)
        head_end = re.search(rb'</head\s*>', plain, re.I)
        if head is None or head_end is None or not head.end() <= at < head_end.start():
            raise SystemExit(f"FAILED: {slot} bootstrap is outside the head")
        charset = re.search(rb'<meta\b[^>]*\bcharset\s*=\s*["\']?utf-8["\']?[^>]*>', plain[head.end():head_end.start()], re.I)
        expected_at = head.end() + charset.end() if charset else head.end()
        if plain[expected_at:at] != note_newline or re.search(rb'<script\b', plain[:at], re.I) or (charset and expected_at > 1024):
            raise SystemExit(f"FAILED: {slot} bootstrap position differs")
        plain = plain[:expected_at] + plain[at + len(inline):]
        if slot == "games/pong/v1":
            new = b"Uses the original game bundle on WebGL2."
            if plain.count(new) != 1:
                raise SystemExit("FAILED: Pong v1 graphics sentence differs")
            plain = plain.replace(new, b"needs WebGPU or WebGL2", 1)
    elif bootstrap in plain:
        raise SystemExit(f"FAILED: {slot} unadmitted page contains the bootstrap")
    return plain, anchor_ok

def check_admission(slot, state):
    if not state.startswith("A@"):
        return
    commit, digest = state.split("@")[1:]
    if hashlib.sha256(bootstrap).hexdigest() != digest:
        raise SystemExit(f"FAILED: {slot} admitted bootstrap digest differs")
    if subprocess.run(["git", "merge-base", "--is-ancestor", commit, source_sha], check=False).returncode != 0:
        raise SystemExit(f"FAILED: {slot} admission commit is not an ancestor of the source")
    names = {"arena": "Arena", "end-game": "End Game", "fire": "Fire", "league": "League", "pong": "Pong"}
    game, version = slot.split("/")[1:]
    heading = f"## {names[game]} {version}"
    try:
        record = subprocess.check_output(["git", "show", f"{commit}:docs/retained-webgl2-admissions.md"], stderr=subprocess.DEVNULL).decode()
    except subprocess.CalledProcessError:
        raise SystemExit(f"FAILED: {slot} admission record is absent") from None
    if len(re.findall(r"(?m)^" + re.escape(heading) + r"\s*$", record)) != 1:
        raise SystemExit(f"FAILED: {slot} admission anchor is absent")

if not (served / "wasm-progress.js").is_file() or "wasm-progress.js" not in placed_file.read_text(encoding="utf-8").splitlines():
    raise SystemExit("FAILED: cared pages have no placed wasm-progress.js")
expected_units = {}
checked_units = {}
slots = set()
graphics_states = {}
for line in data.read_text(encoding="utf-8").splitlines():
    fields = line.split("|")
    if len(fields) not in (7, 8):
        raise SystemExit("FAILED: malformed cared unit line")
    unit, blob, wasm, size, before, after, graphics = fields[:7]
    if not unit_pattern.fullmatch(unit) or unit in expected_units:
        raise SystemExit(f"FAILED: invalid or repeated cared unit path: {unit}")
    slot = unit.rsplit("/", 1)[0]
    if slot in graphics_states and graphics_states[slot] != graphics:
        raise SystemExit(f"FAILED: {slot} has conflicting graphics states")
    graphics_states[slot] = graphics
    reserved = bool(re.fullmatch(r"games/arena/v(?:[3-9]|[12][0-9]|30)|games/league/v[123]", slot))
    if slot in live:
        raise SystemExit(f"FAILED: cared unit is live: {unit}")
    if (unit.endswith(".js") and (len(fields) != 8 or fields[7] != f"{slot}/index.html")) or (unit.endswith(".html") and len(fields) != 7):
        raise SystemExit(f"FAILED: {unit} companion declaration differs")
    if not size_pattern.fullmatch(size) or int(size) > 2**53 - 1:
        raise SystemExit(f"FAILED: {unit} selected size is not a positive decimal integer")
    prefix = f"{slot}/pkg/"
    if not wasm.startswith(prefix) or not bundle_pattern.fullmatch(wasm[len(prefix):]):
        raise SystemExit(f"FAILED: {unit} selected wasm is outside its own slot: {wasm}")
    bundle = wasm[len(prefix):]
    stem = bundle.removesuffix("_bg.wasm")
    if bundle != f"{stem}_bg.wasm":
        raise SystemExit(f"FAILED: {unit} selected wasm has unsupported bundle name")
    original = subprocess.check_output(["git", "show", f"{archive_ref}:{unit}"])
    actual_blob = hashlib.sha1(b"blob " + str(len(original)).encode() + b"\0" + original).hexdigest()
    if actual_blob != blob:
        raise SystemExit(f"FAILED: {unit} archive baseline blob differs: {actual_blob}")
    archived_position = 0
    if unit.endswith(".html"):
        marker = b'<script type="module">\n'
        if original.count(marker) != 1:
            raise SystemExit(f"FAILED: {unit} requires one inline module script")
        archived_position = original.index(marker) + len(marker)
    if re.match(rb"([ \t]*)\S", original[archived_position:]) is None:
        raise SystemExit(f"FAILED: {unit} has no first module line")
    glue_stem = stem
    if before in ("await api.default();", "await m.default();"):
        form = "default"
        variable = "api" if before.startswith("await api") else "m"
        if (variable, stem) not in (("api", "end_game"), ("m", "league")):
            raise SystemExit(f"FAILED: {unit} unsupported default initializer form")
        wait_id = "boot-detail" if stem == "end_game" else "download-progress" if reserved else "loading"
        wanted = f"await {variable}.default({{ module_or_path: emberWasm(new URL('./pkg/{bundle}', import.meta.url), {size}, '{wait_id}') }});"
        glue = f"{variable} = await import('./pkg/{stem}.js')".encode()
        glue_imports = re.findall(rb"(?:api|m) = await import\('\./pkg/([a-z0-9_]+)\.js'\)", original)
    elif before == "init()":
        form = "static"
        if stem != "pong" or unit.endswith(".js"):
            raise SystemExit(f"FAILED: {unit} unsupported static initializer form")
        wanted = f"init({{ module_or_path: emberWasm(new URL('./pkg/{bundle}', import.meta.url), {size}, 'loading') }})"
        glue = b"import init from './pkg/pong.js';"
        glue_imports = re.findall(rb"import init from '\./pkg/([a-z0-9_]+)\.js';", original)
        wait_id = "loading"
    else:
        form = "path"
        call = path_call.fullmatch(before)
        if (call is None or unit.endswith(".js")
                or (call.group(1), call.group(3), call.group(4))
                not in (("await init", "v", ";"), ("let ready = init", "V", ""))):
            raise SystemExit(f"FAILED: {unit} unsupported path initializer form")
        if call.group(2) != stem:
            raise SystemExit(f"FAILED: {unit} selected wasm differs from path initializer bundle")
        glue_stem = call.group(2)
        source_url = f"`./pkg/{call.group(2)}_bg.wasm?v=${{{call.group(3)}}}`"
        wait_id = "download-progress" if reserved else "loading"
        wanted = before.replace(source_url, f"emberWasm({source_url}, {size}, '{wait_id}')")
        glue = f"await import(`./pkg/{call.group(2)}.js?v=${{{call.group(3)}}}`)".encode()
        glue_imports = re.findall(rb"await import\(`\./pkg/([a-z0-9_]+)\.js\?v=\$\{[vV]\}`\)", original)
    if reserved and not ((slot.startswith("games/arena/") and before.startswith("let ready = init(")) or (slot.startswith("games/league/") and before == "await m.default();")):
        raise SystemExit(f"FAILED: {unit} reservation initializer form differs")
    if glue not in original or glue_imports != [glue_stem.encode()]:
        raise SystemExit(f"FAILED: {unit} {form} initializer glue differs")
    markup = original if unit.endswith(".html") else subprocess.check_output(["git", "show", f"{archive_ref}:{slot}/index.html"])
    expected_markup = reserved_markup(slot, markup) if reserved else markup
    wait_ids = WaitIds()
    wait_ids.feed(expected_markup.decode("utf-8", "replace"))
    if wait_ids.ids.count(wait_id) != 1:
        raise SystemExit(f"FAILED: {unit} wait id is absent from page markup: {wait_id}")
    if reserved and wait_ids.reservation_places != [True]:
        raise SystemExit(f"FAILED: {unit} reservation is outside the visible menu or inside a live region")
    if after != wanted:
        raise SystemExit(f"FAILED: {unit} unsupported {form} initializer edit")
    initializer_line = re.compile(rb"(?m)^[ \t]*" + re.escape(before.encode()) + rb"[ \t]*$")
    if original.count(before.encode()) != 1 or len(initializer_line.findall(original)) != 1 or import_line in original:
        raise SystemExit(f"FAILED: {unit} archive initializer form differs")
    check_admission(slot, graphics)
    expected_source = expected_markup if unit.endswith(".html") else original
    if unit.endswith(".html"):
        marker = b'<script type="module">\n'
        position = expected_source.index(marker) + len(marker)
    else:
        position = 0
    following = re.match(rb"([ \t]*)\S", expected_source[position:])
    if following is None:
        raise SystemExit(f"FAILED: {unit} has no first module line")
    indent = following.group(1)
    expected = expected_source[:position] + indent + import_line + expected_source[position:]
    expected = expected.replace(before.encode(), after.encode(), 1)
    if (graphics == "C" or graphics.startswith("A@")) and slot.startswith("games/end-game/"):
        old = b'The renderer has not started. Try a browser with WebGPU or WebGL 2 and hardware acceleration enabled.'
        if expected.count(old) != 1:
            raise SystemExit(f"FAILED: admitted {slot} has no pinned renderer warning")
        expected = expected.replace(old, b'The renderer has not started. Check that WebGL2 and hardware acceleration are available.', 1)
    actual_unit = (served / unit).read_bytes()
    checked_unit, anchor_ok = checked_graphics(slot, graphics, actual_unit, expected) if unit.endswith(".html") else (actual_unit, True)
    if reserved and unit.endswith(".html"):
        check_reservation(unit, checked_unit, expected)
    if not anchor_ok:
        raise SystemExit(f"FAILED: {slot} notice position differs")
    if not checked_unit.startswith(indent + import_line, position):
        raise SystemExit(f"FAILED: {unit} helper import is not the first module line")
    if checked_unit != expected:
        raise SystemExit(f"FAILED: {unit} has an extra edit or missing declared care")
    selected = served / wasm
    if not selected.is_file():
        raise SystemExit(f"FAILED: {unit} selected wasm is missing: {wasm}")
    if selected.stat().st_size != int(size):
        raise SystemExit(f"FAILED: {unit} selected wasm has wrong decoded size")
    expected_units[unit] = actual_unit
    checked_units[unit] = checked_unit
    if unit.endswith(".js"):
        companion = f"{slot}/index.html"
        if companion not in placed_file.read_text(encoding="utf-8").splitlines():
            raise SystemExit(f"FAILED: {unit} companion was not placed: {companion}")
        actual_companion = (served / companion).read_bytes()
        companion_markup = checked_units.get(companion, expected_markup)
        checked_companion, companion_anchor_ok = checked_graphics(slot, graphics, actual_companion, companion_markup)
        if reserved:
            check_reservation(companion, checked_companion, companion_markup)
        if not companion_anchor_ok:
            raise SystemExit(f"FAILED: {slot} notice position differs")
        if checked_companion != companion_markup:
            raise SystemExit(f"FAILED: {unit} companion care differs: {companion}")
        expected_units[companion] = actual_companion
        checked_units[companion] = checked_companion
    slots.add(slot)
    print(f"   cared {unit}: pinned {blob}, selected {size} bytes, only declared edits")

for slot in sorted(slots):
    listing = subprocess.check_output(["git", "ls-tree", "-r", "-z", archive_ref, "--", slot])
    archived = {}
    for record in listing.split(b"\0"):
        if not record:
            continue
        header, path = record.split(b"\t", 1)
        mode, kind, blob = header.split()
        if mode != b"100644" or kind != b"blob":
            raise SystemExit(f"FAILED: {slot} archive contains a non-file entry")
        archived[path.decode()] = blob.decode()
    actual = {p.relative_to(served).as_posix(): p for p in (served / slot).rglob("*") if p.is_file() or p.is_symlink()}
    # League v2 art has a pre-existing, tracked overlay used by the live page.
    # Check that overlay against its source before comparing retained siblings.
    if slot == "games/league/v2":
        art_root = pathlib.Path("web") / slot / "art"
        art_prefix = f"{slot}/art/"
        art_paths = {path for path in actual if path.startswith(art_prefix)}
        source_paths = {f"{slot}/art/{p.relative_to(art_root).as_posix()}" for p in art_root.rglob("*") if p.is_file() and p.name != "README.md"}
        if art_paths != source_paths:
            raise SystemExit(f"FAILED: {slot} changed tracked art overlay: path set differs")
        for path in art_paths:
            if actual[path].is_symlink() or actual[path].read_bytes() != (pathlib.Path("web") / path).read_bytes():
                raise SystemExit(f"FAILED: {slot} changed tracked art overlay: {path}")
            actual.pop(path)
            archived.pop(path, None)
    if archived.keys() != actual.keys():
        raise SystemExit(f"FAILED: {slot} changed another retained file: path set differs")
    for path, old_blob in archived.items():
        if actual[path].is_symlink():
            raise SystemExit(f"FAILED: {slot} changed another retained file: {path} is a symlink")
        if path in expected_units:
            continue  # The main care proof already checked this file's bytes.
        if blob_id(actual[path]) != old_blob:
            raise SystemExit(f"FAILED: {slot} changed another retained file: {path}")
PY

if [ -n "${EMBER_PAGES_COMPARE:-}" ]; then
    case "$EMBER_PAGES_COMPARE" in
        /*) COMPARE_PATH="$EMBER_PAGES_COMPARE" ;;
        *) COMPARE_PATH="$REPO_DIR/$EMBER_PAGES_COMPARE" ;;
    esac
    [ -f "$COMPARE_PATH" ] || die "comparison archive does not exist: $COMPARE_PATH"
    COMPARE_DIR="$(mktemp -d -t ember-pages-compare-XXXX)"
    tar -xzf "$COMPARE_PATH" -C "$COMPARE_DIR"
    if ! diff -qr --exclude=.git "$COMPARE_DIR" "$PAGES_DIR"; then
        die "assembled tree is not byte-identical to $COMPARE_PATH"
    fi
    rm -rf "$COMPARE_DIR"
    COMPARE_DIR=""
    echo "== assembled tree is byte-identical to $COMPARE_PATH =="
fi

if [ -n "${EMBER_PAGES_ARCHIVE:-}" ]; then
    case "$EMBER_PAGES_ARCHIVE" in
        /*) ARCHIVE_PATH="$EMBER_PAGES_ARCHIVE" ;;
        *) ARCHIVE_PATH="$REPO_DIR/$EMBER_PAGES_ARCHIVE" ;;
    esac
    mkdir -p "$(dirname "$ARCHIVE_PATH")"
    tar --exclude='./.git' -czf "$ARCHIVE_PATH" -C "$PAGES_DIR" .
    echo "== assembled release archive at $ARCHIVE_PATH; no branch was published =="
fi

if [ -n "${EMBER_RETAINED_STAGE_DIR:-}" ]; then
    case "$EMBER_RETAINED_STAGE_DIR" in
        /*) STAGE_DIR="$EMBER_RETAINED_STAGE_DIR" ;;
        *) STAGE_DIR="$REPO_DIR/$EMBER_RETAINED_STAGE_DIR" ;;
    esac
    [ ! -e "$STAGE_DIR" ] || die "retained staging destination already exists: $STAGE_DIR"
    mkdir -p "$(dirname "$STAGE_DIR")"
    cp -a "$PAGES_DIR" "$STAGE_DIR"
    rm -rf "$STAGE_DIR/.git"
    echo "== assembled retained staging tree at $STAGE_DIR; no release archive was published =="
fi

if [ -z "${EMBER_PAGES_ARCHIVE:-}" ] && [ -z "${EMBER_PAGES_COMPARE:-}" ] && [ -z "${EMBER_RETAINED_STAGE_DIR:-}" ]; then
    echo "== local dry-run complete; no branch or release asset was published =="
fi
