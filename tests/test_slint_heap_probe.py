"""Negative controls for Slint lab heap and unrelated-draft evidence."""
import sys
from pathlib import Path
import unittest
from tempfile import TemporaryDirectory
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
try:
    from test_slint_about_qemu import (verify_recovery_card_events, card_frame_work, recovery_card_frame_work,
        FRAME_PRESENTED_LINE, FRAME_PUBLISHED_LINE, verify_about_pointer_journey, about_pointer_targets, ABOUT_POINTER_SCOPE, exercise_about_pointer, ABOUT_POINTER_CAPTURES)
    from test_slint_panel_qemu import (ACK, HEAP_RECOVERY, PROBE, verify_heap_recovery,
                                       verify_rejected_surface, verify_terminal_isolation,
                                       interaction_sample, interaction_observations, exercise_input,
                                       ACTION, FRAME_PRESENTED, panel_parking_point, move_pointer)
finally:
    sys.path.pop(0)


class SettingsFrameWorkEvidence(unittest.TestCase):
    presented = FRAME_PRESENTED_LINE + b"\n"
    published = FRAME_PUBLISHED_LINE + b"\n"
    opened = b"IndianOS user: desktop PID4 Slint About open heap=0x0d18 peak=0x1250\n"
    closed = b"IndianOS user: desktop PID4 Slint About closed heap=0x0d18 peak=0x1250\n"

    def metrics(self, width=640, height=480, cycles=10, calls=500):
        return (f"IndianOS user: desktop PID4 frame metrics cycles=0x{cycles:016x} "
                f"calls=0x{calls:016x} pixels=0x{width*height:016x}\n").encode()

    def test_each_transition_uses_fresh_completed_frame_at_both_viewports(self):
        for geometry in ((640, 480), (1280, 800)):
            good = self.presented + self.metrics(*geometry, calls=1000)
            data = good + self.opened + self.published + good + self.closed + self.published
            result = card_frame_work(data, geometry)
            self.assertEqual([row["state"] for row in result], ["open", "closed"])
            self.assertTrue(all(row["pixels"] == geometry[0]*geometry[1] for row in result))
            self.assertEqual(result[0]["heap_bytes"], 3352)
            self.assertEqual(result[0]["peak_bytes"], 4688)

    def test_rejects_stale_or_ambiguous_work_and_incomplete_publication(self):
        good = self.presented + self.metrics()
        for bad in (self.opened + self.published, self.metrics() + self.opened + self.published,
                    good + self.published + self.opened + self.published,
                    good + self.metrics() + self.opened + self.published,
                    good + self.opened, good + self.opened + self.presented,
                    good + self.opened + self.closed + self.published,
                    self.presented + self.metrics(cycles=0) + self.opened + self.published,
                    self.presented + self.metrics(calls=1) + self.opened + self.published,
                    self.presented + self.metrics(1280, 800) + self.opened + self.published):
            with self.subTest(bad=bad), self.assertRaises(AssertionError):
                card_frame_work(bad, (640, 480))
        self.assertEqual(card_frame_work(good + self.published, (640, 480)), [])
        with self.assertRaises(AssertionError):
            card_frame_work(b"", (800, 600))


    def test_recovery_publishes_its_own_frames_within_each_incarnation(self):
        ready = b"IndianOS: G4 compositor-only replacement ready\n"
        for geometry in ((640,480),(1280,800)):
            fresh = self.presented + self.metrics(*geometry,calls=1000)
            before = fresh+self.opened+self.published+fresh+self.closed+self.published
            after = ready+before
            result = recovery_card_frame_work(before+after,len(before),geometry)
            self.assertEqual(result["before"], result["after"])
            for bad in (after.replace(self.published,b"",1),
                        after.replace(fresh,b"",1),
                        ready+fresh+self.opened+self.closed+self.published):
                with self.assertRaises(AssertionError):
                    recovery_card_frame_work(before+bad,len(before),geometry)
            # A publication that crosses the fault boundary is not evidence
            # of the previous incarnation's completed card transition.
            truncated=before[:-len(self.published)]
            with self.assertRaises(AssertionError):
                recovery_card_frame_work(truncated+self.published+after,len(truncated),geometry)

    def test_about_native_pointer_cancel_and_fresh_close_are_independently_replayable(self):
        for geometry in ((640,480),(1280,800)):
            body,back=about_pointer_targets(geometry)
            def frame(event=b""):
                return self.presented+self.metrics(*geometry,calls=1000)+event+self.published
            def pointer(target,buttons):
                x,y=target
                return (f"IndianOS user: desktop physical pointer x=0x{x:08x} "
                        f"y=0x{y:08x} buttons=0x{buttons:08x}\n").encode()
            press=pointer(body,1)
            held=pointer(back,1)
            release=pointer(back,0)
            good=(frame(self.opened)+frame()+pointer(body,0)+frame()+press+
                  frame()+held+frame()+release+frame(self.closed)+held+
                  frame()+release+frame(self.opened))
            actual=verify_about_pointer_journey(good,geometry)
            self.assertEqual(actual["scope"],ABOUT_POINTER_SCOPE)
            self.assertEqual([row["buttons"] for row in actual["states"]],[1,1,0,1,0])
            self.assertEqual([row["y"] for row in actual["states"]],[body[1],back[1],back[1],back[1],back[1]])
            bad=(
                good.replace(press,b"",1), # missing press
                good.replace(press,press+press,1), # duplicate
                good.replace(frame()+held,held,1), # stale/absent presented frame
                good.replace(frame()+held,self.presented+self.metrics(800,600,calls=1000)+self.published+held,1), # wrong viewport
                good.replace(frame()+release+frame(self.closed),frame(self.closed)+release,1), # close before release
                good.replace(frame(self.closed)+held,frame(self.closed)+frame()+held,1), # close from a different frame
                good.replace(frame()+press,frame()+press+b"prefix "+press,1), # forged exact marker
                good.replace(frame()+release,frame()+release+b"IndianOS user: "+ACK.encode()+b"\n",1),
                good.replace(held, pointer((back[0]-1,back[1]),1),1),
            )
            for index,data in enumerate(bad):
                with self.subTest(geometry=geometry,index=index),self.assertRaises(AssertionError):
                    verify_about_pointer_journey(data,geometry)

    def test_about_physical_route_uses_one_fresh_click_after_the_inert_hold(self):
        from types import SimpleNamespace
        for geometry in ((640,480),(1280,800)):
            body,back=about_pointer_targets(geometry);park=(geometry[0]-36,52)
            session=SimpleNamespace(output=bytearray(),until=lambda *a,**k: None)
            calls=[]
            def move(_session,previous,target,buttons=0):
                calls.append(("move",previous,target,buttons))
            def button(_session,target,buttons):
                calls.append(("button",target,buttons))
            def capture(_session,folder,name):
                calls.append(("capture",name));return geometry
            with patch("test_slint_about_qemu.move_pointer",side_effect=move), \
                 patch("test_slint_about_qemu.pointer_button",side_effect=button), \
                 patch("test_slint_about_qemu.picture",side_effect=capture), \
                 patch("test_slint_about_qemu.verify_card") as cards, \
                 patch("test_slint_about_qemu.verify_text_pixels") as settings, \
                 patch("test_slint_about_qemu.verify_read_only_input"):
                exercise_about_pointer(session,Path("."),geometry,park)
            self.assertEqual(calls,[("move",park,body,0),("button",body,1),
                ("move",body,back,1),("capture",ABOUT_POINTER_CAPTURES[0]),("button",back,0),
                ("capture",ABOUT_POINTER_CAPTURES[1]),("button",back,1),("button",back,0),
                ("capture",ABOUT_POINTER_CAPTURES[2]),("move",back,park,0)])
            self.assertEqual(cards.call_count,2)
            settings.assert_called_once_with(geometry,"settings-title","SETTINGS")


