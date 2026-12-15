#!/usr/bin/env bash
# deploy-pages.sh against cargo, wasm-bindgen and git shims.
#
#   bash deploy/tests/test-pages.sh
#
# Nothing here contacts a network, compiles wasm or pushes a branch. The test
# extracts the release archive and inspects the exact assembled Pages tree.
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
DEPLOY="$(cd "$HERE/.." && pwd)"
# shellcheck source=deploy/tests/lib.sh
. "$HERE/lib.sh"

# Exercise the production live slot without freezing a second release number
# into the fixture. The deploy derives Arena's directory from the full catalog
# version, so the fixture reads the same public data and checks the safe shape.
ARENA_LIVE="$("$PY" -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print(next(v["path"].rstrip("/") for g in d["games"] if g["id"] == "arena" for v in g["versions"] if v.get("live") is True))' "$DEPLOY/../web/games.json" | tr -d '\r')"
if [[ ! "$ARENA_LIVE" =~ ^games/arena/v[0-9]+$ ]]; then
    echo "pages fixture: cannot determine deploy-pages.sh's live arena path" >&2
    exit 1
fi
LEAGUE_LIVE="$("$PY" -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print(next(v["path"].rstrip("/") for g in d["games"] if g["id"] == "league" for v in g["versions"] if v.get("live") is True))' "$DEPLOY/../web/games.json" | tr -d '\r')"
if [[ ! "$LEAGUE_LIVE" =~ ^games/league/v[1-9][0-9]*$ ]]; then
    echo "pages fixture: cannot determine the catalog's live League path" >&2
    exit 1
fi

END_GAME_LIVE="$("$PY" -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print(next(v["path"].rstrip("/") for g in d["games"] if g["id"] == "end-game" for v in g["versions"] if v.get("live") is True))' "$DEPLOY/../web/games.json" | tr -d '\r')"
[[ "$END_GAME_LIVE" =~ ^games/end-game/v[1-9][0-9]*$ ]] || exit 1

# deploy-pages.sh refuses a catalog whose live `proto` disagrees with the crate
# constant, so the fixture's proto.rs files are written FROM the catalog rather
# than frozen beside it. Freezing them would make this suite fail on the day a
# game legitimately bumps its protocol, which is the day it is most needed. The
# seed then sits one below each, so the bump-warning paths still fire and their
# assertions stay honest about which numbers they saw.
live_proto() {
    "$PY" -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print(next(v["proto"] for g in d["games"] if g["id"] == sys.argv[2] for v in g["versions"] if v.get("live") is True))' "$DEPLOY/../web/games.json" "$1" | tr -d '\r'
}
ARENA_PROTO="$(live_proto arena)"
FIRE_PROTO="$(live_proto fire)"
KINGS_PROTO="$(live_proto kings)"
LEAGUE_PROTO="$(live_proto league)"
for value in "$ARENA_PROTO" "$FIRE_PROTO" "$KINGS_PROTO" "$LEAGUE_PROTO"; do
    if [[ ! "$value" =~ ^[0-9]+$ ]]; then
        echo "pages fixture: cannot read a live catalog protocol" >&2
        exit 1
    fi
done
ARENA_WAS="$((ARENA_PROTO - 1))"
LEAGUE_WAS="$((LEAGUE_PROTO - 1))"

TMP="$(mktemp -d -t ember-pagestest-XXXXXX)"
trap 'rm -rf "$TMP"' EXIT
REPO="$TMP/repo"
SEED="$TMP/pages-seed"
EXPECTED="$TMP/expected"
export SHIM_PUBLISHED="$TMP/published"
export SHIM_GIT_INDEX="$TMP/git-index"
export SHIM_GIT_TRACKED="$TMP/git-tracked"
export SHIM_LOG="$TMP/argv.log"
retained_siblings_equal() {
    local slot="$1" unit baseline wasm bytes before after graphics companion
    local excludes=()
    while IFS='|' read -r unit baseline wasm bytes before after graphics companion; do
        case "$unit" in
            "$slot"/*)
                excludes+=("--exclude=${unit##*/}")
                [[ "$unit" != *.js ]] || excludes+=("--exclude=index.html")
                ;;
        esac
    done < "$REPO/deploy/cared-pages.txt"
    diff -r "${excludes[@]}" "$SEED/$slot" "$SHIM_PUBLISHED/$slot"
}
care_html_source_equal() {
    "$PY" - "$REPO/web/$1" "$SHIM_PUBLISHED/$1" <<'PY'
import pathlib, re, sys
source, served = (pathlib.Path(path).read_bytes() for path in sys.argv[1:])
pattern = rb'\r?\n<aside id="retained-graphics-notice"[^>]*>[^<]*</aside>'
if len(re.findall(pattern, served)) != 1 or re.sub(pattern, b'', served, count=1) != source:
    raise SystemExit(1)
PY
}
# Carries a loader import of its own, so the stamp pass accepts it and the copy
# order is the only thing that can keep it out of the publication.
# The mark is what the assembled bytes are searched for, and it carries no
# loader token: the stamp pass rewrites every `loader.js?v=` it finds in the
# published tree, so a needle containing one could never match and the search
# would report success whatever the copy order did.
TRACKED_RACE_DECOY_MARK='tracked race.js that must never reach the publication'
TRACKED_RACE_DECOY="import \"../../../loader.js?v=1\"; /* $TRACKED_RACE_DECOY_MARK */"
unset CARGO_TARGET_DIR

SHIMS="$TMP/shims"
mkdir -p "$SHIMS"
for shim in cargo wasm-bindgen git node npm npx; do
    cp "$HERE/shims/$shim" "$SHIMS/$shim"
    chmod +x "$SHIMS/$shim"
done
ln -s "$PY" "$SHIMS/python3"
ln -s "$PY" "$SHIMS/python"
export PATH="$SHIMS:$PATH"

mkdir -p "$REPO/deploy" "$REPO/web/$ARENA_LIVE" "$REPO/web/games/arena/v0"
mkdir -p "$REPO/web/games/fire/v2" "$REPO/web/games/kings/v1" "$REPO/web/games/what-is-this/v1"
mkdir -p "$REPO/web/games/league/v2/art"
mkdir -p "$REPO/web/$LEAGUE_LIVE/art/nested" "$REPO/web/$LEAGUE_LIVE/pkg"
mkdir -p "$REPO/web/labs/julibrot/pkg"
mkdir -p "$REPO/crates/arena-core/src" "$REPO/crates/fire-core/src" "$REPO/crates/kings-core/src"
mkdir -p "$REPO/crates/league-core/src"
mkdir -p "$REPO/crates/arena" "$REPO/crates/fire" "$REPO/crates/kings" "$REPO/crates/league"
mkdir -p "$REPO/crates/end-game" "$REPO/web/$END_GAME_LIVE"
mkdir -p "$REPO/crates/what-is-this" "$REPO/crates/labs/julibrot/app"
cp "$DEPLOY/deploy-pages.sh" "$DEPLOY/stage-wasm-types.sh" "$DEPLOY/stamp-version.sh" "$DEPLOY/publish-host.sh" "$DEPLOY/check-toolchain.sh" "$DEPLOY/verify-emitted-modules.py" "$REPO/deploy/"
cp "$DEPLOY/../Cargo.lock" "$REPO/"
cp "$DEPLOY/../package.json" "$DEPLOY/../package-lock.json" "$DEPLOY/../tsconfig.web.json" "$DEPLOY/../tsconfig.worker.json" "$REPO/"
for manifest in arena fire kings league what-is-this end-game; do
    cp "$DEPLOY/../crates/$manifest/Cargo.toml" "$REPO/crates/$manifest/"
done
cp "$DEPLOY/../crates/labs/julibrot/app/Cargo.toml" "$REPO/crates/labs/julibrot/app/"
# Give recompute a deterministic stamp distinct from deploy-pages.sh's first
# stamp, so the test proves loaders read server.json only after recompute.
"$PY" - "$REPO/deploy/publish-host.sh" <<'PY'
import pathlib, sys
p = pathlib.Path(sys.argv[1])
text = p.read_text(encoding="utf-8")
old = 'doc["v"] = str(int(os.environ.get("SOURCE_DATE_EPOCH", time.time())))'
assert text.count(old) == 1
with open(p, "w", encoding="utf-8", newline="") as fh:
    fh.write(text.replace(old, 'doc["v"] = "recomputed-stamp"'))
PY
cp "$DEPLOY/../web/games.json" "$REPO/web/games.json"
printf '[{"name":"lundi","url":"https://source.example/lundi.json"}]\n' > "$REPO/web/mirrors.json"
printf 'root hosts test template\n' > "$REPO/web/hosts.test.mts.j2"
printf 'hub<script type="module" src="./hub.js"></script>\n' > "$REPO/web/index.html"
printf 'export const hubTemplate = true;\n' > "$REPO/web/hub.ts.j2"
printf 'export const hostsTemplate = true;\n' > "$REPO/web/hosts.ts.j2"
printf 'export function loaderTemplate() {}\n' > "$REPO/web/loader.ts.j2"
printf 'export function wasmProgressTemplate() {}\n' > "$REPO/web/wasm-progress.ts.j2"
printf '{}\n' > "$REPO/web/version.json"
printf 'arena live<script type="module">import "./main.js?v=1";</script>\n' > "$REPO/web/$ARENA_LIVE/index.html"
printf 'export const arenaSettings = true;\n' > "$REPO/web/$ARENA_LIVE/settings.ts.j2"
printf 'export const arenaRumble = true;\n' > "$REPO/web/$ARENA_LIVE/rumble.ts.j2"
printf 'import "./rumble.js?v=1"; const loader = "../../../loader.js?v=1"; const settings = "./settings.js?v=1"; export { loader, settings };\n' > "$REPO/web/$ARENA_LIVE/main.ts.j2"
printf 'arena v0\n' > "$REPO/web/games/arena/v0/index.html"
for name in index.html style.css; do
    printf "fire v2 fixture %s\n" "$name" > "$REPO/web/games/fire/v2/$name"
done
printf '<script type="module" src="./race.js"></script>\n' >> "$REPO/web/games/fire/v2/index.html"
printf 'import "./garage.js"; const LOADER_URL = "../../../loader.js?v=1"; export { LOADER_URL };\n' > "$REPO/web/games/fire/v2/race.ts.j2"
printf 'export const garage = true;\n' > "$REPO/web/games/fire/v2/garage.ts.j2"
# A tracked page file whose name collides with an emitted module. The live-page
# copy places it; only the copy order decides whether compiler output survives.
printf '%s\n' "$TRACKED_RACE_DECOY" > "$REPO/web/games/fire/v2/race.js"
mkdir -p "$REPO/web/games/fire/v2/fonts"
for name in barlow-latin-400.woff2 barlow-condensed-latin-800.woff2 OFL.txt README.md; do
    printf "fire v2 font fixture %s\n" "$name" > "$REPO/web/games/fire/v2/fonts/$name"
done
printf 'kings v1<script type="module">import "./main.js?v=1";</script>\n' > "$REPO/web/games/kings/v1/index.html"
printf '<link href="./ui.css"><link rel="modulepreload" href="../../../loader.js?v=1"><script type="module">import "./ui.js?v=1";</script><img src="../v2/art/arena.webp">\n' > "$REPO/web/$LEAGUE_LIVE/index.html"
printf 'import { emberLoad } from "../../../loader.js?v=1"; const ART = ["../v2/art/swarm.webp", "../v2/art/emberknight.webp", "../v2/art/hallow.webp", "../v2/art/bogmaw.webp", "../v2/art/tessera.webp"]; const ICONS = "../v2/art/icons.svg";\n' > "$REPO/web/$LEAGUE_LIVE/ui.ts.j2"
printf 'league CSS\n' > "$REPO/web/$LEAGUE_LIVE/ui.css"
printf 'league portrait bytes\n' > "$REPO/web/$LEAGUE_LIVE/art/swarm.webp"
printf '{"source":"fleet"}\n' > "$REPO/web/$LEAGUE_LIVE/art/nested/manifest.json"
for name in arena.webp swarm.webp emberknight.webp hallow.webp bogmaw.webp tessera.webp icons.svg; do
    printf "shared League art fixture %s\n" "$name" > "$REPO/web/games/league/v2/art/$name"
done
printf 'League art source notes\n' > "$REPO/web/games/league/v2/art/README.md"
printf 'stale source bundle\n' > "$REPO/web/$LEAGUE_LIVE/pkg/arena.js"
printf 'stale source stamp\n' > "$REPO/web/$LEAGUE_LIVE/version.json"
printf 'what is this v1<script type="module">import "./main.js?v=1";</script>\n' > "$REPO/web/games/what-is-this/v1/index.html"
for name in index.html main.js quality.js style.css cover.png prologue.mp4 ambience.wav; do
    printf "End Game fixture %s\n" "$name" > "$REPO/web/$END_GAME_LIVE/$name"
done
cat > "$REPO/web/$END_GAME_LIVE/main.js" <<'JS'
import { Quality } from './quality.js';
import { VoiceAudio } from './dialogue.js';
import { CastleDialogue } from './castle-audio.js';
import { CASTLE_LINES } from './voice-lines.js';
import { renderCastle } from './castle-ui.js';
import { emberLoad } from '../../../loader.js?v=1';
JS
printf 'export class VoiceAudio {}\n' > "$REPO/web/$END_GAME_LIVE/dialogue.js"
printf 'export class CastleDialogue {}\n' > "$REPO/web/$END_GAME_LIVE/castle-audio.js"
printf 'export const CASTLE_LINES = [];\n' > "$REPO/web/$END_GAME_LIVE/voice-lines.js"
printf 'export function renderCastle() {}\n' > "$REPO/web/$END_GAME_LIVE/castle-ui.js"
for name in boss-defeat.wav boss-intro.wav boss-phase2.wav castle-ambience.wav escape-clue.wav escape-ending.wav warden-death.wav warden-movement.wav warden-sword.wav warden-unlocking.wav; do
    printf "End Game fixture %s\n" "$name" > "$REPO/web/$END_GAME_LIVE/$name"
done
printf '<link href="./style.css?v=1"><script type="module" src="./main.js?v=1"></script>\n' > "$REPO/web/labs/julibrot/index.html"
# main.js imports lab.js statically, exactly as the shipped page does: the
# fixture has to carry the same import for the assembly check to mean anything.
printf 'import { openLab } from "./lab.js?v=1"; fetch("./future.js?v=10");\n' > "$REPO/web/labs/julibrot/main.js"
printf 'globalThis.JULIBROT_WORKER_URL = "./worker.js?v=1"; import("./pkg/ember_lab_julibrot.js?v=1"); fetch("./pkg/ember_lab_julibrot_bg.wasm?v=1"); export function openLab() {}\n' > "$REPO/web/labs/julibrot/lab.js"
printf '<canvas id="julibrot"></canvas><script type="module" src="./drive.js?v=1"></script>\n' > "$REPO/web/labs/julibrot/drive.html"
printf 'import { openLab } from "./lab.js?v=1";\n' > "$REPO/web/labs/julibrot/drive.js"
printf 'import("./pkg/ember_lab_julibrot.js?v=1"); fetch("./pkg/ember_lab_julibrot_bg.wasm?v=1");\n' > "$REPO/web/labs/julibrot/worker.js"
printf '<script type="module">import { openLab } from "./lab.js?v=1";</script>\n' > "$REPO/web/labs/julibrot/whole-grid-oracle.html"
printf '{"fixture":"whole-grid"}\n' > "$REPO/web/labs/julibrot/whole-grid-v1.json"
printf 'compressed whole-grid fixture\n' > "$REPO/web/labs/julibrot/whole-grid-v1.rgba.deflate.bin"
printf 'julibrot style\n' > "$REPO/web/labs/julibrot/style.css"
printf 'pub const PROTO_VERSION: u16 = %s;\n' "$ARENA_PROTO" > "$REPO/crates/arena-core/src/proto.rs"
printf 'pub const PROTO_VERSION: u16 = %s;\n' "$FIRE_PROTO" > "$REPO/crates/fire-core/src/proto.rs"
printf 'pub const PROTO_VERSION: u16 = %s;\n' "$KINGS_PROTO" > "$REPO/crates/kings-core/src/proto.rs"
printf 'pub const PROTO_VERSION: u16 = %s;\n' "$LEAGUE_PROTO" > "$REPO/crates/league-core/src/proto.rs"

