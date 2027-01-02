"""Exercise real Make profile selection without compiling an image."""
from pathlib import Path
import subprocess
import tempfile
import os
import tomllib
import unittest

ROOT = Path(__file__).resolve().parents[1]
RULE = "profile:;@printf '%s\\n' '$(RUST_INIT_FEATURE)' '$(RUST_WORKER_FEATURE)' '$(RUST_THIRD_FEATURE)' '$(RUST_FEATURES)' '$(INITRAMFS_EXTRA_ARGS)'"


def profile(*options):
    return subprocess.run(
        ["make", "-s", "--no-print-directory", "--eval", RULE, "profile", *options],
        cwd=ROOT, text=True, capture_output=True, check=False,
    )


class DesktopBootProfile(unittest.TestCase):
    def test_desktop_edition_requires_explicit_selection_before_toolchain(self):
        result = subprocess.run(["make", "-s", "desktop-image", "DESKTOP_VOLUME_CONFIG=", "CARGO=false"],
                                cwd=ROOT, text=True, capture_output=True, check=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("desktop-image requires DESKTOP_VOLUME_CONFIG", result.stderr)

    def test_desktop_edition_has_a_distinct_automatic_boot_entry(self):
        config = (ROOT / "boot/limine-desktop.conf").read_text()
        self.assertIn("/IndianOS Desktop (experimental)", config)
        self.assertIn("path: boot():/boot/indianos.elf", config)
        self.assertIn("module_string: indianos-initramfs-v1", config)
        self.assertNotIn("test-", config)

    def test_native_desktop_dependencies_do_not_activate_experimental_kernel_code(self):
        features = tomllib.loads((ROOT / "rust/kernel_core/Cargo.toml").read_text())["features"]
        pending = ["normal-desktop"]
        visited = set()
        while pending:
            feature = pending.pop()
            if feature in visited:
                continue
            visited.add(feature)
            self.assertFalse(feature.startswith("test-"), feature)
            self.assertNotEqual(feature, "orbit-ui-preview")
            self.assertIn(feature, features)
            pending.extend(features[feature])
        self.assertIn("user-runtime", visited)
        self.assertIn("kernel-main", visited)

    def test_native_desktop_packages_four_explicit_service_roles_without_test_features(self):
        result = profile("DESKTOP_SESSION=1", "DESKTOP_VOLUME_CONFIG=selected-volume.bin")
        self.assertEqual(result.returncode, 0, result.stderr)
        init, files, terminal, features, archive = result.stdout.splitlines()
        self.assertEqual((init, files, terminal), ("desktop-init", "desktop-files", "desktop-terminal"))
        self.assertIn("--features normal-desktop", features)
        self.assertNotIn("test-", features)
        for path in ("/bin/files", "/bin/terminal", "/bin/compositor", "/etc/desktop-volume"):
            self.assertIn(path, archive)
        self.assertIn("selected-volume.bin", archive)

    def test_files_release_and_lock_probes_share_fixed_image_budget_preflight(self):
        for profile_name in (None, "DESKTOP_LOCK_ACCEPTANCE", "DESKTOP_FPU_ACCEPTANCE",
                             "DESKTOP_G7_ACCEPTANCE", "DESKTOP_G6_WRITER_ACCEPTANCE",
                             "DESKTOP_G6_TWO_WRITERS"):
            with self.subTest(profile=profile_name), tempfile.TemporaryDirectory() as tmp:
                build = str(Path(tmp) / "build")
                worker = build + "/userland/worker.elf"
                args = ["make", "-n", "DESKTOP_SESSION=1",
                        "DESKTOP_VOLUME_CONFIG=selected-volume.bin", "BUILD=" + build, worker]
                if profile_name:
                    args.append(profile_name + "=1")
                result = subprocess.run(args, cwd=ROOT, text=True, capture_output=True, check=False)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn("CARGO_PROFILE_RELEASE_OPT_LEVEL=z", result.stdout)
                self.assertIn("CARGO_PROFILE_RELEASE_LTO=fat", result.stdout)
                self.assertIn("CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1", result.stdout)
                self.assertIn("--features desktop-files", result.stdout)
                guard = "check_elf.py " + build + "/rust-user-worker-target/x86_64-unknown-none/release/indianos-user --max-pages 128"
                self.assertIn(guard, result.stdout)
                self.assertLess(result.stdout.index(guard), result.stdout.index("cp " + build + "/rust-user-worker-target"))
                if profile_name == "DESKTOP_LOCK_ACCEPTANCE":
                    self.assertIn("--features test-blocking-lock", result.stdout)

    def test_legacy_r029_files_keeps_its_original_non_desktop_build_profile(self):
        with tempfile.TemporaryDirectory() as tmp:
            build = str(Path(tmp) / "build")
            result = subprocess.run(
                ["make", "-n", "R029_DESKTOP_SUITE_TEST=1", "BUILD=" + build,
                 build + "/userland/worker.elf"], cwd=ROOT, text=True,
                capture_output=True, check=False)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("--features r029-suite-files", result.stdout)
            self.assertNotIn("CARGO_PROFILE_RELEASE_LTO=fat", result.stdout)
            self.assertNotIn("CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1", result.stdout)
            self.assertIn("CARGO_PROFILE_RELEASE_OPT_LEVEL=z", result.stdout)
            self.assertIn("--max-pages 128", result.stdout)

    def test_terminal_and_instrumented_writers_use_fixed_native_image_preflight(self):
        for profile_name in (None, "DESKTOP_LOCK_ACCEPTANCE", "DESKTOP_FPU_ACCEPTANCE",
                             "DESKTOP_G7_ACCEPTANCE", "DESKTOP_G6_WRITER_ACCEPTANCE",
                             "DESKTOP_G6_TWO_WRITERS"):
            with self.subTest(profile=profile_name), tempfile.TemporaryDirectory() as tmp:
                build = str(Path(tmp) / "build")
                terminal = build + "/userland/terminal.elf"
                args = ["make", "-n", "DESKTOP_SESSION=1",
                        "DESKTOP_VOLUME_CONFIG=selected-volume.bin", "BUILD=" + build, terminal]
                if profile_name:
                    args.append(profile_name + "=1")
                result = subprocess.run(args, cwd=ROOT, text=True, capture_output=True, check=False)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn("CARGO_PROFILE_RELEASE_OPT_LEVEL=z", result.stdout)
                self.assertIn("CARGO_PROFILE_RELEASE_LTO=fat", result.stdout)
                self.assertIn("CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1", result.stdout)
                self.assertIn("--features desktop-terminal", result.stdout)
                guard = "check_elf.py " + build + "/rust-user-third-target/x86_64-unknown-none/release/indianos-user --max-pages 128"
                self.assertIn(guard, result.stdout)
                self.assertLess(result.stdout.index(guard), result.stdout.index("cp " + build + "/rust-user-third-target"))
                if profile_name == "DESKTOP_G6_TWO_WRITERS":
                    self.assertIn("--features test-g6-two-writers", result.stdout)

    def test_native_compositor_size_lto_preserves_the_same_budget_and_all_fixture_features(self):
        profiles = {
            None: None, "DESKTOP_LOCK_ACCEPTANCE": "test-blocking-lock",
            "DESKTOP_FPU_ACCEPTANCE": "test-fpu-context",
            "DESKTOP_G7_ACCEPTANCE": "test-g7-native-files",
            "DESKTOP_G6_WRITER_ACCEPTANCE": "test-g6-writer",
            "DESKTOP_G6_TWO_WRITERS": "test-g6-two-writers",
            "DESKTOP_SLINT_PROBE": "test-slint-panel-input",
            "DESKTOP_SLINT_TIMERS": "test-slint-panel-timers",
        }
        for profile_name, feature in profiles.items():
            with self.subTest(profile=profile_name), tempfile.TemporaryDirectory() as tmp:
                build = str(Path(tmp) / "build")
                compositor = build + "/userland/compositor.elf"
                args = ["make", "-n", "DESKTOP_SESSION=1",
                        "DESKTOP_VOLUME_CONFIG=selected-volume.bin", "BUILD=" + build, compositor]
                if profile_name:
                    args.append(profile_name + "=1")
                    if profile_name == "DESKTOP_SLINT_TIMERS":
                        args.append("DESKTOP_SLINT_PROBE=1")
                result = subprocess.run(args, cwd=ROOT, text=True, capture_output=True, check=False)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn("CARGO_PROFILE_RELEASE_LTO=fat", result.stdout)
                self.assertIn("CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1", result.stdout)
                self.assertIn("CARGO_PROFILE_RELEASE_OPT_LEVEL=z", result.stdout)
                self.assertIn("--features desktop-compositor", result.stdout)
                guard = "check_elf.py " + build + "/rust-user-compositor-target/x86_64-unknown-none/release/indianos-user --max-pages 128"
                self.assertIn(guard, result.stdout)
                self.assertLess(result.stdout.index(guard), result.stdout.index("cp " + build + "/rust-user-compositor-target"))
                if feature:
                    self.assertIn("--features " + feature, result.stdout)

    def test_optional_slint_about_keeps_its_separate_profile(self):
        with tempfile.TemporaryDirectory() as tmp:
            build = str(Path(tmp) / "build")
            target = build + "/userland/compositor.elf"
            result = subprocess.run(["make", "-n", "DESKTOP_SESSION=1",
                "DESKTOP_SLINT_ABOUT=1", "DESKTOP_VOLUME_CONFIG=selected-volume.bin",
                "BUILD=" + build, target], cwd=ROOT, text=True, capture_output=True, check=False)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("rust-slint-about-target", result.stdout)
            self.assertNotIn("CARGO_PROFILE_RELEASE_OPT_LEVEL=z", result.stdout)
            self.assertNotIn("rust-user-compositor-target", result.stdout)

    def test_nested_ui_source_change_invalidates_existing_native_elf(self):
        # A nonempty existing ELF newer than the sources must be considered
        # current, then a hypothetical nested source edit must rebuild it.
        # Dry-run recipes only: no disk image or compiler is invoked.
        with tempfile.TemporaryDirectory() as tmp:
            build = Path(tmp) / "build"
            terminal = build / "userland" / "terminal.elf"
            terminal.parent.mkdir(parents=True)
            terminal.write_bytes(b"fixture")
            # The profile stamp uses FORCE and only changes its mtime when
            # actual content changes. A dry run cannot execute that cmp;
            # pin the already-established profile to isolate source edges.
            stamp = build / "boot-profile.state"
            stamp.write_text("same selected profile")
            args = ["make", "-n", "-o", str(stamp), "DESKTOP_SESSION=1",
                    "DESKTOP_VOLUME_CONFIG=selected-volume.bin", "BUILD=" + str(build)]
            before = subprocess.run([*args, str(terminal)], cwd=ROOT, text=True, capture_output=True)
            self.assertEqual(before.returncode, 0, before.stderr)
            self.assertNotIn("rust-user-third-target", before.stdout)
            after = subprocess.run([*args, "-W", "userland/rust/src/ui/notes/long_document/mod.rs",
                                    str(terminal)], cwd=ROOT, text=True, capture_output=True)
            self.assertEqual(after.returncode, 0, after.stderr)
            self.assertIn("rust-user-third-target", after.stdout)
            self.assertIn("check_elf.py", after.stdout)
            self.assertIn("--max-pages 128", after.stdout)

    def test_no_selection_is_invented_when_configuration_is_absent(self):
        result = profile("DESKTOP_SESSION=1", "DESKTOP_VOLUME_CONFIG=")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("no disk selection is invented", result.stderr)

    def test_experimental_or_reference_build_cannot_impersonate_native_desktop(self):
        for option in ("R031_FILES_GUI_TEST=1", "RUST_CORE=0", "RUST_USERLAND=0", "RUST_TOOLS=0"):
            with self.subTest(option=option):
                result = profile("DESKTOP_SESSION=1", "DESKTOP_VOLUME_CONFIG=selected-volume.bin", option)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("DESKTOP_SESSION", result.stderr)

    def test_trusted_selection_automatically_selects_desktop(self):
        result = profile("DESKTOP_VOLUME_CONFIG=selected-volume.bin")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.splitlines()[0], "desktop-init")
        self.assertIn("--features normal-desktop", result.stdout)
        rule = "edition:;@printf '%s\\n' '$(RESOLVED_EDITION)' '$(BOOT_CONFIG)'"
        result = subprocess.run(["make", "-s", "--eval", rule, "edition",
                                 "DESKTOP_VOLUME_CONFIG=selected-volume.bin"],
                                cwd=ROOT, text=True, capture_output=True, check=False)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.splitlines(), ["desktop", "boot/limine-desktop.conf"])

    def test_explicit_console_does_not_pack_an_ignored_desktop_selection(self):
        result = profile("EDITION=console", "DESKTOP_VOLUME_CONFIG=selected-volume.bin")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.splitlines()[0], "normal-init")
        self.assertNotIn("/etc/desktop-volume", result.stdout)
        self.assertNotIn("normal-desktop", result.stdout)

    def test_invalid_or_conflicting_editions_fail_closed(self):
        for options in (("EDITION=",), ("EDITION=%",), ("EDITION=server",),
                        ("EDITION=desktop console",), ("EDITION=desktop",),
                        ("EDITION=desktop", "DESKTOP_SESSION=0"),
                        ("EDITION=console", "DESKTOP_SESSION=1"),
                        ("DESKTOP_VOLUME_CONFIG=selected-volume.bin", "DESKTOP_SESSION=0"),
                        ("EDITION=desktop", "DESKTOP_VOLUME_CONFIG=path with spaces")):
            with self.subTest(options=options):
                self.assertNotEqual(profile(*options).returncode, 0)

    def test_desktop_rejects_partial_native_runtime_rollbacks(self):
        for option in ("RUST_MAIN", "RUST_USER_RUNTIME", "RUST_CPU_ENTRY", "RUST_BOOT",
                       "RUST_BOOT_PROTOCOL", "RUST_PAGING", "RUST_PAGING_CPU",
                       "RUST_INTERRUPTS", "RUST_TIMER", "RUST_PMM", "RUST_VMM",
                       "RUST_USER_IMAGE", "RUST_RUNTIME", "RUST_BOOT_STAGING"):
            with self.subTest(option=option):
                result = profile("EDITION=desktop", "DESKTOP_VOLUME_CONFIG=selected-volume.bin",
                                 option + "=0")
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(option + "=1", result.stderr)

    def test_desktop_cannot_be_replaced_by_command_line_derived_inputs(self):
        for override in ("RUST_FEATURES=", "RUST_FEATURES=--features normal-init",
                         "RUST_INIT_FEATURE=normal-init", "RUST_WORKER_FEATURE=normal-init",
                         "RUST_THIRD_FEATURE=normal-init", "INITRAMFS_EXTRA_ARGS=",
                         "INITRAMFS_EXTRA_DEPS="):
            with self.subTest(override=override):
                result = profile("EDITION=desktop", "DESKTOP_VOLUME_CONFIG=selected-volume.bin", override)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("derives " + override.split("=", 1)[0], result.stderr)

    def test_environment_override_cannot_replace_native_desktop_roles(self):
        for option in ("RUST_FEATURES", "RUST_INIT_FEATURE", "RUST_WORKER_FEATURE",
                       "RUST_THIRD_FEATURE", "INITRAMFS_EXTRA_ARGS", "INITRAMFS_EXTRA_DEPS"):
            with self.subTest(option=option):
                environment = dict(os.environ, **{option: ""})
                result = subprocess.run(["make", "-e", "-s", "--eval", RULE, "profile",
                                         "EDITION=desktop", "DESKTOP_VOLUME_CONFIG=selected-volume.bin"],
                                        cwd=ROOT, text=True, capture_output=True, check=False,
                                        env=environment)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("derives " + option, result.stderr)

    def test_explicit_console_preserves_advanced_profile_overrides(self):
        result = profile("EDITION=console", "RUST_INIT_FEATURE=normal-init", "RUST_FEATURES=")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.splitlines()[0], "normal-init")

    def test_personality_changes_invalidate_artifacts_in_a_reused_build_tree(self):
        with tempfile.TemporaryDirectory() as directory:
            build = Path(directory)
            artifact, stamp = build / "chosen", build / "boot-profile.state"
            rule = f"{artifact}: {stamp};@printf '%s\\n' '$(RESOLVED_EDITION)' >> $@"
            def choose(*options):
                result = subprocess.run(["make", "-s", "--eval", rule, str(artifact),
                                         "BUILD=" + directory, *options],
                                        cwd=ROOT, text=True, capture_output=True, check=False)
                self.assertEqual(result.returncode, 0, result.stderr)
            choose()
            first = stamp.stat().st_mtime_ns
            choose()
            self.assertEqual(stamp.stat().st_mtime_ns, first)
            self.assertEqual(artifact.read_text().splitlines(), ["console"])
            # A deliberately older artifact makes this independent of clock precision.
            os.utime(artifact, (1, 1))
            choose("DESKTOP_VOLUME_CONFIG=selected-volume.bin")
            self.assertEqual(artifact.read_text().splitlines(), ["console", "desktop"])
            self.assertIn("edition=desktop", stamp.read_text())

    def test_console_baseline_excludes_all_graphical_session_services(self):
        # Console is a headless packaging boundary for future Ops Plane,
        # not evidence that a server workload or product already exists.
        with tempfile.TemporaryDirectory() as directory:
            result = subprocess.run(
                ["make", "-n", "-j1", "MAKE=true", "image", "BUILD=" + directory,
                 "EDITION=console", "RUST_CORE=1"],
                cwd=ROOT, text=True, capture_output=True, check=False,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            commands = result.stdout
            self.assertIn("--features normal-init", commands)
            self.assertIn("pack --elf", commands)
            self.assertIn("--name /bin/init", commands)
            self.assertIn("xorriso -as mkisofs", commands)
            for forbidden in ("--features normal-desktop", "--features desktop-init",
                              "--features desktop-files", "--features desktop-terminal",
                              "--features desktop-compositor", "--features slint-about",
                              "--extra-elf", "--extra2-elf", "--extra3-elf",
                              "/bin/compositor", "/etc/desktop-volume", "--check-selection",
                              "experiments/slint-panel/Cargo.toml"):
                self.assertNotIn(forbidden, commands)
            # Both experimental graphical profiles must fail closed when
            # explicitly selected on the console personality.
            for feature in ("DESKTOP_SLINT_PROBE=1", "DESKTOP_SLINT_ABOUT=1"):
                selected = profile("EDITION=console", "DESKTOP_VOLUME_CONFIG=selected-volume.bin", feature)
                self.assertNotEqual(selected.returncode, 0)
                self.assertIn("requires a desktop edition", selected.stderr)

    def test_console_normal_init_has_no_toolkit_dependency(self):
        user = tomllib.loads((ROOT / "userland/rust/Cargo.toml").read_text())
        kernel = tomllib.loads((ROOT / "rust/kernel_core/Cargo.toml").read_text())
        self.assertEqual(user["dependencies"], {})
        self.assertEqual(user["features"]["normal-init"], [])
        self.assertNotIn("slint-about", user["features"])
        pending = ["normal-init"]
        seen = set()
        while pending:
            feature = pending.pop()
            if feature in seen:
                continue
            seen.add(feature)
            pending.extend(kernel["features"][feature])
        self.assertNotIn("normal-desktop", seen)
        self.assertFalse(any(name.startswith(("test-", "dep:", "orbit-")) for name in seen))

    def test_slint_about_fail_fast_goal_preserves_the_full_image_recipe(self):
        workflow = (ROOT / ".github/workflows/slint-about-pilot.yml").read_text()
        self.assertIn("make -j1 build/about-image/userland/compositor.elf image", workflow)
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            selection = root / "selection.bin"
            selection.touch()  # no real execution; inspect the Make recipe only
            build = root / "image"
            result = subprocess.run(
                ["make", "-n", "-j1", "MAKE=true", str(build / "userland/compositor.elf"), "image",
                 "BUILD=" + str(build), "EDITION=desktop", "DESKTOP_SESSION=1", "RUST_CORE=1",
                 "DESKTOP_SLINT_ABOUT=1", "BOOT_CONFIG=boot/limine-desktop.conf",
                 "DESKTOP_VOLUME_CONFIG=" + str(selection)],
                cwd=ROOT, text=True, capture_output=True, check=False,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            commands = result.stdout
            self.assertEqual(commands.count("--features slint-about --bin indianos-slint-about"), 1)
            slint_check = "experiments/slint-panel/check_elf.py " + str(build) + "/rust-slint-about-target/x86_64-unknown-none/release/indianos-slint-about"
            self.assertEqual(commands.count(slint_check), 1)
            self.assertEqual(commands.count("experiments/slint-panel/check_elf.py"), 3)
            self.assertLess(commands.index("--check-selection"),
                            commands.index("--features slint-about --bin indianos-slint-about"))
            self.assertLess(commands.index(slint_check),
                            commands.index("cargo build --manifest-path rust/kernel_core/Cargo.toml"))
            self.assertIn("--extra3-name /bin/compositor", commands)
            self.assertIn("xorriso -as mkisofs", commands)
            self.assertIn("bios-install", commands)

    def test_generic_desktop_build_validates_selection_before_native_compilation(self):
        with tempfile.TemporaryDirectory() as directory:
            result = subprocess.run(["make", "-s", "kernel", "BUILD=" + directory,
                                     "DESKTOP_VOLUME_CONFIG=missing-selection.bin", "CARGO=false"],
                                    cwd=ROOT, text=True, capture_output=True, check=False)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("desktop-volume-preflight", result.stderr)
            self.assertFalse((Path(directory) / "indianos.elf").exists())

    def test_console_and_existing_experimental_profiles_are_preserved(self):
        for option, expected in ((None, "normal-init"), ("R031_FILES_GUI_TEST=1", "r031-files-shell"),
                                 ("R031_SUPERVISOR_TEST=1", "r031-supervisor-shell"),
                                 ("PREEMPT_SELFTEST=1", "preempt-a")):
            with self.subTest(option=option):
                result = profile(*(tuple() if option is None else (option,)))
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(result.stdout.splitlines()[0], expected)
                self.assertNotIn("--features normal-desktop", result.stdout)