class SlintPid4RecoveryEvidence(unittest.TestCase):
    def test_distinct_card_cycles_before_and_after_fresh_replacement(self):
        opened = b"IndianOS user: desktop PID4 Slint About open   heap=0x0d38 peak=0x1270\n"
        closed = b"IndianOS user: desktop PID4 Slint About closed heap=0x0d38 peak=0x1270\n"
        ready = b"IndianOS: G4 compositor-only replacement ready\n"
        before = opened + closed
        after = ready + opened + closed
        verify_recovery_card_events(before+after, len(before))
        for bad in (opened+closed, ready+closed+opened, ready+opened,
                    opened+ready+closed, ready+ready+opened+closed,
                    ready+opened+opened+closed, ready+opened+closed+b"IndianOS user: desktop PID4 Slint About fallback heap=0x0d38 peak=0x1270\n",
                    ready+b"untrusted "+opened+closed,
                    after.replace(b"heap=0x0d38", b"heap=0x0d39"),
                    after.replace(b"peak=0x1270", b"peak=0x8000")):
            with self.subTest(bad=bad), self.assertRaises(AssertionError):
                verify_recovery_card_events(before+bad,len(before))
        for bad_before in (opened,closed+opened,opened+closed+closed):
            with self.subTest(before=bad_before),self.assertRaises(AssertionError):
                verify_recovery_card_events(bad_before+after,len(bad_before))


