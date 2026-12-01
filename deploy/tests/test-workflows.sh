#!/usr/bin/env bash
# Validate the checked-in workflow contract without contacting GitHub.
#
#   bash deploy/tests/test-workflows.sh
#
# PyYAML performs the full parse and structural policy checks when available.
# A strict shell fallback checks encoding, indentation, document shape and
# normalized quoted or unquoted keys; EMBER_TEST_NO_PYYAML=1 exercises it.
set -u

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
# shellcheck source=deploy/tests/lib.sh
. "$HERE/lib.sh"

cd "$ROOT"
mapfile -t WORKFLOWS < <(git ls-files '.github/workflows/*.yml' '.github/workflows/*.yaml')
HAVE_PYYAML=""
if [ -z "${EMBER_TEST_NO_PYYAML:-}" ] && python3 -c 'import yaml' >/dev/null 2>&1; then
    HAVE_PYYAML=1
fi

strict_shell_yaml() {
    local file="$1"
    if LC_ALL=C grep -q $'\r\|\t' "$file"; then
        return 1
    fi
    if [ "$(LC_ALL=C head -c 3 "$file" | od -An -tx1 | tr -d ' \n')" = efbbbf ]; then
        return 1
    fi
    awk '
        function trim(value) {
            sub(/^[[:space:]]+/, "", value)
            sub(/[[:space:]]+$/, "", value)
            return value
        }
        function key_of(value, first, last, quote) {
            sub(/:.*/, "", value)
            value = trim(value)
            first = substr(value, 1, 1)
            last = substr(value, length(value), 1)
            quote = sprintf("%c", 39)
            if ((first == "\"" && last == "\"") || (first == quote && last == quote)) {
                value = substr(value, 2, length(value) - 2)
            }
            return value
        }
        /^[[:space:]]*($|#)/ { next }
        {
            match($0, /^ */)
            indent = RLENGTH
            if (indent % 2 != 0) bad = 1
            if (indent == 0 && index($0, ":") > 0) {
                key = key_of($0)
                if (++seen[key] > 1) bad = 1
            }
        }
        END {
            if (seen["name"] != 1 || seen["on"] != 1 || seen["jobs"] != 1) bad = 1
            exit bad
        }
    ' "$file"
}

fallback_job_names() {
    local file="$1"
    awk '
        function trim(value) {
            sub(/^[[:space:]]+/, "", value)
            sub(/[[:space:]]+$/, "", value)
            return value
        }
        function key_of(value, first, last, quote) {
            sub(/:.*/, "", value)
            value = trim(value)
            first = substr(value, 1, 1)
            last = substr(value, length(value), 1)
            quote = sprintf("%c", 39)
            if ((first == "\"" && last == "\"") || (first == quote && last == quote)) {
                value = substr(value, 2, length(value) - 2)
            }
            return value
        }
        /^[[:space:]]*($|#)/ { next }
        {
            match($0, /^ */)
            indent = RLENGTH
            if (indent == 0 && index($0, ":") > 0) {
                key = key_of($0)
                inside = key == "jobs"
                next
            }
            if (inside && indent == 2 && index($0, ":") > 0) {
                print key_of($0)
            }
        }
    ' "$file"
}

workflow_has_no_job() {
    local file="$1" job="$2"
    if [ -n "$HAVE_PYYAML" ]; then
        python3 - "$file" "$job" <<'PY'
import pathlib
import sys
import yaml

document = yaml.safe_load(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
jobs = document.get("jobs") if isinstance(document, dict) else None
if not isinstance(jobs, dict):
    raise SystemExit(2)
raise SystemExit(1 if sys.argv[2] in jobs else 0)
PY
    elif fallback_job_names "$file" | grep -Fxq "$job"; then
        return 1
    else
        return 0
    fi
}

workflow_tag_pattern() {
    local file="$1"
    if [ -n "$HAVE_PYYAML" ]; then
        python3 - "$file" <<'PY'
import pathlib
import sys
import yaml

document = yaml.safe_load(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
trigger = document.get("on", document.get(True))
tags = trigger.get("push", {}).get("tags") if isinstance(trigger, dict) else None
if not isinstance(tags, list) or len(tags) != 1 or not isinstance(tags[0], str):
    raise SystemExit(1)
print(tags[0])
PY
    else
        local -a patterns
        mapfile -t patterns < <(sed -nE "s/^[[:space:]]+- ['\"]([^'\"]+)['\"][[:space:]]*$/\1/p" "$file")
        [ "${#patterns[@]}" -eq 1 ] || return 1
        printf '%s\n' "${patterns[0]}"
    fi
}

runtime_tag_pattern() {
    local file="$1"
    if [ -n "$HAVE_PYYAML" ]; then
        python3 - "$file" <<'PY'
import pathlib
import re
import sys
import yaml

document = yaml.safe_load(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
patterns = []
for job in document.get("jobs", {}).values():
    for step in job.get("steps", []):
        if step.get("id") != "tag" or not isinstance(step.get("run"), str):
            continue
        patterns.extend(re.findall(r"(?m)^\s*pattern='([^']+)'\s*$", step["run"]))
if len(patterns) != 1:
    raise SystemExit(1)
print(patterns[0])
PY
    else
        local -a patterns
        mapfile -t patterns < <(sed -nE "s/^[[:space:]]*pattern='([^']+)'[[:space:]]*$/\1/p" "$file")
        [ "${#patterns[@]}" -eq 1 ] || return 1
        printf '%s\n' "${patterns[0]}"
    fi
}

runtime_regex_matches_contract() {
    local file="$1" pattern tag
    pattern="$(runtime_tag_pattern "$file")" || return 1
    for tag in ember-1.0.0 what-is-this-1.2.0; do
        [[ "$tag" =~ $pattern ]] || return 1
    done
    for tag in v1.0.0 ember-1.0.1 ember-01.0.0 ember-1.0.0-rc1; do
        [[ "$tag" =~ $pattern ]] && return 1
    done
    return 0
}

ci_trigger_matches_contract() {
    local file="$1"
    if [ -n "$HAVE_PYYAML" ]; then
        python3 - "$file" <<'PY'
import pathlib
import sys
import yaml

document = yaml.safe_load(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
trigger = document.get("on", document.get(True))
if not isinstance(trigger, dict):
    raise SystemExit(1)
push = trigger.get("push")
pull = trigger.get("pull_request")
if not isinstance(push, dict) or push.get("branches") != ["develop"] or "paths-ignore" in push:
    raise SystemExit(1)
if not isinstance(pull, dict) or pull.get("branches") != ["develop"] or "paths-ignore" in pull:
    raise SystemExit(1)
PY
    else
        [ "$(grep -Fxc '    branches: [develop]' "$file")" -eq 2 ] \
            && ! grep -Fq 'paths-ignore:' "$file"
    fi
}

native_packages_match_contract() {
    local file="$1" job_name="$2"
    if [ -n "$HAVE_PYYAML" ]; then
        python3 - "$file" "$job_name" <<'PY'
import pathlib
import shlex
import sys
import yaml

document = yaml.safe_load(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
steps = document.get("jobs", {}).get(sys.argv[2], {}).get("steps")
if not isinstance(steps, list):
    raise SystemExit(1)

native = [(index, step) for index, step in enumerate(steps) if step.get("name") == "native build packages"]
toolchain = [(index, step) for index, step in enumerate(steps) if step.get("name") == "toolchain (pinned by rust-toolchain.toml)"]
if len(native) != 1 or len(toolchain) != 1 or native[0][0] >= toolchain[0][0]:
    raise SystemExit(1)

run = native[0][1].get("run")
if not isinstance(run, str):
    raise SystemExit(1)
commands = [shlex.split(line) for line in run.splitlines() if line.strip()]
if ["sudo", "apt-get", "update"] not in commands:
    raise SystemExit(1)
prefix = ["sudo", "apt-get", "install", "-y", "--no-install-recommends"]
installs = [command for command in commands if command[:len(prefix)] == prefix]
required = {"pkg-config", "libudev-dev", "libasound2-dev", "mesa-vulkan-drivers"}
if len(installs) != 1 or not required.issubset(installs[0][len(prefix):]):
    raise SystemExit(1)
PY
    else
        awk -v job_name="$job_name" '
            function trim(value) {
                sub(/^[[:space:]]+/, "", value)
                sub(/[[:space:]]+$/, "", value)
                return value
            }
            /^[[:space:]]*($|#)/ { next }
            {
                match($0, /^ */)
                indent = RLENGTH
                text = substr($0, indent + 1)
                if (indent == 0 && text == "jobs:") {
                    inside_jobs = 1
                    next
                }
                if (inside_jobs && indent == 0) {
                    inside_jobs = 0
                    inside_job = 0
                }
                if (inside_jobs && indent == 2 && text ~ /:$/) {
                    job = text
                    sub(/:$/, "", job)
                    inside_job = job == job_name
                    next
                }
                if (!inside_job) next
                if (indent == 6 && text ~ /^- /) {
                    step++
                    step_name = ""
                    sub(/^- /, "", text)
                    if (text ~ /^name:/) {
                        sub(/^name:[[:space:]]*/, "", text)
                        step_name = trim(text)
                    }
                    if (step_name == "native build packages") {
                        native_count++
                        native_step = step
                    }
                    if (step_name == "toolchain (pinned by rust-toolchain.toml)") {
                        toolchain_count++
                        toolchain_step = step
                    }
                }
                if (step_name == "native build packages") {
                    native_text = native_text " " trim(text)
                }
            }
            END {
                padded = " " native_text " "
                if (native_count != 1 || toolchain_count != 1 || native_step >= toolchain_step) exit 1
                if (index(padded, " sudo apt-get update ") == 0) exit 1
                if (index(padded, " sudo apt-get install -y --no-install-recommends ") == 0) exit 1
                if (index(padded, " pkg-config ") == 0) exit 1
                if (index(padded, " libudev-dev ") == 0) exit 1
                if (index(padded, " libasound2-dev ") == 0) exit 1
                if (index(padded, " mesa-vulkan-drivers ") == 0) exit 1
            }
        ' "$file"
    fi
}

typed_web_matches_contract() {
    local file="$1"
    if [ -n "$HAVE_PYYAML" ]; then
        python3 - "$file" <<'PY'
import pathlib
import sys
import yaml

document = yaml.safe_load(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
job = document.get("jobs", {}).get("typed-web")
if not isinstance(job, dict) or job.get("name") != "typed web":
    raise SystemExit(1)
if job.get("env") != {
    "EMBER_SOURCE_SHA": "${{ github.sha }}",
    "EMBER_TYPED_WEB_REQUIRED": "1",
}:
    raise SystemExit(1)
steps = job.get("steps", [])
setups = [step for step in steps if step.get("uses") == "actions/setup-node@v4"]
if len(setups) != 1 or setups[0].get("with") != {
    "node-version": "24.20.0",
    "cache": "npm",
}:
    raise SystemExit(1)
runs = [step.get("run") for step in steps if isinstance(step.get("run"), str)]
required = [
    "npm ci",
    "bash deploy/check-toolchain.sh",
    "rustup target add wasm32-unknown-unknown",
    'cargo install wasm-bindgen-cli --version "$version" --locked',
    'cargo run --locked -p ember-webgen --release -- --out "target/web-generated/$EMBER_SOURCE_SHA"',
    'bash deploy/stage-wasm-types.sh "$EMBER_SOURCE_SHA"',
    "npx --no-install tsc -p tsconfig.web.json --noEmit",
    "bash deploy/tests/test-typescript.sh",
]
if any(not any(command in run for run in runs) for command in required):
    raise SystemExit(1)
PY
    else
        grep -Fq '  typed-web:' "$file" \
            && grep -Fq '    name: typed web' "$file" \
            && grep -Fq '      EMBER_SOURCE_SHA: ${{ github.sha }}' "$file" \
            && grep -Fq '      EMBER_TYPED_WEB_REQUIRED: "1"' "$file" \
            && grep -Fq '      - uses: actions/setup-node@v4' "$file" \
            && grep -Fq '          node-version: "24.20.0"' "$file" \
            && grep -Fq '        run: npm ci' "$file" \
            && grep -Fq '        run: bash deploy/check-toolchain.sh' "$file" \
            && grep -Fq 'rustup target add wasm32-unknown-unknown' "$file" \
            && grep -Fq 'cargo install wasm-bindgen-cli --version "$version" --locked' "$file" \
            && grep -Fq 'cargo run --locked -p ember-webgen --release' "$file" \
            && grep -Fq 'bash deploy/stage-wasm-types.sh "$EMBER_SOURCE_SHA"' "$file" \
            && grep -Fq 'npx --no-install tsc -p tsconfig.web.json --noEmit' "$file" \
            && grep -Fq 'bash deploy/tests/test-typescript.sh' "$file"
    fi
}

release_ci_jobs_match_contract() {
    python3 - "$1" "$2" <<'PY_RELEASE_JOBS'
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import textwrap

sys.path.insert(0, str(pathlib.Path("deploy/tests").resolve()))
from ci_jobs import JobContractError, read_ci_jobs, reader_route

release = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8").splitlines()
ci = pathlib.Path(sys.argv[2]).read_text(encoding="utf-8")
try:
    names = list(read_ci_jobs(sys.argv[2]).values())
except JobContractError as error:
    raise SystemExit(f"release: {error}") from error
print(f"release: CI job reader: {reader_route()}")
ruleset = json.loads(pathlib.Path("deploy/rulesets/develop.json").read_text(encoding="utf-8"))
status = next(rule for rule in ruleset["rules"] if rule["type"] == "required_status_checks")
contexts = [item["context"] for item in status["parameters"]["required_status_checks"]]
if len(contexts) != len(set(contexts)) or set(contexts) != set(names):
    raise SystemExit("release: tracked develop contexts differ from CI job names")

marker = 'python3 - "$jobs" "$run_id" <<\'PY\''
starts = [index for index, line in enumerate(release) if line.strip() == marker]
if len(starts) != 1:
    raise SystemExit("release: CI job validator was not found exactly once")
start = starts[0] + 1
ends = [index for index in range(start, len(release)) if release[index].strip() == "PY"]
if not ends:
    raise SystemExit("release: CI job validator has no end marker")
source = textwrap.dedent("\n".join(release[start:ends[0]]) + "\n")

with tempfile.TemporaryDirectory(prefix="ember-release-jobs-") as work:
    jobs_file = pathlib.Path(work) / "jobs.json"
    ci_file = pathlib.Path(work) / "ci.yml"

    def accepts(jobs):
        jobs_file.write_text(json.dumps({"jobs": jobs}), encoding="utf-8")
        result = subprocess.run(
            [sys.executable, "-c", source, str(jobs_file), "fixture"],
            text=True,
            capture_output=True,
            check=False,
        )
        return result.returncode == 0

    passing = [{"name": name, "conclusion": "success"} for name in names]
    if not accepts(passing):
        raise SystemExit("release: the complete successful CI job set was refused")
    if accepts(passing[1:]):
        raise SystemExit("release: a missing job was accepted")
    if accepts(passing + [{"name": "unexpected", "conclusion": "success"}]):
        raise SystemExit("release: an extra job was accepted")
    if accepts(passing + [passing[0]]):
        raise SystemExit("release: a duplicate job was accepted")
    renamed = [dict(job) for job in passing]
    renamed[0]["name"] = "renamed"
    if accepts(renamed):
        raise SystemExit("release: a renamed job was accepted")
    for conclusion in ("failure", "skipped", "cancelled", "neutral", None):
        changed = [dict(job) for job in passing]
        changed[0]["conclusion"] = conclusion
        if accepts(changed):
            raise SystemExit("release: a %s job was accepted" % conclusion)

    def parsed(extra):
        ci_file.write_text(ci + "\n" + extra, encoding="utf-8")
        results = []
        previous = os.environ.get("EMBER_TEST_NO_PYYAML")
        try:
            for fallback in (False, True):
                if fallback:
                    os.environ["EMBER_TEST_NO_PYYAML"] = "1"
                else:
                    os.environ.pop("EMBER_TEST_NO_PYYAML", None)
                results.append(read_ci_jobs(ci_file))
        finally:
            if previous is None:
                os.environ.pop("EMBER_TEST_NO_PYYAML", None)
            else:
                os.environ["EMBER_TEST_NO_PYYAML"] = previous
        return results

    for extra, key, name in (
        ("  New_Job:\n    runs-on: ubuntu-latest\n    name: Additional job\n    steps: []\n", "New_Job", "Additional job"),
        ("  no_name:\n    runs-on: ubuntu-latest\n    steps: []\n", "no_name", "no_name"),
        ("  later_name:\n    # comment before the name\n    runs-on: ubuntu-latest\n    name: Later job\n    steps: []\n", "later_name", "Later job"),
    ):
        for found in parsed(extra):
            if found.get(key) != name or accepts(passing + [{"name": name, "conclusion": "success"}]):
                raise SystemExit("release: an added CI job was missed or accepted")

    for extra in (
        "  matrix_job:\n    runs-on: ubuntu-latest\n    strategy:\n      matrix:\n        os: [ubuntu-latest]\n    steps: []\n",
        "  flow_matrix:\n    runs-on: ubuntu-latest\n    strategy: {matrix: {os: [ubuntu-latest]}}\n    steps: []\n",
        "  deep_matrix:\n    runs-on: ubuntu-latest\n    strategy:\n        matrix:\n          os: [ubuntu-latest]\n    steps: []\n",
        "  next_line_flow_matrix:\n    runs-on: ubuntu-latest\n    strategy:\n      {matrix: {os: [ubuntu-latest]}}\n    steps: []\n",
        "  quoted_matrix:\n    runs-on: ubuntu-latest\n    strategy:\n      'matrix': {os: [ubuntu-latest]}\n    steps: []\n",
        "  spaced_matrix:\n    runs-on: ubuntu-latest\n    strategy:\n      matrix : {os: [ubuntu-latest]}\n    steps: []\n",
        "  indented_condition:\n      if: false\n      runs-on: ubuntu-latest\n      steps: []\n",
        "  reusable_job:\n    uses: ./.github/workflows/other.yml\n",
        "  conditional_job:\n    if: false\n    runs-on: ubuntu-latest\n    steps: []\n",
        "  invalid.key:\n    runs-on: ubuntu-latest\n",
        "  servers:\n    name: duplicated key\n",
        "  duplicate_name:\n    name: workspace\n    runs-on: ubuntu-latest\n",
    ):
        ci_file.write_text(ci + "\n" + extra, encoding="utf-8")
        previous = os.environ.get("EMBER_TEST_NO_PYYAML")
        try:
            for fallback in (False, True):
                if fallback:
                    os.environ["EMBER_TEST_NO_PYYAML"] = "1"
                else:
                    os.environ.pop("EMBER_TEST_NO_PYYAML", None)
                try:
                    read_ci_jobs(ci_file)
                except JobContractError:
                    pass
                else:
                    raise SystemExit("release: an undecided or malformed CI job was accepted")
        finally:
            if previous is None:
                os.environ.pop("EMBER_TEST_NO_PYYAML", None)
            else:
                os.environ["EMBER_TEST_NO_PYYAML"] = previous
PY_RELEASE_JOBS
}

release_pages_toolchain_matches_contract() {
    local file="$1"
    if [ -n "$HAVE_PYYAML" ]; then
        python3 - "$file" <<'PY'
import pathlib
import sys
import yaml

document = yaml.safe_load(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
steps = document.get("jobs", {}).get("build", {}).get("steps")
if not isinstance(steps, list):
    raise SystemExit(1)
setups = [
    (index, step)
    for index, step in enumerate(steps)
    if step.get("uses") == "actions/setup-node@v4"
]
installs = [
    (index, step)
    for index, step in enumerate(steps)
    if step.get("name") == "install locked TypeScript toolchain"
]
assemblers = [
    (index, step)
    for index, step in enumerate(steps)
    if "bash deploy/deploy-pages.sh" in str(step.get("run", ""))
]
if len(setups) != 1 or setups[0][1].get("with") != {
    "node-version": "24.20.0",
    "cache": "npm",
}:
    raise SystemExit(1)
if len(installs) != 1 or installs[0][1].get("run") != "npm ci":
    raise SystemExit(1)
if len(assemblers) != 1 or not setups[0][0] < installs[0][0] < assemblers[0][0]:
    raise SystemExit(1)
PY
    else
        awk '
            /^  build:$/ { inside = 1; next }
            inside && /^  [^ ]/ { inside = 0 }
            !inside { next }
            /^      - / {
                step++
                setup_here = 0
                install_here = 0
            }
            /uses: actions\/setup-node@v4$/ {
                setup_count++
                setup_step = step
                setup_here = 1
            }
            setup_here && $0 == "          node-version: \"24.20.0\"" { node = 1 }
            setup_here && $0 == "          cache: npm" { cache = 1 }
            $0 == "      - name: install locked TypeScript toolchain" {
                install_count++
                install_step = step
                install_here = 1
            }
            install_here && $0 == "        run: npm ci" { npm = 1 }
            /bash deploy\/deploy-pages\.sh/ {
                assembler_count++
                assembler_step = step
            }
            END {
                exit !(setup_count == 1 && install_count == 1 && assembler_count == 1 \
                    && node && cache && npm \
                    && setup_step < install_step && install_step < assembler_step)
            }
        ' "$file"
    fi
}

release_order_matches_contract() {
    local file="$1"
    if [ -n "$HAVE_PYYAML" ]; then
        python3 - "$file" <<'PY'
import pathlib
import sys
import yaml

document = yaml.safe_load(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
jobs = document.get("jobs", {})
concurrency = document.get("concurrency")
if concurrency != {"group": "release", "cancel-in-progress": False, "queue": "max"}:
    raise SystemExit(1)
expected = {
    "draft": {"validate", "build"},
    "promote": {"validate", "draft"},
    "discard-failed-draft": {"validate", "draft", "promote"},
    "publish": {"validate", "promote"},
}
for name, needs in expected.items():
    job = jobs.get(name)
    if not isinstance(job, dict):
        raise SystemExit(1)
    actual = job.get("needs", [])
    if isinstance(actual, str):
        actual = [actual]
    if set(actual) != needs:
        raise SystemExit(1)

def runs(name):
    return "\n".join(step.get("run", "") for step in jobs[name].get("steps", []) if isinstance(step.get("run"), str))

if "--draft" not in runs("draft") or "ember-pages.tar.gz" not in runs("draft"):
    raise SystemExit(1)
if "refs/heads/main" not in runs("promote"):
    raise SystemExit(1)
if "release delete" not in runs("discard-failed-draft"):
    raise SystemExit(1)
if "deploy/github-releases.sh --apply --tag" not in runs("publish") or "--draft" in runs("publish"):
    raise SystemExit(1)
PY
    else
        local jobs
        jobs="$(fallback_job_names "$file")"
        grep -Fxq draft <<< "$jobs" \
            && grep -Fxq promote <<< "$jobs" \
            && grep -Fxq discard-failed-draft <<< "$jobs" \
            && grep -Fxq publish <<< "$jobs" \
            && grep -Fq 'needs: [validate, draft]' "$file" \
            && grep -Fq 'needs: [validate, promote]' "$file" \
            && grep -Fq '  queue: max' "$file" \
            && grep -Fq 'run: bash deploy/github-releases.sh --apply --tag "$TAG"' "$file"
    fi
}

release_tag_object_matches_contract() {
    local file="$1"
    if [ -n "$HAVE_PYYAML" ]; then
        python3 - "$file" <<'PY'
import pathlib
import sys
import yaml

class UniqueKeyLoader(yaml.SafeLoader):
    pass


def construct_unique_mapping(loader, node, deep=False):
    loader.flatten_mapping(node)
    mapping = {}
    for key_node, value_node in node.value:
        key = loader.construct_object(key_node, deep=deep)
        if key in mapping:
            raise yaml.constructor.ConstructorError(
                "while constructing a mapping",
                node.start_mark,
                "found duplicate key %r" % key,
                key_node.start_mark,
            )
        mapping[key] = loader.construct_object(value_node, deep=deep)
    return mapping


UniqueKeyLoader.add_constructor(
    yaml.resolver.BaseResolver.DEFAULT_MAPPING_TAG,
    construct_unique_mapping,
)
try:
    document = yaml.load(
        pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"),
        Loader=UniqueKeyLoader,
    )
except yaml.YAMLError:
    raise SystemExit(1)
steps = document.get("jobs", {}).get("validate", {}).get("steps")
if not isinstance(steps, list):
    raise SystemExit(1)

checkouts = [(index, step) for index, step in enumerate(steps) if step.get("uses") == "actions/checkout@v4"]
fetches = [(index, step) for index, step in enumerate(steps) if step.get("name") == "fetch the tag object"]
annotated = [(index, step) for index, step in enumerate(steps) if step.get("name") == "require an annotated tag"]
if len(checkouts) != 1 or len(fetches) != 1 or len(annotated) != 1:
    raise SystemExit(1)
if fetches[0][0] != checkouts[0][0] + 1 or fetches[0][0] >= annotated[0][0]:
    raise SystemExit(1)

step = fetches[0][1]
if step.get("env") != {"TAG": "${{ github.ref_name }}"}:
    raise SystemExit(1)
run = step.get("run")
if not isinstance(run, str):
    raise SystemExit(1)
commands = [line.strip() for line in run.splitlines() if line.strip()]
required = {
    "set -euo pipefail",
    'git fetch --no-tags --force origin "+refs/tags/${TAG}:refs/tags/${TAG}"',
    'test "$(git cat-file -t "refs/tags/$TAG")" = tag',
}
if not required.issubset(commands):
    raise SystemExit(1)
PY
    else
        awk '
            function record_step_field(value) {
                if (value == "uses: actions/checkout@v4") checkout[step] = 1
                if (value == "name: fetch the tag object") fetch[step] = 1
                if (value == "name: require an annotated tag") annotated[step] = 1
                if (value == "env:") {
                    section = "env"
                } else if (value ~ /^run:/) {
                    section = "run"
                } else {
                    section = ""
                }
            }
            /^  validate:$/ {
                inside = 1
                next
            }
            inside && /^  [^ ]/ {
                inside = 0
            }
            !inside {
                next
            }
            /^      - / {
                step++
                record_step_field(substr($0, 9))
                next
            }
            /^        [^ ]/ {
                record_step_field(substr($0, 9))
                next
            }
            section == "env" && /^          [^[:space:]#][^:]*:/ {
                env_count[step]++
                if ($0 == "          TAG: ${{ github.ref_name }}") tag_env[step] = 1
                next
            }
            section == "run" {
                if ($0 == "          set -euo pipefail") strict[step] = 1
                if ($0 == "          git fetch --no-tags --force origin \"+refs/tags/${TAG}:refs/tags/${TAG}\"") refspec[step] = 1
                if ($0 == "          test \"$(git cat-file -t \"refs/tags/$TAG\")\" = tag") object_type[step] = 1
            }
            END {
                for (candidate = 1; candidate <= step; candidate++) {
                    if (checkout[candidate]) {
                        checkout_count++
                        checkout_step = candidate
                    }
                    if (fetch[candidate]) {
                        fetch_count++
                        fetch_step = candidate
                    }
                    if (annotated[candidate]) {
                        annotated_count++
                        annotated_step = candidate
                    }
                }
                if (checkout_count != 1 || fetch_count != 1 || annotated_count != 1) exit 1
                if (fetch_step != checkout_step + 1 || fetch_step >= annotated_step) exit 1
                if (env_count[fetch_step] != 1 || !tag_env[fetch_step]) exit 1
                if (!strict[fetch_step] || !refspec[fetch_step] || !object_type[fetch_step]) exit 1
            }
        ' "$file"
    fi
}

pages_matches_contract() {
    local file="$1"
    if [ -n "$HAVE_PYYAML" ]; then
        python3 - "$file" <<'PY'
import pathlib
import sys
import yaml

document = yaml.safe_load(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
trigger = document.get("on", document.get(True))
workflow_run = trigger.get("workflow_run") if isinstance(trigger, dict) else None
if not isinstance(workflow_run, dict) or workflow_run.get("workflows") != ["release"] or workflow_run.get("types") != ["completed"]:
    raise SystemExit(1)
job = document.get("jobs", {}).get("deploy")
if not isinstance(job, dict) or "workflow_run.conclusion == 'success'" not in str(job.get("if", "")):
    raise SystemExit(1)
checkout_refs = [step.get("with", {}).get("ref") for step in job.get("steps", []) if str(step.get("uses", "")).startswith("actions/checkout@")]
if checkout_refs != ["main"]:
    raise SystemExit(1)
runs = "\n".join(step.get("run", "") for step in job.get("steps", []) if isinstance(step.get("run"), str))
if "isDraft" not in runs or "publishedAt" not in runs or "ember-pages.tar.gz" not in runs:
    raise SystemExit(1)
if "refs/tags/*-[0-9]*.[0-9]*.[0-9]*" not in runs:
    raise SystemExit(1)
# The host gate deploys nothing by itself, so two things about it are the
# contract and neither is its presence: WHERE it runs and whether it can stop
# the job. It has to run after the asset is on disk, because it reads that
# tree's own games.json, server.json and hosts.js, and before anything
# publishes, because a site whose pages have no host to join must not reach a
# player. And it has to be able to fail the job: `continue-on-error` or an `if`
# turns the same step, in the same place, into a log line — which is the exact
# shape a green build with a broken site would have.
steps = job.get("steps", [])


def step_index(predicate):
    for index, step in enumerate(steps):
        if predicate(step):
            return index
    return -1


extract = step_index(lambda s: s.get("name") == "extract the release asset")
gate = step_index(lambda s: "check-hosts.mjs" in str(s.get("run", "")))
setup = step_index(lambda s: str(s.get("uses", "")).startswith("actions/setup-node@"))
rust = step_index(lambda s: s.get("name") == "toolchain (pinned by rust-toolchain.toml)")
install = step_index(lambda s: s.get("name") == "install locked TypeScript toolchain")
build = step_index(lambda s: s.get("name") == "rebuild the host gate from this checkout")
configure = step_index(lambda s: str(s.get("uses", "")).startswith("actions/configure-pages@"))
upload = step_index(lambda s: str(s.get("uses", "")).startswith("actions/upload-pages-artifact@"))
deploy = step_index(lambda s: str(s.get("uses", "")).startswith("actions/deploy-pages@"))
if min(extract, setup, rust, install, build, gate, configure, upload, deploy) < 0:
    raise SystemExit(1)
if not extract < setup < rust < install < build < gate < configure < upload < deploy:
    raise SystemExit(1)
if steps[gate].get("continue-on-error") is not None or steps[gate].get("if") is not None:
    raise SystemExit(1)
# It must read the EXTRACTED tree rather than this checkout's own web/
# directory: the asset is what ships, and the two differ by every commit made
# since the tag.
gate_run = str(steps[gate].get("run", ""))
if "target/web-generated/node-js/check-hosts.mjs" not in gate_run or "--tree" not in gate_run or "pages-site" not in gate_run:
    raise SystemExit(1)
# The gate is rebuilt from this checkout using the pinned TypeScript and Rust
# toolchains. It is a tool rather than a release-archive byte, while the
# --tree argument still makes it inspect the extracted release.
setup_with = steps[setup].get("with", {})
if str(setup_with.get("node-version", "")) != "24.20.0" or setup_with.get("cache") != "npm":
    raise SystemExit(1)
if steps[install].get("run") != "npm ci":
    raise SystemExit(1)
build_run = str(steps[build].get("run", ""))
if "cargo run --locked -p ember-webgen --release" not in build_run:
    raise SystemExit(1)
if "npx --no-install tsc -p tsconfig.node.json" not in build_run:
    raise SystemExit(1)
PY
    else
        grep -Fq 'workflows: [release]' "$file" \
            && grep -Fq 'types: [completed]' "$file" \
            && grep -Fq 'ref: main' "$file" \
            && grep -Fq 'publishedAt' "$file" \
            && grep -Fq 'refs/tags/*-[0-9]*.[0-9]*.[0-9]*' "$file" \
            && awk '
                # A step is a block: `continue-on-error` sits beside `run`, not
                # inside it, and may come either side of it, so the flag is
                # collected per step and judged when the step ends.
                function flush() { if (isgate && soft_here) soft = 1 }
                /^      - / { flush(); isgate = 0; soft_here = 0 }
                /^      - name: extract the release asset$/ { extract = NR }
                /uses: actions\/setup-node@/ { setup = NR }
                /node-version: "24.20.0"/ { node = NR }
                /^      - name: toolchain \(pinned by rust-toolchain.toml\)$/ { rust = NR }
                /^      - name: install locked TypeScript toolchain$/ { install = NR }
                /^        run: npm ci$/ { npm = NR }
                /^      - name: rebuild the host gate from this checkout$/ { build = NR }
                /cargo run --locked -p ember-webgen --release/ { cargo = NR }
                /npx --no-install tsc -p tsconfig.node.json/ { tsc = NR }
                /check-hosts\.mjs/ { gate = NR; isgate = 1 }
                /^        (continue-on-error|if):/ { soft_here = 1 }
                /uses: actions\/configure-pages@/ { configure = NR }
                /uses: actions\/deploy-pages@/ { deploy = NR }
                END {
                    flush()
                    exit !(extract && setup && node && rust && install && npm \
                        && build && cargo && tsc && gate && configure && deploy \
                        && !soft \
                        && extract < setup && setup < rust && rust < install \
                        && install < build && build < gate \
                        && gate < configure && configure < deploy)
                }
            ' "$file"
    fi
}

write_quoted_promote_fixture() {
    local file="$1"
    while IFS= read -r line; do printf '%s\n' "$line"; done > "$file" <<'YAML'
name: quoted job fixture
'on':
  workflow_dispatch:
jobs:
  'promote':
    runs-on: ubuntu-latest
    steps:
      - run: 'true'
YAML
}

write_permissive_regex_fixture() {
    local file="$1"
    while IFS= read -r line; do printf '%s\n' "$line"; done > "$file" <<'YAML'
name: permissive regex fixture
'on':
  workflow_dispatch:
jobs:
  validate:
    runs-on: ubuntu-latest
    steps:
      - id: tag
        run: |
          pattern='^(.+)-([0-9]+\.[0-9]+\.[0-9]+)$'
          [[ "$TAG" =~ $pattern ]]
YAML
}

write_missing_native_package_fixture() {
    local source="$1" file="$2"
    sed 's/ mesa-vulkan-drivers//' "$source" > "$file"
}

write_wrong_typed_node_fixture() {
    local source="$1" file="$2"
    sed 's/node-version: "24.20.0"/node-version: "24.19.0"/' "$source" > "$file"
}

write_missing_release_step_fixture() {
    local source="$1" file="$2" marker="$3"
    awk -v marker="$marker" '
        $0 == marker {
            skipping = 1
            next
        }
        skipping && /^      - / {
            skipping = 0
        }
        !skipping {
            print
        }
    ' "$source" > "$file"
}

write_missing_release_tag_object_fixture() {
    local source="$1" file="$2"
    awk '
        $0 == "      - name: fetch the tag object" {
            skipping = 1
            next
        }
        skipping && /^      - / {
            skipping = 0
        }
        !skipping {
            print
        }
    ' "$source" > "$file"
}

write_extra_release_tag_env_fixture() {
    local source="$1" file="$2"
    awk '
        $0 == "      - name: fetch the tag object" {
            fetch = 1
        }
        fetch && $0 == "          TAG: ${{ github.ref_name }}" {
            print
            print "          EXTRA: harmless"
            fetch = 0
            next
        }
        {
            print
        }
    ' "$source" > "$file"
}

write_duplicate_release_tag_env_fixture() {
    local source="$1" file="$2"
    awk '
        $0 == "      - name: fetch the tag object" {
            fetch = 1
        }
        fetch && $0 == "          TAG: ${{ github.ref_name }}" {
            print "          TAG: wrong"
            print
            fetch = 0
            next
        }
        {
            print
        }
    ' "$source" > "$file"
}

write_named_release_checkout_fixture() {
    local source="$1" file="$2"
    awk '
        !replaced && $0 == "      - uses: actions/checkout@v4" {
            print "      - name: check out the release source"
            print "        uses: actions/checkout@v4"
            replaced = 1
            next
        }
        {
            print
        }
    ' "$source" > "$file"
}

write_missing_host_gate_fixture() {
    local source="$1" file="$2"
    awk '
        $0 == "      - name: prove every live game has a host to join" {
            skipping = 1
            next
        }
        skipping && /^      - / {
            skipping = 0
        }
        !skipping {
            print
        }
    ' "$source" > "$file"
}

# The gate moved to the END of the job: every step still present, every name
# still spelled the same, and the site already deployed by the time it runs.
# This is the fixture that separates "the step exists" from "the step gates".
#
# The step is captured to the next step boundary rather than by a line count,
# because a writer that assumed a fixed length would silently produce a
# fixture missing half the step — and a malformed fixture that fails the
# contract for the wrong reason is a test that proves nothing.
write_late_host_gate_fixture() {
    local source="$1" file="$2"
    awk '
        $0 == "      - name: prove every live game has a host to join" {
            holding = 1
            held = $0
            next
        }
        holding && /^      - / { holding = 0 }
        holding { held = held "\n" $0; next }
        { print }
        END {
            if (held == "") exit 1
            print held
        }
    ' "$source" > "$file" || return 1
}

# The gate in its right place, doing nothing: `continue-on-error` makes a
# failing check a log line, and the deploy proceeds over it.
write_soft_host_gate_fixture() {
    local source="$1" file="$2"
    awk '
        $0 == "      - name: prove every live game has a host to join" {
            print
            print "        continue-on-error: true"
            next
        }
        { print }
    ' "$source" > "$file"
}

TEST_WORK="$(mktemp -d -t ember-workflow-test-XXXXXX)" || {
    echo "test-workflows: unable to create fixture directory" >&2
    exit 1
}
trap 'rm -r -- "$TEST_WORK"' EXIT
QUOTED_PROMOTE="$TEST_WORK/quoted-promote.yml"
PERMISSIVE_REGEX="$TEST_WORK/permissive-regex.yml"
MISSING_NATIVE_PACKAGE="$TEST_WORK/missing-native-package.yml"
WRONG_TYPED_NODE="$TEST_WORK/wrong-typed-node.yml"
MISSING_RELEASE_NODE="$TEST_WORK/missing-release-node.yml"
MISSING_RELEASE_NPM="$TEST_WORK/missing-release-npm.yml"
MISSING_RELEASE_TAG_OBJECT="$TEST_WORK/missing-release-tag-object.yml"
EXTRA_RELEASE_TAG_ENV="$TEST_WORK/extra-release-tag-env.yml"
DUPLICATE_RELEASE_TAG_ENV="$TEST_WORK/duplicate-release-tag-env.yml"
NAMED_RELEASE_CHECKOUT="$TEST_WORK/named-release-checkout.yml"
MISSING_HOST_GATE="$TEST_WORK/missing-host-gate.yml"
LATE_HOST_GATE="$TEST_WORK/late-host-gate.yml"
SOFT_HOST_GATE="$TEST_WORK/soft-host-gate.yml"
write_quoted_promote_fixture "$QUOTED_PROMOTE"
write_permissive_regex_fixture "$PERMISSIVE_REGEX"
write_missing_native_package_fixture .github/workflows/ci.yml "$MISSING_NATIVE_PACKAGE"
write_wrong_typed_node_fixture .github/workflows/ci.yml "$WRONG_TYPED_NODE"
write_missing_release_step_fixture .github/workflows/release.yml "$MISSING_RELEASE_NODE" \
    "      - uses: actions/setup-node@v4"
write_missing_release_step_fixture .github/workflows/release.yml "$MISSING_RELEASE_NPM" \
    "      - name: install locked TypeScript toolchain"
write_missing_release_tag_object_fixture .github/workflows/release.yml "$MISSING_RELEASE_TAG_OBJECT"
write_extra_release_tag_env_fixture .github/workflows/release.yml "$EXTRA_RELEASE_TAG_ENV"
write_duplicate_release_tag_env_fixture .github/workflows/release.yml "$DUPLICATE_RELEASE_TAG_ENV"
write_named_release_checkout_fixture .github/workflows/release.yml "$NAMED_RELEASE_CHECKOUT"
write_missing_host_gate_fixture .github/workflows/pages.yml "$MISSING_HOST_GATE"
write_late_host_gate_fixture .github/workflows/pages.yml "$LATE_HOST_GATE" \
    || bad "the late host-gate fixture writer captured no step"
write_soft_host_gate_fixture .github/workflows/pages.yml "$SOFT_HOST_GATE"

FIXTURES_READY=1
for fixture in \
    "$QUOTED_PROMOTE" \
    "$PERMISSIVE_REGEX" \
    "$MISSING_NATIVE_PACKAGE" \
    "$WRONG_TYPED_NODE" \
    "$MISSING_RELEASE_NODE" \
    "$MISSING_RELEASE_NPM" \
    "$MISSING_RELEASE_TAG_OBJECT" \
    "$EXTRA_RELEASE_TAG_ENV" \
    "$DUPLICATE_RELEASE_TAG_ENV" \
    "$NAMED_RELEASE_CHECKOUT" \
    "$MISSING_HOST_GATE" \
    "$LATE_HOST_GATE" \
    "$SOFT_HOST_GATE"
do
    if [ -s "$fixture" ]; then
        ok "$(basename "$fixture") fixture exists and is non-empty"
    else
        bad "$(basename "$fixture") fixture does not exist or is empty"
        FIXTURES_READY=""
    fi
done
if [ -z "$FIXTURES_READY" ]; then
    summary workflows
    exit 1
fi

echo "== workflow YAML =="
if [ "${#WORKFLOWS[@]}" -eq 0 ]; then
    bad "no tracked workflow files were found"
elif [ -n "$HAVE_PYYAML" ]; then
    for workflow in "${WORKFLOWS[@]}"; do
        if python3 - "$workflow" <<'PY'
import pathlib
import sys
import yaml

document = yaml.safe_load(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
if not isinstance(document, dict):
    raise SystemExit("workflow root is not a mapping")
PY
        then
            ok "$workflow parses with PyYAML"
        else
            bad "$workflow does not parse with PyYAML"
        fi
    done
else
    for workflow in "${WORKFLOWS[@]}"; do
        if strict_shell_yaml "$workflow"; then
            ok "$workflow passes the strict shell YAML fallback"
        else
            bad "$workflow fails the strict shell YAML fallback"
        fi
    done
fi

echo "== workflow policy =="
if workflow_has_no_job .github/workflows/ci.yml promote; then
    ok "ci.yml has no promote job"
else
    bad "ci.yml defines a promote job"
fi
if workflow_has_no_job "$QUOTED_PROMOTE" promote; then
    bad "the structural job check accepted a quoted promote job"
else
    ok "the structural job check rejects a quoted promote job"
fi

if grep -En 'ci-passed|heartbeat' "${WORKFLOWS[@]}" > /dev/null; then
    bad "a workflow references a retired branch or heartbeat"
else
    ok "workflows reference neither retired integration state nor heartbeat"
fi

if ci_trigger_matches_contract .github/workflows/ci.yml; then
    ok "ci.yml gates pull requests and every push to develop"
else
    bad "ci.yml does not provide exact-SHA develop gates"
fi
if native_packages_match_contract .github/workflows/ci.yml workspace; then
    ok "ci.yml installs the workspace native packages before the toolchain"
else
    bad "ci.yml does not install the workspace native packages before the toolchain"
fi
if native_packages_match_contract "$MISSING_NATIVE_PACKAGE" workspace; then
    bad "the workspace native-package check accepted a fixture with one package removed"
else
    ok "the workspace native-package check rejects a fixture with one package removed"
fi
if typed_web_matches_contract .github/workflows/ci.yml; then
    ok "ci.yml pins and runs the complete typed web job"
else
    bad "ci.yml does not run the pinned typed web contract"
fi
if typed_web_matches_contract "$WRONG_TYPED_NODE"; then
    bad "the typed web workflow check accepted a different Node patch"
else
    ok "the typed web workflow check rejects a different Node patch"
fi
if release_ci_jobs_match_contract .github/workflows/release.yml .github/workflows/ci.yml; then
    ok "release.yml accepts exactly the successful ci.yml jobs and refuses missing, extra, failed or skipped jobs"
else
    bad "release.yml does not validate the complete ci.yml job set"
fi
if native_packages_match_contract .github/workflows/ci.yml typed-web; then
    ok "ci.yml installs the typed web native packages before the toolchain"
else
    bad "ci.yml does not install the typed web native packages before the toolchain"
fi
if native_packages_match_contract "$MISSING_NATIVE_PACKAGE" typed-web; then
    bad "the typed web native-package check accepted a fixture with one package removed"
else
    ok "the typed web native-package check rejects a fixture with one package removed"
fi
if release_pages_toolchain_matches_contract .github/workflows/release.yml; then
    ok "release.yml installs the pinned Node toolchain before Pages assembly"
else
    bad "release.yml does not install the pinned Node toolchain before Pages assembly"
fi
if release_pages_toolchain_matches_contract "$MISSING_RELEASE_NODE"; then
    bad "the release toolchain check accepted a fixture without setup-node"
else
    ok "the release toolchain check rejects a fixture without setup-node"
fi
if release_pages_toolchain_matches_contract "$MISSING_RELEASE_NPM"; then
    bad "the release toolchain check accepted a fixture without npm ci"
else
    ok "the release toolchain check rejects a fixture without npm ci"
fi

TAG_PATTERN='*-[0-9]*.[0-9]*.[0-9]*'
if actual_pattern="$(workflow_tag_pattern .github/workflows/release.yml)" && [ "$actual_pattern" = "$TAG_PATTERN" ]; then
    ok "release.yml uses the documented $TAG_PATTERN tag trigger"
else
    bad "release.yml does not use the documented $TAG_PATTERN tag trigger"
fi
if grep -Fq -- "workflow trigger omits the \`refs/tags/\` prefix and uses \`$TAG_PATTERN\`" docs/branching.md; then
    ok "branching.md states the same $TAG_PATTERN tag trigger"
else
    bad "branching.md does not state the $TAG_PATTERN tag trigger"
fi
if runtime_regex_matches_contract .github/workflows/release.yml; then
    ok "release.yml runtime regex accepts and rejects the policy fixtures"
else
    bad "release.yml runtime regex does not enforce the release-tag grammar"
fi
if runtime_regex_matches_contract "$PERMISSIVE_REGEX"; then
    bad "the runtime regex check accepted a permissive fixture"
else
    ok "the runtime regex check rejects a permissive fixture"
fi

if release_order_matches_contract .github/workflows/release.yml; then
    ok "release.yml queues tag runs and publishes only after promotion"
else
    bad "release.yml does not preserve its queue, draft, promotion, cleanup and publication contract"
fi
if release_tag_object_matches_contract .github/workflows/release.yml; then
    ok "release.yml fetches the annotated tag object immediately after checkout"
else
    bad "release.yml does not fetch the annotated tag object immediately after checkout"
fi
if release_tag_object_matches_contract "$MISSING_RELEASE_TAG_OBJECT"; then
    bad "the release tag-object check accepted a fixture without the fetch step"
else
    ok "the release tag-object check rejects a fixture without the fetch step"
fi
if release_tag_object_matches_contract "$EXTRA_RELEASE_TAG_ENV"; then
    bad "the release tag-object check accepted a fixture with an extra fetch environment entry"
else
    ok "the release tag-object check rejects a fixture with an extra fetch environment entry"
fi
if release_tag_object_matches_contract "$DUPLICATE_RELEASE_TAG_ENV"; then
    bad "the release tag-object check accepted a fixture with duplicate fetch environment keys"
else
    ok "the release tag-object check rejects a fixture with duplicate fetch environment keys"
fi
if release_tag_object_matches_contract "$NAMED_RELEASE_CHECKOUT"; then
    ok "the release tag-object check accepts checkout with name before uses"
else
    bad "the release tag-object check rejects checkout with name before uses"
fi
if pages_matches_contract .github/workflows/pages.yml; then
    ok "pages.yml waits for release success and selects a published asset at main"
else
    bad "pages.yml does not enforce its release-success and main-asset contract"
fi
if pages_matches_contract "$MISSING_HOST_GATE"; then
    bad "the pages check accepted a fixture with no host gate at all"
else
    ok "the pages check rejects a fixture with no host gate"
fi
if pages_matches_contract "$LATE_HOST_GATE"; then
    bad "the pages check accepted a host gate that runs after the deploy"
else
    ok "the pages check rejects a host gate that runs after the deploy"
fi
if pages_matches_contract "$SOFT_HOST_GATE"; then
    bad "the pages check accepted a host gate that cannot fail the job"
else
    ok "the pages check rejects a host gate marked continue-on-error"
fi
if grep -Fq "\`.github/workflows/pages.yml\` runs after the \`release\` workflow completes successfully" docs/branching.md; then
    ok "branching.md states the release-completion Pages trigger"
else
    bad "branching.md does not state the release-completion Pages trigger"
fi
if grep -Fq "emits \`target/web-generated/node-js/check-hosts.mjs\` from its checkout" docs/branching.md \
    && grep -Fq "runs that gate against the extracted asset and fails the deploy" docs/branching.md; then
    ok "branching.md states the host gate between extraction and deployment"
else
    bad "branching.md does not state the host gate between extraction and deployment"
fi

echo "== retired live paths =="
if python3 - "$TEST_WORK" "$ROOT" <<'PY'
import json
import os
import pathlib
import subprocess
import sys
import textwrap

work = pathlib.Path(sys.argv[1])
root = pathlib.Path(sys.argv[2])
workflow = (root / ".github/workflows/release.yml").read_text(encoding="utf-8")
procedure = (root / "docs/branching.md").read_text(encoding="utf-8")
script = root / "deploy/check-retirement.py"


def section(source, first, last):
    return source.split(first, 1)[1].split(last, 1)[0]


def step(job, name):
    return job.split("      - name: " + name, 1)[1].split("\n      - ", 1)[0]


def run(step_text):
    return textwrap.dedent(step_text.split("        run: |\n", 1)[1])


def ordered(source, *parts):
    positions = [source.find(part) for part in parts]
    return all(position >= 0 for position in positions) and positions == sorted(positions)


def blocking(source, marker):
    if marker not in source:
        return False
    block = source.split(marker, 1)[1].split("\nfi", 1)[0]
    return "exit 1" in block


def contract(source):
    validate = section(source, "\n  validate:\n", "\n  build:\n")
    promote = section(source, "\n  promote:\n", "\n  discard-failed-draft:\n")
    provenance = run(step(validate, "verify develop provenance and retained live paths"))
    pushing = step(promote, "push the peeled tag commit to main")
    promotion = run(pushing)
    fetch = 'git fetch --no-tags origin +refs/heads/main:refs/remotes/origin/main'
    lookup = 'git ls-remote --exit-code release-main refs/heads/main | awk \'$2 == "refs/heads/main"\''
    compare = 'if [ "$main_ref" != "$VALIDATED_MAIN"$\'\\trefs/heads/main\' ]; then'
    return (
        'main_sha: ${{ steps.provenance.outputs.main_sha }}' in validate
        and 'VALIDATED_MAIN: ${{ needs.validate.outputs.main_sha }}' in pushing
        and ordered(provenance, 'TARGET_SHA="$(git rev-parse "$TAG^{commit}")"',
                    fetch, 'MAIN_SHA="$(git rev-parse --verify',
                    'git merge-base --is-ancestor "$MAIN_SHA" "$TARGET_SHA"',
                    'python3 deploy/check-retirement.py "$MAIN_SHA" "$TARGET_SHA"',
                    'echo "main_sha=$MAIN_SHA" >> "$GITHUB_OUTPUT"')
        and fetch + ' || { echo "release: origin/main is absent or its fetch failed" >&2; exit 1; }' in provenance
        and ordered(promote, "configure the release deploy key", "push the peeled tag commit to main")
        and ordered(promotion, 'export GIT_SSH_COMMAND=', lookup, compare,
                    'git push release-main "$TAG^{commit}:refs/heads/main"')
        and blocking(promotion, 'if ! main_ref="$(git ls-remote')
        and blocking(promotion, compare)
        and "re-run all jobs" in promotion
    )


if not contract(workflow):
    raise SystemExit("retirement workflow contract failed")
for label, old, new in (
    ("missing guard", 'python3 deploy/check-retirement.py "$MAIN_SHA" "$TARGET_SHA"', "true"),
    ("missing captured output", 'echo "main_sha=$MAIN_SHA" >> "$GITHUB_OUTPUT"', "true"),
    ("missing promotion input", 'VALIDATED_MAIN: ${{ needs.validate.outputs.main_sha }}', "VALIDATED_MAIN: wrong"),
    ("missing exact-ref filter", " | awk '$2 == \"refs/heads/main\"'", ""),
    ("missing comparison", 'if [ "$main_ref" != "$VALIDATED_MAIN"', 'if [ "$main_ref" != "$TAG"'),
):
    if workflow.count(old) != 1 or contract(workflow.replace(old, new, 1)):
        raise SystemExit(f"retirement workflow accepted {label}")
for label, marker in (
    ("absent main", "origin/main is absent or its fetch failed"),
    ("failed promotion lookup", "main lookup failed; re-run all jobs"),
    ("moved main", "main moved after validation; re-run all jobs"),
):
    start = workflow.index(marker)
    exit_at = workflow.index("exit 1", start)
    if contract(workflow[:exit_at] + "true" + workflow[exit_at + len("exit 1"):]):
        raise SystemExit(f"retirement workflow accepted a soft {label} refusal")
print("fixture: workflow removals refuse")

cut = section(procedure, "### Cutting a release", "\n## ")
commands = [
    'SHA="$(gh pr view NUMBER --json mergeCommit --jq .mergeCommit.oid)" &&',
    'git fetch --no-tags origin +refs/heads/main:refs/remotes/origin/main &&',
    'MAIN_SHA="$(git rev-parse --verify \'refs/remotes/origin/main^{commit}\')" &&',
    'python3 deploy/check-retirement.py "$MAIN_SHA" "$SHA"',
    "git tag -s",
]
if not ordered(cut, *commands) or ordered(cut.replace(commands[3], "", 1), *commands):
    raise SystemExit("pre-tag retirement check is missing or out of order")
print("fixture: pre-tag removal refuses")

env = dict(os.environ, GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")
repo = work / "catalog-repo"
bare = work / "remote.git"
repo.mkdir()


def git(*args, cwd=repo):
    return subprocess.run(["git", *args], cwd=cwd, env=env, check=True,
                          capture_output=True, text=True).stdout.strip()


git("init", "-q")
git("init", "-q", "--bare", str(bare))
git("config", "--local", "user.name", "Workflow Fixture")
git("config", "--local", "user.email", "workflow-fixture@example.invalid")
git("remote", "add", "release-main", str(bare))
catalog = repo / "web/games.json"
catalog.parent.mkdir()


def commit(value):
    if value is None:
        catalog.unlink(missing_ok=True)
    elif isinstance(value, bytes):
        catalog.write_bytes(value)
    else:
        catalog.write_text(json.dumps(value), encoding="utf-8")
    git("add", "-A")
    git("commit", "-qm", "fixture", "--allow-empty")
    return git("rev-parse", "HEAD")


def book(arena=True, lab=True):
    games = []
    if arena:
        games.append({"versions": [{"path": "games/arena/v31/", "live": arena is True}]})
    if lab:
        games.append({"versions": [{"path": "labs/julibrot/", "live": True}]})
    return {"games": games}


def check(base, candidate):
    return subprocess.run([sys.executable, str(script), base, candidate], cwd=repo,
                          env=env, capture_output=True, text=True)


base = commit(book())
expanded = commit({"games": book()["games"] + [{"versions": [{"path": "games/new/v1/", "live": True}]}]})
good = check(base, expanded)
if good.returncode or good.stdout != f"retirement: {base} {expanded} 2 live paths\n":
    raise SystemExit("expanded live set refused")
for label, value, reason in (
    ("non-live", book(arena="non-live"), "games/arena/v31/"),
    ("removed row", {"games": [{"versions": []}, book()["games"][1]]}, "games/arena/v31/"),
    ("removed game", book(arena=False), "games/arena/v31/"),
    ("renamed path", {"games": [
        {"versions": [{"path": "games/arena/renamed/", "live": True}]},
        book()["games"][1],
    ]}, "games/arena/v31/"),
    ("lab retirement", book(lab=False), "labs/julibrot/"),
    ("malformed", b"{", "malformed web/games.json"),
    ("wrong shape", {"games": {}}, "wrongly shaped web/games.json"),
    ("missing catalog", None, "cannot read web/games.json"),
):
    result = check(base, commit(value))
    if result.returncode == 0 or reason not in result.stderr:
        raise SystemExit(f"{label} accepted: {result}")
for bad in (base[:12], base.upper(), "0" * 40):
    if check(bad, expanded).returncode == 0:
        raise SystemExit("bad commit id accepted")
print("fixture: catalog and argument refusals pass")
none_live = commit({"games": []})
missing = check(base, none_live)
if f"base {base} has retired live paths: games/arena/v31/, labs/julibrot/" not in missing.stderr:
    raise SystemExit("retired paths are not sorted or base is unnamed")
print("fixture: retirement names base and sorted missing paths")

retired = commit(book(arena=False))
git("replace", retired, base)
if check(base, retired).returncode == 0:
    raise SystemExit("replacement ref hid a retirement")
git("replace", "-d", retired)
print("fixture: replacement ref cannot hide retirement")

git("push", "-q", "release-main", f"{base}:refs/heads/main")
git("push", "-q", "release-main", f"{expanded}:refs/heads/feature/refs/heads/main")
promotion = run(step(section(workflow, "\n  promote:\n", "\n  discard-failed-draft:\n"),
                     "push the peeled tag commit to main"))
comparison = promotion[promotion.index('if ! main_ref='):promotion.index('git push release-main')]


def compare(expected):
    return subprocess.run(["bash", "-c", "set -euo pipefail\n" + comparison], cwd=repo,
                          env=dict(env, VALIDATED_MAIN=expected), capture_output=True, text=True)


if compare(base).returncode:
    raise SystemExit("equal main refused with a similarly named branch present")
git("push", "-q", "release-main", f"{expanded}:refs/heads/main")
moved = compare(base)
if moved.returncode == 0 or "re-run all jobs" not in moved.stderr:
    raise SystemExit("moved main accepted")
git("--git-dir=" + str(bare), "update-ref", "-d", "refs/heads/main")
if compare(base).returncode == 0:
    raise SystemExit("absent main accepted")
print("fixture: executed promotion comparison accepts equal and refuses moved or absent main")
PY
then
    ok "retirement script, workflow, procedure and promotion fixtures"
else
    bad "retirement guard fixtures failed"
fi

summary workflows
