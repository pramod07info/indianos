#!/usr/bin/env python3
"""Verify retained upstream source notices against a pinned build inventory.

No license is selected; this is provenance validation, not distribution
clearance. Supply both archive directories to recheck the actual crate
and upstream bytes; normal CI can verify the retained records offline.
"""
import argparse
import hashlib
import json
import re
import tarfile
import tomllib
from pathlib import Path, PurePosixPath


def digest(data):
    return hashlib.sha256(data).hexdigest()


def filename(value):
    if not value or PurePosixPath(value).name != value or value in (".", ".."):
        raise ValueError("unsafe retained notice/archive name")
    return value


def archive_member(tar, path):
    member = tar.getmember(path)
    if not member.isfile():
        raise ValueError("archive evidence is not a regular file")
    return tar.extractfile(member).read()


def verify(root, crate_cache=None, upstream_dir=None):
    notices = root / "upstream-notices"
    manifest = json.loads((notices / "manifest.json").read_text())
    if manifest["schema_version"] != 1:
        raise ValueError("unknown notice manifest schema")
    if (crate_cache is None) != (upstream_dir is None):
        raise ValueError("both source archive directories are required for full verification")
    lock_bytes = (root / "Cargo.lock").read_bytes()
    inventory = json.loads((root / filename(manifest["inventory"])).read_text())
    if digest(lock_bytes) != manifest["cargo_lock_sha256"] or inventory["cargo_lock_sha256"] != manifest["cargo_lock_sha256"]:
        raise ValueError("notice records do not match the pinned dependency lock")
    lock = {(p["name"], p["version"]): p for p in tomllib.loads(lock_bytes.decode())["package"]}
    missing = {(p["name"], p["version"]): p for p in inventory["packages"]
               if p["source"] is not None and not p["notice_file_sha256"]}
    seen = set()
    files = set()
    for p in manifest["packages"]:
        key = (p["name"], p["version"])
        if key not in missing or key in seen:
            raise ValueError("unexpected or duplicate missing-notice package")
        seen.add(key)
        inv = missing[key]
        if (p["cargo_lock_checksum"] != lock[key]["checksum"]
                or p["cargo_lock_checksum"] != inv["lock_checksum"]
                or p["declared_license"] != inv["declared_license"]
                or p["roles"] != inv["profiles"]["slint-about"]["roles"]):
            raise ValueError("notice package identity differs from inventory")
        if not re.fullmatch(r"https://github\.com/[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", p["repository"]) or not re.fullmatch(r"[0-9a-f]{40}", p["vcs_commit"]):
            raise ValueError("upstream source must be an exact GitHub commit")
        path = PurePosixPath(p["path_in_vcs"])
        if path.is_absolute() or ".." in path.parts:
            raise ValueError("invalid VCS manifest path")
        if not p["notices"]:
            raise ValueError("missing retained notice")
        retained = {}
        for n in p["notices"]:
            f = filename(n["stored_path"])
            upstream_path = filename(n["upstream_path"])
            if upstream_path in retained:
                raise ValueError("duplicate upstream notice path")
            data = (notices / f).read_bytes()
            if digest(data) != n["sha256"]:
                raise ValueError("retained notice hash mismatch")
            retained[upstream_path] = data
            files.add(f)
        if crate_cache is not None:
            crate_root = f"{key[0]}-{key[1]}"
            crate = crate_cache / (crate_root + ".crate")
            upstream = upstream_dir / filename(p["archive_file"])
            if digest(crate.read_bytes()) != p["cargo_lock_checksum"] or digest(upstream.read_bytes()) != p["archive_sha256"]:
                raise ValueError("source archive digest mismatch")
            with tarfile.open(crate) as c, tarfile.open(upstream) as u:
                vcs = json.loads(archive_member(c, crate_root + "/.cargo_vcs_info.json"))
                normalized = tomllib.loads(archive_member(c, crate_root + "/Cargo.toml").decode())["package"]
                original = archive_member(c, crate_root + "/Cargo.toml.orig")
                if (vcs["git"]["sha1"] != p["vcs_commit"] or vcs["path_in_vcs"] != p["path_in_vcs"]
                        or normalized["repository"] != p["repository"] or normalized["license"] != p["declared_license"]
                        or digest(original) != p["original_manifest_sha256"]):
                    raise ValueError("published crate source identity mismatch")
                prefix = p["repository"].split("/")[-1] + "-" + p["vcs_commit"]
                source_manifest = prefix + "/" + (p["path_in_vcs"] + "/" if p["path_in_vcs"] else "") + "Cargo.toml"
                if archive_member(u, source_manifest) != original:
                    raise ValueError("upstream manifest differs from published original")
                for source_name, data in retained.items():
                    if archive_member(u, prefix + "/" + source_name) != data:
                        raise ValueError("upstream notice differs from retained bytes")
    if seen != set(missing):
        raise ValueError("missing-notice inventory coverage is incomplete")
    if {p.name for p in notices.iterdir() if p.is_file()} != files | {"manifest.json"}:
        raise ValueError("unindexed retained notice file")
    return len(seen), len(files)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1] / "experiments/slint-panel")
    ap.add_argument("--crate-cache", type=Path)
    ap.add_argument("--upstream-dir", type=Path)
    args = ap.parse_args()
    count, files = verify(args.root, args.crate_cache, args.upstream_dir)
    print(f"{count} pinned packages, {files} retained source notices verified; distribution decision remains open.")


if __name__ == "__main__":
    main()
