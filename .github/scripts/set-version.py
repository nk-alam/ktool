#!/usr/bin/env python3
"""Synchronize workspace version in Cargo.toml and Cargo.lock (stdlib only).

Usage:
    set-version.py <version> [--root <repo-root>]
"""

from __future__ import annotations

import pathlib
import re
import sys

SEMVER_RE = re.compile(r"^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$")


def parse_workspace_members(cargo_toml: str) -> list[str]:
    match = re.search(r"(?ms)^\[workspace\]\s*(.*?)(?=^\[|\Z)", cargo_toml)
    if not match:
        raise SystemExit("ERROR: [workspace] section not found in Cargo.toml")
    members_match = re.search(r"(?ms)^members\s*=\s*\[(.*?)\]", match.group(1))
    if not members_match:
        raise SystemExit("ERROR: members list not found in [workspace]")
    return re.findall(r'"([^"]+)"', members_match.group(1))


def parse_package_name(member_toml: pathlib.Path) -> str | None:
    text = member_toml.read_text(encoding="utf-8")
    match = re.search(r"(?ms)^\[package\]\s*(.*?)(?=^\[|\Z)", text)
    if not match:
        return None
    name_match = re.search(r'(?m)^name\s*=\s*"([^"]+)"', match.group(1))
    return name_match.group(1) if name_match else None


def update_workspace_toml(cargo_toml: str, new_version: str) -> tuple[str, str]:
    pattern = re.compile(r"(?ms)(^\[workspace\.package\]\s*.*?^version\s*=\s*\")([^\"]+)(\")")
    match = pattern.search(cargo_toml)
    if not match:
        raise SystemExit("ERROR: version not found in [workspace.package] of Cargo.toml")
    old_version = match.group(2)
    updated = cargo_toml[: match.start(2)] + new_version + cargo_toml[match.end(2) :]
    return updated, old_version


def update_cargo_lock(cargo_lock: str, member_names: set[str], new_version: str) -> tuple[str, int]:
    parts = re.split(r"(?m)(?=^\[\[package\]\]\r?$)", cargo_lock)
    updated_count = 0
    for i, part in enumerate(parts):
        if not part.startswith("[[package]]"):
            continue
        name_match = re.search(r'(?m)^name\s*=\s*"([^"]+)"', part)
        if not name_match or name_match.group(1) not in member_names:
            continue
        # Only update path/workspace packages, never external registry/git crates.
        if re.search(r"(?m)^source\s*=", part):
            continue
        ver_match = re.search(r'(?m)^(version\s*=\s*")([^"]+)(")', part)
        if ver_match and ver_match.group(2) != new_version:
            parts[i] = part[: ver_match.start(2)] + new_version + part[ver_match.end(2) :]
            updated_count += 1
    return "".join(parts), updated_count


def main(argv: list[str]) -> int:
    if len(argv) < 2:
        print(__doc__.strip(), file=sys.stderr)
        return 2
    new_version = argv[1].strip().lstrip("v")
    if not SEMVER_RE.match(new_version):
        print(f"ERROR: invalid version '{new_version}' (expected X.Y.Z)", file=sys.stderr)
        return 2

    root = pathlib.Path(".")
    if len(argv) >= 4 and argv[2] == "--root":
        root = pathlib.Path(argv[3])

    toml_path = root / "Cargo.toml"
    lock_path = root / "Cargo.lock"

    with toml_path.open("r", encoding="utf-8", newline="") as f:
        cargo_toml = f.read()
    members = parse_workspace_members(cargo_toml)
    member_names = {
        name
        for rel in members
        if (name := parse_package_name(root / rel / "Cargo.toml")) is not None
    }

    new_toml, old_version = update_workspace_toml(cargo_toml, new_version)
    with lock_path.open("r", encoding="utf-8", newline="") as f:
        cargo_lock = f.read()
    new_lock, lock_updates = update_cargo_lock(cargo_lock, member_names, new_version)

    if old_version == new_version and lock_updates == 0:
        print(f"Version already {new_version} (no changes needed).")
        return 0

    with toml_path.open("w", encoding="utf-8", newline="") as f:
        f.write(new_toml)
    with lock_path.open("w", encoding="utf-8", newline="") as f:
        f.write(new_lock)
    print(
        f"Updated workspace version {old_version} -> {new_version} "
        f"(Cargo.lock packages updated: {lock_updates}/{len(member_names)})"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