# Small cared units let the fixture drive the real assembly proof without
# storing three multi-megabyte wasm bundles in every repeated archive.
: > "$REPO/deploy/cared-pages.txt"
for spec in '4 17' '10 18' '11 19'; do
    set -- $spec
    slot="$1"
    bytes="$2"
    mkdir -p "$REPO/web/games/end-game/v$slot" "$SEED/games/end-game/v$slot/pkg"
    printf "api = await import('./pkg/end_game.js');\nawait api.default();\n" > "$SEED/games/end-game/v$slot/main.js"
    printf '<section class="title-screen"><div class="title-art"></div><div class="title-content"><h1 id="game-title">End Game</h1></div></section><div id="boot"><p id="boot-detail">retained page %s</p></div>\n' "$slot" > "$SEED/games/end-game/v$slot/index.html"
    cp "$SEED/games/end-game/v$slot/index.html" "$REPO/web/games/end-game/v$slot/index.html"
    truncate -s "$bytes" "$SEED/games/end-game/v$slot/pkg/end_game_bg.wasm"
    printf "import { emberWasm } from '../../../wasm-progress.js?api=1';\napi = await import('./pkg/end_game.js');\nawait api.default({ module_or_path: emberWasm(new URL('./pkg/end_game_bg.wasm', import.meta.url), %s, 'boot-detail') });\n" "$bytes" > "$REPO/web/games/end-game/v$slot/main.js"
    printf "games/end-game/v%s/main.js|e89e1410ab544c32cd9123be0dd2822f9e46baeb|games/end-game/v%s/pkg/end_game_bg.wasm|%s|await api.default();|await api.default({ module_or_path: emberWasm(new URL('./pkg/end_game_bg.wasm', import.meta.url), %s, 'boot-detail') });|D|games/end-game/v%s/index.html\n" "$slot" "$slot" "$bytes" "$bytes" "$slot" >> "$REPO/deploy/cared-pages.txt"
done

mkdir -p "$SEED/games/arena/v0/pkg" "$SEED/games/arena/v17" "$SEED/games/fire/v1" "$SEED/games/kings/old" "$SEED/games/pong/v1/pkg"
mkdir -p "$SEED/games/league/old" "$SEED/games/league/v1/pkg" "$SEED/$LEAGUE_LIVE/pkg"
printf 'keep arena\n' > "$SEED/games/arena/v17/frozen.txt"
printf 'archived arena<script src="./settings.js?v=archived"></script>\n' > "$SEED/games/arena/v17/index.html"
printf 'archived controls\n' > "$SEED/games/arena/v17/settings.js"
printf 'seed arena v0 page\n' > "$SEED/games/arena/v0/index.html"
printf 'seed arena v0 JavaScript\n' > "$SEED/games/arena/v0/pkg/arena.js"
printf 'seed arena v0 wasm bytes\000\377\n' > "$SEED/games/arena/v0/pkg/arena_bg.wasm"
printf 'keep fire\n' > "$SEED/games/fire/v1/frozen.txt"
printf 'keep kings\n' > "$SEED/games/kings/old/frozen.txt"
printf 'keep league archive\n' > "$SEED/games/league/old/frozen.txt"
printf 'frozen league v1\n' > "$SEED/games/league/v1/index.html"
printf 'seed-only League asset\n' > "$SEED/games/league/v1/seed-only.webp"
printf 'frozen league v1 js\n' > "$SEED/games/league/v1/pkg/league.js"
printf 'frozen league v1 wasm\n' > "$SEED/games/league/v1/pkg/league_bg.wasm"
printf 'stale foreign bundle\n' > "$SEED/$LEAGUE_LIVE/pkg/arena.js"
printf 'stale live asset\n' > "$SEED/$LEAGUE_LIVE/obsolete.css"
printf 'frozen pong\n' > "$SEED/games/pong/v1/index.html"
printf 'frozen pong js\n' > "$SEED/games/pong/v1/pkg/pong.js"
printf 'frozen pong wasm\n' > "$SEED/games/pong/v1/pkg/pong_bg.wasm"
# Exercise every retained initializer shape through the real overlay and
# archive proof. The two League v1 units share one slot; Arena v3 lacks EOF LF.
"$PY" - "$REPO" "$SEED" <<'PY'
import hashlib, pathlib, sys

repo, seed = map(pathlib.Path, sys.argv[1:])
reservation = '<div id="download-progress" style="height:5em;min-height:5em;max-height:5em;min-width:0;max-width:100%;overflow:auto;overflow-wrap:anywhere;box-sizing:border-box"></div>'
cases = [
    ("games/arena/v0/index.html", "arena", 11,
     "await init({ module_or_path: `./pkg/arena_bg.wasm?v=${v}` });",
     "    const { default: init } = await import(`./pkg/arena.js?v=${v}`);", "loading", False),
    ("games/arena/v3/index.html", "pong", 12,
     "let ready = init({ module_or_path: `./pkg/pong_bg.wasm?v=${V}` })",
     "    const { default: init } = await import(`./pkg/pong.js?v=${V}`);", "download-progress", True),
    ("games/fire/v1/index.html", "fire", 13,
     "await init({ module_or_path: `./pkg/fire_bg.wasm?v=${v}` });",
     "    const { default: init } = await import(`./pkg/fire.js?v=${v}`);", "loading", False),
    ("games/pong/v1/index.html", "pong", 14, "init()",
     "    import init from './pkg/pong.js';", "loading", False),
    ("games/pong/v2/index.html", "pong", 15,
     "await init({ module_or_path: `./pkg/pong_bg.wasm?v=${v}` });",
     "    const { default: init } = await import(`./pkg/pong.js?v=${v}`);", "loading", False),
    ("games/league/v1/index.html", "league", 16, "await m.default();",
     "const m = await import('./pkg/league.js');", "download-progress", False),
    ("games/league/v1/ui.js", "league", 16, "await m.default();",
     "const m = await import('./pkg/league.js');", "download-progress", False),
    ("games/league/v2/ui.js", "league", 16, "await m.default();",
     "const m = await import('./pkg/league.js');", "download-progress", False),
    ("games/league/v3/ui.js", "league", 16, "await m.default();",
     "const m = await import('./pkg/league.js');", "download-progress", False),
]
with (repo / "deploy/cared-pages.txt").open("a", encoding="utf-8") as listing:
    for unit, stem, size, before, glue, wait_id, no_lf in cases:
        path = pathlib.Path(unit)
        inline = path.suffix == ".html"
        reserved = wait_id == 'download-progress'
        anchor = 'lobby-rows' if stem == 'pong' and unit.startswith('games/arena/') else 'engine-note'
        anchor_line = f'  <div id="{anchor}"></div>\n'
        menu = f'<div id="menu">\n{anchor_line}</div>\n' if reserved else ''
        waiting_id = 'loading' if reserved else wait_id
        waiting = f'<p id="{waiting_id}"></p>'
        if not reserved:
            waiting = f'<div id="ember-root">{waiting}</div>'
        original = (f"<html><head><meta charset=\"utf-8\"></head><body>\n{menu}{waiting}\n<script type=\"module\">\n{glue}\n    {before}\n</script></body></html>"
                    if inline else f"{glue}\n{before}")
        if unit == "games/pong/v1/index.html":
            original = original.replace("</body>", "<div>needs WebGPU or WebGL2</div></body>")
        if not inline and not (seed / path.parent / "index.html").exists():
            (seed / path.parent).mkdir(parents=True, exist_ok=True)
            (seed / path.parent / "index.html").write_text(f'{menu}<p id="{"loading" if reserved else wait_id}"></p>\n')
        if not no_lf:
            original += "\n"
        old = original.encode()
        archived = seed / path
        archived.parent.mkdir(parents=True, exist_ok=True)
        archived.write_bytes(old)
        wasm = path.parent / "pkg" / f"{stem}_bg.wasm"
        selected = seed / wasm
        selected.parent.mkdir(parents=True, exist_ok=True)
        selected.write_bytes(b"w" * size)
        if unit == "games/fire/v1/index.html":
            (seed / path.parent / "pkg/pong_bg.wasm").write_bytes(b"p" * size)
            (seed / path.parent / "pkg/pong.js").write_bytes(b"unused pong glue\n")
        url = f"`./pkg/{stem}_bg.wasm?v=${{{'V' if 'let ready' in before else 'v'}}}`"
        if before == "init()" or before == "await m.default();":
            after = before.replace("()", f"({{ module_or_path: emberWasm(new URL('./pkg/{stem}_bg.wasm', import.meta.url), {size}, '{wait_id}') }})")
        else:
            after = before.replace(url, f"emberWasm({url}, {size}, '{wait_id}')")
        marker = '<script type="module">\n' if inline else ''
        new = original.replace(marker, marker + ("" if not inline else ("    " if glue.startswith("    ") else ""))
                               + "import { emberWasm } from '../../../wasm-progress.js?api=1';\n", 1)
        new = new.replace(before, after, 1)
        if reserved and inline:
            new = new.replace(anchor_line, anchor_line + f'  {reservation}\n', 1)
        source = repo / "web" / path
        source.parent.mkdir(parents=True, exist_ok=True)
        source.write_bytes(new.encode())
        blob = hashlib.sha1(b"blob " + str(len(old)).encode() + b"\0" + old).hexdigest()
        companion = f"|{path.parent.as_posix()}/index.html" if not inline else ""
        listing.write(f"{unit}|{blob}|{wasm.as_posix()}|{size}|{before}|{after}|D{companion}\n")
for slot in ('games/league/v2', 'games/league/v3'):
    original = (seed / slot / 'index.html').read_text(encoding='utf-8')
    (repo / 'web' / slot / 'index.html').write_text(original.replace('  <div id="engine-note"></div>\n',
        '  <div id="engine-note"></div>\n  ' + reservation + '\n', 1), encoding='utf-8')
PY
# Snapshot tracked fixture source after importing seed-only page units. Scratch
# state added below must remain invisible to the git shim.
(cd "$REPO" && find . -type f -printf '%P\n' | LC_ALL=C sort) > "$SHIM_GIT_TRACKED"
printf 'untracked scratch\n' > "$REPO/web/$END_GAME_LIVE/untracked.tmp"
printf '{"v":"seed","proto":%s,"ws":"wss://old.example","league_proto":%s,"league_ws":"wss://old-league.example","mirrors":[{"url":"https://seed.example/quiet-egret.json","name":"quiet-egret"},{"url":"https://stale.example/lundi.json","name":"lundi"}],"hosts":[{"name":"new-host","ws":"wss://new.example","proto":%s,"version":"r2","league_ws":"wss://new-league.example","league_proto":%s},{"name":"lundi","ws":"wss://stale-lundi.example","proto":%s,"version":"r1"},{"name":"quiet-egret","ws":"wss://stale-egret.example","proto":%s,"version":"r1"}]}\n' \
    "$ARENA_WAS" "$LEAGUE_WAS" "$ARENA_PROTO" "$LEAGUE_PROTO" "$ARENA_PROTO" "$ARENA_PROTO" > "$SEED/server.json"
mkdir -p "$SEED/games/end-game/v1/pkg"
printf 'original end game page\n' > "$SEED/games/end-game/v1/index.html"
printf 'original end game bundle\n' > "$SEED/games/end-game/v1/pkg/end_game_bg.wasm"
export SHIM_PAGES_SEED="$SEED"

echo "== fresh prebuilt fixture requires the lab declarations before any build-mode run =="
FRESH_REPO="$TMP/fresh-prebuilt"
cp -a "$REPO" "$FRESH_REPO"
mkdir -p "$FRESH_REPO/web/pkg"
for bundle in fire arena kings league what_is_this end_game ember_loader; do
    for artifact in "$bundle.js" "${bundle}_bg.wasm" "$bundle.d.ts" "${bundle}_bg.wasm.d.ts"; do
        printf 'fresh prebuilt %s\n' "$artifact" > "$FRESH_REPO/web/pkg/$artifact"
    done
done
for artifact in ember_lab_julibrot.js ember_lab_julibrot_bg.wasm ember_lab_julibrot.d.ts ember_lab_julibrot_bg.wasm.d.ts; do
    printf 'fresh prebuilt %s\n' "$artifact" > "$FRESH_REPO/web/labs/julibrot/pkg/$artifact"
done
if (cd "$FRESH_REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/fresh-missing.log" 2>&1; then
    bad "fresh prebuilt mode accepted missing Heap and Layer packages"
else
    ok "fresh prebuilt mode refused missing Heap and Layer packages"
fi
contains "$(cat "$TMP/fresh-missing.log")" "web/labs/heap/pkg/ember_lab_heap.d.ts" "fresh prebuilt failure names Heap declarations"
contains "$(cat "$TMP/fresh-missing.log")" "web/labs/layer/pkg/ember_lab_layer.d.ts" "fresh prebuilt failure names Layer declarations"
contains "$(cat "$TMP/fresh-missing.log")" "PREBUILT=1 requires six game bundles" "fresh prebuilt failure occurs at the package precondition"
for lab in heap layer; do
    bundle="ember_lab_$lab"
    mkdir -p "$FRESH_REPO/web/labs/$lab/pkg"
    for artifact in "$bundle.js" "${bundle}_bg.wasm" "$bundle.d.ts" "${bundle}_bg.wasm.d.ts"; do
        printf 'fresh prebuilt %s\n' "$artifact" > "$FRESH_REPO/web/labs/$lab/pkg/$artifact"
    done
done
if (cd "$FRESH_REPO" && SHIM_PUBLISHED="$TMP/fresh-published" SHIM_GIT_INDEX="$TMP/fresh-index" EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/fresh-complete.log" 2>&1; then
    ok "fresh prebuilt mode assembled with all three lab packages"
else
    bad "fresh prebuilt mode failed with complete lab packages"
    tail -40 "$TMP/fresh-complete.log" >&2
fi

echo "== ordinary build assembles all live games and the Julibrot lab =="
: > "$SHIM_LOG"
rm -f "$SHIM_GIT_INDEX"
ARCHIVE="$TMP/ember-pages.tar.gz"
if (cd "$REPO" && SOURCE_DATE_EPOCH=1700000000 EMBER_PAGES_ARCHIVE="$ARCHIVE" bash deploy/deploy-pages.sh) > "$TMP/build.log" 2>&1; then
    ok "the shimmed build-and-archive run succeeded"
else
    bad "the shimmed build-and-archive run failed"
    tail -40 "$TMP/build.log" >&2
fi
mkdir -p "$SHIM_PUBLISHED"
tar -xzf "$ARCHIVE" -C "$SHIM_PUBLISHED"
while IFS='|' read -r unit baseline wasm bytes before after graphics companion; do
    [ -n "$unit" ] || continue
    if { [[ "$unit" != *.html ]] && cmp -s "$REPO/web/$unit" "$SHIM_PUBLISHED/$unit"; } \
        || { [[ "$unit" == *.html ]] && care_html_source_equal "$unit"; }; then
        ok "$unit differs from its declared source only by the graphics notice"
    else
        bad "$unit was not overlaid from tracked source"
    fi
done < "$REPO/deploy/cared-pages.txt"
for companion in games/end-game/v4/index.html games/end-game/v10/index.html games/end-game/v11/index.html games/league/v2/index.html games/league/v3/index.html; do
    if care_html_source_equal "$companion"; then
        ok "$companion differs from its declared source only by the graphics notice"
    else
        bad "$companion was not overlaid from tracked source"
    fi
done
if [ "$(tail -c 1 "$SHIM_PUBLISHED/games/arena/v3/index.html" | od -An -tu1 | tr -d ' ')" != 10 ]; then
    ok "Arena v3 care preserves the archived page's missing final newline"
else
    bad "Arena v3 care added a final newline"
fi
for spec in '4 17' '10 18' '11 19'; do
    set -- $spec
    slot="$1"
    bytes="$2"
    contains "$(cat "$SHIM_PUBLISHED/games/end-game/v$slot/main.js")" "emberWasm(new URL('./pkg/end_game_bg.wasm', import.meta.url), $bytes, 'boot-detail')" "End Game v$slot serves its declared counted initializer"
    if care_html_source_equal "games/end-game/v$slot/index.html"; then
        ok "End Game v$slot adds only the notice to its archived HTML"
    else
        bad "End Game v$slot changed archived HTML"
    fi
done
cp "$REPO/deploy/cared-pages.txt" "$TMP/graphics-list.saved"
sed -i '/^games\/pong\/v1\/index.html|/s/|D$/|C/' "$REPO/deploy/cared-pages.txt"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 EMBER_PAGES_ARCHIVE="$TMP/candidate.tar.gz" bash deploy/deploy-pages.sh) > "$TMP/candidate-publish.log" 2>&1; then
    bad "a candidate entered a release archive"
else
    ok "publication refuses a candidate before assembly"
fi
contains "$(cat "$TMP/candidate-publish.log")" "candidate care requires a staging directory" "candidate publication names its refusal"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 EMBER_RETAINED_STAGE_DIR="$TMP/candidate-tree" bash deploy/deploy-pages.sh) > "$TMP/candidate-stage.log" 2>&1; then
    ok "the candidate assembles only in its staging destination"
else
    bad "candidate staging failed"
    tail -40 "$TMP/candidate-stage.log" >&2
fi
"$PY" - "$TMP/candidate-tree/games/pong/v1/index.html" "$REPO/target/web-generated/js/retained-webgl2.js" <<'PY'
from pathlib import Path
import sys

