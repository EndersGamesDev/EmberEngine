#!/usr/bin/env python3
"""Refuse a release that retires a path live at the previous publication."""

import json
import re
import subprocess
import sys


def live_paths(commit):
    kind = subprocess.run(
        ["git", "--no-replace-objects", "cat-file", "-t", commit], capture_output=True, check=False
    )
    if kind.returncode or kind.stdout != b"commit\n":
        raise ValueError(f"{commit} is not a readable commit")
    result = subprocess.run(
        ["git", "--no-replace-objects", "show", f"{commit}:web/games.json"],
        capture_output=True,
        check=False,
    )
    if result.returncode:
        raise ValueError(f"cannot read web/games.json at {commit}")
    try:
        catalog = json.loads(result.stdout.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as error:
        raise ValueError(f"malformed web/games.json at {commit}: {error}") from error
    if not isinstance(catalog, dict) or not isinstance(catalog.get("games"), list):
        raise ValueError(f"wrongly shaped web/games.json at {commit}: games must be a list")
    paths = set()
    for game in catalog["games"]:
        if not isinstance(game, dict) or not isinstance(game.get("versions"), list):
            raise ValueError(f"wrongly shaped web/games.json at {commit}: versions must be a list")
        for version in game["versions"]:
            if (
                not isinstance(version, dict)
                or type(version.get("live")) is not bool
                or not isinstance(version.get("path"), str)
                or not version["path"]
            ):
                raise ValueError(f"wrongly shaped web/games.json at {commit}: invalid version")
            if version["live"]:
                paths.add(version["path"])
    return paths


def main(argv):
    if len(argv) != 3 or any(re.fullmatch(r"[0-9a-f]{40}", arg) is None for arg in argv[1:]):
        raise ValueError("usage: check-retirement.py BASE_COMMIT CANDIDATE_COMMIT (40 lowercase hex each)")
    base, candidate = argv[1:]
    before = live_paths(base)
    after = live_paths(candidate)
    missing = sorted(before - after)
    if missing:
        raise ValueError(f"base {base} has retired live paths: {', '.join(missing)}")
    print(f"retirement: {base} {candidate} {len(before)} live paths")


if __name__ == "__main__":
    try:
        main(sys.argv)
    except (OSError, ValueError) as error:
        print(f"retirement: {error}", file=sys.stderr)
        sys.exit(1)
