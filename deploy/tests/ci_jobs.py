"""Read the CI jobs whose names form release and ruleset evidence."""

import json
import os
from pathlib import Path
import re


class JobContractError(ValueError):
    pass


JOB_KEY = re.compile(r"[A-Za-z0-9_-]+\Z")
JOB_LINE = re.compile(r"  ([A-Za-z0-9_-]+):(?:\s*#.*)?\Z")
PROPERTY_LINE = re.compile(r"    ([A-Za-z_][A-Za-z0-9_-]*):(?:\s*(.*))?\Z")
UNDECIDED = "release evidence contract must be decided before adding matrix, uses or job-level if"


def _scalar(value):
    value = value.strip()
    if value.startswith(("|", ">")):
        raise JobContractError("cannot parse CI job name")
    if value.startswith('"'):
        try:
            parsed = json.loads(value)
        except json.JSONDecodeError as error:
            raise JobContractError("cannot parse CI job name") from error
    elif value.startswith("'") and value.endswith("'"):
        parsed = value[1:-1].replace("''", "'")
    else:
        parsed = value.split(" #", 1)[0].strip()
    if not isinstance(parsed, str) or not parsed or "${{" in parsed:
        raise JobContractError("cannot parse CI job name")
    return parsed


def _fallback(text):
    jobs = {}
    inside_jobs = False
    current = None
    seen_properties = set()
    for line in text.splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        if not line.startswith(" "):
            inside_jobs = line == "jobs:"
            current = None
            continue
        if not inside_jobs:
            continue
        if line.startswith("  ") and not line.startswith("   "):
            match = JOB_LINE.fullmatch(line)
            if not match:
                raise JobContractError("cannot parse CI job key")
            current = match.group(1)
            if current in jobs:
                raise JobContractError("duplicate CI job key")
            jobs[current] = current
            seen_properties = set()
            continue
        if current is None:
            raise JobContractError("cannot parse CI jobs block")
        if line.startswith("    ") and not line.startswith("     "):
            match = PROPERTY_LINE.fullmatch(line)
            if not match:
                raise JobContractError("cannot parse CI job property")
            prop, value = match.groups()
            if prop in seen_properties:
                raise JobContractError("duplicate CI job property")
            seen_properties.add(prop)
            if prop in {"uses", "if", "matrix"}:
                raise JobContractError(UNDECIDED)
            if prop == "name":
                jobs[current] = _scalar(value or "")
            if prop == "strategy":
                raise JobContractError(UNDECIDED)
            continue
        if not seen_properties:
            raise JobContractError("cannot parse CI job property indentation")
    return jobs


def _yaml(text):
    import yaml

    class UniqueLoader(yaml.SafeLoader):
        pass

    def unique_mapping(loader, node):
        result = {}
        for key_node, value_node in node.value:
            key = loader.construct_object(key_node)
            if key in result:
                raise JobContractError("duplicate CI YAML key")
            result[key] = loader.construct_object(value_node)
        return result

    UniqueLoader.add_constructor(yaml.resolver.BaseResolver.DEFAULT_MAPPING_TAG, unique_mapping)
    try:
        document = yaml.load(text, Loader=UniqueLoader)
    except JobContractError:
        raise
    except (yaml.YAMLError, TypeError, ValueError) as error:
        raise JobContractError(f"cannot parse CI YAML: {error}") from error
    jobs = document.get("jobs") if isinstance(document, dict) else None
    if not isinstance(jobs, dict):
        raise JobContractError("cannot parse CI jobs block")
    result = {}
    for key, job in jobs.items():
        if not isinstance(key, str) or not JOB_KEY.fullmatch(key) or not isinstance(job, dict):
            raise JobContractError("cannot parse CI job key or body")
        strategy = job.get("strategy", {})
        if "uses" in job or "if" in job or "matrix" in job or not isinstance(strategy, dict) or "matrix" in strategy:
            raise JobContractError(UNDECIDED)
        name = job.get("name", key)
        if not isinstance(name, str) or not name or "${{" in name:
            raise JobContractError("cannot parse CI job name")
        result[key] = name
    return result


def read_ci_jobs(path):
    text = Path(path).read_text(encoding="utf-8")
    if os.environ.get("EMBER_TEST_NO_PYYAML"):
        jobs = _fallback(text)
    else:
        try:
            import yaml  # noqa: F401
        except ImportError:
            jobs = _fallback(text)
        else:
            jobs = _yaml(text)
            if jobs != _fallback(text):
                raise JobContractError("CI job reader routes disagree")
    if not jobs or len(set(jobs.values())) != len(jobs):
        raise JobContractError("CI job names are empty or duplicated")
    return jobs


def reader_route():
    if os.environ.get("EMBER_TEST_NO_PYYAML"):
        return "fallback"
    try:
        import yaml  # noqa: F401
    except ImportError:
        return "fallback"
    return "PyYAML and fallback agreement"