page, bootstrap = map(Path, sys.argv[1:])
markup = page.read_bytes()
inline = b'<script>\n' + bootstrap.read_bytes() + b'</script>'
assert markup.count(inline) == 1, 'candidate bootstrap differs from emitted bytes'
assert markup.index(b'<meta charset="utf-8">') < markup.index(inline) < markup.index(b'<script type="module">')
assert markup.index(inline) < markup.index(b"import init from './pkg/pong.js';")
assert b'The original game bundle has been checked on WebGL2 through play and one transition named in the linked record.' in markup
assert b'/blob/deadbee/docs/retained-webgl2-admissions.md#pong-v1' in markup
assert b'Uses the original game bundle on WebGL2.' in markup
PY
ok "the static-import candidate has exact inline bytes after charset and before its entry"
cp "$TMP/graphics-list.saved" "$REPO/deploy/cared-pages.txt"
ADMISSION_COMMIT=0000000000000000000000000000000000000000
BOOTSTRAP_DIGEST="$(sha256sum "$REPO/target/web-generated/js/retained-webgl2.js" | cut -d' ' -f1)"
sed -i "/^games\\/arena\\/v3\\/index.html|/s/|D$/|A@$ADMISSION_COMMIT@$BOOTSTRAP_DIGEST/" "$REPO/deploy/cared-pages.txt"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/admission-missing.log" 2>&1; then
    bad "an admission without a linked record was accepted"
else
    ok "the proof refuses an admission without a linked record"
