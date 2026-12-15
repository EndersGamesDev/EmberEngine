#!/usr/bin/env bash
# Validate the pinned generated TypeScript pipeline and its failure fixture.
#
#   bash deploy/tests/test-typescript.sh
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
# shellcheck source=deploy/tests/lib.sh
. "$HERE/lib.sh"

cd "$ROOT"

if [ "${1:-}" = --features-only ] || { command -v node >/dev/null 2>&1 && command -v cargo >/dev/null 2>&1; }; then
echo "== locked browser GPU feature graph and backend owners =="
"$PY" - <<'PY'
import pathlib
import re
import shlex
import subprocess
import sys
import tomllib

root = pathlib.Path('.')
stage = (root / 'deploy/stage-wasm-types.sh').read_text(encoding='utf-8')
deploy = (root / 'deploy/deploy-pages.sh').read_text(encoding='utf-8')
stage_packages = set(re.findall(r'^\s*"([a-z0-9-]+):[^\n"]+"$', stage, re.M))

def build_invocations(source, owner):
    for line in source.splitlines():
        build = re.search(r'\bcargo build\b', line)
        if not build:
            continue
        args = shlex.split(line[build.start():])
        if not any(arg == 'wasm32-unknown-unknown' or arg == '--target=wasm32-unknown-unknown'
                   for arg in args):
            continue
        if '--workspace' in args or '--all' in args:
            raise SystemExit(f'{owner}: browser build may not use --workspace')
        selected = []
        for index, arg in enumerate(args):
            if arg in ('-p', '--package'):
                if index + 1 == len(args):
                    raise SystemExit(f'{owner}: browser build has a bare {arg}')
                selected.append(args[index + 1])
            elif arg.startswith('--package='):
                selected.append(arg.split('=', 1)[1])
        if not selected:
            raise SystemExit(f'{owner}: browser build has no explicit package')
        if '$package' in selected:
            if owner != 'deploy/stage-wasm-types.sh':
                raise SystemExit(f'{owner}: unknown dynamic browser package')
            for package in sorted(stage_packages):
                expanded = [package if item == '$package' else item for item in selected]
                yield expanded
        else:
            yield selected

invocations = list(build_invocations(stage, 'deploy/stage-wasm-types.sh'))
invocations += list(build_invocations(deploy, 'deploy/deploy-pages.sh'))
packages = set(stage_packages)
packages.update(package for selected in invocations for package in selected)
for manifest in (root / 'crates/labs').rglob('Cargo.toml'):
    with manifest.open('rb') as stream:
        packages.add(tomllib.load(stream)['package']['name'])

def features(output):
    return set(re.findall(r'wgpu feature "([^"]+)"', output))

def check(package, resolved):
    return 'webgpu' not in resolved and 'default' not in resolved and (
        not resolved or 'webgl' in resolved
    )

for package in sorted(packages):
    command = ['cargo', 'tree', '-e', 'features', '--target', 'wasm32-unknown-unknown',
               '--locked', '-p', package, '-i', 'wgpu']
    result = subprocess.run(command, capture_output=True, text=True, check=False)
    if result.returncode:
        if 'package ID specification `wgpu` did not match any packages' in result.stderr:
            resolved = set()
        else:
            raise SystemExit(f'{package}: locked feature graph failed: {result.stderr.strip()}')
    else:
        resolved = features(result.stdout)
    if not check(package, resolved):
        raise SystemExit(f'{package}: forbidden browser wgpu features {sorted(resolved)}')
    print(f'{package}: {", ".join(sorted(resolved)) or "no wgpu"}')

# Cargo unifies features within one invocation. Inspect each deploy command's
# complete package set rather than a synthetic union of unrelated commands.
for selected in invocations:
    command = ['cargo', 'tree', '-e', 'features', '--target', 'wasm32-unknown-unknown',
               '--locked', *[part for package in selected for part in ('-p', package)], '-i', 'wgpu']
    result = subprocess.run(command, capture_output=True, text=True, check=False)
    no_wgpu = ('package ID specification `wgpu` did not match any packages' in result.stderr)
    if (result.returncode and not no_wgpu) or not check(
        selected[0] if len(selected) == 1 else 'combined deploy',
        set() if no_wgpu else features(result.stdout)
    ):
        raise SystemExit(f'{selected}: browser build resolves forbidden wgpu features')

assert list(build_invocations('timed_step browser cargo build --target wasm32-unknown-unknown '
                              '--release -p arena -p what-is-this --lib', 'deploy/deploy-pages.sh')) == [['arena', 'what-is-this']]

# A restored wgpu default or any WebGPU feature is rejected for every package.
assert not check('arena', features('wgpu feature "default"\nwgpu feature "webgpu"\n'))
assert not check('what-is-this', features('wgpu feature "webgpu"\n'))

def browser_initializers(source):
    lines = source.splitlines()
    for index, line in enumerate(lines):
        if 'wgpu::Instance::new' not in line:
            continue
        argument = '\n'.join(lines[index:index + 8])
        preceding = '\n'.join(lines[max(0, index - 16):index])
        following = '\n'.join(lines[index:index + 55])
        inline_gl = bool(re.search(r'wgpu::Instance::new\(&wgpu::InstanceDescriptor\s*\{\s*backends:\s*wgpu::Backends::GL', argument))
        named_gl = ('wgpu::Instance::new(&descriptor)' in argument
                    and bool(re.search(r'let descriptor = wgpu::InstanceDescriptor\s*\{\s*backends:\s*wgpu::Backends::GL', preceding)))
        yield (inline_gl or named_gl) and 'info.backend != wgpu::Backend::Gl' in following

assert list(browser_initializers('wgpu::Instance::new(&Default::default());')) == [False]
assert list(browser_initializers('let descriptor = wgpu::InstanceDescriptor { backends: wgpu::Backends::GL };\n'
                                 'wgpu::Instance::new(&wgpu::InstanceDescriptor::default());\n'
                                 'if info.backend != wgpu::Backend::Gl {}')) == [False]
manifest_by_package = {}
for manifest in (root / 'crates').rglob('Cargo.toml'):
    with manifest.open('rb') as stream:
        manifest_by_package[tomllib.load(stream)['package']['name']] = manifest.parent
for package in sorted(packages | {'ember-engine'}):
    directory = manifest_by_package.get(package)
    if directory is None:
        continue
    for owner in (directory / 'src').rglob('*.rs'):
        if owner.name.endswith('_test.rs') or 'tests' in owner.parts or owner.name == 'tests.rs':
            continue
        if not all(browser_initializers(owner.read_text(encoding='utf-8'))):
            raise SystemExit(f'{owner}: browser initialization lacks GL selection or assertion')
print('browser GPU feature graph and GL owners: pass')
PY
fi

if [ "${1:-}" = --features-only ]; then
    exit 0
fi

echo "== exact pinned projects and package metadata =="
if "$PY" - package.json package-lock.json tsconfig.web.json tsconfig.worker.json tsconfig.node.json tsconfig.node-browser.json <<'PY'
import json
import pathlib
import sys

package, lock, web, worker, node, node_browser = [
    json.loads(pathlib.Path(path).read_text(encoding="utf-8")) for path in sys.argv[1:]
]
expected_web = {
    "compilerOptions": {
        "target": "ES2022",
        "module": "ES2022",
        "moduleResolution": "Bundler",
        "lib": ["ES2022", "DOM", "DOM.Iterable"],
        "types": [],
        "strict": True,
        "noUncheckedIndexedAccess": True,
        "exactOptionalPropertyTypes": True,
        "noImplicitOverride": True,
        "noPropertyAccessFromIndexSignature": True,
        "noFallthroughCasesInSwitch": True,
        "useUnknownInCatchVariables": True,
        "verbatimModuleSyntax": True,
        "isolatedModules": True,
        "noImplicitReturns": True,
        "noUnusedLocals": True,
        "noUnusedParameters": True,
        "allowUnreachableCode": False,
        "allowUnusedLabels": False,
        "forceConsistentCasingInFileNames": True,
        "skipLibCheck": False,
        "noEmitOnError": True,
        "sourceMap": False,
        "declaration": False,
        "removeComments": True,
        "newLine": "lf",
        "rootDir": "target/web-generated/ts",
        "outDir": "target/web-generated/js",
    },
    "include": ["target/web-generated/ts/**/*.ts"],
}
expected_worker = {
    "extends": "./tsconfig.web.json",
    "compilerOptions": {
        "lib": ["ES2022", "WebWorker"],
        "rootDir": "target/web-generated/worker-ts",
        "outDir": "target/web-generated/worker-js",
    },
    "include": ["target/web-generated/worker-ts/**/*.ts"],
}
expected_node = {
    "extends": "./tsconfig.web.json",
    "compilerOptions": {
        "module": "Node16",
        "moduleResolution": "Node16",
        "lib": ["ES2022"],
        "types": ["node"],
        "rootDir": "target/web-generated/node-ts",
        "outDir": "target/web-generated/node-js",
    },
    "include": [
        "target/web-generated/node-ts/**/*.mts",
        "target/web-generated/node-ts/**/*.cts",
    ],
    "exclude": [
        "target/web-generated/node-ts/tools/v28/browser-controls.cts",
        "target/web-generated/node-ts/tools/v29/browser-harbor.cts",
        "target/web-generated/node-ts/tools/v29/browser-parkour.cts",
        "target/web-generated/node-ts/tools/league/bindings-smoke.cts",
        "target/web-generated/node-ts/tools/league/visual-v4.cts",
        "target/web-generated/node-ts/tools/league/ui-v3-smoke.cts",
        "target/web-generated/node-ts/tools/league/ui-v2-smoke.cts",
        "target/web-generated/node-ts/tools/league/trailer-gameplay.cts",
        "target/web-generated/node-ts/tools/league/public-smoke.cts",
        "target/web-generated/node-ts/tools/league/landing-smoke.cts",
        "target/web-generated/node-ts/tools/league/draft-race.cts",
        "target/web-generated/node-ts/tools/league/combat-gallery.cts",
        "target/web-generated/node-ts/tools/league/browser.cts",
        "target/web-generated/node-ts/tools/league/browser-types.cts",
        "target/web-generated/node-ts/tools/v31/browser-grips.cts",
        "target/web-generated/node-ts/tools/v31/browser-killshot.cts",
    ],
}
expected_node_browser = {
    "extends": "./tsconfig.node.json",
    "compilerOptions": {"lib": ["ES2022", "DOM", "DOM.Iterable"]},
    "include": [
        "target/web-generated/node-ts/tools/v28/browser-controls.cts",
        "target/web-generated/node-ts/tools/v29/browser-harbor.cts",
        "target/web-generated/node-ts/tools/v29/browser-parkour.cts",
        "target/web-generated/node-ts/tools/league/bindings-smoke.cts",
        "target/web-generated/node-ts/tools/league/visual-v4.cts",
        "target/web-generated/node-ts/tools/league/ui-v3-smoke.cts",
        "target/web-generated/node-ts/tools/league/ui-v2-smoke.cts",
        "target/web-generated/node-ts/tools/league/trailer-gameplay.cts",
        "target/web-generated/node-ts/tools/league/public-smoke.cts",
        "target/web-generated/node-ts/tools/league/landing-smoke.cts",
        "target/web-generated/node-ts/tools/league/draft-race.cts",
        "target/web-generated/node-ts/tools/league/combat-gallery.cts",
        "target/web-generated/node-ts/tools/league/browser.cts",
        "target/web-generated/node-ts/tools/league/browser-types.cts",
        "target/web-generated/node-ts/tools/v31/browser-grips.cts",
        "target/web-generated/node-ts/tools/v31/browser-killshot.cts",
    ],
    "exclude": [],
}
if web != expected_web or worker != expected_worker or node != expected_node or node_browser != expected_node_browser:
    raise SystemExit(1)
