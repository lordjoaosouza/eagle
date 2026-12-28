#!/usr/bin/env python3
"""Keeps one version across the repository. Cargo.toml is the source; alone, prints it."""

import argparse
import datetime
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SOURCE = "Cargo.toml"
CHANGELOG = "CHANGELOG.md"
GUIDE = "{repository}/blob/v{version}/docs/user-guide.md#ready-made-packages"
REPOSITORY = "https://github.com/lordjoaosouza/eagle"
UNRELEASED = r"(?ms)^## \[Unreleased\]\n(.*?)(?=^## \[)"
LINK = r"(?m)^\[Unreleased\]: .*\n"
FIXES = {"Fixed", "Security"}
SEMVER = r"(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)"

COPIES = {
    SOURCE: [r'\[package\]\nname = "eagle"\nversion = "([^"]+)"'],
    "Cargo.lock": [r'\nname = "eagle"\nversion = "([^"]+)"'],
    "packaging/Info.plist": [
        r"<key>CFBundleShortVersionString</key>\s*<string>([^<]+)<",
        r"<key>CFBundleVersion</key>\s*<string>([^<]+)<",
    ],
    "mobile/app.json": [r'"slug": "eagle",[^}]*?"version": "([^"]+)"'],
    "mobile/package.json": [r'\A\{\s*"name": "eagle-mobile",\s*"version": "([^"]+)"'],
    "mobile/package-lock.json": [
        r'\A\{\s*"name": "eagle-mobile",\s*"version": "([^"]+)"',
        r'"": \{\s*"name": "eagle-mobile",\s*"version": "([^"]+)"',
    ],
}

PROTOCOL = {
    "src/proto/wire.rs": r"const VERSION: u16 = (\d+);",
    "mobile/modules/eagle/ios/Core/Protocol.swift": r"static let version: UInt16 = (\d+)",
}


def read(path):
    return (ROOT / path).read_text(encoding="utf-8")


def find(path, pattern):
    found = re.search(pattern, read(path))
    if not found:
        sys.exit(f"{path}: no version where one was expected")
    return found


def current():
    return find(SOURCE, COPIES[SOURCE][0])[1]


def entry(version):
    title = rf"^## \[{re.escape(version)}\] - \d{{4}}-\d{{2}}-\d{{2}}\n(.*?)(?=^## |^\[[^\]]+\]: |\Z)"
    found = re.search(title, read(CHANGELOG), re.M | re.S)
    return found[1].strip() if found else None


def problems():
    version = current()
    if not re.fullmatch(SEMVER, version):
        yield f"{SOURCE}: {version} is not X.Y.Z"
    for path, patterns in COPIES.items():
        for pattern in patterns:
            theirs = find(path, pattern)[1]
            if theirs != version:
                yield f"{path}: {theirs}, but {SOURCE} says {version}"

    protocols = {path: find(path, pattern)[1] for path, pattern in PROTOCOL.items()}
    if len(set(protocols.values())) > 1:
        yield f"the protocol differs: {protocols}"
    notes = entry(version)
    if notes is None:
        yield f"{CHANGELOG}: no dated entry for {version}"
    elif f"Protocol {next(iter(protocols.values()))}." not in notes:
        yield f"{CHANGELOG}: the entry for {version} does not name the protocol in use"


def check():
    found = list(problems())
    if found:
        sys.exit("\n".join(found))
    print(f"version {current()} everywhere")


def numbers(version):
    if not re.fullmatch(SEMVER, version):
        sys.exit(f"{version} is not X.Y.Z")
    return tuple(int(number) for number in version.split("."))


def protocol():
    path, pattern = next(iter(PROTOCOL.items()))
    return find(path, pattern)[1]


def following(version, news):
    major, minor, patch = numbers(version)
    has_new_protocol = f"Protocol {protocol()}." not in entry(version)
    has_only_fixes = set(re.findall(r"(?m)^### (.+)$", news)) <= FIXES
    if has_new_protocol and major > 0:
        return f"{major + 1}.0.0"
    if has_new_protocol or not has_only_fixes:
        return f"{major}.{minor + 1}.0"
    return f"{major}.{minor}.{patch + 1}"


def release(version):
    before = current()
    news = find(CHANGELOG, UNRELEASED)[1].strip()
    if not news:
        sys.exit(f"{CHANGELOG}: nothing under Unreleased")
    version = version or following(before, news)
    if numbers(version) <= numbers(before):
        sys.exit(f"{version} does not come after {before}")
    dated = f"## [{version}] - {datetime.date.today()}\n\nProtocol {protocol()}.\n\n{news}\n\n"
    links = (
        f"[Unreleased]: {REPOSITORY}/compare/v{version}...HEAD\n"
        f"[{version}]: {REPOSITORY}/compare/v{before}...v{version}\n"
    )
    find(CHANGELOG, LINK)
    text = re.sub(UNRELEASED, lambda _: f"## [Unreleased]\n\n{dated}", read(CHANGELOG))
    text = re.sub(LINK, lambda _: links, text)
    (ROOT / CHANGELOG).write_text(text, encoding="utf-8")
    write(version)
    check()


def write(version):
    for path, patterns in COPIES.items():
        for pattern in patterns:
            found, text = find(path, pattern), read(path)
            text = text[: found.start(1)] + version + text[found.end(1) :]
            (ROOT / path).write_text(text, encoding="utf-8")


def print_notes():
    version = current()
    print(entry(version) or sys.exit(f"{CHANGELOG}: no entry for {version}"))
    print(f"\n[How to install and check the files]({GUIDE.format(repository=REPOSITORY, version=version)})")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command")
    commands.add_parser("check", help="fail when a file disagrees")
    releasing = commands.add_parser("release", help="turn what is unreleased into a version")
    releasing.add_argument("version", nargs="?", help="the changelog decides when left out")
    commands.add_parser("notes", help="print the changelog entry of this version")
    arguments = parser.parse_args()
    if arguments.command == "check":
        check()
    elif arguments.command == "release":
        release(arguments.version)
    elif arguments.command == "notes":
        print_notes()
    else:
        print(current())


main()