class HeapRecoveryEvidence(unittest.TestCase):
    def test_single_exact_ordered_marker(self):
        verify_heap_recovery([b"unrelated", HEAP_RECOVERY, PROBE.encode()], timed=True)

    def test_missing_duplicate_misordered_or_partial_marker_rejected(self):
        ready = PROBE.encode()
        for lines in ([ready], [HEAP_RECOVERY] * 2 + [ready],
                      [ready, HEAP_RECOVERY], [HEAP_RECOVERY],
                      [HEAP_RECOVERY, ready, ready], [HEAP_RECOVERY[:-1], ready],
                      [b"prefix " + HEAP_RECOVERY, ready]):
            with self.subTest(lines=lines), self.assertRaises(AssertionError):
                verify_heap_recovery(lines, timed=True)

    def test_other_profile_does_not_run_pressure(self):
        verify_heap_recovery([PROBE.encode()], timed=False)
        with self.assertRaises(AssertionError):
            verify_heap_recovery([HEAP_RECOVERY, PROBE.encode()], timed=False)


class TerminalIsolationEvidence(unittest.TestCase):
    def test_only_exact_draft_region_and_no_terminal_ack(self):
        before = (2, 2, bytes(range(12)))
        different_outside = (2, 2, before[2][:3] + b"xyz" + before[2][6:])
        verify_terminal_isolation(before, different_outside, (0, 0, 1, 1), b"Slint action")

    def test_changed_draft_byte_or_terminal_input_rejected(self):
        before = (2, 2, bytes(range(12)))
        changed = (2, 2, b"x" + before[2][1:])
        with self.assertRaises(AssertionError):
            verify_terminal_isolation(before, changed, (0, 0, 1, 1), b"Slint action")
        with self.assertRaises(AssertionError):
            verify_terminal_isolation(before, before, (0, 0, 1, 1), ACK.encode())


class RejectedSurfaceEvidence(unittest.TestCase):
    def test_full_client_region_including_unsampled_row_is_exact(self):
        width, height = 214, 183
        pixels = bytes(width * height * 3)
        before = width, height, pixels
        verify_rejected_surface(before, before)
        changed = bytearray(pixels)
        changed[(140 * width + 139) * 3 + 1] = 1
        with self.assertRaises(AssertionError):
            verify_rejected_surface(before, (width, height, bytes(changed)))

    def test_viewport_mismatch_rejected(self):
        before = (214, 183, bytes(214 * 183 * 3))
        with self.assertRaises(AssertionError):
            verify_rejected_surface(before, (215, 183, bytes(215 * 183 * 3)))


