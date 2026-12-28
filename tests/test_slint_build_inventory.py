import copy
import hashlib
import importlib.util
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


if __name__ == "__main__":
    unittest.main()
