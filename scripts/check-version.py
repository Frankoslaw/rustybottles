#!/usr/bin/env python3
"""Validate staged versions, including strict SemVer ordering against HEAD."""
import argparse
import re
import subprocess
import sys
import tomllib

SEMVER = re.compile(
    r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)"
    r"(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?"
    r"(?:\+([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?"
)


def version_key(version):
    match = SEMVER.fullmatch(version)
    if not match:
        raise ValueError(f"Invalid SemVer: {version}")
    major, minor, patch, prerelease, _ = match.groups()
    identifiers = []
    for identifier in prerelease.split(".") if prerelease else []:
        if identifier.isdigit():
            if len(identifier) > 1 and identifier.startswith("0"):
                raise ValueError(f"Invalid numeric prerelease identifier: {identifier}")
            identifiers.append((0, int(identifier)))
        else:
            identifiers.append((1, identifier))
    return int(major), int(minor), int(patch), prerelease is None, tuple(identifiers)


def git_file(revision, name):
    return subprocess.check_output(["git", "show", f"{revision}:{name}"], text=True)


def validate(manifest, lock, previous=None, tag=None):
    package = tomllib.loads(manifest)["package"]
    version = package["version"]
    key = version_key(version)
    locked = [p for p in tomllib.loads(lock)["package"] if p["name"] == package["name"] and "source" not in p]
    if len(locked) != 1 or locked[0]["version"] != version:
        raise ValueError("Cargo.lock package version must match Cargo.toml; run cargo check and stage both files")
    if previous is not None:
        old = tomllib.loads(previous)["package"]["version"]
        if key <= version_key(old):
            raise ValueError(f"Bump package.version above HEAD ({old}); staged version is {version}")
    if tag is not None and tag != f"v{version}":
        raise ValueError(f"Release tag must be v{version}, got {tag}")
    return version


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release", metavar="TAG", help="validate committed release version instead of staged bump")
    args = parser.parse_args()
    revision = "HEAD" if args.release else ""
    previous = None
    if not args.release and subprocess.run(["git", "rev-parse", "--verify", "HEAD"], capture_output=True).returncode == 0:
        previous = git_file("HEAD", "Cargo.toml")
    try:
        version = validate(git_file(revision, "Cargo.toml"), git_file(revision, "Cargo.lock"), previous, args.release)
    except (ValueError, KeyError, subprocess.CalledProcessError) as error:
        sys.exit(f"Version check failed: {error}")
    print(f"Version OK: {version}")


if __name__ == "__main__":
    main()