class InteractionPerformanceEvidence(unittest.TestCase):
    metrics = [{"cycles": 150, "calls": 4, "pixels": 1280 * 800}]
    digest = "a" * 64

    def sample(self, name="keyboard-0", started=10, published=20, captured=30,
               metrics=None, digest=None):
        return interaction_sample(name, started, published, captured,
                                  self.metrics if metrics is None else metrics,
                                  self.digest if digest is None else digest, (1280, 800))

    def test_distinguishes_publication_capture_and_pointer_parking(self):
        keyboard = self.sample()
        pointer = self.sample("pointer-0")
        self.assertEqual(keyboard["dispatch_to_verified_publication_ns"], 10)
        self.assertEqual(keyboard["dispatch_to_verified_capture_ns"], 20)
        self.assertFalse(keyboard["parking_before_capture"])
        self.assertTrue(pointer["parking_before_capture"])
        self.assertEqual(pointer["pid4_frame_work"], self.metrics)

    def test_rejects_impossible_time_geometry_or_unvalidated_digest(self):
        for kwargs in ({"started": 20}, {"captured": 19}, {"metrics": []},
                       {"metrics": [{"cycles": 50, "calls": 4, "pixels": 640 * 480}]},
                       {"digest": "not-a-frame"}, {"name": "pointer-3"}):
            with self.subTest(kwargs=kwargs), self.assertRaises(AssertionError):
                self.sample(**kwargs)

    def test_complete_ordered_samples_linked_to_exact_frames(self):
        samples = [self.sample(f"{kind}-{index}") for index in range(3)
                   for kind in ("keyboard", "pointer")]
        hashes = {f"slint-{sample['action']}.ppm": self.digest for sample in samples}
        self.assertEqual(interaction_observations(samples, hashes)["clock"], "host-monotonic-ns")
        for bad in (samples[:-1], samples[::-1], samples[:-1] + [samples[0]]):
            with self.assertRaises(AssertionError):
                interaction_observations(bad, hashes)
        hashes["slint-keyboard-0.ppm"] = "b" * 64
        with self.assertRaises(AssertionError):
            interaction_observations(samples, hashes)


    def test_harness_keeps_pixel_oracles_and_records_six_physical_action_samples(self):
        # A synthetic session exercises the host harness wiring, not QEMU.
        width, height = 640, 480

        class Session:
            output = bytearray()
            active = False

            def publication(self):
                self.output.extend(FRAME_PRESENTED + b"\n"
                    + b"IndianOS user: desktop PID4 frame metrics cycles=0x0000000000000096 "
                      b"calls=0x0000000000000004 pixels=0x000000000004b000\n"
                      b"IndianOS user: desktop PID4 full frame published\n")

            def action(self, active):
                self.active = active
                self.output.extend((ACTION + ("active" if active else "idle") + "\n").encode())
                self.publication()

            def hmp(self, command):
                if command == "sendkey ret 80":
                    self.action(True)
                elif command == "sendkey 2 80":
                    self.output.extend(b"R031.1 user switched to Terminal app\n")
                elif command == "sendkey 1 80":
                    self.output.extend(b"R031.1 user switched to Files app\n")
                    self.publication()
                else:
                    raise AssertionError(command)

            def until(self, marker, deadline, since=0):
                assert marker.encode() in self.output[since:]

            def shot(self, path):
                pixels = bytearray(width * height * 3)
                for x, y, w, h, rgb in (
                    (52, 20, 8, 24, b"\x00\xff\xff"),
                    (18, 18, 28, 28, b"\xff\xff\x00" if self.active else b"\xff\x00\x00"),
                    (66, 18, 28, 28, b"\x00\xff\x00"),
                    (114, 18, 28, 28, b"\x00\x00\xff"),
                ):
                    for row in range(119 + y, 119 + y + h):
                        start = (row * width + 54 + x) * 3
                        pixels[start:start + w * 3] = rgb * w
                path.write_bytes(f"P6\n{width} {height}\n255\n".encode() + pixels)
                return width, height, bytes(pixels)

        session = Session()

        def button(target, position, buttons):
            if not buttons and target.active:
                target.action(False)

        with TemporaryDirectory() as folder, \
                patch("test_slint_panel_qemu.move_pointer"), \
                patch("test_slint_panel_qemu.pointer_button", side_effect=button):
            hashes, observations = exercise_input(session, Path(folder),
                                                 (width, height, bytes(width * height * 3)))
        self.assertEqual(len(hashes), 9)  # six actions plus all rejection/focus screenshots
        self.assertEqual(len(observations["samples"]), 6)
        self.assertEqual(observations["pointer_parking_target"], [240, 218])
        self.assertTrue(all(sample["pid4_frame_work"][0]["pixels"] == width * height
                            for sample in observations["samples"]))


class PointerParkingEvidence(unittest.TestCase):
    def test_nearby_park_is_clear_of_complete_client_at_both_viewports(self):
        for width, height in ((640, 480), (1280, 800)):
            x, y = panel_parking_point(width, height)
            self.assertGreaterEqual(x - 214, 24)
            self.assertGreaterEqual(y - 183, 24)
            self.assertLess(x + 24, width)
            self.assertLess(y + 24, height)
        with self.assertRaises(AssertionError):
            panel_parking_point(320, 240)

    def test_parking_uses_real_bounded_motion_path_and_fresh_ack_for_each_packet(self):
        class Session:
            output = bytearray()

            def __init__(self):
                self.commands = []

            def hmp(self, command):
                self.commands.append(command)

        for width, height in ((640, 480), (1280, 800)):
            near = Session()
            far = Session()
            with patch("test_normal_desktop_qemu.await_pointer") as acknowledge:
                move_pointer(near, (78, 143), panel_parking_point(width, height))
                self.assertEqual(acknowledge.call_count, 2)
                self.assertEqual(acknowledge.call_args.args[1:4], (240, 218, 0))
            with patch("test_normal_desktop_qemu.await_pointer") as acknowledge:
                move_pointer(far, (78, 143), (width - 100, 240))
                self.assertEqual(acknowledge.call_count, 5 if width == 640 else 12)
            self.assertEqual(near.commands, ["mouse_move 100 75", "mouse_move 62 0"])


if __name__ == "__main__":
    unittest.main()