fi
contains "$(cat "$TMP/admission-missing.log")" "admission record is absent" "the missing admission record names its refusal"
cp "$TMP/graphics-list.saved" "$REPO/deploy/cared-pages.txt"
cp "$REPO/web/games/end-game/v4/main.js" "$TMP/cared-main.saved"
cp "$REPO/deploy/cared-pages.txt" "$TMP/cared-list.saved"
printf 'extra edit\n' >> "$REPO/web/games/end-game/v4/main.js"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/care-extra.log" 2>&1; then bad "an extra cared edit was accepted"; else ok "an extra cared edit was refused"; fi
contains "$(cat "$TMP/care-extra.log")" "extra edit" "the extra edit reaches the form proof"
cp "$TMP/cared-main.saved" "$REPO/web/games/end-game/v4/main.js"
sed -i "s/), 17, 'boot-detail'/), 18, 'boot-detail'/" "$REPO/web/games/end-game/v4/main.js"
sed -i 's/|17|/|18|/' "$REPO/deploy/cared-pages.txt"
sed -i "s/), 17, 'boot-detail'/), 18, 'boot-detail'/" "$REPO/deploy/cared-pages.txt"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/care-size.log" 2>&1; then bad "a wrong cared size was accepted"; else ok "a wrong cared size was refused"; fi
contains "$(cat "$TMP/care-size.log")" "selected wasm has wrong decoded size" "the agreed wrong size reaches the selected-wasm proof"
cp "$TMP/cared-main.saved" "$REPO/web/games/end-game/v4/main.js"
cp "$TMP/cared-list.saved" "$REPO/deploy/cared-pages.txt"
sed -i 's@./pkg/end_game_bg.wasm@./pkg/wrong_bg.wasm@' "$REPO/web/games/end-game/v4/main.js"
sed -i '/^games\/end-game\/v4\//s@end_game_bg.wasm@wrong_bg.wasm@g' "$REPO/deploy/cared-pages.txt"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/care-bundle.log" 2>&1; then bad "a wrong cared bundle was accepted"; else ok "a wrong cared bundle was refused"; fi
contains "$(cat "$TMP/care-bundle.log")" "unsupported default initializer form" "the agreed wrong bundle reaches the default-form proof"
cp "$TMP/cared-main.saved" "$REPO/web/games/end-game/v4/main.js"
cp "$TMP/cared-list.saved" "$REPO/deploy/cared-pages.txt"
sed -i '/^games\/end-game\/v4\//s@games/end-game/v4/pkg/end_game_bg.wasm@games/end-game/v10/pkg/end_game_bg.wasm@' "$REPO/deploy/cared-pages.txt"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/care-other-slot.log" 2>&1; then bad "another slot's wasm was accepted"; else ok "another slot's wasm was refused"; fi
contains "$(cat "$TMP/care-other-slot.log")" "selected wasm is outside its own slot" "another slot's wasm reaches the path proof"
cp "$TMP/cared-list.saved" "$REPO/deploy/cared-pages.txt"
sed -i '/^games\/end-game\/v4\//s@games/end-game/v4/main.js@games/end-game/v4/../v10/main.js@' "$REPO/deploy/cared-pages.txt"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/care-traversal.log" 2>&1; then bad "a traversing cared path was accepted"; else ok "a traversing cared path was refused"; fi
contains "$(cat "$TMP/care-traversal.log")" "invalid cared unit path" "the path traversal stops before its overlay"
cp "$TMP/cared-list.saved" "$REPO/deploy/cared-pages.txt"
sed "1s@games/end-game/v4/main.js@$END_GAME_LIVE/main.js@" "$TMP/cared-list.saved" > "$REPO/deploy/cared-pages.txt"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/care-live-assembly.log" 2>&1; then bad "a live cared unit was accepted by assembly"; else ok "assembly refused a live cared unit"; fi
contains "$(cat "$TMP/care-live-assembly.log")" "deploy-pages: cared unit is live" "the shell live-slot guard names its failure before the Python proof"
cp "$TMP/cared-list.saved" "$REPO/deploy/cared-pages.txt"
sed -i '/^games\/end-game\/v4\//s@boot-detail@other-detail@' "$REPO/deploy/cared-pages.txt"
sed -i 's@boot-detail@other-detail@' "$REPO/web/games/end-game/v4/main.js"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/care-id.log" 2>&1; then bad "a changed helper id was accepted"; else ok "a changed helper id was refused"; fi
contains "$(cat "$TMP/care-id.log")" "unsupported default initializer edit" "the changed id reaches the default-form proof"
cp "$TMP/cared-main.saved" "$REPO/web/games/end-game/v4/main.js"
cp "$TMP/cared-list.saved" "$REPO/deploy/cared-pages.txt"
cp "$SEED/games/end-game/v4/main.js" "$TMP/cared-seed-main.saved"
printf 'seed changed\n' >> "$SEED/games/end-game/v4/main.js"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/care-blob.log" 2>&1; then bad "a changed archived blob was accepted"; else ok "a changed archived blob was refused"; fi
contains "$(cat "$TMP/care-blob.log")" "archive baseline blob differs" "the changed archive unit reaches the blob pin"
cp "$TMP/cared-seed-main.saved" "$SEED/games/end-game/v4/main.js"
if (cd "$REPO" && SHIM_MUTATE_CARED_SIBLING=1 EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/care-sibling.log" 2>&1; then bad "a changed retained sibling was accepted"; else ok "a changed retained sibling was refused"; fi
contains "$(cat "$TMP/care-sibling.log")" "changed another retained file" "the changed sibling reaches the archived-tree proof"
rm -f "$REPO/target/web-generated/js/wasm-progress.js"
if (cd "$REPO" && SHIM_NPX_OMIT_WASM_PROGRESS=1 EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/care-helper.log" 2>&1; then bad "a missing helper was accepted"; else ok "a missing helper was refused"; fi
contains "$(cat "$TMP/care-helper.log")" "TypeScript did not emit target/web-generated/js/wasm-progress.js" "a missing emitted helper is named before assembly"
# Exercise the proof's own placement guard separately from the earlier emitter check.
python3 - "$REPO/deploy/deploy-pages.sh" "$TMP/care-proof.py" <<'PY'
from pathlib import Path
import sys

source = Path(sys.argv[1]).read_text()
start = source.index("# Check archived objects")
start = source.index("<<'PY'\n", start) + len("<<'PY'\n")
end = source.index("\nPY\n", start)
Path(sys.argv[2]).write_text(source[start:end] + "\n")
PY
printf 'wasm-progress.js\ngames/end-game/v4/index.html\ngames/end-game/v10/index.html\ngames/end-game/v11/index.html\ngames/league/v1/index.html\ngames/league/v2/index.html\ngames/league/v3/index.html\n' > "$TMP/care-placed.txt"
run_care_proof() {
    (cd "$REPO" && python3 "$TMP/care-proof.py" "$SHIM_PUBLISHED" "$1" "$2" FETCH_HEAD games/arena/v31 games/fire/v3 games/kings/v2 games/league/v4 games/what-is-this/v2 games/end-game/v12 target/web-generated/js/retained-webgl2.js deadbee)
}
sed '/^games\/pong\/v1\/index.html|/s/|D$/|C/' "$TMP/cared-list.saved" > "$TMP/candidate-list.txt"
candidate_page="$TMP/candidate-tree/games/pong/v1/index.html"
if (cd "$REPO" && "$PY" "$TMP/care-proof.py" "$TMP/candidate-tree" "$TMP/candidate-list.txt" "$TMP/care-placed.txt" FETCH_HEAD games/arena/v31 games/fire/v3 games/kings/v2 games/league/v4 games/what-is-this/v2 games/end-game/v12 target/web-generated/js/retained-webgl2.js deadbee) > "$TMP/candidate-proof.log" 2>&1; then
    ok "the staged candidate passes the exact care proof"
else
    bad "the staged candidate failed its exact care proof"
    tail -20 "$TMP/candidate-proof.log" >&2
fi
sed "/^games\\/pong\\/v1\\/index.html|/s/|C$/|A@$ADMISSION_COMMIT@$BOOTSTRAP_DIGEST/" "$TMP/candidate-list.txt" > "$TMP/admitted-list.txt"
printf '## Pong v1\n\nBrowser evidence fixture.\n' > "$TMP/admission-record.md"
export SHIM_ADMISSION_RECORD="$TMP/admission-record.md"
sed -i "s@/blob/deadbee/docs/retained-webgl2-admissions.md#pong-v1@/blob/$ADMISSION_COMMIT/docs/retained-webgl2-admissions.md#pong-v1@" "$candidate_page"
if (cd "$REPO" && "$PY" "$TMP/care-proof.py" "$TMP/candidate-tree" "$TMP/admitted-list.txt" "$TMP/care-placed.txt" FETCH_HEAD games/arena/v31 games/fire/v3 games/kings/v2 games/league/v4 games/what-is-this/v2 games/end-game/v12 target/web-generated/js/retained-webgl2.js deadbee) > "$TMP/admission-present.log" 2>&1; then
    ok "an admitted page with its record, ancestor and pinned bootstrap passes"
else
    bad "an admitted page with its record, ancestor and pinned bootstrap failed"
    tail -20 "$TMP/admission-present.log" >&2
fi
export SHIM_ADMISSION_NOT_ANCESTOR=1
if (cd "$REPO" && "$PY" "$TMP/care-proof.py" "$TMP/candidate-tree" "$TMP/admitted-list.txt" "$TMP/care-placed.txt" FETCH_HEAD games/arena/v31 games/fire/v3 games/kings/v2 games/league/v4 games/what-is-this/v2 games/end-game/v12 target/web-generated/js/retained-webgl2.js deadbee) > "$TMP/admission-nonancestor.log" 2>&1; then
    bad "a non-ancestor admission was accepted"
else
    ok "a non-ancestor admission was refused"
fi
contains "$(cat "$TMP/admission-nonancestor.log")" "admission commit is not an ancestor" "the non-ancestor refusal names its cause"
unset SHIM_ADMISSION_NOT_ANCESTOR SHIM_ADMISSION_RECORD
sed -i "s@/blob/$ADMISSION_COMMIT/docs/retained-webgl2-admissions.md#pong-v1@/blob/deadbee/docs/retained-webgl2-admissions.md#pong-v1@" "$candidate_page"
cp "$candidate_page" "$TMP/candidate-page.saved"
for defect in bytes position; do
    "$PY" - "$candidate_page" "$defect" <<'PY'
from pathlib import Path
import sys

path = Path(sys.argv[1])
markup = path.read_bytes()
inline = b'<script>\n/* inline retained WebGL2 fixture */\n</script>'
assert markup.count(inline) == 1
if sys.argv[2] == 'bytes':
    markup = markup.replace(b'retained WebGL2 fixture', b'retained GL fixture', 1)
else:
    markup = markup.replace(b'<meta charset="utf-8">\n' + inline, inline + b'\n<meta charset="utf-8">', 1)
path.write_bytes(markup)
PY
    if (cd "$REPO" && "$PY" "$TMP/care-proof.py" "$TMP/candidate-tree" "$TMP/candidate-list.txt" "$TMP/care-placed.txt" FETCH_HEAD games/arena/v31 games/fire/v3 games/kings/v2 games/league/v4 games/what-is-this/v2 games/end-game/v12 target/web-generated/js/retained-webgl2.js deadbee) > "$TMP/candidate-$defect.log" 2>&1; then
        bad "the proof accepted changed candidate inline $defect"
    else
        ok "the proof refuses changed candidate inline $defect"
    fi
    cp "$TMP/candidate-page.saved" "$candidate_page"
done
for defect in note-hidden note-separator note-crlf duplicate-href inline-separator inline-crlf; do
    "$PY" - "$candidate_page" "$defect" <<'PY'
from pathlib import Path
import sys

path = Path(sys.argv[1])
markup = path.read_bytes()
defect = sys.argv[2]
if defect == 'note-hidden':
    old, new = b'<aside id="retained-graphics-notice"', b'<aside hidden id="retained-graphics-notice"'
elif defect == 'note-separator':
    old, new = b'\n<aside id="retained-graphics-notice"', b'X<aside id="retained-graphics-notice"'
elif defect == 'note-crlf':
    old, new = b'\n<aside id="retained-graphics-notice"', b'\r\n<aside id="retained-graphics-notice"'
elif defect == 'duplicate-href':
    old, new = b'<a href="https://github.com/', b'<a href="https://elsewhere" href="https://github.com/'
elif defect == 'inline-crlf':
    old, new = b'<meta charset="utf-8">\n<script>', b'<meta charset="utf-8">\r\n<script>'
else:
    old, new = b'<meta charset="utf-8">\n<script>', b'<meta charset="utf-8">X<script>'
assert markup.count(old) == 1, defect
path.write_bytes(markup.replace(old, new, 1))
PY
    if (cd "$REPO" && "$PY" "$TMP/care-proof.py" "$TMP/candidate-tree" "$TMP/candidate-list.txt" "$TMP/care-placed.txt" FETCH_HEAD games/arena/v31 games/fire/v3 games/kings/v2 games/league/v4 games/what-is-this/v2 games/end-game/v12 target/web-generated/js/retained-webgl2.js deadbee) > "$TMP/candidate-$defect.log" 2>&1; then
        bad "the proof accepted changed candidate $defect"
    else
        ok "the proof refuses changed candidate $defect"
    fi
    cp "$TMP/candidate-page.saved" "$candidate_page"
done
mv "$SHIM_PUBLISHED/wasm-progress.js" "$TMP/care-helper.saved"
if run_care_proof deploy/cared-pages.txt "$TMP/care-placed.txt" > "$TMP/care-proof-helper.log" 2>&1; then bad "the proof accepted a missing placed helper"; else ok "the proof refused a missing placed helper"; fi
contains "$(cat "$TMP/care-proof-helper.log")" "cared pages have no placed wasm-progress.js" "the proof's own missing-helper guard names its failure"
mv "$TMP/care-helper.saved" "$SHIM_PUBLISHED/wasm-progress.js"
: > "$TMP/care-unplaced.txt"
if run_care_proof deploy/cared-pages.txt "$TMP/care-unplaced.txt" > "$TMP/care-proof-unplaced.log" 2>&1; then bad "the proof accepted an unlisted helper"; else ok "the proof refused an unlisted helper"; fi
contains "$(cat "$TMP/care-proof-unplaced.log")" "cared pages have no placed wasm-progress.js" "the placed-manifest guard names its failure"
cp "$TMP/cared-list.saved" "$TMP/care-direct.txt"
head -1 "$TMP/cared-list.saved" >> "$TMP/care-direct.txt"
if run_care_proof "$TMP/care-direct.txt" "$TMP/care-placed.txt" > "$TMP/care-proof-duplicate.log" 2>&1; then bad "the proof accepted a repeated unit"; else ok "the proof refused a repeated unit"; fi
contains "$(cat "$TMP/care-proof-duplicate.log")" "invalid or repeated cared unit path" "the repeated-unit guard names its failure"
sed '1s@games/end-game/v4/main.js@games/end-game/v4/../v10/main.js@' "$TMP/cared-list.saved" > "$TMP/care-direct.txt"
if run_care_proof "$TMP/care-direct.txt" "$TMP/care-placed.txt" > "$TMP/care-proof-traversal.log" 2>&1; then bad "the proof accepted a traversing path"; else ok "the proof refused a traversing path"; fi
contains "$(cat "$TMP/care-proof-traversal.log")" "invalid or repeated cared unit path" "the proof's own traversal guard names its failure"
sed '1s@games/end-game/v4/main.js@games/end-game/v12/main.js@' "$TMP/cared-list.saved" > "$TMP/care-direct.txt"
if run_care_proof "$TMP/care-direct.txt" "$TMP/care-placed.txt" > "$TMP/care-proof-live.log" 2>&1; then bad "the proof accepted a live unit"; else ok "the proof refused a live unit"; fi
contains "$(cat "$TMP/care-proof-live.log")" "cared unit is live" "the live-slot guard names its failure"
sed '1s/|17|/|0|/' "$TMP/cared-list.saved" > "$TMP/care-direct.txt"
if run_care_proof "$TMP/care-direct.txt" "$TMP/care-placed.txt" > "$TMP/care-proof-zero.log" 2>&1; then bad "the proof accepted a zero selected size"; else ok "the proof refused a zero selected size"; fi
contains "$(cat "$TMP/care-proof-zero.log")" "selected size is not a positive decimal integer" "the positive-size guard names its failure"
"$PY" - "$REPO/deploy/cared-pages.txt" "$TMP/care-direct.txt" <<'PY'
import pathlib, sys
source, dest = map(pathlib.Path, sys.argv[1:])
lines = source.read_text().splitlines()
fields = lines[0].split('|')
fields[3] = str(2**53)
lines[0] = '|'.join(fields)
dest.write_text('\n'.join(lines) + '\n')
PY
if run_care_proof "$TMP/care-direct.txt" "$TMP/care-placed.txt" > "$TMP/care-unsafe-size.log" 2>&1; then bad "an unsafe selected size was accepted"; else ok "an unsafe selected size was refused"; fi
contains "$(cat "$TMP/care-unsafe-size.log")" "selected size is not a positive decimal integer" "the safe-integer size bound names its failure"
"$PY" - "$REPO/deploy/cared-pages.txt" "$TMP/care-direct.txt" <<'PY'
import pathlib, sys
source, dest = map(pathlib.Path, sys.argv[1:])
lines = source.read_text().splitlines()
fields = lines[0].split('|')
fields[2] = 'games/end-game/v4/pkg/end_game.wasm'
lines[0] = '|'.join(fields)
dest.write_text('\n'.join(lines) + '\n')
PY
if run_care_proof "$TMP/care-direct.txt" "$TMP/care-placed.txt" > "$TMP/care-bundle-name.log" 2>&1; then bad "an unsupported bundle name was accepted"; else ok "an unsupported bundle name was refused"; fi
contains "$(cat "$TMP/care-bundle-name.log")" "selected wasm has unsupported bundle name" "the unsupported-bundle diagnostic names its failure"
"$PY" - "$REPO/deploy/cared-pages.txt" "$TMP/care-direct.txt" <<'PY'
import pathlib, sys
source, dest = map(pathlib.Path, sys.argv[1:])
lines = source.read_text().splitlines()
for index, line in enumerate(lines):
    fields = line.split('|')
    if fields[0] == 'games/arena/v0/index.html':
        fields[4] = 'init()'
        lines[index] = '|'.join(fields)
        break
dest.write_text('\n'.join(lines) + '\n')
PY
if run_care_proof "$TMP/care-direct.txt" "$TMP/care-placed.txt" > "$TMP/care-static-form.log" 2>&1; then bad "an unsupported static initializer was accepted"; else ok "an unsupported static initializer was refused"; fi
contains "$(cat "$TMP/care-static-form.log")" "unsupported static initializer form" "the static-form diagnostic names its failure"
cp "$SEED/games/end-game/v4/main.js" "$TMP/care-first-line.before"
: > "$SEED/games/end-game/v4/main.js"
"$PY" - "$REPO/deploy/cared-pages.txt" "$TMP/care-direct.txt" <<'PY'
import hashlib, pathlib, sys
source, dest = map(pathlib.Path, sys.argv[1:])
lines = source.read_text().splitlines()
fields = lines[0].split('|')
fields[1] = hashlib.sha1(b'blob 0\0').hexdigest()
lines[0] = '|'.join(fields)
dest.write_text('\n'.join(lines) + '\n')
PY
if run_care_proof "$TMP/care-direct.txt" "$TMP/care-placed.txt" > "$TMP/care-first-line.log" 2>&1; then bad "a missing first module line was accepted"; else ok "a missing first module line was refused"; fi
contains "$(cat "$TMP/care-first-line.log")" "has no first module line" "the missing-first-line diagnostic names its failure"
cp "$TMP/care-first-line.before" "$SEED/games/end-game/v4/main.js"
mv "$SHIM_PUBLISHED/games/end-game/v4/pkg/end_game_bg.wasm" "$TMP/care-selected-wasm.saved"
if run_care_proof deploy/cared-pages.txt "$TMP/care-placed.txt" > "$TMP/care-proof-missing-wasm.log" 2>&1; then bad "the proof accepted a missing selected wasm"; else ok "the proof refused a missing selected wasm"; fi
contains "$(cat "$TMP/care-proof-missing-wasm.log")" "selected wasm is missing" "the missing selected wasm is diagnosed distinctly"
mv "$TMP/care-selected-wasm.saved" "$SHIM_PUBLISHED/games/end-game/v4/pkg/end_game_bg.wasm"
printf 'extra retained file\n' > "$SHIM_PUBLISHED/games/end-game/v4/extra.js"
if run_care_proof deploy/cared-pages.txt "$TMP/care-placed.txt" > "$TMP/care-proof-path-set.log" 2>&1; then bad "the proof accepted an extra retained sibling"; else ok "the proof refused an extra retained sibling"; fi
contains "$(cat "$TMP/care-proof-path-set.log")" "changed another retained file: path set differs" "the archived path-set guard names its failure"
rm "$SHIM_PUBLISHED/games/end-game/v4/extra.js"
cp "$SEED/games/end-game/v4/main.js" "$TMP/care-seed-original.txt"
sed -i 's/await api.default();/\/\/ await api.default();/' "$SEED/games/end-game/v4/main.js"
python3 - "$SEED/games/end-game/v4/main.js" "$TMP/cared-list.saved" "$TMP/care-direct.txt" <<'PY'
import hashlib, pathlib, sys
source = pathlib.Path(sys.argv[1]).read_bytes()
blob = hashlib.sha1(b"blob " + str(len(source)).encode() + b"\0" + source).hexdigest()
lines = pathlib.Path(sys.argv[2]).read_text().splitlines()
fields = lines[0].split("|")
fields[1] = blob
lines[0] = "|".join(fields)
pathlib.Path(sys.argv[3]).write_text("\n".join(lines) + "\n")
PY
if run_care_proof "$TMP/care-direct.txt" "$TMP/care-placed.txt" > "$TMP/care-proof-original.log" 2>&1; then bad "the proof accepted a commented archive initializer"; else ok "the proof refused a commented archive initializer"; fi
contains "$(cat "$TMP/care-proof-original.log")" "archive initializer form differs" "the original-initializer guard names its failure"
cp "$TMP/care-seed-original.txt" "$SEED/games/end-game/v4/main.js"
# Mutate an agreed page and declaration together, then remove only the guard
# under test from a scratch copy of the real proof. Each normal refusal must
# become an acceptance when its guard is absent.
probe_care_rule() {
    local name="$1" mode="$2" unit="$3" old="$4" new="$5" rule="$6" diagnostic="$7"
    local served="$SHIM_PUBLISHED/$unit" archive="$SEED/$unit"
    if [ "$mode" = markup-wait ]; then
        served="$SHIM_PUBLISHED/${unit%/*}/index.html"
        archive="$SEED/${unit%/*}/index.html"
    fi
    cp "$served" "$TMP/care-served.before"
    if [ "$mode" != art ]; then cp "$archive" "$TMP/care-archive.before"; fi
    cp "$REPO/deploy/cared-pages.txt" "$TMP/care-list.before"
    "$PY" - "$mode" "$unit" "$old" "$new" "$SEED" "$SHIM_PUBLISHED" "$TMP/care-list.before" "$TMP/care-direct.txt" <<'PY'
import hashlib, pathlib, sys

mode, unit, old, new = sys.argv[1:5]
seed, served, source_list, changed_list = map(pathlib.Path, sys.argv[5:9])
target = f"{unit.rsplit('/', 1)[0]}/index.html" if mode == "markup-wait" else unit
actual = served / target
if mode == "art":
    actual.write_bytes(actual.read_bytes() + b"wrong art\n")
else:
    archive = seed / target
    if mode == "inline":
        addition = b'<script type="module">\nconst extra = true;\n</script>\n'
        archive.write_bytes(archive.read_bytes() + addition)
        actual.write_bytes(actual.read_bytes() + addition)
    elif mode in ("glue", "shape", "wait", "markup-wait", "menu-live"):
        for path in (archive, actual):
            data = path.read_bytes()
            assert data.count(old.encode()) == (2 if mode == "shape" else 1)
            path.write_bytes(data.replace(old.encode(), new.encode()))
    elif mode == "glue-extra":
        for path in (archive, actual):
            data = path.read_bytes()
            assert data.count(old.encode()) == 1
            path.write_bytes(data.replace(old.encode(), old.encode() + b"\n" + new.encode()))
    elif mode == "bundle":
        pass
    else:
        data = actual.read_bytes()
        assert data.count(old.encode()) == 1
        actual.write_bytes(data.replace(old.encode(), new.encode()))
    lines = source_list.read_text().splitlines()
    for index, line in enumerate(lines):
        fields = line.split("|")
        if fields[0] != unit:
            continue
        if mode == "edit":
            assert fields[5].count(old) == 1
            fields[5] = fields[5].replace(old, new)
        elif mode == "shape":
            assert fields[4].count(old) == fields[5].count(old) == 1
            fields[4] = fields[4].replace(old, new)
            fields[5] = fields[5].replace(old, new)
            data = archive.read_bytes()
            fields[1] = hashlib.sha1(b"blob " + str(len(data)).encode() + b"\0" + data).hexdigest()
        elif mode == "bundle":
            assert fields[2].count(old) == 1
            fields[2] = fields[2].replace(old, new)
        elif mode == "markup-wait":
            pass
        else:
            data = archive.read_bytes()
            fields[1] = hashlib.sha1(b"blob " + str(len(data)).encode() + b"\0" + data).hexdigest()
        lines[index] = "|".join(fields)
        break
    else:
        raise AssertionError(unit)
    changed_list.write_text("\n".join(lines) + "\n")
if mode == "art":
    changed_list.write_bytes(source_list.read_bytes())
PY
    if run_care_proof "$TMP/care-direct.txt" "$TMP/care-placed.txt" > "$TMP/care-$name.log" 2>&1; then
        bad "$name was accepted by the intact proof"
    else
        ok "$name was refused by the intact proof"
    fi
    contains "$(cat "$TMP/care-$name.log")" "$diagnostic" "$name names its own proof failure"
    "$PY" - "$TMP/care-proof.py" "$TMP/care-removed.py" "$rule" <<'PY'
import pathlib, sys
source, dest = map(pathlib.Path, sys.argv[1:3])
rule = sys.argv[3]
guards = {
    "edit": "if after != wanted:",
    "glue": "if glue not in original or glue_imports != [glue_stem.encode()]:",
    "static-glue": "if glue not in original or glue_imports != [glue_stem.encode()]:",
    "inline": "if original.count(marker) != 1:",
    "art": 'if actual[path].is_symlink() or actual[path].read_bytes() != (pathlib.Path("web") / path).read_bytes():',
    "shape": 'if (call is None or unit.endswith(".js")\n                or (call.group(1), call.group(3), call.group(4))\n                not in (("await init", "v", ";"), ("let ready = init", "V", ""))):',
    "bundle": 'if call.group(2) != stem:',
    "glue-extra": 'if glue not in original or glue_imports != [glue_stem.encode()]:',
    "wait": 'if wait_ids.ids.count(wait_id) != 1:',
    "reservation-place": 'if reserved and wait_ids.reservation_places != [True]:',
}
guard = guards[rule]
text = source.read_text()
assert guard in text
dest.write_text(text.replace(guard, "if False:"))
PY
    if (cd "$REPO" && "$PY" "$TMP/care-removed.py" "$SHIM_PUBLISHED" "$TMP/care-direct.txt" "$TMP/care-placed.txt" FETCH_HEAD games/arena/v31 games/fire/v3 games/kings/v2 games/league/v4 games/what-is-this/v2 games/end-game/v12 target/web-generated/js/retained-webgl2.js deadbee) > "$TMP/care-$name-removed.log" 2>&1; then
        ok "$name goes red when its rule is removed"
    else
        bad "$name still fails after its rule was removed"
        tail -10 "$TMP/care-$name-removed.log" >&2
    fi
    cp "$TMP/care-served.before" "$served"
    if [ "$mode" != art ]; then cp "$TMP/care-archive.before" "$archive"; fi
}
probe_care_rule path-edit edit games/arena/v3/index.html "'download-progress'" "'boot-detail'" edit "unsupported path initializer edit"
probe_care_rule static-edit edit games/pong/v1/index.html "'loading'" "'boot-detail'" edit "unsupported static initializer edit"
probe_care_rule league-edit edit games/league/v1/index.html "'download-progress'" "'boot-detail'" edit "unsupported default initializer edit"
probe_care_rule path-glue glue games/arena/v3/index.html ./pkg/pong.js ./pkg/foreign.js glue "path initializer glue differs"
probe_care_rule static-glue glue games/pong/v1/index.html ./pkg/pong.js ./pkg/foreign.js static-glue "static initializer glue differs"
probe_care_rule default-glue glue games/end-game/v4/main.js ./pkg/end_game.js ./pkg/foreign.js glue "default initializer glue differs"
probe_care_rule inline-module inline games/pong/v1/index.html ignored ignored inline "requires one inline module script"
probe_care_rule league-art art games/league/v2/art/arena.webp ignored ignored art "changed tracked art overlay"
probe_care_rule path-shape shape games/arena/v3/index.html '${V}' '${v}' shape "unsupported path initializer form"
probe_care_rule fire-bundle bundle games/fire/v1/index.html fire_bg.wasm pong_bg.wasm bundle "selected wasm differs from path initializer bundle"
probe_care_rule default-glue-bundle glue-extra games/league/v1/index.html "m = await import('./pkg/league.js')" "m = await import('./pkg/foreign.js')" glue-extra "default initializer glue differs"
probe_care_rule path-glue-bundle glue-extra games/arena/v3/index.html 'await import(`./pkg/pong.js?v=${V}`)' 'await import(`./pkg/foreign.js?v=${V}`)' glue-extra "path initializer glue differs"
probe_care_rule static-glue-bundle glue-extra games/pong/v1/index.html "import init from './pkg/pong.js';" "import init from './pkg/foreign.js';" glue-extra "static initializer glue differs"
probe_care_rule default-wait markup-wait games/end-game/v4/main.js 'id="boot-detail"' 'id="other"' wait "wait id is absent from page markup"
probe_care_rule path-wait wait games/arena/v0/index.html 'id="loading"' 'id="other"' wait "wait id is absent from page markup"
probe_care_rule static-wait wait games/pong/v1/index.html 'id="loading"' 'id="other"' wait "wait id is absent from page markup"
probe_care_rule reservation-live menu-live games/arena/v3/index.html '<div id="menu">' '<div id="menu" role="status">' reservation-place "reservation is outside the visible menu or inside a live region"
probe_reservation() {
    local name="$1" unit="$2" mode="$3" diagnostic="$4"
    local served="$SHIM_PUBLISHED/$unit"
    cp "$served" "$TMP/reservation-before"
    "$PY" - "$served" "$mode" <<'PY'
import pathlib, sys
path = pathlib.Path(sys.argv[1])
mode = sys.argv[2]
source = path.read_bytes()
line = next(line for line in source.splitlines(keepends=True) if b'id="download-progress"' in line)
if mode == 'missing':
    changed = source.replace(line, b'', 1)
elif mode == 'wrong':
    changed = source.replace(b'id="download-progress"', b'id="wrong-progress"', 1)
elif mode == 'duplicate':
    changed = source.replace(line, line + line, 1)
elif mode == 'misplaced':
    anchor = b'lobby-rows' if b'games/arena/' in str(path).encode() else b'engine-note'
    anchor_line = next(item for item in source.splitlines(keepends=True) if b'id="' + anchor + b'"' in item)
    changed = source.replace(line, b'', 1).replace(anchor_line, line + anchor_line, 1)
elif mode == 'extra':
    changed = source + b'unrelated edit\n'
else:
    raise AssertionError(mode)
path.write_bytes(changed)
PY
    if run_care_proof deploy/cared-pages.txt "$TMP/care-placed.txt" > "$TMP/reservation-$name.log" 2>&1; then
        bad "$name was accepted by the proof"
    else
        ok "$name was refused by the proof"
    fi
    contains "$(cat "$TMP/reservation-$name.log")" "$diagnostic" "$name names its own refusal"
    "$PY" - "$TMP/care-proof.py" "$TMP/care-removed.py" "$unit" "$mode" <<'PY'
import pathlib, sys
source, dest = map(pathlib.Path, sys.argv[1:3])
guard = ('if checked_companion != companion_markup:' if sys.argv[4] == 'extra'
         else 'check_reservation(companion, checked_companion, companion_markup)' if sys.argv[3].startswith('games/league/v')
         else 'check_reservation(unit, checked_unit, expected)')
text = source.read_text()
assert text.count(guard) == 1
dest.write_text(text.replace(guard, 'if False:' if sys.argv[4] == 'extra' else 'pass', 1))
PY
    if (cd "$REPO" && "$PY" "$TMP/care-removed.py" "$SHIM_PUBLISHED" deploy/cared-pages.txt "$TMP/care-placed.txt" FETCH_HEAD games/arena/v31 games/fire/v3 games/kings/v2 games/league/v4 games/what-is-this/v2 games/end-game/v12 target/web-generated/js/retained-webgl2.js deadbee) > "$TMP/reservation-$name-removed.log" 2>&1; then
        ok "$name goes red when its reservation check is removed"
    elif grep -Fq "$diagnostic" "$TMP/reservation-$name-removed.log"; then
        bad "$name still has its diagnostic without the reservation check"
    else
        ok "$name goes red when its reservation check is removed"
    fi
    cp "$TMP/reservation-before" "$served"
}
probe_reservation reservation-missing games/arena/v3/index.html missing "reservation is missing"
probe_reservation reservation-wrong games/arena/v3/index.html wrong "reservation ID or markup differs"
probe_reservation reservation-misplaced games/arena/v3/index.html misplaced "reservation is misplaced"
probe_reservation reservation-duplicate games/arena/v3/index.html duplicate "reservation is duplicated"
probe_reservation companion-missing games/league/v2/index.html missing "reservation is missing"
probe_reservation companion-misplaced games/league/v3/index.html misplaced "reservation is misplaced"
probe_reservation companion-extra games/league/v2/index.html extra "companion care differs"
cp "$TMP/care-placed.txt" "$TMP/care-placed-before"
sed -i '/games\/league\/v2\/index.html/d' "$TMP/care-placed.txt"
if run_care_proof deploy/cared-pages.txt "$TMP/care-placed.txt" > "$TMP/companion-unplaced.log" 2>&1; then bad "an unplaced League companion was accepted"; else ok "an unplaced League companion was refused"; fi
contains "$(cat "$TMP/companion-unplaced.log")" "companion was not placed" "the companion path names its own refusal"
"$PY" - "$TMP/care-proof.py" "$TMP/care-removed.py" <<'PY'
import pathlib, sys
source, dest = map(pathlib.Path, sys.argv[1:])
text = source.read_text()
guard = 'if companion not in placed_file.read_text(encoding="utf-8").splitlines():'
assert text.count(guard) == 1
dest.write_text(text.replace(guard, 'if False:', 1))
PY
if (cd "$REPO" && "$PY" "$TMP/care-removed.py" "$SHIM_PUBLISHED" deploy/cared-pages.txt "$TMP/care-placed.txt" FETCH_HEAD games/arena/v31 games/fire/v3 games/kings/v2 games/league/v4 games/what-is-this/v2 games/end-game/v12 target/web-generated/js/retained-webgl2.js deadbee) > "$TMP/companion-unplaced-removed.log" 2>&1; then
    ok "the companion placement check goes red when removed"
else
    bad "the companion placement check still fails without its guard"
    tail -10 "$TMP/companion-unplaced-removed.log" >&2
fi
cp "$TMP/care-placed-before" "$TMP/care-placed.txt"
probe_import_position() {
    local name="$1" unit="$2" mode="$3" served="$SHIM_PUBLISHED/$2"
    cp "$served" "$TMP/care-import.before"
    "$PY" - "$served" "$mode" <<'PY'
import pathlib, sys
path = pathlib.Path(sys.argv[1])
data = path.read_bytes()
line = b"import { emberWasm } from '../../../wasm-progress.js?api=1';\n"
if sys.argv[2] == "external":
    assert data.startswith(line)
    rest = data[len(line):]
    next_line, suffix = rest.split(b"\n", 1)
    path.write_bytes(next_line + b"\n" + line + suffix)
else:
    old = b"    " + line
    assert data.count(old) == 1
    path.write_bytes(data.replace(old, line, 1))
PY
    if run_care_proof deploy/cared-pages.txt "$TMP/care-placed.txt" > "$TMP/care-$name.log" 2>&1; then
        bad "$name was accepted"
    else
        ok "$name was refused"
    fi
    contains "$(cat "$TMP/care-$name.log")" "helper import is not the first module line" "$name names the import placement rule"
    "$PY" - "$TMP/care-proof.py" "$TMP/care-removed.py" <<'PY'
import pathlib, sys
source, dest = map(pathlib.Path, sys.argv[1:])
text = source.read_text()
guard = "if not checked_unit.startswith(indent + import_line, position):"
assert guard in text
dest.write_text(text.replace(guard, "if False:"))
PY
    if (cd "$REPO" && "$PY" "$TMP/care-removed.py" "$SHIM_PUBLISHED" deploy/cared-pages.txt "$TMP/care-placed.txt" FETCH_HEAD games/arena/v31 games/fire/v3 games/kings/v2 games/league/v4 games/what-is-this/v2 games/end-game/v12 target/web-generated/js/retained-webgl2.js deadbee) > "$TMP/care-$name-removed.log" 2>&1; then
        bad "$name escaped the remaining archive check"
    else
        ok "$name still fails the archive check without the placement rule"
    fi
    if grep -Fq 'helper import is not the first module line' "$TMP/care-$name-removed.log"; then
        bad "$name did not go red when its placement rule was removed"
    else
        ok "$name goes red when its placement rule is removed"
    fi
    cp "$TMP/care-import.before" "$served"
}
probe_import_position external-import games/end-game/v4/main.js external
probe_import_position inline-indent games/pong/v1/index.html inline
if grep -q '^git \[push\]' "$SHIM_LOG"; then bad "the archive build attempted a branch push"; else ok "the archive build attempted no branch push"; fi
ARGV="$(cat "$SHIM_LOG")"
contains "$ARGV" "cargo [build] [--locked] [--target] [wasm32-unknown-unknown] [--release] [-p] [what-is-this] [--lib]" "what-is-this is built as a wasm library by the type-staging owner"
contains "$ARGV" "[target/wasm32-unknown-unknown/release/what_is_this.wasm]" "what-is-this uses Cargo's default target directory"
contains "$ARGV" "cargo [build] [--locked] [--target] [wasm32-unknown-unknown] [--release] [-p] [league] [--lib]" "League is built as a wasm library"
contains "$ARGV" "release/league.wasm" "League is passed to wasm-bindgen"
contains "$ARGV" "cargo [build] [--locked] [--target] [wasm32-unknown-unknown] [--release] [-p] [ember-julibrot-app] [--lib]" "Julibrot is built as a wasm library"
is "$(grep -Fc '[-p] [ember-julibrot-app] [--lib]' "$SHIM_LOG")" 2 "Julibrot is built by Pages and the declaration stager"
contains "$ARGV" "[--out-dir] [web/labs/julibrot/pkg]" "Julibrot wasm-bindgen output stays in the lab"
is "$(grep -Fc '[--out-dir] [web/labs/julibrot/pkg]' "$SHIM_LOG")" 2 "Julibrot bindings are generated by Pages and the declaration stager"
contains "$ARGV" "release/ember_lab_julibrot.wasm" "Julibrot artifact is passed to wasm-bindgen"
contains "$ARGV" "cargo [run] [--locked] [-p] [ember-webgen] [--release] [--] [--out] [target/web-generated/deadbee]" "the generator receives the checkout source identifier"
contains "$ARGV" "npx [--no-install] [tsc] [-p] [tsconfig.web.json]" "the pinned TypeScript compiler emits the browser modules"
contains "$(cat "$TMP/build.log")" "TIMING ember-webgen wall=" "the generator wall time is recorded"
contains "$(cat "$TMP/build.log")" "TIMING typescript wall=" "the TypeScript wall time is recorded"
contains "$(cat "$TMP/build.log")" "TIMING care-proof wall=" "the retained care proof wall time is recorded"
if grep -Fq '[--no-typescript]' "$SHIM_LOG"; then bad "wasm-bindgen declarations were disabled"; else ok "every wasm-bindgen invocation emits declarations"; fi
for bundle in fire arena kings league what_is_this end_game ember_loader; do
    for declaration in "$bundle.d.ts" "${bundle}_bg.wasm.d.ts"; do
        if [ -f "$REPO/target/web-generated/deadbee/pkg-types/$bundle/$declaration" ]; then ok "staged $bundle declaration $declaration"; else bad "missing staged $bundle declaration $declaration"; fi
    done
done
for declaration in ember_lab_julibrot.d.ts ember_lab_julibrot_bg.wasm.d.ts; do
    if [ -f "$REPO/target/web-generated/deadbee/pkg-types/ember_lab_julibrot/$declaration" ]; then ok "staged Julibrot declaration $declaration"; else bad "missing staged Julibrot declaration $declaration"; fi
done
if find "$SHIM_PUBLISHED" -type f -name '*.d.ts' -print -quit | grep -q .; then bad "the Pages tree contains compiler declarations"; else ok "the Pages tree excludes compiler declarations"; fi
if [ -e "$REPO/target/wasm32-unknown-unknown" ]; then bad "the default-target fixture made an unexpected Cargo target entry"; else ok "the default-target build needs no Cargo target symlink"; fi

echo "== converted root modules cannot regain handwritten compiler inputs =="
cp "$SHIM_GIT_TRACKED" "$TMP/git-tracked.saved"
printf 'export const staleHosts = true;\n' > "$REPO/web/hosts.js"
printf 'web/hosts.js\n' >> "$SHIM_GIT_TRACKED"
if (cd "$REPO" && EMBER_PAGES_ARCHIVE="$TMP/tracked-hosts.tar.gz" bash deploy/deploy-pages.sh) > "$TMP/tracked-hosts.log" 2>&1; then
    bad "a tracked web/hosts.js was accepted"
else
    ok "a tracked web/hosts.js is refused before generation"
fi
contains "$(cat "$TMP/tracked-hosts.log")" "converted browser modules must come from TypeScript emission" "the tracked-JavaScript refusal explains the generated source"
mv "$TMP/git-tracked.saved" "$SHIM_GIT_TRACKED"
rm "$REPO/web/hosts.js"
printf 'export const bareLoader = true;\n' > "$REPO/web/loader.ts"
if (cd "$REPO" && EMBER_PAGES_ARCHIVE="$TMP/bare-loader.tar.gz" bash deploy/deploy-pages.sh) > "$TMP/bare-loader.log" 2>&1; then
    bad "a bare web/loader.ts was accepted"
else
    ok "a bare web/loader.ts is refused before generation"
fi
contains "$(cat "$TMP/bare-loader.log")" "use web/loader.ts.j2" "the bare-TypeScript refusal names the template form"
rm "$REPO/web/loader.ts"

echo "== a TypeScript failure refuses assembly before the Pages seed =="
: > "$SHIM_LOG"
TSC_FAIL_ARCHIVE="$TMP/tsc-failure.tar.gz"
if (cd "$REPO" && SHIM_NPX_FAIL=1 EMBER_PAGES_ARCHIVE="$TSC_FAIL_ARCHIVE" bash deploy/deploy-pages.sh) > "$TMP/tsc-failure.log" 2>&1; then
    bad "a failed TypeScript compile was accepted"
else
    ok "a failed TypeScript compile was refused"
fi
contains "$(cat "$TMP/tsc-failure.log")" "TIMING typescript wall=" "the failed TypeScript wall time is recorded"
if [ -f "$TSC_FAIL_ARCHIVE" ]; then bad "a failed TypeScript compile produced an archive"; else ok "a failed TypeScript compile produced no archive"; fi
if grep -q '^git \[fetch\]' "$SHIM_LOG"; then bad "a failed TypeScript compile reached Pages assembly"; else ok "a failed TypeScript compile stopped before Pages assembly"; fi

echo "== a configured Cargo target directory supplies wasm-bindgen inputs =="
: > "$SHIM_LOG"
CUSTOM_TARGET="$TMP/shared-cargo-target"
CUSTOM_ARCHIVE="$TMP/custom-target-pages.tar.gz"
if (cd "$REPO" && SOURCE_DATE_EPOCH=1700000000 CARGO_TARGET_DIR="$CUSTOM_TARGET" EMBER_PAGES_ARCHIVE="$CUSTOM_ARCHIVE" bash deploy/deploy-pages.sh) > "$TMP/custom-target.log" 2>&1; then
    ok "the configured-target build-and-archive run succeeded"
else
    bad "the configured-target build-and-archive run failed"
    tail -40 "$TMP/custom-target.log" >&2
fi
CUSTOM_ARGV="$(cat "$SHIM_LOG")"
contains "$CUSTOM_ARGV" "[$CUSTOM_TARGET/wasm32-unknown-unknown/release/fire.wasm]" "wasm-bindgen reads Fire from the configured Cargo target directory"
contains "$CUSTOM_ARGV" "[$CUSTOM_TARGET/wasm32-unknown-unknown/release/ember_lab_julibrot.wasm]" "wasm-bindgen reads Julibrot from the configured Cargo target directory"
if [ -e "$REPO/target/wasm32-unknown-unknown" ]; then bad "the configured-target build used a default Cargo target entry"; else ok "the configured-target build needs no Cargo target symlink"; fi
for f in index.html main.js quality.js dialogue.js castle-audio.js castle-ui.js voice-lines.js style.css cover.png prologue.mp4 ambience.wav boss-defeat.wav boss-intro.wav boss-phase2.wav castle-ambience.wav escape-clue.wav escape-ending.wav warden-death.wav warden-movement.wav warden-sword.wav warden-unlocking.wav pkg/end_game.js pkg/end_game_bg.wasm; do
    if [ -f "$SHIM_PUBLISHED/$END_GAME_LIVE/$f" ]; then ok "assembled End Game $f"; else bad "missing End Game $f"; fi
done
for module in main dialogue castle-audio castle-ui quality voice-lines; do
    contains "$(cat "$SHIM_PUBLISHED/$END_GAME_LIVE/$module.js")" \
        "/* emitted $module */" \
        "assembled End Game $module.js comes from TypeScript emission"
done
contains "$ARGV" "[-p] [end-game] [--lib]" "End Game is built as an Ember wasm library"
if [ "$END_GAME_LIVE" != games/end-game/v1 ]; then
    if retained_siblings_equal games/end-game/v1 > "$TMP/end-game-v1.diff"; then ok "End Game v1 retains every file except its declared cared units"; else bad "End Game v1 changed beyond its declared care"; fi
fi
for f in index.html main.js pkg/what_is_this.js pkg/what_is_this_bg.wasm; do
    if [ -f "$SHIM_PUBLISHED/games/what-is-this/v1/$f" ]; then
        ok "assembled what-is-this $f"
    else
        bad "assembled what-is-this is missing $f"
    fi
done
for f in index.html ui.js ui.css art/swarm.webp art/nested/manifest.json version.json pkg/league.js pkg/league_bg.wasm; do
    if [ -f "$SHIM_PUBLISHED/$LEAGUE_LIVE/$f" ]; then
        ok "assembled League $f"
    else
        bad "assembled League is missing $f"
    fi
done
for f in arena.webp swarm.webp emberknight.webp hallow.webp bogmaw.webp tessera.webp icons.svg; do
    if cmp -s "$REPO/web/games/league/v2/art/$f" "$SHIM_PUBLISHED/games/league/v2/art/$f"; then
        ok "League v4 shared art $f is derived from tracked source"
    else
        bad "League v4 shared art $f is missing or came from the seed"
    fi
done
is "$(find "$SHIM_PUBLISHED/$LEAGUE_LIVE/pkg" -type f -printf '%f\n' | sort | tr '\n' ' ')" "league.js league_bg.wasm " "League gets only its own generated bundle and replaces stale files"
if cmp -s "$REPO/web/version.json" "$SHIM_PUBLISHED/$LEAGUE_LIVE/version.json"; then
    ok "League carries the source build stamp beside its page"
else
    bad "League is missing the source build stamp"
fi
if [ "$LEAGUE_LIVE" != games/league/v1 ]; then
    if retained_siblings_equal games/league/v1 > "$TMP/league-v1.diff"; then
        ok "League v1 retains every file except its declared cared units"
    else
        bad "frozen League v1 changed"
        cat "$TMP/league-v1.diff" >&2
    fi
fi
for f in index.html main.js lab.js drive.html drive.js worker.js style.css whole-grid-oracle.html whole-grid-v1.json whole-grid-v1.rgba.deflate.bin pkg/ember_lab_julibrot.js pkg/ember_lab_julibrot_bg.wasm; do
    if [ -f "$SHIM_PUBLISHED/labs/julibrot/$f" ]; then
        ok "assembled Julibrot $f"
    else
        bad "assembled Julibrot is missing $f"
    fi
done
for module in main lab drive worker; do
    contains "$(cat "$SHIM_PUBLISHED/labs/julibrot/$module.js")" \
        "/* emitted Julibrot $module */" "Julibrot $module.js uses the emitted module"
done
if [ -e "$SHIM_PUBLISHED/$END_GAME_LIVE/untracked.tmp" ]; then
    bad "an untracked file under a live tree was published"
else
    ok "untracked files under live trees are not published"
fi
if [ -e "$SHIM_PUBLISHED/mirrors.json" ] || [ -e "$SHIM_PUBLISHED/hosts.test.mjs" ] \
    || [ -e "$SHIM_PUBLISHED/hosts.test.mts.j2" ]; then
    bad "root-only deployment metadata or test templates were published"
else
    ok "web/mirrors.json and web test templates stay out of the root publication"
fi
if [ -e "$SHIM_PUBLISHED/hosts.ts.j2" ] || [ -e "$SHIM_PUBLISHED/loader.ts.j2" ] \
    || [ -e "$SHIM_PUBLISHED/exhaustive-consumer.js" ]; then
    bad "templates or an unrelated compiler output entered the root publication"
else
    ok "only the named emitted browser modules enter the root publication"
fi
STAMP="$(jget "$SHIM_PUBLISHED/server.json" 'd["v"]')"
END_GAME_EXPECTED="$TMP/end-game-emitted-expected"
module_args=()
for module in main dialogue castle-audio castle-ui quality voice-lines; do
    module_args+=(--module "$END_GAME_LIVE/$module.js")
done
"$PY" "$REPO/deploy/verify-emitted-modules.py" --write \
    --emitted-root "$REPO/target/web-generated/js" \
    --assembled-root "$END_GAME_EXPECTED" \
    --stamp "$STAMP" \
    "${module_args[@]}" \
    --stamped "$END_GAME_LIVE/main.js" >/dev/null
for module in main dialogue castle-audio castle-ui quality voice-lines; do
    if cmp -s "$END_GAME_EXPECTED/$END_GAME_LIVE/$module.js" \
            "$SHIM_PUBLISHED/$END_GAME_LIVE/$module.js"; then
        ok "assembled End Game $module.js matches its emitted expectation"
    else
        bad "assembled End Game $module.js differs from its emitted expectation"
    fi
done
is "$STAMP" "recomputed-stamp" "address recompute changed the deploy stamp"
is "$(jget "$SHIM_PUBLISHED/server.json" 'd["ws"]')" "wss://new.example" "address recompute changed the legacy address"
is "$(jget "$SHIM_PUBLISHED/server.json" 'd["league_proto"]')" "$LEAGUE_PROTO" "League ships its independent source protocol"
is "$(jget "$SHIM_PUBLISHED/server.json" '[m["name"] for m in d["mirrors"]]')" "['quiet-egret', 'lundi']" "the seed's bindings keep their order and the source binding merges by name"
is "$(jget "$SHIM_PUBLISHED/server.json" '[m["url"] for m in d["mirrors"] if m["name"] == "lundi"][0]')" "https://source.example/lundi.json" "source wins for the name it declares, so a frozen URL can be corrected"
is "$(jget "$SHIM_PUBLISHED/server.json" '[m["url"] for m in d["mirrors"] if m["name"] == "quiet-egret"][0]')" "https://seed.example/quiet-egret.json" "a binding only the seed carries is not dropped"
# The seed's own binding is the previous release's declaration, made through
# this same path: a host it binds is served from its mirror too, so its stale
# entry goes with the rest. Taking only this release's bindings would leave
# every previously bound host shadowed by its own entry.
is "$(jget "$SHIM_PUBLISHED/server.json" '[h["name"] for h in d["hosts"] if h["name"] == "quiet-egret"]')" "[]" "a host bound by the seed's own mirrors list is dropped too"
# Without this the binding is a no-op: mergeBook gives the book's own hosts[]
# precedence over any mirror of the same name, so the seed's stale entry would
# win on every page and the mirror would never be read at all.
is "$(jget "$SHIM_PUBLISHED/server.json" '[h["name"] for h in d["hosts"]]')" "['new-host']" "every bound name's stale entry is removed, so the mirror is what pages read"
contains "$(cat "$TMP/build.log")" "dropped 2 seed host entry" "both the source-bound and the seed-bound host were superseded"
is "$(jget "$SHIM_PUBLISHED/server.json" 'd["league_ws"]')" "wss://new-league.example" "League address recompute follows its shipped protocol"
contains "$(cat "$TMP/build.log")" "LEAGUE PROTOCOL BUMP: v$LEAGUE_WAS -> v$LEAGUE_PROTO" "a League protocol change reports its required server restart"
if cmp -s "$REPO/target/web-generated/js/$ARENA_LIVE/settings.js" "$SHIM_PUBLISHED/$ARENA_LIVE/settings.js"; then
    ok "Arena settings.js is copied from TypeScript emission beside its live page"
else
    bad "Arena emitted settings.js was omitted or changed"
fi
contains "$(cat "$SHIM_PUBLISHED/$ARENA_LIVE/main.js")" "./settings.js?v=$STAMP" "Arena settings import uses the final recomputed deploy stamp"
contains "$(cat "$SHIM_PUBLISHED/$ARENA_LIVE/main.js")" "./rumble.js?v=$STAMP" "Arena rumble import uses the final recomputed deploy stamp"
# The shared loader: one copy at the root, one bundle under the root pkg, and
# the page's single cache token rewritten to the same stamp as everything else.
if cmp -s "$REPO/target/web-generated/js/loader.js" "$SHIM_PUBLISHED/loader.js" \
    && cmp -s "$REPO/target/web-generated/js/hosts.js" "$SHIM_PUBLISHED/hosts.js" \
    && cmp -s "$REPO/target/web-generated/js/hub.js" "$SHIM_PUBLISHED/hub.js"; then
    ok "the emitted hub, host picker and shared loader ship at the pages root"
else
    bad "a root browser module did not come from compiler output"
fi
FIRE_EXPECTED="$TMP/fire-emitted-expected"
verify_fire_modules() {
    "$PY" "$REPO/deploy/verify-emitted-modules.py" "$@" \
        --stamp "$STAMP" \
        --module games/fire/v2/race.js \
        --module games/fire/v2/garage.js \
        --stamped games/fire/v2/race.js
}
verify_fire_modules --write \
    --emitted-root "$REPO/target/web-generated/js" \
    --assembled-root "$FIRE_EXPECTED" >/dev/null
if cmp -s "$FIRE_EXPECTED/games/fire/v2/race.js" \
        "$SHIM_PUBLISHED/games/fire/v2/race.js" \
    && cmp -s "$FIRE_EXPECTED/games/fire/v2/garage.js" \
        "$SHIM_PUBLISHED/games/fire/v2/garage.js"; then
    ok "stamped and unstamped Fire modules match their emitted expectations"
else
    bad "a Fire module differs from its emitted expectation"
fi
contains "$(cat "$REPO/target/web-generated/js/games/fire/v2/race.js")" \
    'loader.js?v=1' "the emitted Fire module remains stamp-independent"
if grep -qF "$TRACKED_RACE_DECOY_MARK" "$SHIM_PUBLISHED/games/fire/v2/race.js"; then
    bad "a same-named tracked page source replaced the emitted module"
else
    ok "the emitted module survives a same-named tracked page source"
fi
DUPLICATE_EMITTED="$TMP/fire-duplicate-emitted"
mkdir -p "$DUPLICATE_EMITTED/games/fire/v2"
cp "$REPO/target/web-generated/js/games/fire/v2/race.js" \
    "$REPO/target/web-generated/js/games/fire/v2/garage.js" \
    "$DUPLICATE_EMITTED/games/fire/v2/"
printf '\nimport "../../../loader.js?v=1";\n' >> "$DUPLICATE_EMITTED/games/fire/v2/race.js"
if verify_fire_modules \
    --emitted-root "$DUPLICATE_EMITTED" \
    --assembled-root "$FIRE_EXPECTED" > "$TMP/fire-duplicate.log" 2>&1; then
    bad "a stamped module with duplicate loader tokens passed emitted verification"
else
    ok "a stamped module with duplicate loader tokens is rejected by emitted verification"
fi
contains "$(cat "$TMP/fire-duplicate.log")" \
    "stamped emitted module must contain exactly one loader cache token" \
    "the duplicate-token rejection comes from the emitted verifier"
CORRUPT_STAMPED="$TMP/fire-corrupt-stamped"
cp -R "$FIRE_EXPECTED" "$CORRUPT_STAMPED"
printf '\n// corrupt stamped module\n' >> "$CORRUPT_STAMPED/games/fire/v2/race.js"
if verify_fire_modules \
    --emitted-root "$REPO/target/web-generated/js" \
    --assembled-root "$CORRUPT_STAMPED" > "$TMP/fire-corrupt-stamped.log" 2>&1; then
    bad "a corrupted stamped module passed emitted verification"
else
    ok "a corrupted stamped module is rejected by emitted verification"
fi
contains "$(cat "$TMP/fire-corrupt-stamped.log")" \
    "assembled module does not match its emitted expectation: games/fire/v2/race.js" \
    "the corrupted stamped-module rejection comes from the emitted verifier"
CORRUPT_UNSTAMPED="$TMP/fire-corrupt-unstamped"
cp -R "$FIRE_EXPECTED" "$CORRUPT_UNSTAMPED"
printf '\n// corrupt unstamped module\n' >> "$CORRUPT_UNSTAMPED/games/fire/v2/garage.js"
if verify_fire_modules \
    --emitted-root "$REPO/target/web-generated/js" \
    --assembled-root "$CORRUPT_UNSTAMPED" > "$TMP/fire-corrupt-unstamped.log" 2>&1; then
    bad "a corrupted unstamped module passed emitted verification"
else
    ok "a corrupted unstamped module is rejected by emitted verification"
fi
contains "$(cat "$TMP/fire-corrupt-unstamped.log")" \
    "assembled module does not match its emitted expectation: games/fire/v2/garage.js" \
    "the corrupted unstamped-module rejection comes from the emitted verifier"
KINGS_EXPECTED="$TMP/kings-emitted-expected"
"$PY" "$REPO/deploy/verify-emitted-modules.py" --write \
    --emitted-root "$REPO/target/web-generated/js" \
    --assembled-root "$KINGS_EXPECTED" \
    --stamp "$STAMP" \
    --module games/kings/v1/main.js \
    --stamped games/kings/v1/main.js >/dev/null
if cmp -s "$KINGS_EXPECTED/games/kings/v1/main.js" \
        "$SHIM_PUBLISHED/games/kings/v1/main.js"; then
    ok "the stamped Kings module matches its emitted expectation"
else
    bad "the Kings module differs from its emitted expectation"
fi
contains "$(cat "$REPO/target/web-generated/js/games/kings/v1/main.js")" \
    'loader.js?v=1' "the emitted Kings module remains stamp-independent"
LEAGUE_EXPECTED="$TMP/league-emitted-expected"
"$PY" "$REPO/deploy/verify-emitted-modules.py" --write \
    --emitted-root "$REPO/target/web-generated/js" \
    --assembled-root "$LEAGUE_EXPECTED" \
    --stamp "$STAMP" \
    --module "$LEAGUE_LIVE/ui.js" \
    --stamped "$LEAGUE_LIVE/ui.js" >/dev/null
if cmp -s "$LEAGUE_EXPECTED/$LEAGUE_LIVE/ui.js" \
        "$SHIM_PUBLISHED/$LEAGUE_LIVE/ui.js"; then
    ok "the stamped League module matches its emitted expectation"
else
    bad "the League module differs from its emitted expectation"
fi
contains "$(cat "$REPO/target/web-generated/js/$LEAGUE_LIVE/ui.js")" \
    'loader.js?v=1' "the emitted League module remains stamp-independent"
WHAT_EXPECTED="$TMP/what-is-this-emitted-expected"
"$PY" "$REPO/deploy/verify-emitted-modules.py" --write \
    --emitted-root "$REPO/target/web-generated/js" \
    --assembled-root "$WHAT_EXPECTED" \
    --stamp "$STAMP" \
    --module games/what-is-this/v1/main.js \
    --stamped games/what-is-this/v1/main.js >/dev/null
if cmp -s "$WHAT_EXPECTED/games/what-is-this/v1/main.js" \
        "$SHIM_PUBLISHED/games/what-is-this/v1/main.js"; then
    ok "the stamped diagnostic module matches its emitted expectation"
else
    bad "the diagnostic module differs from its emitted expectation"
fi
contains "$(cat "$REPO/target/web-generated/js/games/what-is-this/v1/main.js")" \
    'loader.js?v=1' "the emitted diagnostic module remains stamp-independent"
contains "$(cat "$SHIM_PUBLISHED/games/what-is-this/v1/index.html")" \
    "main.js?v=$STAMP" "the diagnostic bootstrap points to the stamped emitted module"
for f in pkg/ember_loader.js pkg/ember_loader_bg.wasm; do
    if [ -f "$SHIM_PUBLISHED/$f" ]; then ok "assembled the shared loader $f"; else bad "missing the shared loader $f"; fi
done
if [ -f "$SHIM_PUBLISHED/$ARENA_LIVE/pkg/ember_loader.js" ]; then
    bad "the shared loader was copied into a game directory as well as the root"
else
    ok "the shared loader is shipped once, not once per game"
fi
contains "$ARGV" "[-p] [ember-loader] [--lib]" "the shared loader is built as a wasm library"
contains "$ARGV" "release/ember_loader.wasm" "the shared loader is passed to wasm-bindgen"
contains "$(cat "$SHIM_PUBLISHED/$ARENA_LIVE/main.js")" "../../../loader.js?v=$STAMP" "the page's loader import carries the deploy stamp"
contains "$(cat "$TMP/build.log")" "stamped the shared loader into 6 live game page" "the assembly reports one stamp per live game page"
contains "$(cat "$TMP/build.log")" "resolved " "the assembly reports its live-page reference walk"
if grep -qE 'loader\.js\?v=1([^0-9]|$)' "$SHIM_PUBLISHED/$ARENA_LIVE/main.js"; then
    bad "the assembled page kept a stale loader cache key"
else
    ok "the assembled page has no stale loader cache key"
fi
contains "$(cat "$REPO/web/$ARENA_LIVE/main.ts.j2")" 'loader.js?v=1' "the Arena source loader import remains pinned at v=1"
cp "$REPO/web/games/fire/v2/race.ts.j2" "$TMP/fire-race.saved"
sed -i '/loader\.js?v=1/d' "$REPO/web/games/fire/v2/race.ts.j2"
if (cd "$REPO" && SOURCE_DATE_EPOCH=1700000000 EMBER_PAGES_ARCHIVE="$TMP/loader-missing.tar.gz" bash deploy/deploy-pages.sh) > "$TMP/loader-missing.log" 2>&1; then
    bad "a live game page with no loader import was accepted"
else
    ok "a live game page with no loader import was refused"
fi
contains "$(cat "$TMP/loader-missing.log")" "missing: games/fire/v2" "the loader stamp mismatch names the missing live page"
mv "$TMP/fire-race.saved" "$REPO/web/games/fire/v2/race.ts.j2"
if grep -q '"bytes"' "$REPO/web/games.json"; then
    bad "the tracked catalog carries a generated bundle size"
else
    ok "the tracked catalog leaves generated bundle sizes to the deploy"
fi
for spec in "$ARENA_LIVE arena arena" "$END_GAME_LIVE end-game end_game" "$LEAGUE_LIVE league league" "games/fire/v2 fire fire" "games/kings/v1 kings kings" "games/what-is-this/v1 what-is-this what_is_this"; do
    # shellcheck disable=SC2086
    set -- $spec
    live_path="$1"
    game_id="$2"
    bundle="$3"
    expected_bytes="$(wc -c < "$SHIM_PUBLISHED/$live_path/pkg/${bundle}_bg.wasm" | tr -d ' ')"
    served_bytes="$(jget "$SHIM_PUBLISHED/games.json" '[v["bytes"] for g in d["games"] if g["id"] == "'"$game_id"'" for v in g["versions"] if v.get("live") is True][0]')"
    is "$served_bytes" "$expected_bytes" "$game_id live catalog bytes match its decoded wasm file"
done
if grep -qE '\./settings\.js\?v=1([^0-9]|$)' "$SHIM_PUBLISHED/$ARENA_LIVE/main.js"; then
    bad "assembled Arena settings loader retained its stale cache key"
else
    ok "assembled Arena settings loader has no stale cache key"
fi
contains "$(cat "$REPO/web/$ARENA_LIVE/index.html")" 'main.js?v=1' "Arena source bootstrap remains pinned at v=1"
if retained_siblings_equal games/arena/v17 > "$TMP/arena-v17.diff"; then
    ok "Arena v17 retains every file except its declared cared unit"
else
    bad "Arena v17 changed beyond its declared care"
fi
if retained_siblings_equal games/arena/v0 > "$TMP/arena-v0.diff"; then
    ok "Arena v0 retains every file except its declared cared unit"
else
    bad "frozen Arena v0 changed"
    cat "$TMP/arena-v0.diff" >&2
fi
while IFS= read -r seed_file; do
    relative="${seed_file#"$SEED/games/arena/v0/"}"
    [ "$relative" = index.html ] && continue
    seed_sha="$(sha256sum "$seed_file" | cut -d ' ' -f 1)"
    assembled_sha="$(sha256sum "$SHIM_PUBLISHED/games/arena/v0/$relative" | cut -d ' ' -f 1)"
    is "$assembled_sha" "$seed_sha" "Arena v0 retained sibling $relative keeps its seed SHA-256"
done < <(find "$SEED/games/arena/v0" -type f | sort)
if care_html_source_equal games/arena/v0/index.html; then
    ok "Arena v0 adds only the notice to its declared source page overlay"
else
    bad "Arena v0 failed to serve its cared page"
fi
while IFS= read -r f; do
    name="${f#"$SHIM_PUBLISHED/labs/julibrot/"}"
    contains "$(cat "$f")" "?v=$STAMP" "Julibrot $name uses the deploy stamp"
    if grep -qE '\?v=1([^0-9]|$)' "$f"; then
        bad "assembled Julibrot $name retained ?v=1"
    else
        ok "assembled Julibrot $name has no stale ?v=1 cache key"
    fi
    if grep -qE '\?v=1([^0-9]|$)' "$REPO/web/labs/julibrot/$name"; then
        ok "Julibrot source $name remains pinned at ?v=1"
    else
        bad "Julibrot source $name was rewritten"
    fi
done < <(find "$SHIM_PUBLISHED/labs/julibrot" -maxdepth 1 -type f \( -name '*.html' -o -name '*.js' \) | LC_ALL=C sort)
contains "$(cat "$SHIM_PUBLISHED/labs/julibrot/lab.js")" "JULIBROT_WORKER_URL = \"./worker.js?v=$STAMP\"" "the worker bootstrap URL uses the deploy stamp"
contains "$(cat "$SHIM_PUBLISHED/labs/julibrot/main.js")" "./future.js?v=10" "a future two-digit cache key is not partly rewritten"
contains "$(cat "$SHIM_PUBLISHED/labs/julibrot/main.js")" "from \"./lab.js?v=$STAMP\"" "the page's static import of the lab module is stamped"
is "$(jget "$SHIM_PUBLISHED/games.json" '[v["path"] for g in d["games"] if g.get("kind") == "lab" for v in g["versions"] if v.get("live")][0]')" "labs/julibrot/" "the live Julibrot catalog path was assembled"

echo "== comparison mode proves byte identity without pushing =="
cp "$REPO/web/version.json" "$TMP/version.before-archive.json"
: > "$SHIM_LOG"
if (cd "$REPO" && SOURCE_DATE_EPOCH=1700000000 EMBER_PAGES_PREBUILT=1 EMBER_PAGES_COMPARE="$ARCHIVE" bash deploy/deploy-pages.sh) > "$TMP/archive.log" 2>&1; then
    ok "the prebuilt comparison run succeeded"
else
    bad "the prebuilt comparison run failed"
    tail -40 "$TMP/archive.log" >&2
fi
if grep -q '^git \[push\]' "$SHIM_LOG"; then
    bad "comparison mode pushed a branch"
else
    ok "comparison mode made no branch push"
fi
tar -tzf "$ARCHIVE" > "$TMP/archive.list"
if grep -Fqx './index.html' "$TMP/archive.list" && grep -Fqx "./$ARENA_LIVE/index.html" "$TMP/archive.list"; then
    ok "the archive contains the hub and live game tree"
else
    bad "the archive is missing the hub or live game tree"
fi
if grep -Eq '^\./\.git(/|$)' "$TMP/archive.list"; then
    bad "the release archive contains worktree metadata"
else
    ok "the release archive excludes worktree metadata"
fi
if grep -Eq '\.d\.ts$' "$TMP/archive.list"; then bad "the release archive contains declarations"; else ok "the release archive excludes declarations"; fi
contains "$(cat "$TMP/archive.log")" "byte-identical to" "comparison mode reports byte identity"
cp "$TMP/version.before-archive.json" "$REPO/web/version.json"

mkdir -p "$EXPECTED"
cp -R "$SEED/games" "$EXPECTED/"
for spec in "${ARENA_LIVE#games/} arena" "fire/v2 fire" "kings/v1 kings" "${LEAGUE_LIVE#games/} league"; do
    # shellcheck disable=SC2086
    set -- $spec
    live="$1"
    bundle="$2"
    rm -rf "$EXPECTED/games/$live"
    mkdir -p "$EXPECTED/games/$live/pkg"
    cp "$REPO/web/games/$live/index.html" "$EXPECTED/games/$live/"
    if [ "$bundle" = fire ]; then
        cp "$REPO/web/games/$live/style.css" "$EXPECTED/games/$live/"
        # The faces and their licence ship; README.md does not.
        mkdir -p "$EXPECTED/games/$live/fonts"
        cp "$REPO/web/games/$live"/fonts/*.woff2 "$REPO/web/games/$live/fonts/OFL.txt" "$EXPECTED/games/$live/fonts/"
    fi
    if [ "$bundle" = league ]; then
        cp "$REPO/web/version.json" "$EXPECTED/games/$live/"
        cp "$REPO/target/web-generated/js/games/$live/ui.js" "$REPO/web/games/$live/ui.css" "$EXPECTED/games/$live/"
        cp -R "$REPO/web/games/$live/art" "$EXPECTED/games/$live/"
    fi
    if [ "$bundle" = kings ]; then
        cp "$REPO/target/web-generated/js/games/kings/v1/main.js" "$EXPECTED/games/$live/"
    fi
    if [ "games/$live" = "$ARENA_LIVE" ]; then
        # Expected output is authored independently of the publisher's rewrite.
        printf 'arena live<script type="module">import "./main.js?v=%s";</script>\n' "$STAMP" > "$EXPECTED/games/$live/index.html"
    fi
    printf 'shim js for %s\n' "$bundle" > "$EXPECTED/games/$live/pkg/$bundle.js"
    printf 'shim wasm for %s\n' "$bundle" > "$EXPECTED/games/$live/pkg/${bundle}_bg.wasm"
done
"$PY" "$REPO/deploy/verify-emitted-modules.py" --write \
    --emitted-root "$REPO/target/web-generated/js" \
    --assembled-root "$EXPECTED" \
    --stamp "$STAMP" \
    --module games/fire/v2/race.js \
    --module games/fire/v2/garage.js \
    --module games/kings/v1/main.js \
    --module "$LEAGUE_LIVE/ui.js" \
    --module "$ARENA_LIVE/settings.js" \
    --module "$ARENA_LIVE/rumble.js" \
    --module "$ARENA_LIVE/main.js" \
    --stamped games/fire/v2/race.js \
    --stamped games/kings/v1/main.js \
    --stamped "$LEAGUE_LIVE/ui.js" \
    --stamped "$ARENA_LIVE/main.js"
mkdir -p "$EXPECTED/games/league/v2"
cp -R "$REPO/web/games/league/v2/art" "$EXPECTED/games/league/v2/"
rm "$EXPECTED/games/league/v2/art/README.md"
for page in games/kings/v1/index.html "$LEAGUE_LIVE/index.html" "$LEAGUE_LIVE/ui.js"; do
    sed -i "s/loader\\.js?v=1/loader.js?v=$STAMP/" "$EXPECTED/$page"
done
sed -i "s/main\\.js?v=1/main.js?v=$STAMP/" "$EXPECTED/games/kings/v1/index.html"
sed -i "s/ui\\.js?v=1/ui.js?v=$STAMP/" "$EXPECTED/$LEAGUE_LIVE/index.html"
while IFS='|' read -r unit baseline wasm bytes before after graphics companion; do
    [ -n "$unit" ] || continue
    mkdir -p "$(dirname "$EXPECTED/$unit")"
    if [[ "$unit" == *.html ]]; then
        # The care proof owns these pages; the tree diff still checks live HTML.
        cp "$SHIM_PUBLISHED/$unit" "$EXPECTED/$unit"
    else
        cp "$REPO/web/$unit" "$EXPECTED/$unit"
    fi
done < "$REPO/deploy/cared-pages.txt"
for companion in games/end-game/v4/index.html games/end-game/v10/index.html games/end-game/v11/index.html games/league/v2/index.html games/league/v3/index.html; do
    # Companion HTML is checked by the care proof before this tree comparison.
    cp "$SHIM_PUBLISHED/$companion" "$EXPECTED/$companion"
done
for game in arena fire kings league; do
    if diff -r "$EXPECTED/games/$game" "$SHIM_PUBLISHED/games/$game" > "$TMP/$game.diff"; then
        ok "$game Pages tree is unchanged"
    else
        bad "$game Pages tree changed"
        cat "$TMP/$game.diff" >&2
    fi
done

echo "== prebuilt mode fails closed on missing game and Julibrot artifacts =="
rm "$REPO/web/pkg/what_is_this_bg.wasm" "$REPO/web/pkg/league.js" "$REPO/web/pkg/league_bg.wasm" "$REPO/web/pkg/ember_loader.js" "$REPO/web/labs/julibrot/pkg/ember_lab_julibrot.js" "$REPO/web/labs/julibrot/pkg/ember_lab_julibrot_bg.wasm"
: > "$SHIM_LOG"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/missing.log" 2>&1; then
    bad "prebuilt mode accepted a missing artifact"
else
    ok "prebuilt mode refused a missing artifact"
fi
contains "$(cat "$TMP/missing.log")" "web/labs/julibrot/pkg/ember_lab_julibrot.js" "the failure lists the missing Julibrot JavaScript"
contains "$(cat "$TMP/missing.log")" "web/labs/julibrot/pkg/ember_lab_julibrot_bg.wasm" "the failure lists the missing Julibrot wasm"
contains "$(cat "$TMP/missing.log")" "web/pkg/what_is_this_bg.wasm" "the failure lists the missing game wasm"
contains "$(cat "$TMP/missing.log")" "web/pkg/league.js" "the failure lists the missing League JavaScript"
contains "$(cat "$TMP/missing.log")" "web/pkg/league_bg.wasm" "the failure lists the missing League wasm"
contains "$(cat "$TMP/missing.log")" "web/pkg/ember_loader.js" "the failure lists the missing shared loader"
if grep -q '^cargo' "$SHIM_LOG"; then bad "the refused prebuilt run invoked cargo"; else ok "the refused prebuilt run invoked no cargo"; fi
if grep -q '^git \[fetch\]' "$SHIM_LOG"; then bad "missing prebuilt artifacts reached Pages assembly"; else ok "missing prebuilt artifacts stopped before Pages assembly"; fi

echo "== complete prebuilt mode reuses wasm and refreshes declarations =="
printf 'shim wasm for what_is_this\n' > "$REPO/web/pkg/what_is_this_bg.wasm"
printf 'shim js for league\n' > "$REPO/web/pkg/league.js"
printf 'shim wasm for league\n' > "$REPO/web/pkg/league_bg.wasm"
printf 'shim js for ember_loader\n' > "$REPO/web/pkg/ember_loader.js"
printf 'shim js for ember_lab_julibrot\n' > "$REPO/web/labs/julibrot/pkg/ember_lab_julibrot.js"
printf 'shim wasm for ember_lab_julibrot\n' > "$REPO/web/labs/julibrot/pkg/ember_lab_julibrot_bg.wasm"
rm -rf "$REPO/web/$END_GAME_LIVE/pkg"
if [ -f "$REPO/web/pkg/end_game.d.ts" ] && [ -f "$REPO/web/pkg/end_game_bg.wasm.d.ts" ] && [ ! -e "$REPO/web/$END_GAME_LIVE/pkg" ]; then
    ok "complete prebuilt mode needs End Game declarations only at the documented root package path"
else
    bad "the End Game prebuilt fixture did not isolate the documented root package path"
fi
: > "$SHIM_LOG"
rm -f "$SHIM_GIT_INDEX"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/prebuilt.log" 2>&1; then
    ok "complete prebuilt mode assembled the tree"
else
    bad "complete prebuilt mode failed"
    tail -40 "$TMP/prebuilt.log" >&2
fi
if grep -q '^cargo \[build\]' "$SHIM_LOG" || grep -q '^wasm-bindgen' "$SHIM_LOG"; then bad "complete prebuilt mode rebuilt wasm"; else ok "complete prebuilt mode reused every wasm artifact"; fi
contains "$(cat "$SHIM_LOG")" "cargo [run] [--locked] [-p] [ember-webgen]" "complete prebuilt mode still refreshes Rust-owned declarations"
contains "$(cat "$SHIM_LOG")" "npx [--no-install] [tsc]" "complete prebuilt mode still compiles declarations"

echo "== unsafe or ambiguous League catalog destinations are refused =="
cp "$REPO/web/games.json" "$TMP/catalog.saved"
for fixture in traversal other-game duplicate; do
    "$PY" - "$TMP/catalog.saved" "$REPO/web/games.json" "$fixture" <<'PY'
import json, sys
catalog = json.load(open(sys.argv[1], encoding="utf-8"))
league = next(g for g in catalog["games"] if g["id"] == "league")
live = next(v for v in league["versions"] if v.get("live") is True)
if sys.argv[3] == "duplicate":
    league["versions"].append(dict(live))
else:
    live["path"] = {"traversal": "games/league/v2/../../fire/v2/", "other-game": "games/fire/v2/"}[sys.argv[3]]
with open(sys.argv[2], "w", encoding="utf-8") as fh:
    json.dump(catalog, fh)
PY
    : > "$SHIM_LOG"
    if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/league-$fixture.log" 2>&1; then
        bad "the $fixture League destination was accepted"
    else
        ok "the $fixture League destination was refused"
    fi
    if [ "$fixture" = duplicate ]; then
        contains "$(cat "$TMP/league-$fixture.log")" "exactly one live release" "the $fixture League failure identifies the catalog contract"
    else
        contains "$(cat "$TMP/league-$fixture.log")" "exactly one safe live version path" "the $fixture League failure identifies the catalog contract"
    fi
    if grep -q '^git \[fetch\]' "$SHIM_LOG"; then bad "$fixture League destination reached Pages assembly"; else ok "$fixture League destination stopped before Pages assembly"; fi
done
cp "$TMP/catalog.saved" "$REPO/web/games.json"

echo "== catalog release versions are three-grade and match live packages =="
for fixture in missing malformed mismatch; do
    "$PY" - "$TMP/catalog.saved" "$REPO/web/games.json" "$fixture" <<'PY'
import json, sys
catalog = json.load(open(sys.argv[1], encoding="utf-8"))
arena = next(game for game in catalog["games"] if game["id"] == "arena")
live = next(release for release in arena["versions"] if release.get("live") is True)
if sys.argv[3] == "missing":
    del arena["versions"][-1]["version"]
elif sys.argv[3] == "malformed":
    arena["versions"][-1]["version"] = "v1"
else:
    # Derived, never frozen, for the reason the protocol fixtures above are:
    # a hardcoded "wrong" version becomes the RIGHT one the day the series
    # reaches it, and the suite then proves the opposite of what it says.
    major, minor, patch = live["version"].split(".")
    live["version"] = "%d.%s.%s" % (int(major) + 1, minor, patch)
with open(sys.argv[2], "w", encoding="utf-8") as fh:
    json.dump(catalog, fh)
PY
    : > "$SHIM_LOG"
    if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/version-$fixture.log" 2>&1; then
        bad "the $fixture catalog release version was accepted"
    else
        ok "the $fixture catalog release version was refused"
    fi
    contains "$(cat "$TMP/version-$fixture.log")" "version" "the $fixture release-version failure identifies the contract"
    if grep -q '^git \[fetch\]' "$SHIM_LOG"; then bad "$fixture release version reached Pages assembly"; else ok "$fixture release version stopped before Pages assembly"; fi
done
cp "$TMP/catalog.saved" "$REPO/web/games.json"

echo "== the catalog protocol must equal the crate constant, both directions =="
# This check is what lets the deploy-time host gate believe games.json at all,
# so the agreeing case has to keep passing or the gate is bought at the price
# of never being able to ship.
: > "$SHIM_LOG"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/proto-agree.log" 2>&1; then
    ok "a catalog whose live protocol equals the crate constant is accepted"
else
    bad "an agreeing catalog protocol was refused"
    tail -20 "$TMP/proto-agree.log" >&2
fi
for fixture in stale-catalog absent-catalog; do
    "$PY" - "$TMP/catalog.saved" "$REPO/web/games.json" "$fixture" <<'PY'
import json, sys
catalog = json.load(open(sys.argv[1], encoding="utf-8"))
fire = next(game for game in catalog["games"] if game["id"] == "fire")
live = next(release for release in fire["versions"] if release.get("live") is True)
if sys.argv[3] == "stale-catalog":
    # The exact 2026-09 shape: the crate moved and the catalog did not.
    live["proto"] = live["proto"] + 1
else:
    del live["proto"]
with open(sys.argv[2], "w", encoding="utf-8") as fh:
    json.dump(catalog, fh)
PY
    : > "$SHIM_LOG"
    if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/proto-$fixture.log" 2>&1; then
        bad "the $fixture catalog protocol was accepted"
    else
        ok "the $fixture catalog protocol was refused"
    fi
    contains "$(cat "$TMP/proto-$fixture.log")" "fire live catalog proto is" "the $fixture refusal names the game and both numbers"
    contains "$(cat "$TMP/proto-$fixture.log")" "crates/fire-core/src/proto.rs declares $FIRE_PROTO" "the $fixture refusal names the crate constant it must equal"
    if grep -q '^git \[fetch\]' "$SHIM_LOG"; then bad "$fixture protocol drift reached Pages assembly"; else ok "$fixture protocol drift stopped before Pages assembly"; fi
done
cp "$TMP/catalog.saved" "$REPO/web/games.json"

# The other direction, and the one a hardcoded list of game ids would have
# passed silently: a live protocol number nothing in the tree can confirm. That
# is how a fifth server game ends up gated by nothing at all.
for fixture in uncheckable lab-proto; do
    "$PY" - "$TMP/catalog.saved" "$REPO/web/games.json" "$fixture" <<'PY'
import json, sys
catalog = json.load(open(sys.argv[1], encoding="utf-8"))
if sys.argv[3] == "uncheckable":
    game = next(g for g in catalog["games"] if g["id"] == "what-is-this")
    next(r for r in game["versions"] if r.get("live") is True)["proto"] = 3
else:
    # A lab has no protocol at all, and a number here is inert in both readers.
    game = next(g for g in catalog["games"] if g.get("kind") == "lab")
    next(r for r in game["versions"] if r.get("live") is True)["proto"] = 3
with open(sys.argv[2], "w", encoding="utf-8") as fh:
    json.dump(catalog, fh)
PY
    : > "$SHIM_LOG"
    if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 EMBER_PAGES_ARCHIVE="$TMP/proto-$fixture.tar.gz" bash deploy/deploy-pages.sh) > "$TMP/proto-$fixture.log" 2>&1; then
        bad "the $fixture catalog protocol was accepted"
    else
        ok "the $fixture catalog protocol was refused"
    fi
    if [ -f "$TMP/proto-$fixture.tar.gz" ]; then bad "$fixture still produced an archive"; else ok "$fixture produced no archive"; fi
    if grep -q '^git \[fetch\]' "$SHIM_LOG"; then bad "$fixture reached Pages assembly"; else ok "$fixture stopped before Pages assembly"; fi
done
contains "$(cat "$TMP/proto-uncheckable.log")" "what-is-this live catalog declares proto 3" "the uncheckable refusal names the game and the number"
contains "$(cat "$TMP/proto-uncheckable.log")" "no crates/what-is-this-core/src/proto.rs to check it against" "and the crate path it would have needed"
contains "$(cat "$TMP/proto-lab-proto.log")" "julibrot is a lab and must declare no proto" "the lab refusal names the lab, whose proto both readers ignore"
cp "$TMP/catalog.saved" "$REPO/web/games.json"

echo "== a protocol crate with no constant is named, not a traceback =="
cp "$REPO/crates/kings-core/src/proto.rs" "$TMP/kings-proto.saved"
printf 'pub const SOMETHING_ELSE: u16 = 1;\n' > "$REPO/crates/kings-core/src/proto.rs"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/proto-noconst.log" 2>&1; then
    bad "a protocol crate with no constant was accepted"
else
    ok "a protocol crate with no constant was refused"
fi
contains "$(cat "$TMP/proto-noconst.log")" "FAILED: crates/kings-core/src/proto.rs declares no PROTO_VERSION" "the refusal names the file rather than raising a traceback"
case "$(cat "$TMP/proto-noconst.log")" in
    *Traceback*) bad "the missing constant produced a Python traceback" ;;
    *)           ok "no traceback reached the operator" ;;
esac
cp "$TMP/kings-proto.saved" "$REPO/crates/kings-core/src/proto.rs"

echo "== a deleted protocol crate is named too =="
mv "$REPO/crates/kings-core/src/proto.rs" "$TMP/kings-proto.moved"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/proto-nocrate.log" 2>&1; then
    bad "a live protocol whose crate was deleted was accepted"
else
    ok "a live protocol whose crate was deleted was refused"
fi
contains "$(cat "$TMP/proto-nocrate.log")" "no crates/kings-core/src/proto.rs to check it against" "the refusal names the crate that went missing"
mv "$TMP/kings-proto.moved" "$REPO/crates/kings-core/src/proto.rs"

echo "== a malformed mirror binding file fails closed =="
# This one file decides which third-party URLs every player's page will fetch.
# A typo in it must stop the release rather than be skipped into a book that
# silently binds nothing, or binds a name nobody authorised.
cp "$REPO/web/mirrors.json" "$TMP/mirrors.saved"
for fixture in not-json not-a-list bad-name bad-url duplicate; do
    case "$fixture" in
        not-json)   printf '[{"name": "lundi",\n' > "$REPO/web/mirrors.json" ;;
        not-a-list) printf '{"name":"lundi","url":"https://source.example/lundi.json"}\n' > "$REPO/web/mirrors.json" ;;
        bad-name)   printf '[{"name":"Lundi Host","url":"https://source.example/lundi.json"}]\n' > "$REPO/web/mirrors.json" ;;
        bad-url)    printf '[{"name":"lundi","url":"lundi.json"}]\n' > "$REPO/web/mirrors.json" ;;
        duplicate)  printf '[{"name":"lundi","url":"https://a.example/l.json"},{"name":"lundi","url":"https://b.example/l.json"}]\n' > "$REPO/web/mirrors.json" ;;
    esac
    if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 EMBER_PAGES_ARCHIVE="$TMP/mirrors-$fixture.tar.gz" bash deploy/deploy-pages.sh) > "$TMP/mirrors-$fixture.log" 2>&1; then
        bad "the $fixture mirror binding file was accepted"
    else
        ok "the $fixture mirror binding file was refused"
    fi
    contains "$(cat "$TMP/mirrors-$fixture.log")" "mirrors.json" "the $fixture refusal names the file"
    if [ -f "$TMP/mirrors-$fixture.tar.gz" ]; then bad "$fixture mirror bindings still produced an archive"; else ok "$fixture mirror bindings produced no archive"; fi
done
contains "$(cat "$TMP/mirrors-duplicate.log")" "binds lundi twice; a host has one mirror" "a repeated name is refused by name, not silently resolved"
printf '[]\n' > "$REPO/web/mirrors.json"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/mirrors-empty.log" 2>&1; then
    ok "an empty binding list is a legitimate release that binds no new mirror"
else
    bad "an empty binding list was refused"
    tail -20 "$TMP/mirrors-empty.log" >&2
fi
contains "$(cat "$TMP/mirrors-empty.log")" "bound mirrors: quiet-egret, lundi" "and leaves the seed's own bindings alone"
cp "$TMP/mirrors.saved" "$REPO/web/mirrors.json"

echo "== a missing League page is refused before any archive =="
mv "$REPO/web/$LEAGUE_LIVE/index.html" "$TMP/league-index.saved"
: > "$SHIM_LOG"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/missing-league.log" 2>&1; then
    bad "a missing live League page was accepted"
else
    ok "a missing live League page was refused"
fi
contains "$(cat "$TMP/missing-league.log")" "$LEAGUE_LIVE/index.html" "the failure identifies the missing League page"
if grep -q '^git \[push\]' "$SHIM_LOG"; then bad "missing League page attempted a branch push"; else ok "missing League page attempted no branch push"; fi
mv "$TMP/league-index.saved" "$REPO/web/$LEAGUE_LIVE/index.html"

echo "== the Arena module cache-token contract fails closed =="
cp "$REPO/web/$ARENA_LIVE/index.html" "$TMP/arena-index.saved"
for fixture in missing duplicate two-digit; do
    case "$fixture" in
        missing) printf 'arena live<script type="module">import "./main.js";</script>\n' > "$REPO/web/$ARENA_LIVE/index.html" ;;
        duplicate) printf '<script type="module">import "./main.js?v=1"; import "./main.js?v=1";</script>\n' > "$REPO/web/$ARENA_LIVE/index.html" ;;
        two-digit) printf 'arena live<script type="module">import "./main.js?v=10";</script>\n' > "$REPO/web/$ARENA_LIVE/index.html" ;;
    esac
    : > "$SHIM_LOG"
    if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/settings-$fixture.log" 2>&1; then
        bad "the $fixture Arena main cache token was accepted"
    else
        ok "the $fixture Arena main cache token was refused"
    fi
    contains "$(cat "$TMP/settings-$fixture.log")" "main.js cache key must occur exactly once" "the $fixture cache-token failure explains the contract"
    if grep -q '^git \[push\]' "$SHIM_LOG"; then bad "$fixture settings cache token attempted a branch push"; else ok "$fixture settings cache token attempted no branch push"; fi
done
cp "$TMP/arena-index.saved" "$REPO/web/$ARENA_LIVE/index.html"

echo "== a missing emitted Arena module is refused before publication =="
rm "$REPO/target/web-generated/js/$ARENA_LIVE/rumble.js"
: > "$SHIM_LOG"
if (cd "$REPO" && SHIM_NPX_OMIT_ARENA_RUMBLE=1 EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/missing-arena-module.log" 2>&1; then
    bad "a missing emitted Arena rumble module was accepted"
else
    ok "a missing emitted Arena rumble module was refused"
fi
contains "$(cat "$TMP/missing-arena-module.log")" "$ARENA_LIVE/rumble.js" "the missing emitted module is named"
if grep -q '^git \[push\]' "$SHIM_LOG"; then bad "missing Arena module attempted a branch push"; else ok "missing Arena module attempted no branch push"; fi

echo "== the Arena settings token rewrite refuses a missing source token =="
cp "$REPO/web/$ARENA_LIVE/main.ts.j2" "$TMP/arena-main.saved"
sed -i 's@settings.js?v=1@settings.js?v=2@' "$REPO/web/$ARENA_LIVE/main.ts.j2"
: > "$SHIM_LOG"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/missing-settings-token.log" 2>&1; then
    bad "an Arena main module without the settings token was accepted"
else
    ok "an Arena main module without the settings token was refused"
fi
contains "$(cat "$TMP/missing-settings-token.log")" "Arena settings cache key must occur exactly once" "the missing settings token explains the refusal"
if grep -q '^git \[push\]' "$SHIM_LOG"; then bad "missing settings token attempted a branch push"; else ok "missing settings token attempted no branch push"; fi
mv "$TMP/arena-main.saved" "$REPO/web/$ARENA_LIVE/main.ts.j2"

echo "== seed-only references and source symlinks are refused =="
cp "$REPO/web/$LEAGUE_LIVE/index.html" "$TMP/league-index.saved"
printf '<img src="../v1/seed-only.webp">\n' >> "$REPO/web/$LEAGUE_LIVE/index.html"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/seed-only.log" 2>&1; then
    bad "a live reference supplied only by the seed was accepted"
else
    ok "a live reference supplied only by the seed was refused"
fi
contains "$(cat "$TMP/seed-only.log")" "$LEAGUE_LIVE/index.html references ../v1/seed-only.webp, which this assembly did not place" "the seed-only refusal names the live edge"
mv "$TMP/league-index.saved" "$REPO/web/$LEAGUE_LIVE/index.html"

ln -s index.html "$REPO/web/$END_GAME_LIVE/linked.html"
printf 'web/%s/linked.html\n' "$END_GAME_LIVE" >> "$SHIM_GIT_TRACKED"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/source-symlink.log" 2>&1; then
    bad "a tracked symlink under a live tree was accepted"
else
    ok "a tracked symlink under a live tree was refused"
fi
contains "$(cat "$TMP/source-symlink.log")" "live source contains a symlink" "the live-tree symlink refusal identifies its cause"
rm "$REPO/web/$END_GAME_LIVE/linked.html"
sed -i "\\|^web/$END_GAME_LIVE/linked.html$|d" "$SHIM_GIT_TRACKED"

mv "$REPO/web/games" "$REPO/tracked-games"
ln -s ../tracked-games "$REPO/web/games"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/source-ancestor-symlink.log" 2>&1; then
    bad "a symlinked web/games source ancestor was accepted"
else
    ok "a symlinked web/games source ancestor was refused"
fi
contains "$(cat "$TMP/source-ancestor-symlink.log")" "live source contains a symlink: web/games" "the ancestor symlink refusal walks to the repository root"
rm "$REPO/web/games"
mv "$REPO/tracked-games" "$REPO/web/games"

echo "== a statically imported module the deploy does not ship is refused =="
printf 'import { openLab } from "./lab.js?v=1"; import nowhere from "./nowhere.js?v=1";\n' > "$REPO/web/labs/julibrot/main.js"
: > "$SHIM_LOG"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/unshipped.log" 2>&1; then
    bad "a page importing a module the deploy does not ship was accepted"
else
    ok "a page importing a module the deploy does not ship was refused"
fi
contains "$(cat "$TMP/unshipped.log")" "main.js references ./nowhere.js" "the failure names the page and the module it cannot resolve"

echo "== dropping the lab module from the copy list is refused =="
printf 'import { openLab } from "./lab.js?v=1";\n' > "$REPO/web/labs/julibrot/main.js"
"$PY" - "$REPO/deploy/deploy-pages.sh" <<'PY'
import pathlib, sys
p = pathlib.Path(sys.argv[1])
text = p.read_text(encoding="utf-8")
old = 'if relative.name == "README.md":\n        continue'
assert text.count(old) == 1
emitted = '    labs/julibrot/lab.js\n'
assert text.count(emitted) == 1
stamp = 'for module in lab main drive; do'
assert text.count(stamp) == 1
with open(p, "w", encoding="utf-8", newline="") as fh:
    fh.write(text.replace(old, 'if relative.name in {"README.md", "lab.js"}:\n        continue')
             .replace(emitted, '').replace(stamp, 'for module in main drive; do'))
PY
: > "$SHIM_LOG"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/unshipped-lab.log" 2>&1; then
    bad "a deploy that omits the statically imported lab module was accepted"
else
    ok "a deploy that omits the statically imported lab module was refused"
fi
cp "$DEPLOY/deploy-pages.sh" "$REPO/deploy/"

echo "== unshipped dynamic imports and direct worker entries are refused =="
cp "$REPO/web/labs/julibrot/worker.js" "$TMP/worker.saved"
printf 'await import("./pkg/missing-worker.js?v=1");\n' > "$REPO/web/labs/julibrot/worker.js"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/unshipped-worker-import.log" 2>&1; then
    bad "an unshipped module imported only by worker.js was accepted"
else
    ok "an unshipped module imported only by worker.js was refused"
fi
contains "$(cat "$TMP/unshipped-worker-import.log")" "worker.js references ./pkg/missing-worker.js" "the dynamic-import refusal names worker.js and its target"
mv "$TMP/worker.saved" "$REPO/web/labs/julibrot/worker.js"

cp "$REPO/web/labs/julibrot/lab.js" "$TMP/lab.saved"
printf 'new Worker("./missing-worker.js?v=1"); import("./pkg/ember_lab_julibrot.js?v=1");\n' > "$REPO/web/labs/julibrot/lab.js"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/unshipped-worker-entry.log" 2>&1; then
    bad "an unshipped direct worker entry was accepted"
else
    ok "an unshipped direct worker entry was refused"
fi
contains "$(cat "$TMP/unshipped-worker-entry.log")" "lab.js references ./missing-worker.js" "the worker-entry refusal names its source and target"
mv "$TMP/lab.saved" "$REPO/web/labs/julibrot/lab.js"

echo "== every live catalog path must be assembled =="
mkdir -p "$SEED/games/fire/v2"
# One ABOVE this source's Fire protocol, derived for the same reason the
# proto.rs files are: a frozen 2 stopped exercising the downgrade the moment
# Fire's own protocol reached 2, and the suite kept passing while proving
# nothing.
printf '{"protocol":%s,"commit":"peer-release"}\n' "$((FIRE_PROTO + 1))" > "$SEED/games/fire/v2/release.json"
: > "$SHIM_LOG"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/peer-fire.log" 2>&1; then
    bad "newer independently published Fire was overwritten"
else
    ok "newer independently published Fire is protected"
fi
contains "$(cat "$TMP/peer-fire.log")" "live Fire is newer than this source" "Fire downgrade refusal identifies the source mismatch"
if grep -q '^git \[push\]' "$SHIM_LOG"; then bad "Fire downgrade attempted a branch push"; else ok "Fire downgrade attempted no branch push"; fi
rm "$SEED/games/fire/v2/release.json"

"$PY" - "$REPO/web/games.json" <<'PY'
import json, sys
p = sys.argv[1]
with open(p, encoding="utf-8") as fh:
    d = json.load(fh)
d["games"].append({"id": "not-assembled", "versions": [{"version": "1.0.0", "path": "games/not-assembled/v1/", "live": True}]})
with open(p, "w", encoding="utf-8") as fh:
    json.dump(d, fh)
PY
: > "$SHIM_LOG"
if (cd "$REPO" && EMBER_PAGES_PREBUILT=1 bash deploy/deploy-pages.sh) > "$TMP/drift.log" 2>&1; then
    bad "a live catalog path absent from the Pages tree was accepted"
else
    ok "a missing live catalog path was refused"
fi
contains "$(cat "$TMP/drift.log")" "games/not-assembled/v1/" "the drift failure names the live path"

summary pages
