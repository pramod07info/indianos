#!/usr/bin/env python3
"""Inventory actual locked Slint target/host build artifacts and license evidence.

Inputs are Cargo metadata, Cargo.lock and successful cargo build JSON streams
from the two IndianOS opt-in binaries. This does not decide legal permission,
prove which object sections survive LTO, or assert a font is embedded.
"""
import argparse
import hashlib
import json
import os
import re
import tomllib
from collections import defaultdict
from pathlib import Path

TARGET = "x86_64-unknown-none"
PROFILES = {"timed": "indianos-slint-panel", "slint-about": "indianos-slint-about"}
NOTICE_NAME = re.compile(r"^(?:licen[cs]e|copying|notice|copyright|ofl)(?:$|[-_. ])", re.I)
FONT_SUFFIXES = {".ttf", ".otf", ".woff", ".woff2", ".ttc"}


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def relative_file(root, path):
    """Do not follow a crate's notice path outside its package."""
    return path.resolve(strict=True).relative_to(root.resolve()).as_posix()


def source_evidence(package):
    root = Path(package["manifest_path"]).parent
    explicit = package.get("license_file")
    notices = {p for p in root.iterdir() if p.is_file() and NOTICE_NAME.match(p.name)}
    if explicit:
        p = root / explicit
        if not p.is_file():
            raise ValueError(f"declared license file missing for {package['name']}: {explicit}")
        notices.add(p)
    for p in root.iterdir():
        if p.is_dir() and p.name.upper() == "LICENSES":
            notices.update(q for q in p.rglob("*") if q.is_file())
    fonts = []
    # Exclude build and VCS output even when a local package is built in-place.
    def source_files():
        for directory, dirs, names in os.walk(root):
            dirs[:] = [d for d in dirs if d not in {"target", ".git"}]
            for name in names:
                yield Path(directory) / name

    for p in source_files():
        if p.is_file() and p.suffix.lower() in FONT_SUFFIXES:
            candidates = {p.with_name(p.name + ".license")}
            candidates.update(q for q in p.parent.iterdir() if q.is_file() and NOTICE_NAME.match(q.name))
            related = {q for q in candidates if q.is_file()}
            notices.update(related)
            fonts.append({"path": relative_file(root, p), "sha256": sha(p),
                          "candidate_notice_paths": sorted(relative_file(root, q) for q in related)})
    return {
        "declared_license": package.get("license"),
        "declared_license_file": relative_file(root, root / explicit) if explicit else None,
        "notice_file_sha256": {
            relative_file(root, p): sha(p) for p in sorted(notices)
        },
        "source_font_candidates": sorted(fonts, key=lambda f: f["path"]),
    }


def collect(metadata, lock, target_root, builds):
    packages = {p["id"]: p for p in metadata["packages"]}
    locked = {(p["name"], p["version"], p.get("source")): p for p in lock["package"]}
    if set(builds) != set(PROFILES):
        raise ValueError("exactly both opt-in build profiles are required")
    roles = defaultdict(lambda: defaultdict(set))
    features = defaultdict(lambda: defaultdict(lambda: defaultdict(set)))
    binaries = {}
    target_root = target_root.resolve()
    for profile, expected_bin in PROFILES.items():
        events = builds[profile]
        endings = [e for e in events if e.get("reason") == "build-finished"]
        if (len(endings) != 1 or endings[0].get("success") is not True
                or not events or events[-1] != endings[0]):
            raise ValueError(f"{profile}: missing unique final successful build receipt")
        seen_bin = []
        for event in events:
            if event.get("reason") != "compiler-artifact":
                continue
            package_id = event["package_id"]
            if package_id not in packages:
                raise ValueError(f"compiled package is absent from metadata: {package_id}")
            kinds = set(event["target"]["kind"])
            paths = [Path(f).resolve().relative_to(target_root) for f in event["filenames"]]
            if not paths or any(not p.parts or p.parts[0] not in (TARGET, "release") for p in paths):
                raise ValueError(f"{profile}: artifact outside expected release directories")
            # Build scripts and procedural macros are host code, even where
            # Cargo places a target-specific build script in the target directory.
            host_kind = bool(kinds & {"custom-build", "proc-macro"})
            platform_dirs = {p.parts[0] for p in paths}
            if len(platform_dirs) != 1:
                raise ValueError(f"{profile}: mixed platform compiler artifact")
            role = "target-compiled" if not host_kind and platform_dirs == {TARGET} else "host-build"
            roles[package_id][profile].add(role)
            features[package_id][profile][role].update(event.get("features", []))
            if role == "target-compiled" and "bin" in kinds and event["target"]["name"] == expected_bin:
                executable = Path(event["executable"]).resolve()
                rel = executable.relative_to(target_root)
                if rel != Path(TARGET) / "release" / expected_bin or not executable.is_file():
                    raise ValueError(f"{profile}: expected target executable missing")
                seen_bin.append({"file": rel.as_posix(), "sha256": sha(executable)})
        if len(seen_bin) != 1:
            raise ValueError(f"{profile}: expected one target executable, got {len(seen_bin)}")
        binaries[profile] = seen_bin[0]
    records = []
    for package_id in sorted(roles):
        p = packages[package_id]
        key = (p["name"], p["version"], p.get("source"))
        if key not in locked:
            raise ValueError(f"compiled package is absent from Cargo.lock: {key}")
        lock_entry = locked[key]
        if p.get("source") and not lock_entry.get("checksum"):
            raise ValueError(f"nonlocal package lacks lock checksum: {key}")
        evidence = source_evidence(p)
        records.append({
            "name": p["name"], "version": p["version"], "source": p.get("source"),
            "lock_checksum": lock_entry.get("checksum"),
            "profiles": {k: {"roles": sorted(v),
                              "features_by_role": {r: sorted(features[package_id][k][r]) for r in sorted(v)}}
                         for k, v in sorted(roles[package_id].items())},
            **evidence,
        })
    return {
        "schema_version": 1, "target": TARGET,
        "scope": "Actual successful release compiler artifacts; target compiled is not proof of linked bytes after LTO. Font files are source candidates, not proof of embedding. No distribution decision.",
        "binaries": binaries,
        "packages": sorted(records, key=lambda p: (p["name"], p["version"], p["source"] or "")),
    }


def read_stream(path):
    with path.open(encoding="utf-8") as stream:
        return [json.loads(line) for line in stream if line.strip()]


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--metadata", type=Path, required=True)
    p.add_argument("--lock", type=Path, required=True)
    p.add_argument("--target-dir", type=Path, required=True)
    p.add_argument("--timed", type=Path, required=True)
    p.add_argument("--slint-about", type=Path, required=True)
    p.add_argument("--output", type=Path, required=True)
    args = p.parse_args()
    inventory = collect(json.loads(args.metadata.read_text()),
                        tomllib.loads(args.lock.read_text()), args.target_dir,
                        {"timed": read_stream(args.timed), "slint-about": read_stream(args.slint_about)})
    inventory["cargo_lock_sha256"] = sha(args.lock)
    # One compact, diffable record per package; no absolute machine paths.
    packages = inventory.pop("packages")
    header = json.dumps(inventory, indent=2, sort_keys=True).rstrip()[:-1].rstrip()
    package_lines = ",\n".join("    " + json.dumps(p, sort_keys=True, separators=(",", ":")) for p in packages)
    args.output.write_text(header + ',\n  "packages": [\n' + package_lines + "\n  ]\n}\n", encoding="utf-8")


if __name__ == "__main__":
    main()