if package.get("packageManager") != "npm@11.19.0":
    raise SystemExit(1)
if package.get("engines") != {"node": "24.20.0"}:
    raise SystemExit(1)
if package.get("devDependencies") != {
    "@types/node": "24.13.4",
    "typescript": "5.9.3",
}:
    raise SystemExit(1)
if set(package.get("scripts", {}).values()) != {
    "tsc -p tsconfig.web.json --noEmit",
    "tsc -p tsconfig.worker.json --noEmit",
    "tsc -p tsconfig.node.json --noEmit",
    "tsc -p tsconfig.node-browser.json --noEmit",
}:
    raise SystemExit(1)
packages = lock.get("packages", {})
if packages.get("node_modules/typescript", {}).get("version") != "5.9.3":
    raise SystemExit(1)
if packages.get("node_modules/@types/node", {}).get("version") != "24.13.4":
    raise SystemExit(1)
PY
then
    ok "package metadata and all four TypeScript projects are exact"
else
    bad "package metadata or a TypeScript project differs from the pinned contract"
fi

echo "== no tracked generated or naked TypeScript outputs =="
while IFS= read -r -d '' path; do
    case "$path" in
        target/*) bad "tracked target output: $path" ;;
        *.d.ts) bad "tracked declaration output: $path" ;;
        *.ts.j2|*.mts.j2|*.cts.j2) ;;
        *.ts|*.mts|*.cts) bad "tracked TypeScript outside a template: $path" ;;
    esac
done < <(git ls-files -z)
ok "tracked outputs were inspected"

echo "== converted modules have no tracked JavaScript twin =="
converted_javascript=(
    web/hosts.js
    web/loader.js
    web/wasm-progress.js
    web/hub.js
    web/games/arena/landing.js
    web/games/league/landing.js
    web/labs/heap/index.js
    web/labs/heap/bench.js
    web/labs/heap/spike.js
    web/labs/layer/index.js
    web/hosts.test.mjs
    web/loader.test.mjs
    web/wasm-progress.test.mjs
    deploy/check-hosts.mjs
    deploy/check-hosts.test.mjs
    web/games/fire/v2/race.js
    web/games/fire/v2/garage.js
    web/games/kings/v1/main.js
    web/games/league/v4/ui.js
    web/games/arena/v31/settings.js
    web/games/arena/v31/rumble.js
    web/games/arena/v31/main.js
    web/games/end-game/v12/main.js
    web/games/end-game/v12/dialogue.js
    web/games/end-game/v12/castle-audio.js
    web/games/end-game/v12/castle-ui.js
    web/games/end-game/v12/quality.js
    web/games/end-game/v12/voice-lines.js
    tools/v29/release-book.cjs
    tools/v29/release-book.test.cjs
    tools/v28/browser-controls.cjs
    tools/v28/public-release.cjs
    tools/v28/settings.test.cjs
    tools/v29/browser-harbor.cjs
    tools/v29/browser-parkour.cjs
    tools/v29/network-parkour.cjs
    tools/v29/public-release.cjs
    tools/v29/publish-arena.cjs
    tools/v29/settings.test.cjs
    tools/v30/browser-killshot.cjs
    tools/v30/browser-supplies.cjs
    tools/v30/network-killshot.cjs
    tools/v30/public-release.cjs
    tools/v30/publish-arena.cjs
    tools/v30/release-book.cjs
    tools/v30/release-book.test.cjs
    tools/v30/release-scope.cjs
    tools/v30/release-scope.test.cjs
    tools/v30/settings.test.cjs
    web/labs/julibrot/lab.js
    web/labs/julibrot/main.js
    web/labs/julibrot/worker.js
    web/labs/julibrot/drive.js
    deploy/tests/fixtures/julibrot-main-boot.mjs
    tools/league/publish-host.cjs
    tools/league/preview.cjs
    tools/league/publish.cjs
    tools/league/prove-live.cjs
    tools/league/publish-landing.cjs
    tools/league/prove-landing.cjs
    tools/league/deployment.test.cjs
    tools/league/landing-publish.test.cjs
    tools/league/server-compatibility.test.cjs
    tools/league/landing-smoke.cjs
    tools/league/ui-v3-smoke.cjs
    tools/league/draft-race.cjs
    tools/league/public-smoke.cjs
    tools/league/bindings-smoke.cjs
    tools/league/ui-v2-smoke.cjs
    tools/league/visual-v4.cjs
    tools/league/trailer-gameplay.cjs
    tools/league/combat-gallery.cjs
    tools/league/browser.cjs
    tools/trailer/make-captions.cjs
    tools/trailer/title-card.cjs
    tools/trailer/contact-sheet.cjs
    tools/v24/network-smoke.cjs
    tools/v25/network-harbor.cjs
    tools/v22/browser-environment-smoke.cjs
    tools/v23/browser-grips.cjs
    tools/trailer/probe-look.cjs
    tools/v25/browser-harbor.cjs
    tools/trailer/capture-gameplay.cjs
    tools/v24/browser-ads.cjs
    tools/v31/shotgun-events.cjs
    tools/v31/shotgun-events.test.cjs
    tools/v31/network-shotgun.cjs
    assets/end-game/v10/voice-lines.js
    tools/v31/release-book.cjs
    tools/v31/release-book.test.cjs
    tools/v31/release-scope.cjs
    tools/v31/release-scope.test.cjs
    tools/v31/publish-arena.cjs
    tools/v31/public-release.cjs
    tools/v31/settings.test.cjs
    tools/v31/build_shotgun.cjs
    tools/v31/browser-grips.cjs
    tools/v31/browser-killshot.cjs
)
for path in "${converted_javascript[@]}"; do
    if [ -n "$(git ls-files -- "$path")" ]; then
        bad "converted JavaScript remains tracked: $path"
    fi
done
frozen_javascript=0
while IFS= read -r path; do
    case "$path" in
        web/games/*/v*/*|web/labs/*|tools/*) frozen_javascript=$((frozen_javascript + 1)) ;;
    esac
done < <(git ls-files '*.js' '*.mjs' '*.cjs')
[ "$frozen_javascript" -gt 0 ] || bad "the frozen JavaScript allowlist matched no files"
ok "converted names are absent and the phase allowlist preserves $frozen_javascript frozen files"

no_inline_pages=(
    "web/index.html|  <script type=\"module\" src=\"./hub.js\"></script>"
    "web/games/kings/v1/index.html|  <script type=\"module\">import './main.js?v=1';</script>"
    "web/games/league/v4/index.html|  <script type=\"module\">import './ui.js?v=1';</script>"
    "web/games/arena/v31/index.html|  <script type=\"module\">import './main.js?v=1';</script>"
    "web/games/what-is-this/v1/index.html|  <script type=\"module\">import \"./main.js?v=1\";</script>"
    "web/labs/julibrot/drive.html|  <script type=\"module\" src=\"./drive.js?v=1\"></script>"
    "web/labs/heap/index.html|  <script type=\"module\" src=\"./index.js?v=10\"></script>"
    "web/labs/heap/bench.html|  <script type=\"module\" src=\"./bench.js?v=3\"></script>"
    "web/labs/heap/spike.html|  <script type=\"module\" src=\"./spike.js?v=spike-1\"></script>"
    "web/labs/layer/index.html|  <script type=\"module\" src=\"./index.js?v=5\"></script>"
)
for specification in "${no_inline_pages[@]}"; do
    page="${specification%%|*}"
    bootstrap="${specification#*|}"
    if "$PY" - "$page" "$bootstrap" <<'PY'
import pathlib, sys
text = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")
raise SystemExit(0 if text.lower().count("<script") == 1 and text.splitlines().count(sys.argv[2]) == 1 else 1)
PY
    then
        ok "$page carries only its stamped module bootstrap"
    else
        bad "$page contains inline script beyond its stamped module bootstrap"
    fi
done

skip_execution() {
    local reason="$1"
    if [ "${EMBER_TYPED_WEB_REQUIRED:-}" = 1 ]; then
        echo "ERROR: $reason; typed web execution is required" >&2
        exit 1
    fi
    echo "SKIP: $reason; typed web execution not run"
    summary typescript
    exit 0
}

if ! command -v node >/dev/null 2>&1; then
    skip_execution "node absent"
fi
NODE_MODULES_DIR="${EMBER_TYPED_WEB_NODE_MODULES_DIR:-node_modules}"
if [ ! -x "$NODE_MODULES_DIR/.bin/tsc" ]; then
    skip_execution "node_modules absent"
fi
if ! bash deploy/check-toolchain.sh >/dev/null 2>&1; then
    skip_execution "toolchain version mismatch"
fi
if ! wasm_types_check="$(bash deploy/stage-wasm-types.sh --check 2>&1)"; then
    skip_execution "$wasm_types_check"
fi
if missing_render="$(bash deploy/stage-wasm-types.sh --prebuilt "missing-render-$$" 2>&1)"; then
    bad "staging accepted a source without rendered templates"
elif [[ "$missing_render" == *"render templates for missing-render-$$"* ]]; then
    ok "staging refuses a source that was not rendered first"
else
    bad "staging failed for an unrelated reason: $missing_render"
fi

bash deploy/check-toolchain.sh

TMP="$(mktemp -d -t ember-typescript-test-XXXXXX)"
SOURCE_ID="typescript-test"
SCOPED="target/web-generated/$SOURCE_ID"
PICK_IMPORT_ASSIGNMENT="target/web-generated/node-ts/pick-import-assignment"
trap 'rm -rf "$TMP" "$PICK_IMPORT_ASSIGNMENT"' EXIT

hash_tree() {
    (cd "$SCOPED" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum)
}

source_ast_gate() {
    node - "$@" <<'NODE'
const fs = require('node:fs');
const path = require('node:path');
const ts = require('typescript');

const onlyLiteralRequires = process.argv[2] === '--literal-requires-only';
const files = process.argv.slice(onlyLiteralRequires ? 3 : 2);
const failures = [];
const checkedDeclarations = new Set();
const isBrowserTool = file => /(^|[/\\])tools[/\\].*\.browser\.ts$/.test(file);
const browserFiles = files.filter(isBrowserTool);
const browserProgram = browserFiles.length ? ts.createProgram(browserFiles, {
  target: ts.ScriptTarget.ES2022,
  module: ts.ModuleKind.NodeNext,
  moduleResolution: ts.ModuleResolutionKind.NodeNext,
  noEmit: true,
  skipLibCheck: true,
}) : null;
const browserChecker = browserProgram?.getTypeChecker();

function renderedLocation(source, position) {
  const point = source.getLineAndCharacterOfPosition(position);
  return `${source.fileName}:${point.line + 1}:${point.character + 1}`;
}

function failure(source, position, message) {
  const point = source.getLineAndCharacterOfPosition(position);
  const renderedLine = point.line + 1;
  const column = point.character + 1;
  const mapPath = `${source.fileName}.map.json`;
  if (fs.existsSync(mapPath)) {
    const lineMap = JSON.parse(fs.readFileSync(mapPath, 'utf8'));
    const templateLine = lineMap.lines[point.line];
    if (Number.isInteger(templateLine)) {
      return `${lineMap.template_path}(${templateLine},${column}): ${message} `
        + `[rendered ${lineMap.rendered_path}(${renderedLine},${column})]`;
    }
  }
  return `${renderedLocation(source, position)}: ${message}`;
}

function reject(source, node, message) {
  failures.push(failure(source, node.getStart(source), message));
}

function unwrap(expression) {
  let current = expression;
  while (ts.isParenthesizedExpression(current)) current = current.expression;
  return current;
}

function memberName(node) {
  if (ts.isPropertyAccessExpression(node)) return node.name.text;
  if (ts.isElementAccessExpression(node) && node.argumentExpression
    && ts.isStringLiteralLike(node.argumentExpression)) return node.argumentExpression.text;
  return null;
}

function directNavigator(node) {
  let expression = node;
  while (ts.isParenthesizedExpression(expression) || ts.isAsExpression(expression)
    || ts.isSatisfiesExpression(expression) || ts.isTypeAssertionExpression(expression)
    || ts.isNonNullExpression(expression)) expression = expression.expression;
  if (ts.isIdentifier(expression)) return expression.text === 'navigator';
  return memberName(expression) === 'navigator'
    && ts.isIdentifier(expression.expression)
    && ['window', 'globalThis', 'self'].includes(expression.expression.text);
}

function declarationCandidates(sourcePath, specifier) {
  const resolved = path.resolve(path.dirname(sourcePath), specifier);
  const extension = path.extname(resolved);
  const stem = extension ? resolved.slice(0, -extension.length) : resolved;
  return [`${stem}.d.ts`, `${stem}.d.mts`, `${stem}.d.cts`];
}

function scanWasmDeclaration(declaration, importedNames, origin) {
  const selection = importedNames === null ? '*' : [...importedNames].sort().join(',');
  const checkedKey = `${declaration}\0${selection}`;
  if (checkedDeclarations.has(checkedKey) || !fs.existsSync(declaration)) return;
  checkedDeclarations.add(checkedKey);
  const text = fs.readFileSync(declaration, 'utf8');
  const source = ts.createSourceFile(declaration, text, ts.ScriptTarget.ES2022, true);
  const declarations = new Map();
  const bindings = new Map();
  const starExports = [];
  function add(map, name, value) {
    const entries = map.get(name) || [];
    entries.push(value);
    map.set(name, entries);
  }
  function moduleText(statement) {
    return statement.moduleSpecifier && ts.isStringLiteralLike(statement.moduleSpecifier)
      ? statement.moduleSpecifier.text
      : null;
  }
  for (const statement of source.statements) {
    // A referenced name may be declared only inside a same-file global
    // augmentation. Index those declarations without scanning unrelated
    // ambient declarations when an ordinary platform type is referenced.
    if (ts.isModuleDeclaration(statement) && statement.name.text === 'global'
      && statement.body && ts.isModuleBlock(statement.body)) {
      for (const ambient of statement.body.statements) {
        if (ambient.name && ts.isIdentifier(ambient.name)) {
          add(declarations, ambient.name.text, ambient);
        }
      }
    }
    if (ts.isVariableStatement(statement)) {
      for (const declarationNode of statement.declarationList.declarations) {
        if (ts.isIdentifier(declarationNode.name)) add(declarations, declarationNode.name.text, declarationNode);
      }
    } else if (statement.name && ts.isIdentifier(statement.name)) {
      add(declarations, statement.name.text, statement);
    }
    if (ts.isImportDeclaration(statement) && statement.importClause) {
      const specifier = moduleText(statement);
      if (!specifier) continue;
      const clause = statement.importClause;
      if (clause.name) add(bindings, clause.name.text, { specifier, imported: null });
      if (clause.namedBindings && ts.isNamespaceImport(clause.namedBindings)) {
        add(bindings, clause.namedBindings.name.text, { specifier, imported: null });
      } else if (clause.namedBindings) {
        for (const element of clause.namedBindings.elements) {
          add(bindings, element.name.text, {
            specifier,
            imported: (element.propertyName || element.name).text,
          });
        }
      }
    }
    if (ts.isExportDeclaration(statement)) {
      const specifier = moduleText(statement);
      if (!statement.exportClause) {
        if (specifier) starExports.push(specifier);
      } else if (ts.isNamespaceExport(statement.exportClause)) {
        add(bindings, statement.exportClause.name.text, { specifier, imported: null });
      } else {
        for (const element of statement.exportClause.elements) {
          const target = (element.propertyName || element.name).text;
          add(bindings, element.name.text, specifier
            ? { specifier, imported: target }
            : { local: target });
        }
      }
    }
  }
  const visited = new Set();
  const visitedNames = new Set();
  function scanExternal(specifier, names) {
    let found = false;
    for (const candidate of declarationCandidates(declaration, specifier)) {
      if (!fs.existsSync(candidate)) continue;
      found = true;
      scanWasmDeclaration(candidate, names, origin);
    }
    if (!found) visit(source);
  }
  function visitNamed(name, required = false) {
    if (visitedNames.has(name)) return;
    visitedNames.add(name);
    let found = false;
    for (const candidate of declarations.get(name) || []) {
      found = true;
      visit(candidate);
    }
    for (const binding of bindings.get(name) || []) {
      found = true;
      if (binding.local) visitNamed(binding.local);
      else scanExternal(binding.specifier, binding.imported === null ? null : new Set([binding.imported]));
    }
    if (!found && starExports.length) {
      found = true;
      for (const specifier of starExports) scanExternal(specifier, new Set([name]));
    }
    // A selected export must exist in this declaration. A referenced name
    // absent from it can instead be ambient (for example Promise or a DOM
    // constructor); TypeScript resolves that name during the compiler gate.
    if (!found && required) visit(source);
  }
  function visitEntityName(name) {
    if (ts.isIdentifier(name)) {
      visitNamed(name.text);
    } else if (ts.isQualifiedName(name)) {
      if (ts.isIdentifier(name.left)) {
        const namespaceBindings = bindings.get(name.left.text) || [];
        if (namespaceBindings.length) {
          for (const binding of namespaceBindings) {
            if (binding.local) visitNamed(binding.local);
            else scanExternal(binding.specifier, new Set([name.right.text]));
          }
        } else {
          visitNamed(name.left.text);
        }
      } else {
        visitEntityName(name.left);
      }
    }
  }
  function visitHeritageExpression(expression) {
    if (ts.isIdentifier(expression)) {
      visitNamed(expression.text);
    } else if (ts.isPropertyAccessExpression(expression)
      && ts.isIdentifier(expression.expression)) {
      const namespaceBindings = bindings.get(expression.expression.text) || [];
      if (namespaceBindings.length) {
        for (const binding of namespaceBindings) {
          if (binding.local) visitNamed(binding.local);
          else scanExternal(binding.specifier, new Set([expression.name.text]));
        }
      } else {
        visit(source);
      }
    } else {
      visit(source);
    }
  }
  function visit(node) {
    if (visited.has(node)) return;
    visited.add(node);
    if (node.kind === ts.SyntaxKind.AnyKeyword) {
      reject(
        origin.source,
        origin.node,
        `wasm declaration exposes AnyKeyword at ${renderedLocation(source, node.getStart(source))}`,
      );
    }
    if (ts.isTypeReferenceNode(node)) {
      visitEntityName(node.typeName);
    }
    if (ts.isTypeQueryNode(node)) {
      visitEntityName(node.exprName);
    }
    if (ts.isExpressionWithTypeArguments(node)) {
      visitHeritageExpression(node.expression);
    }
    if (ts.isImportEqualsDeclaration(node)) {
      const reference = node.moduleReference;
      if (ts.isExternalModuleReference(reference)
        && reference.expression && ts.isStringLiteralLike(reference.expression)) {
        scanExternal(reference.expression.text, null);
      } else if (ts.isIdentifier(reference) || ts.isQualifiedName(reference)) {
        visitEntityName(reference);
      } else {
        visit(source);
      }
    }
    if (ts.isImportTypeNode(node) && ts.isLiteralTypeNode(node.argument)
      && ts.isStringLiteralLike(node.argument.literal)) {
      const names = node.qualifier && ts.isIdentifier(node.qualifier)
        ? new Set([node.qualifier.text])
        : null;
      scanExternal(node.argument.literal.text, names);
    }
    if (ts.isExportDeclaration(node) && node.moduleSpecifier
      && ts.isStringLiteralLike(node.moduleSpecifier)) {
      if (!node.exportClause || ts.isNamespaceExport(node.exportClause)) {
        scanExternal(node.moduleSpecifier.text, null);
      } else {
        for (const element of node.exportClause.elements) {
          scanExternal(
            node.moduleSpecifier.text,
            new Set([(element.propertyName || element.name).text]),
          );
        }
      }
    }
    ts.forEachChild(node, visit);
  }
  // Ambient names need no local declaration, but a same-file global or
  // module augmentation can expose an unsafe type without a top-level name.
  for (const statement of source.statements) {
    if (ts.isModuleDeclaration(statement)
      && ((statement.flags & ts.NodeFlags.GlobalAugmentation) !== 0
        || ts.isStringLiteral(statement.name))) visit(statement);
  }
  if (importedNames === null) visit(source);
  else for (const name of importedNames) visitNamed(name, true);
}

function namedImports(node) {
  const clause = node.importClause;
  if (!clause || clause.name || !clause.namedBindings || ts.isNamespaceImport(clause.namedBindings)) {
    return null;
  }
  return new Set(clause.namedBindings.elements.map(
    (element) => (element.propertyName || element.name).text,
  ));
}

function checkSpecifier(source, node, specifier, importedNames = null) {
  if (!specifier.startsWith('./') && !specifier.startsWith('../')) return;
  const bare = specifier.split(/[?#]/, 1)[0];
  const extension = path.posix.extname(bare);
  if (!extension) reject(source, node, 'relative import must name an emitted extension');
  if (['.ts', '.mts', '.cts'].includes(extension)) {
    reject(source, node, 'relative import names a TypeScript source extension');
  }
  for (const declaration of declarationCandidates(source.fileName, bare)) {
    if (declaration.split(path.sep).includes('wasm')) {
      scanWasmDeclaration(declaration, importedNames, { source, node });
    }
  }
}

function checkImportEqualsTarget(source, node) {
  const reference = node.moduleReference;
  if (ts.isExternalModuleReference(reference)
    && reference.expression && ts.isStringLiteralLike(reference.expression)) {
    checkSpecifier(source, reference.expression, reference.expression.text);
    return;
  }
  if (!ts.isIdentifier(reference) && !ts.isQualifiedName(reference)) return;
  let root = reference;
  let selected = null;
  while (ts.isQualifiedName(root)) {
    selected = selected || root.right.text;
    root = root.left;
  }
  if (!ts.isIdentifier(root)) return;
  for (const statement of source.statements) {
    if (ts.isImportEqualsDeclaration(statement) && statement !== node
      && statement.name.text === root.text) {
      checkImportEqualsTarget(source, statement);
    }
    if (ts.isImportDeclaration(statement) && statement.importClause
      && statement.moduleSpecifier && ts.isStringLiteralLike(statement.moduleSpecifier)) {
      const bindings = statement.importClause.namedBindings;
      if (bindings && ts.isNamespaceImport(bindings) && bindings.name.text === root.text) {
        checkSpecifier(
          source,
          statement.moduleSpecifier,
          statement.moduleSpecifier.text,
          selected === null ? null : new Set([selected]),
        );
      }
    }
  }
}

function shadowsPick(source) {
  let shadowed = false;
  function visit(node) {
    const namedDeclaration = ts.isTypeAliasDeclaration(node)
      || ts.isInterfaceDeclaration(node)
      || ts.isClassDeclaration(node)
      || ts.isFunctionDeclaration(node)
      || ts.isEnumDeclaration(node)
      || ts.isModuleDeclaration(node)
      || ts.isTypeParameterDeclaration(node)
      || ts.isVariableDeclaration(node);
    const importedBinding = ts.isImportClause(node)
      || ts.isImportSpecifier(node)
      || ts.isNamespaceImport(node)
      || ts.isImportEqualsDeclaration(node);
    if ((namedDeclaration || importedBinding)
      && node.name && ts.isIdentifier(node.name) && node.name.text === 'Pick') {
      shadowed = true;
      return;
    }
    ts.forEachChild(node, visit);
  }
  visit(source);
  return shadowed;
}

function importTypeNames(node, pickIsShadowed) {
  if (node.qualifier && ts.isIdentifier(node.qualifier)) return new Set([node.qualifier.text]);
  const parent = node.parent;
  if (!ts.isTypeReferenceNode(parent) || !ts.isIdentifier(parent.typeName)
    || parent.typeName.text !== 'Pick' || parent.typeArguments?.[0] !== node
    || pickIsShadowed) return null;
  const selection = parent.typeArguments[1];
  const names = new Set();
  function collect(candidate) {
    if (ts.isLiteralTypeNode(candidate) && ts.isStringLiteralLike(candidate.literal)) {
      names.add(candidate.literal.text);
      return true;
    }
    if (ts.isUnionTypeNode(candidate)) return candidate.types.every(collect);
    return false;
  }
  return selection && collect(selection) && names.size ? names : null;
}

function checkBrowserCallbacks(source) {
  const moduleSymbol = browserChecker.getSymbolAtLocation(source);
  if (!moduleSymbol) {
    reject(source, source, 'browser callback module has no resolvable exports');
    return;
  }
  function moduleScoped(declaration) {
    let parent = declaration.parent;
    while (parent && parent !== source) {
      if (ts.isFunctionLike(parent)) return false;
      parent = parent.parent;
    }
    return parent === source;
  }
  function importBinding(declaration) {
    let parent = declaration;
    while (parent && parent !== source) {
      if (ts.isImportDeclaration(parent) || ts.isImportEqualsDeclaration(parent)) return true;
      parent = parent.parent;
    }
    return false;
  }
  function ambientBinding(declaration) {
    for (let parent = declaration; parent && parent !== source; parent = parent.parent) {
      if (ts.getCombinedModifierFlags(parent) & ts.ModifierFlags.Ambient) return true;
    }
    return false;
  }
  function propertyName(node) {
    const parent = node.parent;
    return (ts.isPropertyAccessExpression(parent) && parent.name === node)
      || (ts.isPropertyAssignment(parent) && parent.name === node)
      || (ts.isMethodDeclaration(parent) && parent.name === node)
      || (ts.isPropertyDeclaration(parent) && parent.name === node)
      || (ts.isBindingElement(parent) && parent.propertyName === node);
  }
  function visitCallback(node) {
    if (ts.isTypeNode(node)) return;
    if (ts.isIdentifier(node) && !propertyName(node)) {
      const symbol = ts.isShorthandPropertyAssignment(node.parent) && node.parent.name === node
        ? browserChecker.getShorthandAssignmentValueSymbol(node.parent)
        : browserChecker.getSymbolAtLocation(node);
      const declaration = symbol?.declarations?.find(item =>
        item.getSourceFile() === source && moduleScoped(item) && !ambientBinding(item));
      if (declaration) {
        const kind = importBinding(declaration) ? 'value import' : 'module-scope value';
        reject(source, node, `browser callback captures ${kind} ${node.text}`);
      }
    }
    ts.forEachChild(node, visitCallback);
  }
  for (const exported of browserChecker.getExportsOfModule(moduleSymbol)) {
    const target = (exported.flags & ts.SymbolFlags.Alias)
      ? browserChecker.getAliasedSymbol(exported) : exported;
    if (!(target.flags & ts.SymbolFlags.Value)) continue;
    const declarations = target.declarations || [];
    if (!declarations.length)
      reject(source, source, `browser callback value export ${exported.name} has no declaration`);
    for (const declaration of declarations) {
      if (declaration.getSourceFile() !== source) {
        reject(source, source, `browser callback value export ${exported.name} resolves outside its module`);
      } else if (ts.isFunctionDeclaration(declaration) && declaration.body) {
        for (const parameter of declaration.parameters) {
          if (parameter.initializer) visitCallback(parameter.initializer);
        }
        visitCallback(declaration.body);
      } else if (ts.isVariableDeclaration(declaration) && declaration.initializer
        && (ts.isArrowFunction(declaration.initializer)
          || ts.isFunctionExpression(declaration.initializer))) {
        for (const parameter of declaration.initializer.parameters) {
          if (parameter.initializer) visitCallback(parameter.initializer);
        }
        visitCallback(declaration.initializer.body);
      } else {
        reject(source, declaration, `browser callback value export ${exported.name} has unsupported form`);
      }
    }
  }
}

function scan(file) {
  const text = fs.readFileSync(file, 'utf8');
  const source = isBrowserTool(file)
    ? browserProgram.getSourceFile(file)
    : ts.createSourceFile(file, text, ts.ScriptTarget.ES2022, true);
  if (!source) throw new Error(`browser callback source is missing from the TypeScript program: ${file}`);
  if (onlyLiteralRequires) {
    function visitLiteralRequires(node) {
      if (ts.isCallExpression(node) && ts.isIdentifier(node.expression)
        && node.expression.text === 'require' && node.arguments.length === 1
        && ts.isStringLiteralLike(node.arguments[0])) {
        reject(source, node, 'literal require must use typed import assignment');
      }
      ts.forEachChild(node, visitLiteralRequires);
    }
    visitLiteralRequires(source);
    return;
  }
  if (isBrowserTool(file)) checkBrowserCallbacks(source);
  const pickIsShadowed = shadowsPick(source);
  const typeAliases = new Map();
  const interfaces = new Map();
  const callables = new Map();
  function collectDeclarations(node) {
    if (ts.isTypeAliasDeclaration(node)) typeAliases.set(node.name.text, node.type);
    if (ts.isInterfaceDeclaration(node)) interfaces.set(node.name.text, node);
    if (ts.isFunctionDeclaration(node) && node.name) callables.set(node.name.text, node);
    if (ts.isVariableDeclaration(node) && ts.isIdentifier(node.name)
      && node.initializer
      && (ts.isArrowFunction(node.initializer) || ts.isFunctionExpression(node.initializer))) {
      callables.set(node.name.text, node.initializer);
    }
    ts.forEachChild(node, collectDeclarations);
  }
  collectDeclarations(source);
  function isUnknownType(node) {
    return node?.kind === ts.SyntaxKind.UnknownKeyword;
  }
  function isPromiseUnknown(node, seen = new Set()) {
    if (!node) return false;
    if (ts.isParenthesizedTypeNode(node)) return isPromiseUnknown(node.type, seen);
    if (!ts.isTypeReferenceNode(node) || !ts.isIdentifier(node.typeName)) return false;
    if (node.typeName.text === 'Promise') {
      return node.typeArguments?.length === 1 && isUnknownType(node.typeArguments[0]);
    }
    if (seen.has(node.typeName.text)) return false;
    const alias = typeAliases.get(node.typeName.text);
    if (!alias) return false;
    seen.add(node.typeName.text);
    return isPromiseUnknown(alias, seen);
  }
  function functionTypeReturnsPromiseUnknown(node, seen = new Set()) {
    if (!node) return false;
    if (ts.isParenthesizedTypeNode(node)) {
      return functionTypeReturnsPromiseUnknown(node.type, seen);
    }
    if (ts.isFunctionTypeNode(node)) return isPromiseUnknown(node.type);
    if (!ts.isTypeReferenceNode(node) || !ts.isIdentifier(node.typeName)
      || seen.has(node.typeName.text)) return false;
    const alias = typeAliases.get(node.typeName.text);
    if (!alias) return false;
    seen.add(node.typeName.text);
    return functionTypeReturnsPromiseUnknown(alias, seen);
  }
  function contextualPropertyReturnsPromiseUnknown(fn) {
    let property = fn.parent;
    while (ts.isParenthesizedExpression(property) || ts.isConditionalExpression(property)
      || ts.isAsExpression(property)) property = property.parent;
    if (!ts.isPropertyAssignment(property)) return false;
    const propertyName = ts.isIdentifier(property.name) || ts.isStringLiteralLike(property.name)
      ? property.name.text
      : null;
    if (propertyName === null) return false;
    let owner = property.parent;
    while (owner && !ts.isFunctionLike(owner)) owner = owner.parent;
    if (!owner?.type || !ts.isTypeReferenceNode(owner.type)
      || !ts.isIdentifier(owner.type.typeName)) return false;
    const declaration = interfaces.get(owner.type.typeName.text);
    if (!declaration) return false;
    for (const member of declaration.members) {
      if (!ts.isPropertySignature(member) || !member.type || !member.name) continue;
      const memberName = ts.isIdentifier(member.name) || ts.isStringLiteralLike(member.name)
        ? member.name.text
        : null;
      if (memberName === propertyName && functionTypeReturnsPromiseUnknown(member.type)) return true;
    }
    return false;
  }
  function callableReturnsPromiseUnknown(fn) {
    if (fn.type && isPromiseUnknown(fn.type)) return true;
    const parent = fn.parent;
    if (ts.isVariableDeclaration(parent)
      && functionTypeReturnsPromiseUnknown(parent.type)) return true;
    return contextualPropertyReturnsPromiseUnknown(fn);
  }
  function directFunctionResult(node, fn) {
    let current = node;
    while (current.parent && (ts.isAwaitExpression(current.parent)
      || ts.isParenthesizedExpression(current.parent)
      || ts.isAsExpression(current.parent))) current = current.parent;
    if (fn.body === current) return true;
    return ts.isReturnStatement(current.parent) && current.parent.expression === current;
  }
  function argumentAcceptsUnknown(call, expression) {
    if (!ts.isIdentifier(call.expression)) return false;
    const callable = callables.get(call.expression.text);
    if (!callable) return false;
    const index = call.arguments.indexOf(expression);
    return index >= 0 && isUnknownType(callable.parameters[index]?.type);
  }
  function nonLiteralImportIsNarrowed(call) {
    let current = call;
    let awaited = false;
    while (current.parent) {
      const parent = current.parent;
      if (ts.isAwaitExpression(parent)) {
        awaited = true;
        current = parent;
        continue;
      }
      if (ts.isParenthesizedExpression(parent)) {
        current = parent;
        continue;
      }
      if (ts.isAsExpression(parent)) {
        if (awaited && isUnknownType(parent.type)) return true;
        current = parent;
        continue;
      }
      if (awaited && ts.isVariableDeclaration(parent) && parent.initializer === current) {
        return isUnknownType(parent.type);
      }
      if (awaited && ts.isCallExpression(parent) && argumentAcceptsUnknown(parent, current)) {
        return true;
      }
      break;
    }
    let owner = call.parent;
    while (owner && !ts.isFunctionLike(owner)) owner = owner.parent;
    return !!owner && directFunctionResult(call, owner) && callableReturnsPromiseUnknown(owner);
  }
  for (const match of text.matchAll(/@ts-(?:ignore|expect-error)/g)) {
    const position = match.index === undefined ? 0 : match.index;
    failures.push(failure(source, position, `forbidden directive ${match[0]}`));
  }
  function visit(node) {
    if (node.kind === ts.SyntaxKind.AnyKeyword) reject(source, node, 'forbidden AnyKeyword');
    if (memberName(node) === 'gpu' && directNavigator(node.expression)) {
      reject(source, node, 'direct navigator.gpu access is forbidden in browser source');
    }
    if (ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.InKeyword
      && ts.isStringLiteralLike(node.left) && node.left.text === 'gpu'
      && directNavigator(node.right)) {
      reject(source, node, "'gpu' in navigator is forbidden in browser source");
    }
    if (ts.isCallExpression(node) && memberName(node.expression) === 'getContext'
      && node.arguments.length > 0 && ts.isStringLiteralLike(node.arguments[0])
      && node.arguments[0].text.toLowerCase() === 'webgpu') {
      reject(source, node, "getContext('webgpu') is forbidden in browser source");
    }
    if (ts.isAsExpression(node)) {
      const inner = unwrap(node.expression);
      if (ts.isAsExpression(inner) && inner.type.kind === ts.SyntaxKind.UnknownKeyword) {
        reject(source, node, 'double assertion through unknown');
      }
    }
    if (ts.isImportDeclaration(node)
      && node.moduleSpecifier && ts.isStringLiteralLike(node.moduleSpecifier)) {
      checkSpecifier(source, node.moduleSpecifier, node.moduleSpecifier.text, namedImports(node));
    }
    if (ts.isImportEqualsDeclaration(node)) checkImportEqualsTarget(source, node);
    if (ts.isCallExpression(node) && ts.isIdentifier(node.expression)
      && node.expression.text === 'require' && node.arguments.length === 1
      && ts.isStringLiteralLike(node.arguments[0])) {
      reject(source, node, 'literal require must use typed import assignment');
    }
    if (ts.isExportDeclaration(node)
      && node.moduleSpecifier && ts.isStringLiteralLike(node.moduleSpecifier)) {
      checkSpecifier(source, node.moduleSpecifier, node.moduleSpecifier.text);
    }
    if (ts.isCallExpression(node) && node.expression.kind === ts.SyntaxKind.ImportKeyword) {
      if (node.arguments.length === 1 && ts.isStringLiteralLike(node.arguments[0])) {
        checkSpecifier(source, node.arguments[0], node.arguments[0].text);
      } else if (!nonLiteralImportIsNarrowed(node)) {
        reject(
          source,
          node,
          'non-literal dynamic import must narrow its result immediately to unknown',
        );
      }
    }
    if (ts.isImportTypeNode(node) && ts.isLiteralTypeNode(node.argument)
      && ts.isStringLiteralLike(node.argument.literal)) {
      checkSpecifier(source, node, node.argument.literal.text, importTypeNames(node, pickIsShadowed));
    }
    ts.forEachChild(node, visit);
  }
  visit(source);
}

for (const file of files) scan(file);
if (failures.length) {
  process.stderr.write(`${failures.join('\n')}\n`);
  process.exitCode = 1;
}
NODE
}

echo "== generated hashes are stable =="
EMBER_SOURCE_SHA="$SOURCE_ID" cargo run --locked -p ember-webgen -- --out "$SCOPED"
bash deploy/stage-wasm-types.sh "$SOURCE_ID"
WEBGEN_BIN="${CARGO_TARGET_DIR:-target}/debug/ember-webgen"
[ -x "$WEBGEN_BIN" ] || bad "the diagnostic mapper binary was not built: $WEBGEN_BIN"
mapped_tsc() {
    npx --no-install tsc "$@" 2>&1 | "$WEBGEN_BIN" --map-diagnostics
}
hash_tree > "$TMP/first.sha256"
ok "one generator run produced a hashed tree; Rust tests own repeat-render stability"
if diff -qr "$SCOPED/ts" target/web-generated/ts >/dev/null; then
    ok "fixed compiler inputs exactly match the source-scoped tree"
else
    bad "fixed compiler inputs differ from the source-scoped tree"
fi

echo "== rendered production sources pass the compiler-API policy =="
mapfile -d '' production_sources < <(
    find target/web-generated/ts target/web-generated/worker-ts target/web-generated/node-ts \
        -type f \( -name '*.ts' -o -name '*.mts' -o -name '*.cts' \) \
        ! -name '*.d.ts' ! -name '*.d.mts' ! -name '*.d.cts' \
        ! -name '*.test.ts' ! -name '*.test.mts' ! -name '*.test.cts' \
        -print0 2>/dev/null | LC_ALL=C sort -z
)
hand_written_browser_paths() {
"$PY" - <<'PY'
import json
import subprocess
import sys

catalog = json.load(open('web/games.json', encoding='utf-8'))
live_roots = tuple(
    'web/' + version['path']
    for game in catalog['games']
    for version in game['versions']
    if version.get('live') is True
)
tracked = subprocess.check_output(['git', 'ls-files', '-z', '--', 'web'])
for path in tracked.decode().split('\0'):
    if not path.endswith(('.js', '.mjs', '.cjs')):
        continue
    landing = path.count('/') == 3 and path.startswith(('web/games/arena/', 'web/games/league/'))
    if path.count('/') == 1 or path.startswith('web/labs/') or path.startswith(live_roots) or landing:
        sys.stdout.buffer.write(path.encode() + b'\0')
PY
}
mapfile -d '' hand_written_browser_sources < <(hand_written_browser_paths)
selection_root="$TMP/browser-source-selection"
mkdir -p "$selection_root/web"
cat > "$selection_root/web/games.json" <<'JSON'
{"games":[{"versions":[{"path":"games/arena/v31/","live":true}]}]}
JSON
for source_path in web/entry.js web/labs/unlisted/demo.js web/games/arena/landing.js \
    web/games/league/landing.js web/games/arena/v31/main.js web/games/arena/v30/old.js; do
    mkdir -p "$selection_root/${source_path%/*}"
    : > "$selection_root/$source_path"
done
git -C "$selection_root" init -q
git -C "$selection_root" add web
printf '%s\n' web/entry.js web/labs/unlisted/demo.js web/games/arena/landing.js \
    web/games/league/landing.js web/games/arena/v31/main.js | LC_ALL=C sort > "$TMP/selection-expected"
(cd "$selection_root" && hand_written_browser_paths) | tr '\0' '\n' > "$TMP/selection-actual"
if diff -u "$TMP/selection-expected" "$TMP/selection-actual"; then
    ok "browser source selection includes root, live game, lab and landing scripts but excludes frozen games"
else
    bad "browser source selection missed a current source or included a frozen game"
fi
production_sources+=("${hand_written_browser_sources[@]}")
if [ "${#production_sources[@]}" -eq 0 ]; then
    bad "the generator rendered no production TypeScript sources"
elif source_ast_gate "${production_sources[@]}"; then
    ok "every rendered production source passes the compiler-API policy"
else
    bad "a rendered production source violates the compiler-API policy"
fi
mapfile -d '' test_sources < <(
    find target/web-generated/ts target/web-generated/worker-ts target/web-generated/node-ts \
        -type f \( -name '*.test.ts' -o -name '*.test.mts' -o -name '*.test.cts' \) \
        -print0 2>/dev/null | LC_ALL=C sort -z
)
if [ "${#test_sources[@]}" -eq 0 ]; then
    bad "the generator rendered no TypeScript test sources"
elif source_ast_gate --literal-requires-only "${test_sources[@]}"; then
    ok "rendered test sources use typed literal imports"
else
    bad "a rendered test source uses an untyped literal require"
fi

echo "== compiler-API policy rejection fixtures =="
mkdir -p "$TMP/ast/wasm"
ast_fixture() {
    local name="$1" expected="$2"
    cp "deploy/tests/fixtures/$name.ts.j2" "$TMP/ast/$name.ts"
    if source_ast_gate "$TMP/ast/$name.ts" > "$TMP/$name.log" 2>&1; then
        bad "$name was accepted by the compiler-API policy"
    else
        contains "$(cat "$TMP/$name.log")" "$expected" "$name exercises $expected"
    fi
}
ast_fixture typescript-any "forbidden AnyKeyword"
ast_fixture typescript-ignore "forbidden directive @ts-ignore"
ast_fixture typescript-expect-error "forbidden directive @ts-expect-error"
ast_fixture typescript-double-assertion "double assertion through unknown"
ast_fixture typescript-direct-navigator-gpu "direct navigator.gpu access is forbidden"
gpu_line=0
while IFS= read -r gpu_form; do
    gpu_line=$((gpu_line + 1))
    printf '%s\n' "$gpu_form" > "$TMP/ast/direct-gpu-form.ts"
    if source_ast_gate "$TMP/ast/direct-gpu-form.ts" > "$TMP/direct-gpu-form.log" 2>&1; then
        bad "direct navigator GPU form $gpu_line was accepted"
    elif [[ "$gpu_form" == "'gpu' in navigator;" ]]; then
        contains "$(cat "$TMP/direct-gpu-form.log")" "'gpu' in navigator is forbidden" \
            "direct navigator GPU probe form $gpu_line is refused"
    else
        contains "$(cat "$TMP/direct-gpu-form.log")" "direct navigator.gpu access is forbidden" \
            "direct navigator GPU access form $gpu_line is refused"
    fi
done < deploy/tests/fixtures/typescript-direct-navigator-gpu.ts.j2
ast_fixture typescript-direct-webgpu-context "getContext('webgpu') is forbidden"
ast_fixture typescript-extensionless-import "relative import must name an emitted extension"
ast_fixture typescript-source-import "relative import names a TypeScript source extension"
cp deploy/tests/fixtures/typescript-gpu-mentions-allowed.ts.j2 "$TMP/ast/gpu-mentions-allowed.ts"
if source_ast_gate "$TMP/ast/gpu-mentions-allowed.ts"; then
    ok "quoted GPU API names and WebGL2 context requests stay allowed"
else
    bad "quoted GPU API names or WebGL2 context requests were refused"
fi
cp deploy/tests/fixtures/typescript-direct-webgpu-context.ts.j2 "$TMP/ast/hand-written-browser.js"
if source_ast_gate "$TMP/ast/hand-written-browser.js" > "$TMP/hand-written-browser.log" 2>&1; then
    bad "a hand-written browser script requested WebGPU without refusal"
else
    contains "$(cat "$TMP/hand-written-browser.log")" "getContext('webgpu') is forbidden" \
        "hand-written browser scripts receive the same direct API check"
fi
mkdir -p "$TMP/ast/tools"
cp deploy/tests/fixtures/typescript-browser-module-value.browser.ts.j2 "$TMP/ast/tools/module-value.browser.ts"
if source_ast_gate "$TMP/ast/tools/module-value.browser.ts" > "$TMP/browser-module-value.log" 2>&1; then
    bad "a nested browser callback captured a module-scope value"
else
    contains "$(cat "$TMP/browser-module-value.log")" "browser callback captures module-scope value helper" \
        "nested browser callbacks reject module-scope values"
fi
cp deploy/tests/fixtures/typescript-browser-value-import.browser.ts.j2 "$TMP/ast/tools/value-import.browser.ts"
if source_ast_gate "$TMP/ast/tools/value-import.browser.ts" > "$TMP/browser-value-import.log" 2>&1; then
    bad "a browser callback captured a value import"
else
    contains "$(cat "$TMP/browser-value-import.log")" "browser callback captures value import helper" \
        "browser callbacks reject value imports"
fi
cp deploy/tests/fixtures/typescript-browser-local-shadow.browser.ts.j2 "$TMP/ast/tools/local-shadow.browser.ts"
if source_ast_gate "$TMP/ast/tools/local-shadow.browser.ts"; then
    ok "browser callbacks may call local helpers that shadow module values"
else
    bad "a local browser callback helper was mistaken for a module value"
fi
cp deploy/tests/fixtures/typescript-browser-shorthand.browser.ts.j2 "$TMP/ast/tools/shorthand.browser.ts"
if source_ast_gate "$TMP/ast/tools/shorthand.browser.ts" > "$TMP/browser-shorthand.log" 2>&1; then
    bad "a shorthand property captured a module-scope value"
else
    contains "$(cat "$TMP/browser-shorthand.log")" "browser callback captures module-scope value helper" \
        "shorthand properties reject module-scope values"
fi
cp deploy/tests/fixtures/typescript-browser-parameter-default.browser.ts.j2 "$TMP/ast/tools/parameter-default.browser.ts"
if source_ast_gate "$TMP/ast/tools/parameter-default.browser.ts" > "$TMP/browser-parameter-default.log" 2>&1; then
    bad "a parameter default captured a module-scope value"
else
    contains "$(cat "$TMP/browser-parameter-default.log")" "browser callback captures module-scope value helper" \
        "parameter defaults reject module-scope values"
fi
cp deploy/tests/fixtures/typescript-browser-unsupported-export.browser.ts.j2 "$TMP/ast/tools/unsupported-export.browser.ts"
if source_ast_gate "$TMP/ast/tools/unsupported-export.browser.ts" > "$TMP/browser-unsupported-export.log" 2>&1; then
    bad "unsupported browser callback exports were accepted"
else
    contains "$(cat "$TMP/browser-unsupported-export.log")" "browser callback value export default has unsupported form" \
        "default expressions are refused"
    contains "$(cat "$TMP/browser-unsupported-export.log")" "browser callback value export Driver has unsupported form" \
        "exported classes are refused"
    contains "$(cat "$TMP/browser-unsupported-export.log")" "browser callback value export made has unsupported form" \
        "non-function export initializers are refused"
fi
cp deploy/tests/fixtures/typescript-browser-outside.ts.j2 "$TMP/ast/tools/outside.ts"
cp deploy/tests/fixtures/typescript-browser-outside.browser.ts.j2 "$TMP/ast/tools/outside.browser.ts"
if source_ast_gate "$TMP/ast/tools/outside.browser.ts" > "$TMP/browser-outside.log" 2>&1; then
    bad "an out-of-module browser callback export was accepted"
else
    contains "$(cat "$TMP/browser-outside.log")" "browser callback value export callback resolves outside its module" \
        "out-of-module exports are refused"
fi
cp deploy/tests/fixtures/typescript-browser-ambient-renamed.browser.ts.j2 "$TMP/ast/tools/ambient-renamed.browser.ts"
if source_ast_gate "$TMP/ast/tools/ambient-renamed.browser.ts"; then
    ok "ambient page globals and renamed local destructuring are accepted"
else
    bad "ambient page globals or a renamed local property were mistaken for module values"
fi
for specifier in node builtin relative; do
    cp "deploy/tests/fixtures/typescript-require-$specifier.cts.j2" "$TMP/ast/typescript-require-$specifier.cts"
    if source_ast_gate "$TMP/ast/typescript-require-$specifier.cts" > "$TMP/typescript-require-$specifier.log" 2>&1; then
        bad "literal $specifier require was accepted"
    else
        contains "$(cat "$TMP/typescript-require-$specifier.log")" \
            "literal require must use typed import assignment" \
            "literal $specifier require is rejected"
    fi
done
cp deploy/tests/fixtures/typescript-require-relative.cts.j2 "$TMP/ast/typescript-require-relative.test.cts"
if source_ast_gate --literal-requires-only "$TMP/ast/typescript-require-relative.test.cts" \
    > "$TMP/typescript-require-test.log" 2>&1; then
    bad "a literal relative require in a test source was accepted"
else
    contains "$(cat "$TMP/typescript-require-test.log")" \
        "literal require must use typed import assignment" \
        "literal relative require in a test source is rejected"
fi
cp deploy/tests/fixtures/typescript-wasm-any.d.ts.j2 "$TMP/ast/wasm/fake.d.ts"
cp deploy/tests/fixtures/typescript-wasm-any.d.ts.j2 "$TMP/ast/wasm/fake.d.cts"
cp deploy/tests/fixtures/typescript-wasm-imported.d.ts.j2 "$TMP/ast/wasm/imported.d.ts"
cp deploy/tests/fixtures/typescript-wasm-bridge.d.ts.j2 "$TMP/ast/wasm/bridge.d.ts"
cat > "$TMP/ast/wasm/ambient.d.ts" <<'TS'
export function clean(): Promise<void>;
export function unrelated(): any;
TS
cat > "$TMP/ast/wasm/global-any.d.ts" <<'TS'
export function clean(): void;
declare global {
  interface GlobalUnsafe { value: any }
}
TS
cp deploy/tests/fixtures/typescript-wasm-payload.d.ts.j2 "$TMP/ast/wasm/payload.d.ts"
cp deploy/tests/fixtures/typescript-wasm-julibrot-ambient-safe.d.ts.j2 "$TMP/ast/wasm/julibrot-ambient-safe.d.ts"
cp deploy/tests/fixtures/typescript-wasm-julibrot-ambient-leak.d.ts.j2 "$TMP/ast/wasm/julibrot-ambient-leak.d.ts"
cat > "$TMP/ast/wasm/assignment-alias.d.ts" <<'TS'
import Model = require('./assignment-model.js');
import Alias = Model.Unsafe;
export function clean(): Alias;
TS
cat > "$TMP/ast/wasm/assignment-model.d.ts" <<'TS'
declare namespace Model { type Unsafe = any; }
export = Model;
TS
write_fixture_map() {
    "$PY" - "$1" "$2" <<'PY'
import json
import pathlib
import sys

template, rendered = map(pathlib.Path, sys.argv[1:])
line_count = len(template.read_text(encoding="utf-8").splitlines())
line_map = {
    "version": 1,
    "rendered_path": rendered.as_posix(),
    "template_path": template.as_posix(),
    "lines": list(range(1, line_count + 1)),
}
rendered.with_name(rendered.name + ".map.json").write_text(
    json.dumps(line_map, indent=2) + "\n",
    encoding="utf-8",
)
PY
}

cp deploy/tests/fixtures/typescript-dynamic-import-unknown-negative.ts.j2 \
    "$TMP/ast/typescript-dynamic-import-unknown-negative.ts"
write_fixture_map deploy/tests/fixtures/typescript-dynamic-import-unknown-negative.ts.j2 \
    "$TMP/ast/typescript-dynamic-import-unknown-negative.ts"
cp deploy/tests/fixtures/typescript-dynamic-import-unknown-positive.ts.j2 \
    "$TMP/ast/typescript-dynamic-import-unknown-positive.ts"
write_fixture_map deploy/tests/fixtures/typescript-dynamic-import-unknown-positive.ts.j2 \
    "$TMP/ast/typescript-dynamic-import-unknown-positive.ts"
if source_ast_gate "$TMP/ast/typescript-dynamic-import-unknown-negative.ts" \
    > "$TMP/typescript-dynamic-import-unknown-negative.log" 2>&1; then
    bad "an untyped non-literal dynamic import was accepted"
else
    rejection="$(cat "$TMP/typescript-dynamic-import-unknown-negative.log")"
    contains "$rejection" \
        "non-literal dynamic import must narrow its result immediately to unknown" \
        "an untyped non-literal dynamic import is rejected"
    printf 'dynamic-import rejection: %s\n' "$rejection"
fi
if source_ast_gate "$TMP/ast/typescript-dynamic-import-unknown-positive.ts"; then
    ok "a non-literal dynamic import in a contextually typed Promise<unknown> position passes"
else
    bad "a non-literal dynamic import in a contextually typed Promise<unknown> position was rejected"
fi

for fixture in ambient global-any named-clean named-transitive namespace overload variable export-alias inherited \
    ambient-clean ambient-leak \
    type-alias import-type named-reexport nested-type nested-typeof pick-shadow pick-selected; do
    cp "deploy/tests/fixtures/typescript-wasm-$fixture.ts.j2" \
        "$TMP/ast/typescript-wasm-$fixture.ts"
    write_fixture_map "deploy/tests/fixtures/typescript-wasm-$fixture.ts.j2" \
        "$TMP/ast/typescript-wasm-$fixture.ts"
done
cp deploy/tests/fixtures/typescript-wasm-pick-import-assignment.cts.j2 \
    "$TMP/ast/typescript-wasm-pick-import-assignment.cts"
write_fixture_map deploy/tests/fixtures/typescript-wasm-pick-import-assignment.cts.j2 \
    "$TMP/ast/typescript-wasm-pick-import-assignment.cts"
cp deploy/tests/fixtures/typescript-wasm-import-assignment-source.cts.j2 \
    "$TMP/ast/typescript-wasm-import-assignment-source.cts"
write_fixture_map deploy/tests/fixtures/typescript-wasm-import-assignment-source.cts.j2 \
    "$TMP/ast/typescript-wasm-import-assignment-source.cts"
cp deploy/tests/fixtures/typescript-wasm-import-assignment-declaration.ts.j2 \
    "$TMP/ast/typescript-wasm-import-assignment-declaration.ts"
write_fixture_map deploy/tests/fixtures/typescript-wasm-import-assignment-declaration.ts.j2 \
    "$TMP/ast/typescript-wasm-import-assignment-declaration.ts"

mkdir -p "$PICK_IMPORT_ASSIGNMENT/wasm"
cp deploy/tests/fixtures/typescript-wasm-pick-import-assignment.cts.j2 \
    "$PICK_IMPORT_ASSIGNMENT/consumer.cts"
cp deploy/tests/fixtures/typescript-wasm-import-assignment-source.cts.j2 \
    "$PICK_IMPORT_ASSIGNMENT/direct.cts"
cat > "$PICK_IMPORT_ASSIGNMENT/keep.cts" <<'TS'
class Keep<T, K> { value!: T; key!: K; }
export = Keep;
TS
cat > "$PICK_IMPORT_ASSIGNMENT/wasm/fake.d.cts" <<'TS'
export function clean(): void;
export const leak: any;
TS
node_project_files="$(npx --no-install tsc -p tsconfig.node.json --noEmit --listFilesOnly)"
if [[ "$node_project_files" == *"lib.dom.d.ts"* ]]; then
    bad "the general Node compilation includes browser DOM declarations"
else
    ok "the general Node compilation excludes browser DOM declarations"
fi
contains "$node_project_files" "$PICK_IMPORT_ASSIGNMENT/consumer.cts" \
    "the import-assignment Pick reproducer is inside the Node project"
contains "$node_project_files" "$PICK_IMPORT_ASSIGNMENT/direct.cts" \
    "the direct import-assignment reproducer is inside the Node project"
if mapped_tsc -p tsconfig.node.json --noEmit; then
    ok "the import-assignment reproducers type-check under the Node project"
else
    bad "the import-assignment reproducers do not type-check under the Node project"
fi
rm -rf "$PICK_IMPORT_ASSIGNMENT"
if source_ast_gate "$TMP/ast/typescript-wasm-named-clean.ts"; then
    ok "a named wasm import ignores an unreachable AnyKeyword sibling"
else
    bad "a clean named wasm import beside an AnyKeyword sibling was rejected"
fi
if source_ast_gate "$TMP/ast/typescript-wasm-ambient.ts"; then
    ok "an ambient reference in a selected declaration passes"
else
    bad "an ambient reference in a selected declaration was rejected"
fi
if source_ast_gate "$TMP/ast/typescript-wasm-global-any.ts" \
    > "$TMP/typescript-wasm-global-any.log" 2>&1; then
    bad "a same-file global AnyKeyword was accepted"
else
    contains "$(cat "$TMP/typescript-wasm-global-any.log")" \
        "wasm declaration exposes AnyKeyword" \
        "a same-file global AnyKeyword is rejected"
fi
if source_ast_gate "$TMP/ast/typescript-wasm-ambient-clean.ts"; then
    ok "an ambient platform reference passes without a whole-file declaration scan"
else
    bad "an ambient platform reference scanned an unrelated declaration"
fi
if source_ast_gate "$TMP/ast/typescript-wasm-ambient-leak.ts" \
    > "$TMP/typescript-wasm-ambient-leak.log" 2>&1; then
    bad "an AnyKeyword reached through a same-file global declaration was accepted"
else
    contains "$(cat "$TMP/typescript-wasm-ambient-leak.log")" \
        "wasm declaration exposes AnyKeyword" \
        "a named import scans its same-file global declaration"
fi
if source_ast_gate "$TMP/ast/typescript-wasm-named-transitive.ts" \
    > "$TMP/typescript-wasm-named-transitive.log" 2>&1; then
    bad "a named wasm import transitively exposing AnyKeyword was accepted"
else
    contains "$(cat "$TMP/typescript-wasm-named-transitive.log")" \
        "deploy/tests/fixtures/typescript-wasm-named-transitive.ts.j2(1," \
        "a transitive wasm failure names the template coordinate"
    contains "$(cat "$TMP/typescript-wasm-named-transitive.log")" \
        "[rendered $TMP/ast/typescript-wasm-named-transitive.ts(1," \
        "a transitive wasm failure retains the rendered coordinate"
    printf 'wasm named-transitive rejection: %s\n' \
        "$(cat "$TMP/typescript-wasm-named-transitive.log")"
fi
if source_ast_gate "$TMP/ast/typescript-wasm-namespace.ts" \
    > "$TMP/typescript-wasm-namespace.log" 2>&1; then
    bad "a namespace wasm import beside an AnyKeyword was accepted"
else
    contains "$(cat "$TMP/typescript-wasm-namespace.log")" \
        "wasm declaration exposes AnyKeyword" \
        "a namespace wasm import scans the whole declaration"
fi
if source_ast_gate "$TMP/ast/typescript-wasm-overload.ts" \
    > "$TMP/typescript-wasm-overload.log" 2>&1; then
    bad "an AnyKeyword in an earlier wasm overload was accepted"
else
    contains "$(cat "$TMP/typescript-wasm-overload.log")" \
        "wasm declaration exposes AnyKeyword" \
        "every overload of a named wasm import is scanned"
fi
if source_ast_gate "$TMP/ast/typescript-wasm-pick-selected.ts"; then
    ok "Fire's selected wasm import form ignores unreachable declarations"
else
    bad "Fire's selected wasm import form rejected an unreachable declaration"
fi

for fixture in variable export-alias inherited type-alias import-type named-reexport \
    nested-type nested-typeof pick-shadow pick-import-assignment \
    import-assignment-source import-assignment-declaration; do
    extension=ts
    case "$fixture" in
        pick-import-assignment|import-assignment-source) extension=cts ;;
    esac
    if source_ast_gate "$TMP/ast/typescript-wasm-$fixture.$extension" \
        > "$TMP/typescript-wasm-$fixture.log" 2>&1; then
        bad "the $fixture wasm declaration bypass was accepted"
    else
        rejection="$(cat "$TMP/typescript-wasm-$fixture.log")"
        contains "$rejection" "wasm declaration exposes AnyKeyword" \
            "the $fixture wasm declaration path is rejected"
        printf 'wasm %s rejection: %s\n' "$fixture" "$rejection"
    fi
done

mapped_tsc -p tsconfig.web.json --noEmit
ok "generated declarations and exhaustive consumers compile"

cp deploy/tests/fixtures/wasm-bindgen-symbol.d.ts.j2 \
    target/web-generated/ts/wasm-bindgen-symbol.d.ts
mapped_tsc -p tsconfig.web.json --noEmit
rm -f target/web-generated/ts/wasm-bindgen-symbol.d.ts
ok "current wasm-bindgen disposal declarations compile under ES2022"

echo "== an omitted variant fails exhaustiveness =="
cp deploy/tests/fixtures/missing-variant.ts.j2 target/web-generated/ts/missing-variant.ts
"$PY" - deploy/tests/fixtures/missing-variant.ts.j2 \
    target/web-generated/ts/missing-variant.ts.map.json <<'PY'
import json
import pathlib
import sys

template, output = map(pathlib.Path, sys.argv[1:])
line_count = len(template.read_text(encoding="utf-8").splitlines())
line_map = {
    "version": 1,
    "rendered_path": "ts/missing-variant.ts",
    "template_path": "deploy/tests/fixtures/missing-variant.ts.j2",
    "lines": list(range(1, line_count + 1)),
}
output.write_text(json.dumps(line_map, indent=2) + "\n", encoding="utf-8")
PY
if mapped_tsc -p tsconfig.web.json --noEmit > "$TMP/compile-fail.log" 2>&1; then
    bad "the missing-variant consumer compiled"
else
    code="$(grep -oE 'TS[0-9]+' "$TMP/compile-fail.log" | LC_ALL=C sort -u | tr '\n' ' ' | sed 's/ $//')"
    is "$code" "TS2322" "the omitted variant fails with exactly TS2322"
    contains "$(cat "$TMP/compile-fail.log")" \
        "deploy/tests/fixtures/missing-variant.ts.j2(15," \
        "the diagnostic names the template path and line"
    contains "$(cat "$TMP/compile-fail.log")" \
        "[rendered target/web-generated/ts/missing-variant.ts(15," \
        "the mapped diagnostic retains the rendered coordinate"
    printf 'compile-fail error code: %s\n' "$code"
fi
rm -f target/web-generated/ts/missing-variant.ts \
    target/web-generated/ts/missing-variant.ts.map.json
mapped_tsc -p tsconfig.web.json --noEmit
ok "the clean generated tree compiles after the failure fixture"

echo "== emitted browser modules and explicit Node suites =="
mapped_tsc -p tsconfig.web.json
mapped_tsc -p tsconfig.worker.json
mapped_tsc -p tsconfig.node.json
mapped_tsc -p tsconfig.node-browser.json
if "$PY" - <<'PY'
import json
from pathlib import Path

manifest = json.loads(Path('assets/end-game/v10/voice-manifest.json').read_text(encoding='utf-8'))
expected = {row['id']: {key: row[key] for key in ('file', 'text', 'duration', 'speaker')}
            for row in manifest['files']}
def table(path, marker):
    text = Path(path).read_text(encoding='utf-8')
    return json.loads(text.split(marker, 1)[1].split(';', 1)[0])
asset = table('assets/end-game/v10/voice-lines.ts.j2', 'export const CASTLE_LINES: VoiceLines = ')
live = table('web/games/end-game/v12/voice-lines.ts.j2', 'export const CASTLE_LINES: VoiceLines = ')
emitted = table('target/web-generated/js/assets/end-game/v10/voice-lines.js', 'export const CASTLE_LINES = ')
assert asset == live == emitted == expected
PY
then
    ok "asset voice template, emitted data, live page and PCM manifest agree"
else
    bad "asset voice data diverged from its generated or live contract"
fi
emitted_legacy_tools=(
    target/web-generated/node-js/tools/v28/browser-controls.cjs
    target/web-generated/node-js/tools/v28/public-release.cjs
    target/web-generated/node-js/tools/v28/settings.test.cjs
    target/web-generated/node-js/tools/v29/browser-harbor.cjs
    target/web-generated/node-js/tools/v29/browser-parkour.cjs
    target/web-generated/node-js/tools/v29/network-parkour.cjs
    target/web-generated/node-js/tools/v29/public-release.cjs
    target/web-generated/node-js/tools/v29/publish-arena.cjs
    target/web-generated/node-js/tools/v29/release-book.cjs
    target/web-generated/node-js/tools/v29/release-book.test.cjs
    target/web-generated/node-js/tools/v29/settings.test.cjs
)
for tool in "${emitted_legacy_tools[@]}"; do
    [ -f "$tool" ] || bad "the emitted legacy tool is missing: $tool"
    node --check "$tool" || bad "the emitted legacy tool has invalid syntax: $tool"
done
ok "all eleven emitted Arena legacy tools pass Node syntax checks"
node target/web-generated/node-js/deploy/tests/fixtures/julibrot-main-boot.mjs \
    target/web-generated/js/labs/julibrot/main.js web/labs/julibrot/index.html
ok "emitted Julibrot control page binds every control through its first frame"
for module in \
    target/web-generated/js/hub.js \
    target/web-generated/js/games/arena/landing.js \
    target/web-generated/js/games/league/landing.js \
    target/web-generated/js/labs/heap/index.js \
    target/web-generated/js/labs/heap/bench.js \
    target/web-generated/js/labs/heap/spike.js \
    target/web-generated/js/labs/layer/index.js
do
    [ -s "$module" ] || bad "converted page module is missing: $module"
done
ok "hub, both scoped landings and all four developer lab modules are emitted"
[ -f target/web-generated/node-js/tools/league/publish-host.cjs ] ||
    bad "the emitted League host publisher is missing"
[ -f target/web-generated/node-js/tools/league/preview.cjs ] ||
    bad "the emitted League preview is missing"
[ -f target/web-generated/node-js/tools/league/publish.cjs ] ||
    bad "the emitted League publish module is missing"
[ -f target/web-generated/node-js/tools/league/prove-live.cjs ] ||
    bad "the emitted League prove-live module is missing"
[ -f target/web-generated/node-js/tools/league/publish-landing.cjs ] ||
    bad "the emitted League publish-landing module is missing"
[ -f target/web-generated/node-js/tools/league/prove-landing.cjs ] ||
    bad "the emitted League prove-landing module is missing"
[ -f target/web-generated/node-js/tools/league/deployment.test.cjs ] ||
    bad "the emitted League deployment.test module is missing"
[ -f target/web-generated/node-js/tools/league/landing-publish.test.cjs ] ||
    bad "the emitted League landing-publish.test module is missing"
[ -f target/web-generated/node-js/tools/league/server-compatibility.test.mjs ] ||
    bad "the emitted League server-compatibility.test module is missing"
[ -f target/web-generated/node-js/tools/league/landing-smoke.cjs ] ||
    bad "the emitted League landing-smoke module is missing"
[ -f target/web-generated/node-js/tools/league/browser-types.cjs ] ||
    bad "the emitted League browser-types module is missing"
[ -f target/web-generated/node-js/tools/league/ui-v3-smoke.cjs ] ||
    bad "the emitted League ui-v3-smoke module is missing"
[ -f target/web-generated/node-js/tools/league/draft-race.cjs ] ||
    bad "the emitted League draft-race module is missing"
[ -f target/web-generated/node-js/tools/league/public-smoke.cjs ] ||
    bad "the emitted League public-smoke module is missing"
[ -f target/web-generated/node-js/tools/league/bindings-smoke.cjs ] ||
    bad "the emitted League bindings-smoke module is missing"
[ -f target/web-generated/node-js/tools/league/ui-v2-smoke.cjs ] ||
    bad "the emitted League ui-v2-smoke module is missing"
[ -f target/web-generated/node-js/tools/league/visual-v4.cjs ] ||
    bad "the emitted League visual-v4 module is missing"
[ -f target/web-generated/node-js/tools/league/trailer-gameplay.cjs ] ||
    bad "the emitted League trailer-gameplay module is missing"
[ -f target/web-generated/node-js/tools/league/combat-gallery.cjs ] ||
    bad "the emitted League combat-gallery module is missing"
[ -f target/web-generated/node-js/tools/league/browser.cjs ] ||
    bad "the emitted League browser module is missing"
converted_tool_modules=(
    target/web-generated/node-js/tools/trailer/make-captions.cjs
    target/web-generated/node-js/tools/trailer/title-card.cjs
    target/web-generated/node-js/tools/trailer/contact-sheet.cjs
    target/web-generated/js/tools/trailer/contact-sheet.browser.js
    target/web-generated/node-js/tools/v24/network-smoke.cjs
    target/web-generated/node-js/tools/v25/network-harbor.cjs
    target/web-generated/node-js/tools/v22/browser-environment-smoke.cjs
    target/web-generated/js/tools/v22/browser-environment.browser.js
    target/web-generated/node-js/tools/v23/browser-grips.cjs
    target/web-generated/js/tools/v23/browser-grips.browser.js
    target/web-generated/node-js/tools/trailer/probe-look.cjs
    target/web-generated/js/tools/trailer/probe-look.browser.js
    target/web-generated/node-js/tools/v25/browser-harbor.cjs
    target/web-generated/js/tools/v25/browser-harbor.browser.js
    target/web-generated/node-js/tools/trailer/capture-gameplay.cjs
    target/web-generated/js/tools/trailer/capture-gameplay.browser.js
    target/web-generated/node-js/tools/v24/browser-ads.cjs
    target/web-generated/js/tools/v24/browser-ads.browser.js
)
for module in "${converted_tool_modules[@]}"; do
    [ -f "$module" ] || bad "the emitted tool module is missing: $module"
done
ok "all listed converted tool modules were emitted with their expected extensions"
end_game_modules=(
    target/web-generated/js/games/end-game/v12/main.js
    target/web-generated/js/games/end-game/v12/dialogue.js
    target/web-generated/js/games/end-game/v12/castle-audio.js
    target/web-generated/js/games/end-game/v12/castle-ui.js
    target/web-generated/js/games/end-game/v12/quality.js
    target/web-generated/js/games/end-game/v12/voice-lines.js
)
for module in "${end_game_modules[@]}"; do
    [ -f "$module" ] || bad "the emitted End Game module is missing: $module"
done
check_module_closure() {
node - "$@" <<'NODE'
const fs = require('node:fs');
const path = require('node:path');
const ts = require('typescript');
const expected = new Set(process.argv.slice(2).map(file => path.resolve(file)));
const pending = [path.resolve(process.argv[2])];
const visited = new Set();
while (pending.length) {
  const file = pending.pop();
  if (!file || visited.has(file)) continue;
  if (!expected.has(file)) throw new Error(`End Game import closure contains unexpected module ${file}`);
  visited.add(file);
  const source = ts.createSourceFile(file, fs.readFileSync(file, 'utf8'), ts.ScriptTarget.ES2022, true);
  function follow(specifierNode) {
    if (!specifierNode || !ts.isStringLiteralLike(specifierNode)) return;
    const specifier = specifierNode.text;
    if (!specifier.startsWith('./')) return;
    pending.push(path.resolve(path.dirname(file), specifier));
  }
  function visit(node) {
    if (ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) follow(node.moduleSpecifier);
    if (ts.isCallExpression(node) && node.expression.kind === ts.SyntaxKind.ImportKeyword) {
      follow(node.arguments[0]);
    }
    ts.forEachChild(node, visit);
  }
  visit(source);
}
const missing = [...expected].filter(file => !visited.has(file));
if (missing.length) throw new Error(`End Game import closure omits ${missing.join(', ')}`);
NODE
}
check_module_closure "${end_game_modules[@]}"
ok "emitted End Game main import closure is exactly the six shipped modules"
closure_fixture="$TMP/module-closure"
mkdir -p "$closure_fixture"
cp deploy/tests/fixtures/module-closure-main.js.j2 "$closure_fixture/main.js"
cp deploy/tests/fixtures/module-closure-reexport.js.j2 "$closure_fixture/reexport.js"
cp deploy/tests/fixtures/module-closure-dynamic.js.j2 "$closure_fixture/dynamic.js"
if check_module_closure "$closure_fixture/main.js" "$closure_fixture/reexport.js" "$closure_fixture/dynamic.js"; then
    ok "module closure follows re-exports and dynamic sibling imports"
else
    bad "module closure missed a re-export or dynamic sibling import"
fi
EMBER_LEAGUE_BRIDGE_FIXTURE_PATH="$PWD/target/web-generated/league-bridge-fixtures.json" \
    cargo test --locked -p league --test bridge_fixtures
[ -f target/web-generated/league-bridge-fixtures.json ] || bad "League Rust bridge fixtures are missing"
ok "League Rust writers produced the emitted page's JSON fixtures"
node_suites=(
    target/web-generated/node-js/retained-webgl2.test.mjs
    target/web-generated/node-js/hosts.test.mjs
    target/web-generated/node-js/loader.test.mjs
    target/web-generated/node-js/wasm-progress.test.mjs
    target/web-generated/node-js/check-hosts.test.mjs
    target/web-generated/node-js/fire.test.mjs
    target/web-generated/node-js/games/kings/v1/main.test.mjs
    target/web-generated/node-js/games/league/v4/ui.test.mjs
    target/web-generated/node-js/games/arena/v31/main.test.mjs
    target/web-generated/node-js/games/what-is-this/v1/main.test.mjs
    target/web-generated/node-js/tools/end-game/castle.test.mjs
    target/web-generated/node-js/tools/end-game/dialogue.test.mjs
    target/web-generated/node-js/tools/end-game/guard.test.mjs
    target/web-generated/node-js/tools/end-game/quality.test.mjs
    target/web-generated/node-js/tools/end-game/main-boot.test.mjs
    target/web-generated/node-js/tools/v29/release-book.test.cjs
    target/web-generated/node-js/tools/v30/release-book.test.cjs
    target/web-generated/node-js/tools/v30/release-scope.test.cjs
    target/web-generated/node-js/tools/league/deployment.test.cjs
    target/web-generated/node-js/tools/league/landing-publish.test.cjs
    target/web-generated/node-js/tools/league/server-compatibility.test.mjs
    target/web-generated/node-js/tools/trailer/typed-tools.test.mjs
    target/web-generated/node-js/tools/v24/network-tools.test.mjs
    target/web-generated/node-js/tools/v22/browser-environment.test.mjs
    target/web-generated/node-js/tools/v23/browser-grips.test.mjs
    target/web-generated/node-js/tools/trailer/probe-look.test.mjs
    target/web-generated/node-js/tools/v25/browser-harbor.test.mjs
    target/web-generated/node-js/tools/trailer/capture-gameplay.test.mjs
    target/web-generated/node-js/tools/v24/browser-ads.test.mjs
    target/web-generated/node-js/tools/v31/shotgun-events.test.cjs
    target/web-generated/node-js/tools/v31/release-book.test.cjs
    target/web-generated/node-js/tools/v31/release-scope.test.cjs
)
for suite in "${node_suites[@]}"; do
    [ -f "$suite" ] || bad "the emitted Node suite is missing: $suite"
done
node --test "${node_suites[@]}"
ok "all explicit emitted Node suites pass"
vm_node_suites=(
    target/web-generated/node-js/tools/v28/settings.test.cjs
    target/web-generated/node-js/tools/v29/settings.test.cjs
    target/web-generated/node-js/tools/v30/settings.test.cjs
    target/web-generated/node-js/tools/v31/settings.test.cjs
)
for suite in "${vm_node_suites[@]}"; do
    [ -f "$suite" ] || bad "the emitted Node suite is missing: $suite"
done
node --experimental-vm-modules --test "${vm_node_suites[@]}"
ok "all four emitted Arena settings suites pass"

node target/web-generated/node-js/tools/v31/build_shotgun.cjs --check > "$TMP/shotgun-asset-check.json"
ok "emitted shotgun generator reproduces the checked-in GLB and rig sidecar"

echo "== unavailable optional toolchains skip for distinct reasons =="
mkdir -p "$TMP/node-free-path" "$TMP/mismatch-path"
for command in date dirname git python3; do
    ln -s "$(command -v "$command")" "$TMP/node-free-path/$command"
done
node_absent="$(EMBER_TYPED_WEB_REQUIRED= PATH="$TMP/node-free-path" /bin/bash "$0")"
contains "$node_absent" "SKIP: node absent; typed web execution not run" \
    "node absence is explicit and successful"

for command in bash date dirname git python3; do
    ln -s "$(command -v "$command")" "$TMP/mismatch-path/$command"
done
ln -s "$ROOT/deploy/tests/shims/node" "$TMP/mismatch-path/node"
ln -s "$ROOT/deploy/tests/shims/npm" "$TMP/mismatch-path/npm"
ln -s "$ROOT/deploy/tests/shims/npx" "$TMP/mismatch-path/npx"
version_mismatch="$(EMBER_TYPED_WEB_REQUIRED= SHIM_NODE_VERSION=v24.19.0 \
    PATH="$TMP/mismatch-path" /bin/bash "$0")"
contains "$version_mismatch" "SKIP: toolchain version mismatch; typed web execution not run" \
    "a version mismatch is explicit and successful"

node_modules_absent="$(EMBER_TYPED_WEB_REQUIRED= \
    EMBER_TYPED_WEB_NODE_MODULES_DIR="$TMP/missing-node-modules" /bin/bash "$0")"
contains "$node_modules_absent" "SKIP: node_modules absent; typed web execution not run" \
    "missing node_modules is explicit and successful"
if EMBER_TYPED_WEB_NODE_MODULES_DIR="$TMP/missing-node-modules" \
    EMBER_TYPED_WEB_REQUIRED=1 /bin/bash "$0" > "$TMP/required.log" 2>&1
then
    bad "required typed-web execution accepted missing node_modules"
else
    required="$(cat "$TMP/required.log")"
    contains "$required" "ERROR: node_modules absent; typed web execution is required" \
        "required typed-web execution fails on missing node_modules"
fi

summary typescript
