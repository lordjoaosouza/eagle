#!/usr/bin/env python3
"""Fails when a package of the mobile app has a license outside the list."""

import json
import pathlib
import sys

LOCK = pathlib.Path(__file__).resolve().parent.parent / "mobile/package-lock.json"
PERMISSIVE = {
    "0BSD",
    "Apache-2.0",
    "BlueOak-1.0.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "CC0-1.0",
    "ISC",
    "MIT",
    "Python-2.0",
    "Unlicense",
}
ONLY_FOR_BUILDING = {"CC-BY-4.0", "MPL-2.0"}
ALLOWED = PERMISSIVE | ONLY_FOR_BUILDING


def is_allowed(expression):
    choices = expression.strip("()").split(" OR ")
    return any(set(choice.split(" AND ")) <= ALLOWED for choice in choices)


packages = json.loads(LOCK.read_text(encoding="utf-8"))["packages"]
refused = [
    f"{path}: {package.get('license')}"
    for path, package in packages.items()
    if path and not is_allowed(package.get("license") or "")
]
if refused:
    sys.exit("\n".join(refused))
print(f"licenses of {len(packages) - 1} npm packages ok")
