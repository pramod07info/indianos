import copy
import hashlib
import importlib.util
import json
import shutil
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "tools" / "audit_slint_build_inventory.py"
spec = importlib.util.spec_from_file_location("audit_slint_build_inventory", SCRIPT)
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)


class SlintBuildInventoryTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.target = self.root / "target"
        self.source = "registry+https://example.invalid/index"
        self.meta = {"packages": []}
        self.lock = {"package": []}
        for name, license in (("panel", None), ("engine", "MIT OR Apache-2.0"),
                              ("macro", "MIT"), ("unused", "GPL-3.0-only")):
            package = self.root / name
            package.mkdir()
            (package / "Cargo.toml").write_text("")
            source = None if name == "panel" else self.source
            self.meta["packages"].append({
                "id": name, "name": name, "version": "1.0.0", "source": source,
                "manifest_path": str(package / "Cargo.toml"), "license": license,
                "license_file": None,
            })
            self.lock["package"].append({
                "name": name, "version": "1.0.0", "source": source,
                "checksum": "aa" * 32 if source else None,
            })
        (self.root / "engine" / "LICENSE-MIT").write_text("test license")
        (self.root / "engine" / "sample.ttf").write_bytes(b"test font")
        (self.root / "engine" / "sample.ttf.license").write_text("test font license")
        self.builds = {}
        for profile, binary in audit.PROFILES.items():
            exe = self.target / audit.TARGET / "release" / binary
            exe.parent.mkdir(parents=True, exist_ok=True)
            exe.write_bytes(profile.encode())
            self.builds[profile] = [
                self.event("engine", "lib", self.target / audit.TARGET / "release/deps/engine.rlib"),
                self.event("macro", "proc-macro", self.target / "release/deps/macro.so"),
                self.event("engine", "custom-build", self.target / audit.TARGET / "release/build/engine/build-script"),
                self.event("panel", "bin", exe, name=binary, executable=str(exe)),
                {"reason": "build-finished", "success": True},
            ]

    @staticmethod
    def event(package, kind, path, name=None, executable=None):
        return {"reason": "compiler-artifact", "package_id": package,
                "target": {"kind": [kind], "name": name or package},
                "filenames": [str(path)], "executable": executable,
                "features": ["test"]}

    def inventory(self):
        return audit.collect(self.meta, self.lock, self.target, self.builds)

    def test_actual_compilation_and_license_evidence(self):
        result = self.inventory()
        packages = {p["name"]: p for p in result["packages"]}
        self.assertEqual(set(packages), {"panel", "engine", "macro"})
        self.assertEqual(packages["engine"]["profiles"]["timed"]["roles"],
                         ["host-build", "target-compiled"])
        self.assertEqual(packages["macro"]["profiles"]["timed"]["roles"], ["host-build"])
        self.assertEqual(packages["engine"]["declared_license"], "MIT OR Apache-2.0")
        self.assertEqual(packages["engine"]["notice_file_sha256"]["LICENSE-MIT"],
                         hashlib.sha256(b"test license").hexdigest())
        self.assertEqual(packages["engine"]["source_font_candidates"][0]["candidate_notice_paths"],
                         ["LICENSE-MIT", "sample.ttf.license"])
        self.assertIsNone(packages["panel"]["declared_license"])
        self.assertEqual(result["binaries"]["timed"]["sha256"], hashlib.sha256(b"timed").hexdigest())

    def test_host_only_compiled_not_target(self):
        del self.builds["timed"][0]
        record = next(p for p in self.inventory()["packages"] if p["name"] == "engine")
        self.assertEqual(record["profiles"]["timed"]["roles"], ["host-build"])
        self.assertIn("target-compiled", record["profiles"]["slint-about"]["roles"])

    def test_failed_build_rejected(self):
        self.builds["timed"][-1]["success"] = False
        with self.assertRaisesRegex(ValueError, "successful build"):
            self.inventory()

    def test_duplicate_receipt_or_missing_executable_rejected(self):
        self.builds["timed"].append({"reason": "build-finished", "success": True})
        with self.assertRaisesRegex(ValueError, "successful build"):
            self.inventory()
        self.builds["timed"].pop()
        del self.builds["timed"][-2]
        with self.assertRaisesRegex(ValueError, "target executable"):
            self.inventory()

    def test_unlocked_and_absent_checksum_rejected(self):
        lock = copy.deepcopy(self.lock)
        self.lock["package"] = [p for p in lock["package"] if p["name"] != "engine"]
        with self.assertRaisesRegex(ValueError, "absent from Cargo.lock"):
            self.inventory()
        self.lock = lock
        self.lock["package"][1]["checksum"] = None
        with self.assertRaisesRegex(ValueError, "lacks lock checksum"):
            self.inventory()

    def test_unknown_package_or_outside_root_rejected(self):
        self.builds["timed"][0]["package_id"] = "unknown"
        with self.assertRaisesRegex(ValueError, "absent from metadata"):
            self.inventory()
        self.builds["timed"][0]["package_id"] = "engine"
        self.builds["timed"][0]["filenames"] = [str(self.root / "unrelated" / audit.TARGET / "release" / "bad")]
        with self.assertRaises(ValueError):
            self.inventory()

    def test_missing_declared_license_file_and_escape_rejected(self):
        self.meta["packages"][1]["license_file"] = "MISSING"
        with self.assertRaisesRegex(ValueError, "declared license file missing"):
            self.inventory()
        (self.root / "outside.txt").write_text("not a crate license")
        self.meta["packages"][1]["license_file"] = "../outside.txt"
        with self.assertRaises(ValueError):
            self.inventory()


class SlintUpstreamNoticeTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        script = SCRIPT.with_name("verify_slint_upstream_notices.py")
        spec = importlib.util.spec_from_file_location("upstream_notices", script)
        cls.verify_module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(cls.verify_module)
        cls.original = SCRIPT.parents[1] / "experiments/slint-panel"

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        for name in ("Cargo.lock", "build-inventory-2026-12-27.json"):
            shutil.copy(self.original / name, self.root / name)
        shutil.copytree(self.original / "upstream-notices", self.root / "upstream-notices")
        self.manifest = self.root / "upstream-notices/manifest.json"

    def modify_manifest(self, change):
        record = json.loads(self.manifest.read_text())
        change(record)
        self.manifest.write_text(json.dumps(record))

    def test_pinned_notices_cover_the_missing_package_inventory(self):
        self.assertEqual(self.verify_module.verify(self.root), (5, 4))

    def test_tampered_notice_and_unindexed_file_are_rejected(self):
        file = self.root / "upstream-notices/taffy-LICENSE.txt"
        original = file.read_bytes()
        file.write_bytes(original + b"changed")
        with self.assertRaisesRegex(ValueError, "notice hash mismatch"):
            self.verify_module.verify(self.root)
        file.write_bytes(original)
        (self.root / "upstream-notices/unindexed.txt").write_text("unindexed")
        with self.assertRaisesRegex(ValueError, "unindexed"):
            self.verify_module.verify(self.root)

    def test_missing_package_and_wrong_role_are_rejected(self):
        original = self.manifest.read_text()
        self.modify_manifest(lambda d: d["packages"].pop())
        with self.assertRaisesRegex(ValueError, "coverage is incomplete"):
            self.verify_module.verify(self.root)
        self.manifest.write_text(original)
        self.modify_manifest(lambda d: d["packages"][0].update(roles=["target-compiled"]))
        with self.assertRaisesRegex(ValueError, "identity differs"):
            self.verify_module.verify(self.root)

    def test_wrong_lock_and_unsafe_notice_path_are_rejected(self):
        lock = self.root / "Cargo.lock"
        original = lock.read_bytes()
        lock.write_bytes(original + b"\n# changed")
        with self.assertRaisesRegex(ValueError, "dependency lock"):
            self.verify_module.verify(self.root)
        lock.write_bytes(original)
        self.modify_manifest(lambda d: d["packages"][0]["notices"][0].update(stored_path="../outside"))
        with self.assertRaisesRegex(ValueError, "unsafe"):
            self.verify_module.verify(self.root)

    def test_archive_verification_requires_both_sources(self):
        with self.assertRaisesRegex(ValueError, "both source archive directories"):
            self.verify_module.verify(self.root, crate_cache=self.root)


if __name__ == "__main__":
    unittest.main()
