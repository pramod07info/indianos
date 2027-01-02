"""Negative controls for actual normal desktop QEMU evidence, not a guest mock."""
import ast
import contextlib
import io
import json
from pathlib import Path
import struct
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch
import zlib

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
try:
    import test_normal_desktop_qemu as harness
    import test_window_switcher_qemu as switcher_harness
finally:
    sys.path.pop(0)


class RejectedFilesFilterPhysicalPointerEvidence(unittest.TestCase):
    def test_click_uses_last_released_park_and_restores_it(self):
        for size,previous in (((1280,800),(1180,650)),((640,480),(540,330))):
            with self.subTest(size=size):
                def receipt(x,y,b=0):
                    return (f"IndianOS user: desktop physical pointer x=0x{x:08x} "
                            f"y=0x{y:08x} buttons=0x{b:08x}\n").encode()
                session=SimpleNamespace(output=receipt(size[0]//2,size[1]//2)+receipt(*previous))
                frame=(*size,bytes(size[0]*size[1]*3))
                x,y,_=harness.text_field_bounds(frame,"files-browser-0")
                target=(x+17*12+4,y+7)
                with patch.object(harness,"move_pointer") as move, patch.object(harness,"pointer_button") as button:
                    harness.click_rejected_files_filter(session,frame)
                self.assertEqual([c.args for c in move.call_args_list],[(session,previous,target),(session,target,previous)])
                self.assertEqual([c.args for c in button.call_args_list],[(session,target,1),(session,target,0)])

    def test_missing_partial_held_or_out_of_bounds_pointer_fails_closed(self):
        good=b"IndianOS user: desktop physical pointer x=0x0000049c y=0x0000028a buttons=0x00000000\n"
        for trace in (b"",good[:-1],good.replace(b"buttons=0x00000000",b"buttons=0x00000001"),
                      good.replace(b"x=0x0000049c",b"x=0x00000500"),good+b"prefix "+good):
            with self.subTest(trace=trace), patch.object(harness,"move_pointer") as move, patch.object(harness,"pointer_button") as button:
                with self.assertRaises(AssertionError):
                    harness.click_rejected_files_filter(SimpleNamespace(output=trace),(1280,800,b""))
                move.assert_not_called()
                button.assert_not_called()


class DockPinCaptureLabelEvidence(unittest.TestCase):
    def test_multiword_pin_names_are_single_hmp_filename_tokens(self):
        labels=("FOCUS LAYOUT","FAVORITES","STATUS","RECENT")
        names=[harness.dock_pin_capture_label(label) for label in labels]
        self.assertEqual(names,["pins-focus-layout","pins-favorites","pins-status","pins-recent"])
        self.assertEqual(len(set(names)),len(labels))
        for name in names:
            for phase in ("preview","applied","open","undo"):
                self.assertNotRegex(name+"-"+phase,r"\s")
        for label in ("","../outside","focus;shutdown"):
            with self.assertRaises(AssertionError):
                harness.dock_pin_capture_label(label)


class NativePaletteScopeInventory(unittest.TestCase):
    def test_independent_source_inventory_catches_stale_scope_counts(self):
        apps,views,total=harness.native_palette_scope_counts()
        self.assertGreaterEqual(apps,3)
        self.assertGreaterEqual(views,26)
        self.assertEqual(apps+views,total)

    def test_catalog_parser_rejects_missing_duplicate_and_unknown_rows(self):
        source = ('const INDEX_SIZE:usize=if cfg!(feature="slint-about"){1}else{2};\n'
                  'const INDEX:[Command;INDEX_SIZE]=[\n'
                  ' Command{target:Target::Files,label:b"OPEN FILES",category:b"APP",keywords:b"FILES"},\n'
                  ' Command{target:Target::FocusLayout,label:b"FOCUS LAYOUT",category:b"VIEW",keywords:b"WORKSPACE"},\n'
                  '];\n')
        self.assertEqual(harness.native_palette_scope_counts(source),(1,1,2))
        for invalid in (source.replace("FocusLayout","Files"),source.replace('category:b"VIEW"','category:b"UNKNOWN"'),
                        source.replace('else{2}','else{3}')):
            with self.assertRaisesRegex(AssertionError,"missing, unknown or duplicate"):
                harness.native_palette_scope_counts(invalid)


class FreeWorkAreaMapEvidence(unittest.TestCase):
    def test_independent_union_matches_deduplicated_pixel_set(self):
        cases = ((0,44,10,8,False),(4,50,8,5,False),(-5,46,10,9,False),
                 (100,100,0,0,False),(1,50,5,5,True))
        for a in cases:
            for b in cases:
                expected = {(x,y) for x in range(12) for y in range(48,58)
                            if not any(not z[4] and z[0]<=x<z[0]+z[2] and z[1]<=y<z[1]+z[3] for z in (a,b))}
                self.assertEqual(harness.free_work_area_pixels(12,100,(a,b)),len(expected))
        for bad in ((0,100,cases[:2]),(12,90,cases[:2]),(12,100,cases[:1]),(12,100,((0,0,-1,1,False),cases[0]))):
            with self.assertRaises(ValueError):
                harness.free_work_area_pixels(*bad)

    def test_no_proposal_is_not_zero_or_live_geometry(self):
        image = (640,480,b"")
        live = ((45,75,338,294,False),(266,121,338,294,False))
        with patch.object(harness,"verify_text_pixels") as check:
            harness.verify_map_free(image,live,None)
        self.assertEqual(check.call_args_list[1].args,(image,"placement-map-free-proposed","FREE PX NONE"))
        self.assertEqual(check.call_args_list[0].args[2],"FREE PX "+str(harness.free_work_area_pixels(640,480,live)))


class SessionEntryTitleEvidence(unittest.TestCase):
    @staticmethod
    def frame(size, titles):
        w, h = size
        pixels = bytearray(w * h * 3)
        for x, y, label in titles:
            for i, char in enumerate(label):
                for dy in range(14):
                    for dx in range(10):
                        if harness.GLYPHS[char][dy // 2] & (1 << (4 - dx // 2)):
                            offset = ((y + dy) * w + x + i * 12 + dx) * 3
                            pixels[offset:offset+3] = bytes((38, 53, 80))
        return w, h, bytes(pixels)

    def test_exact_position_and_page_are_independent_at_both_viewports(self):
        for size in ((640, 480), (1280, 800)):
            x = size[0] - 418
            listing = self.frame(size, [(x, 110, "1 VISUAL AIDS CHANGED"),
                                        (x, 133, "2 FOCUS FILES"),
                                        (x, 156, "3 STYLE APPLIED")])
            detail = self.frame(size, [(x, 73, "AIDS 2 OF 2  ENTRY 1/3")])
            harness.verify_session_entry_title(detail, listing, "AIDS 2 OF 2", 1)
            for wrong in ("AIDS 2 OF 2  ENTRY 1/4", "AIDS 2 OF 2  ENTRY 2/3",
                          "AIDS 1 OF 2  ENTRY 1/3"):
                with self.assertRaises(AssertionError):
                    harness.verify_session_entry_title(self.frame(size, [(x, 73, wrong)]),
                                                       listing, "AIDS 2 OF 2", 1)
            with self.assertRaisesRegex(AssertionError, "no matching retained"):
                harness.verify_session_entry_title(detail, listing, "AIDS 2 OF 2", 4)
            gap = self.frame(size, [(x, 110, "1 VISUAL AIDS CHANGED"),
                                    (x, 156, "3 STYLE APPLIED")])
            with self.assertRaisesRegex(AssertionError, "numbering has a gap"):
                harness.verify_session_entry_title(detail, gap, "AIDS 2 OF 2", 1)


class DesktopPhaseTimings(unittest.TestCase):
    def test_success_preserves_return_value_and_reports_host_time(self):
        output = io.StringIO()
        result = object()
        call = Mock(return_value=result)
        with patch.object(harness.time, "monotonic", side_effect=(10, 12.5)), \
             contextlib.redirect_stdout(output):
            self.assertIs(harness.timed_phase("fixture-step", call, "disk", 2), result)
        call.assert_called_once_with("disk", 2)
        self.assertEqual(output.getvalue().splitlines(),
                         ["Desktop phase START fixture-step", "Desktop phase DONE fixture-step: 2.50s"])

    def test_failure_is_not_retried_or_converted_to_success(self):
        output = io.StringIO()
        failure = AssertionError("actual guest assertion")
        call = Mock(side_effect=failure)
        with patch.object(harness.time, "monotonic", side_effect=(42, 43)), \
             contextlib.redirect_stdout(output):
            with self.assertRaises(AssertionError) as issued:
                harness.timed_phase("fixture-step", call)
        self.assertIs(issued.exception, failure)
        call.assert_called_once_with()
        self.assertEqual(output.getvalue().splitlines(),
                         ["Desktop phase START fixture-step", "Desktop phase FAIL fixture-step: 1.00s"])


def literal_pixel_expectation_errors(source):
    """Fail fast on impossible static pixel checks before the real QEMU journey.

    The full physical-input scenario remains authoritative. Computed labels,
    field names and offsets still require runtime verification.
    """
    size = (1280, 800)
    frame = (*size, bytes(size[0] * size[1] * 3))
    for node in ast.walk(ast.parse(source)):
        if not (isinstance(node, ast.Call) and isinstance(node.func, ast.Name)
                and node.func.id == "verify_text_pixels" and len(node.args) >= 3):
            continue
        field, expected = node.args[1:3]
        if not (isinstance(expected, ast.Constant) and isinstance(expected.value, str)):
            continue
        label = expected.value
        prefix = f"line {node.lineno}: {label!r}"
        if not label or not label.isascii() or any(c not in harness.GLYPHS for c in label.upper()):
            yield f"{prefix}: unsupported glyph expectation"
            continue
        if not (isinstance(field, ast.Constant) and isinstance(field.value, str)):
            continue
        try:
            x, y, count = harness.text_field_bounds(frame, field.value)
        except AssertionError as exc:
            yield f"{prefix}: {exc}"
            continue
        # The explicitly condensed Memory and Hex review controls use 11px pitch.
        required = (len(label)-1)*11+10 if field.value in ("calculator-memory-sub-label","converter-hex-bases","decimal-history-recover-label") else len(label)*12
        if required > count:
            yield f"{prefix}: label exceeds {field.value} width"
        offset = node.args[3] if len(node.args) > 3 else None
        if offset is not None:
            try:
                dx, dy = ast.literal_eval(offset)
            except (TypeError, ValueError):
                continue
            if not isinstance(dx, int) or not isinstance(dy, int):
                yield f"{prefix}: invalid constant offset"
                continue
            x, y = x + dx, y + dy
        if x < 0 or y < 0 or x + count > size[0] or y + 14 > size[1]:
            yield f"{prefix}: translated field outside framebuffer"


def literal_physical_key_errors(source):
    """Preflight direct or literal-loop calls to the narrow physical key helper.

    Call the real helper against a non-guest recorder; do not duplicate its
    allowed-key table, execute the source script or claim guest input proof.
    Computed runtime values remain covered by the real guest path.
    """
    errors = []
    def check(line, value):
        if not isinstance(value, str):
            return
        recorder = Mock()
        recorder.output = bytearray()
        try:
            harness.acknowledged_key(recorder, value)
        except AssertionError as exc:
            errors.append(f"line {line}: {value!r}: {exc}")
        else:
            if recorder.hmp.call_args_list != [unittest.mock.call(f"sendkey {value} 80")]:
                errors.append(f"line {line}: {value!r}: incorrect physical key command")

    def literal_values(node):
        if isinstance(node, (ast.Tuple, ast.List)):
            values = []
            for child in node.elts:
                if isinstance(child, ast.Starred):
                    expanded = literal_values(child.value)
                    if not isinstance(expanded, (str, tuple, list)):
                        raise ValueError("nonliteral starred key sequence")
                    values.extend(expanded)
                else:
                    values.append(literal_values(child))
            return values
        return ast.literal_eval(node)

    class StaticCalls(ast.NodeVisitor):
        def __init__(self):
            self.bindings = {}

        def visit_For(self, node):
            previous = self.bindings.copy()
            targets = [node.target] if isinstance(node.target, ast.Name) else getattr(node.target, "elts", ())
            names = [target.id if isinstance(target, ast.Name) else None for target in targets]
            for name in names:
                self.bindings.pop(name, None)
            try:
                values = literal_values(node.iter)
            except (ValueError, TypeError):
                values = None
            if isinstance(values, (str, tuple, list)) and names:
                for i, name in enumerate(names):
                    if name is None:
                        continue
                    if len(names) == 1:
                        self.bindings[name] = list(values)
                    elif all(isinstance(v, (tuple, list)) and len(v) == len(names) for v in values):
                        self.bindings[name] = [v[i] for v in values]
            for statement in node.body:
                self.visit(statement)
            self.bindings = previous
            for statement in node.orelse:
                self.visit(statement)

        def visit_Call(self, node):
            if isinstance(node.func, ast.Name) and node.func.id == "acknowledged_key" and len(node.args) >= 2:
                key = node.args[1]
                if isinstance(key, ast.Constant):
                    check(node.lineno, key.value)
                elif isinstance(key, ast.Name):
                    for value in self.bindings.get(key.id, ()):
                        check(node.lineno, value)
            self.generic_visit(node)

    StaticCalls().visit(ast.parse(source))
    return errors


class PhysicalKeyPreflight(unittest.TestCase):
    def test_static_normal_and_switcher_key_commands_use_the_real_helper_contract(self):
        for script in ("test_normal_desktop_qemu.py", "test_window_switcher_qemu.py"):
            with self.subTest(script=script):
                self.assertEqual(literal_physical_key_errors((ROOT / "tools" / script).read_text()), [])

    def test_files_digit_helper_requires_exact_single_digit_and_fresh_files_ack(self):
        for digit in "0123456789":
            session=Mock();session.output=b"prior bytes"
            with self.assertRaisesRegex(AssertionError,"invalid frame publication boundary"):
                harness.files_digit_key(session,digit)
            session.hmp.assert_called_once_with(f"sendkey {digit} 80")
            session.until.assert_called_once_with("desktop Files browser action acknowledged",20,since=len(session.output))
        for invalid in ("","02","q","9;quit","٠"):
            session=Mock();session.output=b""
            with self.assertRaises(AssertionError):
                harness.files_digit_key(session,invalid)
            session.hmp.assert_not_called();session.until.assert_not_called()

    def test_rejects_the_previous_notes_help_failure_and_unapproved_tokens(self):
        source = """
acknowledged_key(session, "2")
acknowledged_key(session, "3")
for key, title in (("2", "second"), ("3", "third"), ("6", "sixth")):
    acknowledged_key(session, key)
for key in ("up", "ret", "q;quit"):
    acknowledged_key(session, key)
for key in runtime_choices():
    acknowledged_key(session, key)
"""
        errors = literal_physical_key_errors(source)
        self.assertEqual(len(errors), 4, errors)
        self.assertEqual(sum("'3'" in e for e in errors), 2, errors)
        self.assertTrue(any("'6'" in e for e in errors), errors)
        self.assertTrue(any("'q;quit'" in e for e in errors), errors)


class NotesContentRejectionPixels(unittest.TestCase):
    def test_reader_hint_uses_exact_native_field_geometry_and_status(self):
        # Derive the relative row from the actual production Notes layout,
        # not a generous band or a second guessed screenshot coordinate.
        source=(ROOT/"userland/rust/src/ui/shared/notes_menu_layout.rs").read_text()
        rows=tuple(map(int,source.split("FIELD_ROWS:[u16;4]=[",1)[1].split("]",1)[0].split(",")))
        self.assertEqual(rows,(123,143,162,181))
        for width,height in ((640,480),(1280,800)):
            for status in ("FILE OVER 20 BYTES","NOT PLAIN TEXT","UNREADABLE OR NOT TEXT"):
                for shift in (0,1,-1):
                    pixels=bytearray(width*height*3)
                    x,footer,_=harness.text_field_bounds((width,height,pixels),"terminal")
                    for y,label in ((footer,status),(footer+rows[2]-rows[3]+shift,"TAB THEN O READER")):
                        for column,char in enumerate(label):
                            for dy in range(14):
                                for dx in range(10):
                                    if harness.GLYPHS[char][dy//2]&(1<<(4-dx//2)):
                                        at=((y+dy)*width+x+column*12+dx)*3
                                        pixels[at:at+3]=b"\xff\xff\xff"
                    frame=(width,height,bytes(pixels))
                    if shift==0:
                        harness.verify_notes_content_rejection(frame,status)
                        with self.assertRaises(AssertionError):
                            harness.verify_notes_content_rejection(frame,"WRONG STATUS")
                    else:
                        with self.assertRaises(AssertionError):
                            harness.verify_notes_content_rejection(frame,status)


class NotesHelpPhysicalInput(unittest.TestCase):
    def test_all_early_help_rows_match_the_existing_native_notes_reference(self):
        import re
        source=(ROOT/"userland/rust/src/ui/notes/desktop_notes.rs").read_text()
        rows=source.split("const HELP:")[1].split("];",1)[0]
        exact=tuple(re.findall(r'\(b"([^"]+)", b"([^"]+)", b"([^"]+)"\)',rows))
        self.assertEqual(len(exact),6)
        self.assertEqual(harness.NOTES_HELP_TOPICS,exact)

    def test_direct_topics_use_fixed_physical_digits_and_fresh_ack(self):
        session = Mock()
        session.output = bytearray((harness.ACK + "\n").encode())
        initial = len(session.output)
        def send(command):
            session.output.extend((harness.ACK + "\n").encode())
        def until(marker, deadline, since=0):
            self.assertIn(marker.encode(), session.output[since:])
        session.hmp.side_effect = send
        session.until.side_effect = until
        shot = Mock(side_effect=lambda label: label)
        with patch.object(harness, "verify_text_pixels") as verify:
            harness.exercise_notes_help_topics(session, shot)
        self.assertEqual([a.args[0] for a in session.hmp.call_args_list],
                         [f"sendkey {digit} 80" for digit in "23456"])
        self.assertEqual([a.kwargs["since"] for a in session.until.call_args_list],
                         [initial * i for i in range(1, 6)])
        self.assertEqual([a.args[0] for a in shot.call_args_list],
                         [f"help-topic-{digit}" for digit in "23456"])
        self.assertEqual(verify.call_count, 15)
        for digit, call in zip("23456", verify.call_args_list[::3]):
            self.assertEqual(call.args[2], f"NOTES HELP {digit} OF 6 BACK")
        session.serial.assert_not_called()

    def test_missing_or_escaped_ack_stops_before_pixel_checks(self):
        for response in (b"", (harness.ACK + "\n" + harness.SHUTDOWN + "\n").encode()):
            session = Mock()
            session.output = bytearray((harness.ACK + "\n").encode())
            session.hmp.side_effect = lambda _: session.output.extend(response)
            def until(marker, deadline, since=0):
                if marker.encode() not in session.output[since:]:
                    raise AssertionError("fresh response missing")
            session.until.side_effect = until
            shot = Mock()
            with self.assertRaises(AssertionError):
                harness.exercise_notes_help_topics(session, shot)
            self.assertEqual(session.hmp.call_count, 1)
            shot.assert_not_called()


class FittedUtilityLabelPixels(unittest.TestCase):
    def test_complete_condensed_label_rejects_missing_final_glyph(self):
        for width,height in ((640,480),(1280,800)):
            field,label="calculator-memory-sub-label","SUB FROM MEM"
            ink=bytes((38,53,80))
            pixels=bytearray(width*height*3)
            x,y,count=harness.text_field_bounds((width,height,pixels),field)
            self.assertEqual(count,133)
            for row in range(14):
                for column in range(count):
                    index,inside=divmod(column,11)
                    if index<len(label) and inside<10 and harness.GLYPHS[label[index]][row//2] & (1 << (4-inside//2)):
                        p=((y+row)*width+x+column)*3
                        pixels[p:p+3]=ink
            harness.verify_text_pixels((width,height,bytes(pixels)),field,label)
            for row in range(14):
                start=((y+row)*width+x+11*11)*3
                pixels[start:start+10*3]=bytes(10*3)
            with self.assertRaises(AssertionError):
                harness.verify_text_pixels((width,height,bytes(pixels)),field,label)


class LayoutReviewHeaderPixels(unittest.TestCase):
    def test_three_separate_header_fields_remain_exact(self):
        for width,height in ((640,480),(1280,800)):
            ink=bytes((38,53,80))
            pixels=bytearray(width*height*3)
            fields=(("organizer-review-title","LAYOUT REVIEW"),
                    ("organizer-review-session","SESSION ONLY"),
                    ("organizer-review-map-button","COMPARE MAP"))
            for field,label in fields:
                x,y,count=harness.text_field_bounds((width,height,pixels),field)
                for row in range(14):
                    for column in range(len(label)*12):
                        index,inside=divmod(column,12)
                        if inside<10 and harness.GLYPHS[label[index]][row//2] & (1 << (4-inside//2)):
                            p=((y+row)*width+x+column)*3
                            pixels[p:p+3]=ink
            harness.verify_layout_review_header((width,height,bytes(pixels)))
            # Corrupt an actual ink pixel in each independent field in turn.
            for field,label in fields:
                x,y,count=harness.text_field_bounds((width,height,pixels),field)
                bad=bytearray(pixels)
                touched=next(((y+row)*width+x+column)*3 for row in range(14)
                    for column in range(len(label)*12)
                    if pixels[((y+row)*width+x+column)*3:((y+row)*width+x+column)*3+3]==ink)
                bad[touched:touched+3]=b"\x00\x00\x00"
                with self.subTest(field=field,viewport=(width,height)),self.assertRaises(AssertionError):
                    harness.verify_layout_review_header((width,height,bytes(bad)))


class RecipeAndCompactRecoveryPixels(unittest.TestCase):
    @staticmethod
    def frame(width,height,points):
        raw=bytearray(width*height*3)
        for (x,y),color in points.items():
            at=(y*width+x)*3
            raw[at:at+3]=bytes(color)
        return width,height,bytes(raw)

    def test_recipe_swatches_require_all_ten_actual_stored_palette_tokens(self):
        for width,height in ((640,480),(1280,800)):
            points={}
            for x,values in (
                (47,((219,231,252),(246,233,248),(247,249,255),(236,241,253),(83,65,145))),
                (210,((13,21,42),(27,38,68),(20,30,52),(28,39,66),(57,80,153))),
            ):
                points.update({(x+i*26,height-122):color for i,color in enumerate(values)})
            harness.verify_recipe_comparison_swatches(self.frame(width,height,points))
            for point in points:
                bad=dict(points);bad[point]=(0,0,0)
                with self.subTest(point=point,size=(width,height)),self.assertRaises(AssertionError):
                    harness.verify_recipe_comparison_swatches(self.frame(width,height,bad))

    def test_compact_recovery_requires_separate_chrome_service_and_desktop_pixels(self):
        points={(10,10):(247,249,255),(10,55):(222,231,251),
                (80,85):(215,224,255),(125,245):(69,150,124),
                (545,135):(232,237,248),(430,356):(62,88,159)}
        harness.check_compact_windows(self.frame(640,480,points))
        for point in points:
            bad=dict(points);bad[point]=(0,0,0)
            with self.subTest(point=point),self.assertRaises(AssertionError):
                harness.check_compact_windows(self.frame(640,480,bad))
        with self.assertRaises(AssertionError):
            harness.check_compact_windows(self.frame(1280,800,points))


class SearchDigitControls(unittest.TestCase):
    def test_digit_uses_fresh_desktop_ack_and_frame_publication(self):
        session = Mock()
        session.output = bytearray(b"stale")
        with patch.object(harness, "verify_frame_publication") as published:
            harness.query_digit_key(session, "9")
        session.hmp.assert_called_once_with("sendkey 9 80")
        session.until.assert_called_once_with(
            "desktop Apps search query acknowledged", 20, since=5)
        published.assert_called_once_with(b"stale", 5)

    def test_unapproved_search_input_is_not_injected(self):
        session = Mock()
        for invalid in ("", "12", "a", "9;quit", "９", "9\n"):
            with self.subTest(invalid=invalid), self.assertRaises(AssertionError):
                harness.query_digit_key(session, invalid)
        session.hmp.assert_not_called()
        session.until.assert_not_called()


class FilesDigitControls(unittest.TestCase):
    def test_every_fixed_digit_requires_fresh_files_ack_and_publication(self):
        for digit in "0123456789":
            session = Mock()
            session.output = bytearray(b"stale")
            with self.subTest(digit=digit), patch.object(harness, "verify_frame_publication") as published:
                harness.files_digit_key(session, digit)
            session.hmp.assert_called_once_with(f"sendkey {digit} 80")
            session.until.assert_called_once_with(
                "desktop Files browser action acknowledged", 20, since=5)
            published.assert_called_once_with(b"stale", 5)

    def test_unapproved_files_input_is_not_injected(self):
        session = Mock()
        for invalid in ("", "12", "a", "0;quit", "０", "0\n"):
            with self.subTest(invalid=invalid), self.assertRaises(AssertionError):
                harness.files_digit_key(session, invalid)
        session.hmp.assert_not_called()
        session.until.assert_not_called()

    def test_literal_preflight_expands_starred_strings_and_lists(self):
        source = """
for key in ("f", *"file02", *["tab", "3"]):
    acknowledged_key(session, key)
"""
        errors = literal_physical_key_errors(source)
        self.assertEqual(len(errors), 2, errors)
        self.assertIn("'0'", errors[0])
        self.assertIn("'3'", errors[1])


class HealthyBootSchedulingControls(unittest.TestCase):
    def test_parallel_budget_requires_spare_cpu_memory_and_valid_quota(self):
        enough = 2 * 1024 * 1024
        self.assertTrue(harness.preview_parallel_budget(4, ["max 100000"], enough))
        self.assertTrue(harness.preview_parallel_budget(4, ["300000 100000"], enough))
        for cores, limits, memory in [(2, [], enough), (4, ["200000 100000"], enough),
                                        (4, ["max 100000", "250000 100000"], enough),
                                        (4, ["bad quota"], enough), (4, ["max 0"], enough),
                                        (4, [], enough - 1)]:
            with self.subTest(cores=cores, limits=limits, memory=memory):
                self.assertFalse(harness.preview_parallel_budget(cores, limits, memory))

    def schedule(self, parallel, repeat_failure=False, primary_failure=False,
                 missing_receipt=False):
        # These are storage and scheduling controls, not QEMU emulation.
        # A deterministic child-process seam exercises the exact worker,
        # private fixture, log and failure aggregation.
        original = bytes(harness.TOTAL * 512)
        records = []
        processes = []
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            disk, artifacts = root / "selected.raw", root / "artifacts"
            artifacts.mkdir(); disk.write_bytes(original)
            def fake_boot(qemu, iso, ovmf, volume, folder, index):
                repeat = folder.name == "native-preview-repeat"
                before = volume.read_bytes()
                records.append((repeat, index, volume, before))
                if (repeat and repeat_failure) or (not repeat and primary_failure):
                    raise AssertionError("fixture failure")
                if index == 0:
                    self.assertEqual(before, original)
                    changed = bytearray(before)
                    changed[harness.START*512] = 2 if repeat else 1
                    volume.write_bytes(changed)
                else:
                    self.assertEqual(before[harness.START*512], 1)
                    self.assertEqual(volume, disk)
            class FakeProcess:
                def __init__(self, target, args, name):
                    self.target = target; self.args = args; self.exitcode = None
                    self.joined = False
                    processes.append(self)
                def start(self):
                    if missing_receipt:
                        self.exitcode = 0
                        return
                    try:
                        self.target(*self.args)
                    except SystemExit as error:
                        self.exitcode = error.code
                    else:
                        self.exitcode = 0
                def join(self):
                    self.joined = True
            with patch.object(harness, "boot", side_effect=fake_boot), \
                 patch.object(harness.multiprocessing, "get_context",
                              return_value=SimpleNamespace(Process=FakeProcess)) as context, \
                 contextlib.redirect_stdout(io.StringIO()):
                if repeat_failure or primary_failure or missing_receipt:
                    with self.assertRaises(AssertionError):
                        harness.healthy_desktop_boots("qemu", root/"iso", root/"ovmf",
                                                      disk, artifacts, original, parallel)
                else:
                    harness.healthy_desktop_boots("qemu", root/"iso", root/"ovmf",
                                                  disk, artifacts, original, parallel)
                if parallel:
                    context.assert_called_once_with("spawn")
                    self.assertEqual(len(processes), 1)
                    self.assertTrue(processes[0].joined)
                else:
                    context.assert_not_called()
            return records

    def test_healthy_repeat_and_content_keep_independent_storage_and_propagate_content_failure(self):
        original=bytes(harness.TOTAL*512)
        for parallel,content_failure in [(False,False),(True,False),(False,True),(True,True)]:
            with self.subTest(parallel=parallel,content_failure=content_failure), tempfile.TemporaryDirectory() as d:
                root=Path(d);disk=root/"selected.raw";artifacts=root/"artifacts"
                disk.write_bytes(original);artifacts.mkdir();calls=[];processes=[]
                def fake_boot(qemu,iso,ovmf,volume,folder,index):
                    repeat=folder.name=="native-preview-repeat"
                    before=volume.read_bytes();calls.append(("repeat" if repeat else "primary",index,volume))
                    if index==0:
                        self.assertEqual(before,original)
                        altered=bytearray(before);altered[harness.START*512]=2 if repeat else 1
                        volume.write_bytes(altered)
                    else:
                        self.assertEqual(before[harness.START*512],1)
                def fake_content(qemu,iso,ovmf,tool,initial,destination):
                    self.assertEqual((qemu,iso,ovmf,tool,initial,destination),
                                     ("qemu",root/"iso",root/"ovmf",root/"fixture",original,artifacts))
                    calls.append(("content",0,None))
                    if content_failure:raise AssertionError("content failed")
                class FakeProcess:
                    def __init__(self,target,args,name):
                        self.target=target;self.args=args;self.exitcode=None;self.joined=False;processes.append(self)
                    def start(self):
                        try:self.target(*self.args)
                        except SystemExit as exc:self.exitcode=exc.code
                        else:self.exitcode=0
                    def join(self):self.joined=True
                with patch.object(harness,"boot",side_effect=fake_boot), \
                     patch.object(harness,"notes_content_limits_boot",side_effect=fake_content), \
                     patch.object(harness.multiprocessing,"get_context",return_value=SimpleNamespace(Process=FakeProcess)), \
                     contextlib.redirect_stdout(io.StringIO()):
                    args=("qemu",root/"iso",root/"ovmf",disk,artifacts,original,parallel,root/"fixture")
                    if content_failure:
                        with self.assertRaises(AssertionError):harness.healthy_desktop_boots(*args)
                    else:harness.healthy_desktop_boots(*args)
                    expected=[("repeat",0),("content",0),("primary",0),("primary",1)] if parallel else [
                        ("primary",0),("primary",1),("repeat",0),("content",0)]
                    self.assertEqual([(name,index) for name,index,_ in calls],expected)
                    if parallel:
                        self.assertTrue(processes[0].joined)
                        self.assertNotEqual(calls[0][2],calls[2][2])
                        self.assertEqual(calls[2][2],calls[3][2])
                    self.assertEqual(sum(name=="content" for name,_,_ in calls),1)

    def test_document_suites_retain_exact_arguments_both_manifests_and_required_failures(self):
        original=bytes(harness.TOTAL*512)
        revision="a"*40;viewport=(640,480)
        for parallel, primary_failure, worker_failure, missing_receipt in (
            (False,False,False,False),(True,False,False,False),(True,True,False,False),
            (True,False,True,False),(True,True,True,False),(True,False,False,True),
        ):
            with self.subTest(parallel=parallel,primary_failure=primary_failure,worker_failure=worker_failure,
                              missing_receipt=missing_receipt), tempfile.TemporaryDirectory() as directory:
                root=Path(directory);calls=[];processes=[]
                args=("qemu",root/"iso",root/"ovmf",root/"fixture",original,root,revision,viewport)
                def run(name,failure,*received):
                    self.assertEqual(received,args)
                    calls.append(name)
                    if failure:raise AssertionError(name+" failed")
                    (root/(name+"-document-manifest.json")).write_text(name)
                class FakeProcess:
                    def __init__(self,target,args,name):
                        self.target=target;self.args=args;self.exitcode=None;self.joined=False;processes.append(self)
                    def start(self):
                        if missing_receipt:self.exitcode=0;return
                        try:self.target(*self.args)
                        except SystemExit as exc:self.exitcode=exc.code
                        else:self.exitcode=0
                    def join(self):self.joined=True
                with patch.object(harness,"longer_document_cold_boots",side_effect=lambda *a:run("longer",primary_failure,*a)), \
                     patch.object(harness,"larger_document_cold_boots",side_effect=lambda *a:run("larger",worker_failure,*a)), \
                     patch.object(harness.multiprocessing,"get_context",return_value=SimpleNamespace(Process=FakeProcess)) as context, \
                     contextlib.redirect_stdout(io.StringIO()):
                    if primary_failure or worker_failure or missing_receipt:
                        with self.assertRaises(AssertionError):harness.native_document_cold_boots(*args,parallel)
                    else:harness.native_document_cold_boots(*args,parallel)
                    if parallel:
                        context.assert_called_once_with("spawn");self.assertEqual(len(processes),1);self.assertTrue(processes[0].joined)
                        self.assertEqual(calls,["longer"] if missing_receipt else ["larger","longer"])
                    else:
                        context.assert_not_called();self.assertEqual(calls,["longer","larger"])
                    # A successful rerun may not accept older evidence.
                    if not (primary_failure or worker_failure or missing_receipt):
                        with self.assertRaisesRegex(AssertionError,"fresh evidence"):
                          harness.native_document_cold_boots(*args,parallel)
                    self.assertEqual(original,bytes(harness.TOTAL*512))

    def test_document_parallel_flag_is_exclusive_to_exact_revision_mode(self):
        with patch.object(sys,"argv",["qemu-test","--iso","x","--disk","x","--qemu","qemu","--ovmf","x",
                                      "--artifact-dir","x","--parallel-document-boots"]), \
             contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as error:
            harness.main()
        self.assertEqual(error.exception.code,2)

    def test_isolated_runner_preserves_full_repeat_and_content_and_propagates_failure(self):
        original = bytes(harness.TOTAL * 512)
        for failure in (None, "preview", "content"):
            with self.subTest(failure=failure), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                disk = root / "selected.raw"
                artifacts = root / "artifacts"
                artifacts.mkdir()
                disk.write_bytes(original)
                calls = []
                def repeat(qemu, iso, ovmf, volume, output, initial):
                    self.assertEqual((qemu, iso, ovmf, volume, output, initial),
                                     ("qemu", root/"iso", root/"ovmf", disk, artifacts/"native-preview-repeat", original))
                    self.assertEqual(volume.read_bytes(), original)
                    self.assertTrue(output.is_dir())
                    calls.append("preview")
                    if failure == "preview":
                        raise AssertionError("preview failed")
                def content(qemu, iso, ovmf, fixture, initial, output):
                    self.assertEqual((qemu, iso, ovmf, fixture, initial, output),
                                     ("qemu", root/"iso", root/"ovmf", root/"fixture", original, artifacts))
                    calls.append("content")
                    if failure == "content":
                        raise AssertionError("content failed")
                args = ("qemu", root/"iso", root/"ovmf", disk, artifacts, original, root/"fixture")
                transcript = io.StringIO()
                with patch.object(harness, "native_preview_repeat", side_effect=repeat), \
                     patch.object(harness, "notes_content_limits_boot", side_effect=content), \
                     contextlib.redirect_stdout(transcript):
                    if failure:
                        with self.assertRaises(AssertionError):
                            harness.isolated_preview_and_content(*args)
                    else:
                        harness.isolated_preview_and_content(*args)
                self.assertEqual(calls, ["preview"] if failure == "preview" else ["preview", "content"])
                self.assertEqual(transcript.getvalue().count("Independent native preview repeat PASS"), int(failure != "preview"))
                self.assertEqual(transcript.getvalue().count("Independent Notes content limits PASS"), int(failure is None))

    def test_split_modes_reject_ambiguous_or_wrong_revision_before_boot(self):
        base = ["qemu-test", "--iso", "x", "--disk", "x", "--qemu", "qemu", "--ovmf", "x", "--artifact-dir", "x"]
        sha = "a" * 40
        cases = (
            ["--separate-primary-revision", sha, "--independent-preview-revision", sha],
            ["--separate-primary-revision", sha],  # missing shutdown fixture
            ["--independent-preview-revision", sha, "--shutdown-fixture", "x"],
            ["--independent-preview-revision", sha, "--parallel-preview-repeat"],
            ["--independent-preview-revision", sha, "--unready-compositor-only"],
            ["--independent-preview-revision", "b"*40],
            ["--separate-primary-revision", sha, "--shutdown-fixture", "x", "--longer-document-revision", sha],
        )
        for args in cases:
            with self.subTest(args=args), patch.object(sys, "argv", base+args), \
                 patch.object(harness.subprocess, "check_output", return_value=sha+"\n"), \
                 patch.object(harness, "boot") as boot, contextlib.redirect_stderr(io.StringIO()), \
                 self.assertRaises(SystemExit) as error:
                harness.main()
            self.assertEqual(error.exception.code, 2)
            boot.assert_not_called()

    def test_original_sequential_path_keeps_pair_and_fresh_repeat(self):
        calls = self.schedule(False)
        self.assertEqual([(repeat,index) for repeat,index,_,_ in calls],
                         [(False,0),(False,1),(True,0)])
        self.assertEqual(len({volume for _,_,volume,_ in calls}), 1)
        self.assertEqual(calls[0][3], calls[2][3])

    def test_parallel_uses_private_fresh_repeat_and_same_primary_disk_pair(self):
        calls = self.schedule(True)
        self.assertEqual([(repeat,index) for repeat,index,_,_ in calls],
                         [(True,0),(False,0),(False,1)])
        self.assertNotEqual(calls[0][2], calls[1][2])
        self.assertEqual(calls[1][2], calls[2][2])
        self.assertEqual(calls[0][3], calls[1][3])

    def test_parallel_failure_or_missing_completion_cannot_pass_or_retry(self):
        calls = self.schedule(True, repeat_failure=True)
        self.assertEqual([(repeat,index) for repeat,index,_,_ in calls],
                         [(True,0),(False,0),(False,1)])
        calls = self.schedule(True, primary_failure=True)
        self.assertEqual([(repeat,index) for repeat,index,_,_ in calls], [(True,0),(False,0)])
        calls = self.schedule(True, missing_receipt=True)
        self.assertEqual([(repeat,index) for repeat,index,_,_ in calls], [(False,0),(False,1)])


class NormalDesktopControls(unittest.TestCase):
    def test_query_caret_oracle_rejects_missing_or_extra_ink(self):
        width, height = 640, 480
        for command, position in [(False, 0), (True, 16), (True, 3)]:
            image = bytearray(width * height * 3)
            top = height - (233 if command else 152)
            left = 41 + 12 * position
            for y in range(top, top + 3):
                for x in range(left, left + 3):
                    at = (y*width+x)*3
                    image[at:at+3] = bytes((38, 53, 80))
            harness.verify_query_caret((width,height,bytes(image)), command=command, position=position)
            missing=bytearray(image);at=(top*width+left)*3;missing[at:at+3]=b"\0"*3
            with self.assertRaises(AssertionError):
                harness.verify_query_caret((width,height,bytes(missing)), command=command, position=position)
            stray=bytearray(image);x=40 if left!=40 else 235;at=(top*width+x)*3
            stray[at:at+3]=bytes((38,53,80))
            with self.assertRaises(AssertionError):
                harness.verify_query_caret((width,height,bytes(stray)), command=command, position=position)

    def test_static_desktop_pixel_expectations_fit_oracle(self):
        for script in ("test_normal_desktop_qemu.py", "test_window_switcher_qemu.py"):
            with self.subTest(script=script):
                source = (ROOT / "tools" / script).read_text()
                self.assertEqual(list(literal_pixel_expectation_errors(source)), [])

    def test_static_preflight_rejects_missing_glyph_and_truncated_field(self):
        checks = [
            'verify_text_pixels(frame, "settings-title", "CLEAR RECENT?")',
            'verify_text_pixels(frame, "palette-recent-detail", "NO RECENT COMMANDS")',
            'verify_text_pixels(frame, "settings-title", "INVALID@")',
            'verify_text_pixels(frame, "search-query", "NO RECENT COMMANDS")',
            'verify_text_pixels(frame, "settings-title", "OK", (2000, 0))',
            'verify_text_pixels(frame, "absent", "OK")',
        ]
        errors = list(literal_pixel_expectation_errors("\n".join(checks)))
        self.assertEqual(len(errors), 4, errors)
        for marker in ("unsupported glyph", "exceeds", "outside framebuffer", "unknown graphical"):
            self.assertTrue(any(marker in e for e in errors), errors)

    def test_crystal_dark_chrome_cannot_accept_stale_light_or_wrong_dock(self):
        width, height = 20, 60
        pixels = bytearray(width * height * 3)
        for y, rgb in ((4, (20, 30, 52)), (47, (88, 111, 151)), (52, (28, 39, 66))):
            offset = (y * width + width - 6) * 3
            pixels[offset:offset + 3] = bytes(rgb)
        harness.verify_crystal_dark((width, height, bytes(pixels)))
        for y, rgb in ((4, (247, 249, 255)), (52, (236, 241, 253))):
            wrong = bytearray(pixels)
            offset = (y * width + width - 6) * 3
            wrong[offset:offset + 3] = bytes(rgb)
            with self.subTest(y=y), self.assertRaises(AssertionError):
                harness.verify_crystal_dark((width, height, bytes(wrong)))

    def test_crystal_light_chrome_rejects_stale_or_wrong_pixels(self):
        width, height = 80, 60
        pixels = bytearray(width * height * 3)
        for y, rgb in ((4, b"\xf7\xf9\xff"), (47, b"\x9b\xab\xcc"), (52, b"\xec\xf1\xfd")):
            offset = (y * width + width - 6) * 3
            pixels[offset:offset + 3] = rgb
        harness.verify_crystal_light((width, height, bytes(pixels)))
        for y in (4, 47, 52):
            wrong = pixels.copy()
            wrong[(y * width + width - 6) * 3] ^= 1
            with self.subTest(row=y), self.assertRaises(AssertionError):
                harness.verify_crystal_light((width, height, bytes(wrong)))
        with self.assertRaises(AssertionError):
            harness.verify_crystal_light((4, 2, bytes(24)))

    def test_g5_i8042_status_is_a_unique_byte_read(self):
        self.assertEqual(harness.i8042_status("echo\r\nportb[0x0064] = 0x21\r\n(qemu) "), 0x21)
        for malformed in ("", "portb[0x0060] = 0x21\n", "portb[0x0064] = 0x221\n",
                          "portb[0x0064] = 0x21\nportb[0x0064] = 0x00\n"):
            with self.subTest(reply=malformed), self.assertRaises(AssertionError):
                harness.i8042_status(malformed)

    def test_g5_suppression_rejects_forwarded_input_and_invalid_boundaries(self):
        marker = b"desktop physical pointer"
        good = marker + b"\n" + b"live barrier\n"
        start = len(marker) + 1
        harness.verify_g5_suppression(good, start, len(good), (marker,))
        for begin, end in ((0, len(good)), (start, start), (-1, len(good)),
                           (start, len(good) + 1)):
            with self.subTest(begin=begin, end=end), self.assertRaises(AssertionError):
                harness.verify_g5_suppression(good, begin, end, (marker,))

    def test_g5_keyboard_rearm_accepts_silent_suffix_but_requires_one_fresh_enter_ack(self):
        ack = ("IndianOS user: " + harness.ACK + "\n").encode()
        old = b"prior data\n"
        boundary = len(old)
        harness.verify_g5_keyboard_rearm(old + ack, boundary, boundary)
        running = b"unrelated live output\n"
        harness.verify_g5_keyboard_rearm(old + running + ack, boundary, boundary + len(running))
        for trace, delimiter in ((old, boundary), (old + ack, boundary + 1),
                                 (old + ack * 2, boundary), (old + b"prefix " + ack, boundary),
                                 (old + ack[:-1], boundary)):
            with self.subTest(trace=trace), self.assertRaises(AssertionError):
                harness.verify_g5_keyboard_rearm(trace, boundary, delimiter)

    def test_shared_lease_commit_requires_original_token_and_fresh_verified_read(self):
        commit = b"IndianOS user: " + harness.NAMED_COMMIT.encode()
        good = harness.LEASE_CURSOR + b"\n" + harness.LEASE_REFRESH + b"\n" + commit + b"\n"
        harness.verify_lease_commit(good, 0)
        for bad in (good[:-1], commit + b"\n", good + good,
                    commit + b"\n" + harness.LEASE_REFRESH + b"\n",
                    b"prefix " + good, good + harness.LEASE_ACQUIRED + b"\n",
                    good + harness.LEASE_RELEASED + b"\n",
                    good + harness.LEASE_DENIED + b"\n"):
            with self.subTest(trace=bad), self.assertRaises(AssertionError):
                harness.verify_lease_commit(bad, 0)
        with self.assertRaises(AssertionError):
            harness.verify_lease_commit(good, len(good))
        with self.assertRaises(AssertionError):
            harness.verify_lease_commit(good, 1)

    def test_positioned_commit_requires_one_fresh_ordered_native_write_and_cursor_proof(self):
        records = (harness.DESCRIPTOR_SYNC, harness.POSITIONED_WRITE, harness.LEASE_CURSOR,
                   harness.LEASE_REFRESH, b"IndianOS user: " + harness.NAMED_COMMIT.encode())
        good = b"\n".join(records) + b"\n"
        harness.verify_lease_commit(good, 0, positioned=True)
        for marker in records:
            for bad in (good.replace(marker + b"\n", b""), good + marker + b"\n",
                        good.replace(marker, b"stale " + marker), good[:-1]):
                with self.subTest(marker=marker, trace=bad), self.assertRaises(AssertionError):
                    harness.verify_lease_commit(bad, 0, positioned=True)
        for order in ((1, 0, 2, 3, 4), (0, 2, 1, 3, 4), (0, 1, 3, 2, 4), (0, 1, 2, 4, 3)):
            with self.assertRaises(AssertionError):
                harness.verify_lease_commit(b"\n".join(records[i] for i in order) + b"\n",
                                           0, positioned=True)
        with self.assertRaises(AssertionError):
            harness.verify_lease_commit(good, len(records[0]) + 1, positioned=True)
        with self.assertRaises(AssertionError):
            harness.verify_lease_commit(good, 0)
        denial = harness.LEASE_DENIED + b"\n"
        for marker in (harness.DESCRIPTOR_SYNC, harness.POSITIONED_WRITE, harness.LEASE_CURSOR):
            with self.assertRaises(AssertionError):
                harness.verify_lease_denial(b"disk", b"disk", denial + marker + b"\n", 0)

    def test_shared_lease_contention_is_nondestructive_without_retiring_authority(self):
        media = b"unchanged admitted media"
        trace = harness.LEASE_DENIED + b"\n" + harness.ACK.encode() + b"\n"
        harness.verify_lease_denial(media, media, trace, 0)
        for bad in (trace[:-len(harness.ACK)-2], harness.ACK.encode() + b"\n",
                    trace + harness.LEASE_DENIED + b"\n",
                    trace + harness.NAMED_COMMIT.encode() + b"\n",
                    trace + harness.LEASE_RELEASED + b"\n",
                    trace + b"selected volume sync failed\n",
                    trace + b"IndianOS recovery: read-only console\n",
                    trace + harness.STOPPED.encode() + b"\n"):
            with self.subTest(trace=bad), self.assertRaises(AssertionError):
                harness.verify_lease_denial(media, media, bad, 0)
        with self.assertRaises(AssertionError):
            harness.verify_lease_denial(media, media + b"changed", trace, 0)

    def test_files_shortcut_denial_requires_its_own_fresh_nondestructive_record(self):
        marker = b"IndianOS user: desktop Files update refused by file service"
        trace = marker + b"\n"
        harness.verify_lease_denial(b"disk", b"disk", trace, 0, marker)
        harness.verify_lease_denial(b"disk", b"disk", b"f" + trace, 0, marker)
        for bad in (trace + harness.LEASE_DENIED + b"\n", trace + trace,
                    b"stale " + trace, b"ff" + trace, trace[:-1]):
            with self.assertRaises(AssertionError):
                harness.verify_lease_denial(b"disk", b"disk", bad, 0, marker)
        with self.assertRaises(AssertionError):
            harness.verify_lease_denial(b"disk", b"disk", trace, 0)
        with self.assertRaises(AssertionError):
            harness.verify_lease_denial(b"disk", b"changed", trace, 0, marker)

    def test_same_file_write_requires_prior_release_without_reacquisition(self):
        commit = b"IndianOS user: " + harness.NAMED_COMMIT.encode()
        good = harness.LEASE_RELEASED + b"\n" + commit + b"\n"
        harness.verify_released_lease_write(good, 0)
        for bad in (good[:-1], commit + b"\n", good + good,
                    commit + b"\n" + harness.LEASE_RELEASED + b"\n",
                    good + harness.LEASE_ACQUIRED + b"\n",
                    good + harness.LEASE_REFRESH + b"\n",
                    good + harness.LEASE_DENIED + b"\n"):
            with self.subTest(trace=bad), self.assertRaises(AssertionError):
                harness.verify_released_lease_write(bad, 0)

    def test_irq_acceptance_requires_fresh_complete_delivery_and_decoded_queue_records(self):
        trace = b"\n".join(harness.IRQ_INGRESS) + b"\n"
        harness.verify_irq_ingress(trace, 0)
        for marker in harness.IRQ_INGRESS:
            for bad in (trace.replace(marker + b"\n", b""), trace + marker + b"\n"):
                with self.assertRaises(AssertionError):
                    harness.verify_irq_ingress(bad, 0)
        with self.assertRaises(AssertionError):
            harness.verify_irq_ingress(trace, 1)
        with self.assertRaises(AssertionError):
            harness.verify_irq_ingress(trace[:-1], 0)
        with self.assertRaises(AssertionError):
            harness.verify_irq_ingress(b"\n".join(reversed(harness.IRQ_INGRESS)) + b"\n", 0)

    def test_publication_cut_tracks_real_data_and_checkpoint_command_order(self):
        for phase in ("data", "metadata-before", "metadata-after"):
            cut = harness.PublicationCut(phase)
            self.assertFalse(cut.observe(0x20, 0))
            for index in range(4):
                stop = cut.observe(0x30, harness.START + 10 + index)
                self.assertEqual(stop, phase == "data" and index == 1)
                if stop:
                    break
            if phase != "data":
                self.assertEqual(cut.observe(0x30, harness.START), phase == "metadata-before")
                if phase == "metadata-after":
                    self.assertFalse(cut.observe(0x20, harness.START + 1))
                    self.assertTrue(cut.observe(0x20, harness.START))
        for command, lba in ((0x40, harness.START), (0x30, harness.START - 1),
                             (0x30, harness.START + harness.COUNT), (0x20, harness.TOTAL)):
            with self.assertRaises(AssertionError):
                harness.PublicationCut("data").observe(command, lba)
        cut = harness.PublicationCut("metadata-before")
        with self.assertRaises(AssertionError):
            cut.observe(0x30, harness.START)
        cut.observe(0x30, harness.START + 8)
        with self.assertRaises(AssertionError):
            cut.observe(0x30, harness.START + 10)

    def test_pre_ack_cut_requires_actual_mutation_and_valid_old_or_new_checkpoint(self):
        before = bytearray(harness.TOTAL * 512)
        for index, generation in enumerate((8, 9)):
            at = (harness.START + index) * 512
            before[at:at+8] = b"INDR027!"
            struct.pack_into("<Q", before, at+16, generation)
        after = bytearray(before)
        after[(harness.START + 12) * 512] = 1
        output = b"native command pending\n"
        for phase in ("data", "metadata-before"):
            harness.verify_publication_cut(bytes(before), bytes(after), phase, output, 1)
        with self.assertRaises(AssertionError):
            harness.verify_publication_cut(bytes(before), bytes(before), "data", output, 1)
        with self.assertRaises(AssertionError):
            harness.verify_publication_cut(bytes(before), bytes(after), "data",
                output + harness.NAMED_COMMIT.encode(), 1)
        at = harness.START * 512
        struct.pack_into("<Q", after, at+16, 10)
        head = after[at:at+512]
        struct.pack_into("<I", after, at+24, zlib.crc32(head))
        harness.verify_publication_cut(bytes(before), bytes(after), "metadata-after", output, 1)
        for phase in ("data", "metadata-before"):
            with self.assertRaises(AssertionError):
                harness.verify_publication_cut(bytes(before), bytes(after), phase, output, 1)
        after[at+24] ^= 1
        with self.assertRaises(AssertionError):
            harness.verify_publication_cut(bytes(before), bytes(after), "metadata-after", output, 1)

    def test_namespace_publication_requires_exact_zero_or_four_data_sector_geometry(self):
        for phase in ("metadata-before", "metadata-after"):
            cut = harness.PublicationCut(phase, 0)
            self.assertEqual(cut.observe(0x30, harness.START), phase == "metadata-before")
            if phase == "metadata-after":
                self.assertTrue(cut.observe(0x20, harness.START))
            with self.assertRaises(AssertionError):
                harness.PublicationCut(phase, 0).observe(0x30, harness.START + 2)
        for phase, count in (("data", 0), ("metadata-before", 1),
                             ("metadata-after", -1), ("metadata-after", 8)):
            with self.assertRaises(AssertionError):
                harness.PublicationCut(phase, count)
        partial = harness.PublicationCut("metadata-before", 4)
        for index in range(3):
            self.assertFalse(partial.observe(0x30, harness.START + 2 + index))
        with self.assertRaises(AssertionError):
            partial.observe(0x30, harness.START)

    def test_namespace_contract_has_exclusive_names_and_preserves_unrelated_readback(self):
        old = ("f:readme", "f:cut")
        for operation, count in (("rename", 0), ("unlink", 0), ("mkdir", 4)):
            before = harness.namespace_cut_contract(operation, "metadata-before")
            self.assertEqual(before[1], count)
            self.assertEqual(before[2], old)
            self.assertEqual(before[3], (("readme", "HELLO INDIANOS"), ("cut", "saved")))
            after = harness.namespace_cut_contract(operation, "metadata-after")
            # Native Terminal listing replies contain at most 20 text bytes.
            self.assertLessEqual(len(" ".join(after[2])), 20)
            self.assertIn(("readme", "HELLO INDIANOS"), after[3])
            if operation == "rename":
                self.assertEqual(after[2], ("f:readme", "f:moved"))
                self.assertIn(("moved", "saved"), after[3])
            elif operation == "unlink":
                self.assertEqual(after[2], ("f:readme",))
                self.assertEqual(after[3], (("readme", "HELLO INDIANOS"),))
            else:
                self.assertEqual(after[2], old + ("d:d",))
        for operation, phase in (("rename", "data"), ("unlink", "unknown"),
                                  ("format", "metadata-after")):
            with self.assertRaises(AssertionError):
                harness.namespace_cut_contract(operation, phase)

    def test_exact_namespace_listing_refuses_leaks_dual_names_and_stale_evidence(self):
        prefix = b"IndianOS user: R055 Terminal directory: "
        expected = ("f:readme", "f:moved")
        good = prefix + b"f:readme f:moved\n"
        harness.verify_namespace_listing(good, 0, expected)
        for bad in (prefix + b"f:readme f:cut f:moved\n", prefix + b"f:readme\n",
                    prefix + b"f:readme f:moved f:secret\n", good + good,
                    prefix + b"f:readme f:moved f:moved\n", good[:-1]):
            with self.assertRaises(AssertionError):
                harness.verify_namespace_listing(bad, 0, expected)
        with self.assertRaises(AssertionError):
            harness.verify_namespace_listing(good, len(good), expected)
        with self.assertRaises(AssertionError):
            harness.verify_namespace_listing(good, 1, expected)

    def test_only_metadata_only_prepublication_may_leave_unchanged_media(self):
        before = bytearray(harness.TOTAL * 512)
        for index, generation in enumerate((8, 9)):
            at = (harness.START + index) * 512
            before[at:at+8] = b"INDR027!"
            struct.pack_into("<Q", before, at+16, generation)
        original = bytes(before)
        output = b"native namespace operation pending\n"
        harness.verify_publication_cut(original, original, "metadata-before", output, 1, data_sectors=0)
        for phase, sectors in (("metadata-before", 4), ("metadata-after", 0), ("data", 4)):
            with self.assertRaises(AssertionError):
                harness.verify_publication_cut(original, original, phase, output, 1, data_sectors=sectors)
        corrupt = bytearray(original)
        corrupt[(harness.START + 8) * 512] ^= 1
        for phase in ("metadata-before", "metadata-after"):
            with self.assertRaises(AssertionError):
                harness.verify_publication_cut(original, bytes(corrupt), phase, output, 1, data_sectors=0)
        at = harness.START * 512
        struct.pack_into("<Q", before, at+16, 10)
        struct.pack_into("<I", before, at+24, zlib.crc32(before[at:at+512]))
        harness.verify_publication_cut(original, bytes(before), "metadata-after", output, 1, data_sectors=0)
        before[(harness.START + 10) * 512] ^= 1
        with self.assertRaises(AssertionError):
            harness.verify_publication_cut(original, bytes(before), "metadata-after", output, 1, data_sectors=0)

    def frame_cost(self, cycles=1000, calls=500, pixels=640 * 480):
        return (harness.FRAME_METRICS +
                f"cycles=0x{cycles:016x} calls=0x{calls:016x} pixels=0x{pixels:016x}".encode())

    def measured(self, trace):
        return trace.replace(harness.FRAME_PUBLISHED + b"\n",
                             self.frame_cost() + b"\n" + harness.FRAME_PUBLISHED + b"\n")

    def pixel_startup(self):
        return self.measured(b"\n".join(harness.PIXEL_APP_EVIDENCE +
                           (harness.LIFECYCLE_READY.encode(),)) + b"\n")

    def test_native_pixel_evidence_requires_both_fresh_apps_and_guard_before_commit(self):
        trace = self.pixel_startup()
        harness.verify_pixel_startup(trace)
        for marker in harness.PIXEL_APP_EVIDENCE:
            with self.subTest(marker=marker), self.assertRaises(AssertionError):
                harness.verify_pixel_startup(trace.replace(marker + b"\n", b"", 1))
            with self.subTest(duplicate=marker), self.assertRaises(AssertionError):
                harness.verify_pixel_startup(trace + marker + b"\n")
        for bad in (trace[:-1], b"prefix " + trace,
                    harness.LIFECYCLE_READY.encode() + b"\n" +
                    trace.replace(harness.LIFECYCLE_READY.encode() + b"\n", b"")):
            with self.assertRaises(AssertionError):
                harness.verify_pixel_startup(bad)
        guard = b"IndianOS: PID 2 PIXEL_GUARDS_READY\n"
        with self.assertRaises(AssertionError):
            harness.verify_pixel_startup(trace.replace(guard, b"") + guard)

    def test_compositor_snapshot_evidence_must_follow_both_app_commits(self):
        trace = self.pixel_startup()
        snapshot = harness.COMPOSITOR_SNAPSHOT + b"\n"
        with self.assertRaises(AssertionError):
            harness.verify_pixel_startup(snapshot + trace.replace(snapshot, b""))

    def test_app_scratch_ledger_requires_distinct_owners_not_distinct_virtual_addresses(self):
        # Identical VAs in independent app CR3s are expected and must not be
        # mistaken for shared app storage or queried through PID4's root.
        rows = [(root, 0x410000, 0x411000, 0x412000) for root in (0x1000, 0x2000)]
        raw = struct.pack("<8Q", *(word for row in rows for word in row))
        self.assertEqual(harness.app_scratch_records(raw, 0x3000), rows)
        invalid = [bytes(64), raw[:-1], raw[:32] + raw[:32]]
        words = list(struct.unpack("<8Q", raw))
        for index, value in ((0, 0x3000), (0, 0x1001), (1, 0xffff800000000000),
                             (2, 0x411001), (3, 0x413000)):
            changed = words.copy();changed[index] = value
            invalid.append(struct.pack("<8Q", *changed))
        for ledger in invalid:
            with self.subTest(ledger=ledger), self.assertRaises(AssertionError):
                harness.app_scratch_records(ledger, 0x3000)

    def scratch_page_tables(self):
        class PhysicalMemory:
            def __init__(self):
                self.words = {
                    0x1000: 0x4007, 0x4000: 0x5007, 0x5010: 0x6007,
                    0x6088: 0xa007 | (1 << 63),
                    0x2000: 0x7007, 0x7000: 0x8007, 0x8010: 0x9007,
                    0x9088: 0xb007 | (1 << 63),
                }
                self.reads = []
            def hmp(self, command):
                if not command.startswith("xp /1gx "):
                    raise AssertionError("page-table proof issued a mutating monitor command")
                address = int(command.rsplit(" ", 1)[1], 16)
                self.reads.append(address)
                return f"{address:016x}: 0x{self.words.get(address, 0):016x}\n(qemu) "
        return PhysicalMemory()

    def test_physical_scratch_walk_checks_ancestors_guards_and_private_payloads(self):
        records = [(root, 0x410000, 0x411000, 0x412000) for root in (0x1000, 0x2000)]
        session = self.scratch_page_tables();evidence = []
        harness.verify_app_scratch_mappings(session, records, 0x3000, evidence)
        self.assertEqual(len(evidence), 2)
        self.assertTrue(session.reads)
        mutations = (
            (0x6088, 0),                       # missing payload
            (0x6080, 0xc007 | (1 << 63)),       # mapped lower guard
            (0x6090, 0xc007 | (1 << 63)),       # mapped upper guard
            (0x1000, 0x4003),                  # supervisor ancestor
            (0x4000, 0x5005),                  # read-only ancestor
            (0x6088, 0xa007),                  # executable payload
            (0x5010, 0x6087),                  # unexpected huge page
            (0x9088, 0xa007 | (1 << 63)),       # peer aliases same payload
            (0x3000, 0x4007),                  # compositor aliases app tables
            (0x4000, 7),                       # physical frame zero
        )
        for address, value in mutations:
            session = self.scratch_page_tables();session.words[address] = value
            with self.subTest(address=address, value=value), self.assertRaises(AssertionError):
                harness.verify_app_scratch_mappings(session, records, 0x3000, [])

    def test_canvas_walk_checks_every_payload_page(self):
        rows = [(root, 0x410000, 0x411000, 0x413000) for root in (0x1000, 0x2000)]
        ledger = struct.pack("<8Q", *(word for row in rows for word in row))
        records = harness.app_scratch_records(ledger, 0x3000, pages=2)
        memory = self.scratch_page_tables()
        nx = 1 << 63
        memory.words.update({0x6090: 0xc007 | nx, 0x9090: 0xd007 | nx})
        harness.verify_app_scratch_mappings(memory, records, 0x3000, [])
        memory.words[0x9090] = 0xc007 | nx
        with self.assertRaises(AssertionError):
            harness.verify_app_scratch_mappings(memory, records, 0x3000, [])

    def test_physical_word_response_requires_exact_complete_addressed_data(self):
        session = Mock()
        session.hmp.return_value = "0000000000001000: 0x0000000000004007\n(qemu) "
        self.assertEqual(harness.physical_qword(session, 0x1000), 0x4007)
        session.hmp.assert_called_once_with("xp /1gx 0x1000")
        for bad in ("", "1008: 0x0000000000004007\n", "1000: 0x4007\n",
                    "1000: 0x0000000000004007\n1000: 0x0000000000004007\n"):
            session.hmp.return_value = bad
            with self.subTest(response=bad), self.assertRaises(AssertionError):
                harness.physical_qword(session, 0x1000)
        for address in (-8, 1, 1 << 52):
            with self.assertRaises(AssertionError):
                harness.physical_qword(session, address)

    def test_boot_stack_evidence_is_boot_wide_not_a_service_restart_marker(self):
        trace = harness.BOOT_STACK + b"\r\n"
        harness.verify_boot_stack(trace)
        self.assertNotIn(harness.BOOT_STACK, harness.TERMINAL_AUTHORITY)
        for bad in (b"", trace[:-1], trace + trace, b"prefix " + trace):
            with self.assertRaises(AssertionError):
                harness.verify_boot_stack(bad)
    def test_pixel_ledger_requires_full_guarded_planes(self):
        records = [(base, base + 4096, base + 1189 * 4096, base + 1189 * 4096)
                   for base in (0xffff800010000000, 0xffff800020000000)]
        raw = struct.pack("<8Q", *(word for record in records for word in record))
        self.assertEqual(harness.surface_guard_records(raw, 1188), records)
        with self.assertRaises(AssertionError):
            harness.surface_guard_records(raw)
        with self.assertRaises(AssertionError):
            harness.surface_guard_records(raw, 594)
        with self.assertRaises(AssertionError):
            harness.surface_guard_records(raw[:32] + raw[:32], 1188)
    def test_editor_authority_requires_fresh_denial_and_no_unsolicited_commit(self):
        broker = b"IndianOS user: desktop broker denied filesystem request outside submitted Enter\n"
        app = b"IndianOS user: desktop Terminal unsolicited filesystem mutation denied\n"
        trace = broker + app
        harness.verify_editor_authority(trace, 0)
        for output, since in ((trace, len(trace)), (broker, 0), (app, 0),
                              (trace[:-1], 0), (trace + app, 0),
                              (trace + harness.COMMITTED.encode(), 0),
                              (trace + harness.NAMED_COMMIT.encode(), 0),
                              (trace + harness.PERSISTED.encode(), 0)):
            with self.subTest(output=output), self.assertRaises(AssertionError):
                harness.verify_editor_authority(output, since)

    def test_frame_settlement_requires_identical_real_samples_with_bounded_wait(self):
        partial = (640, 480, b"partial repaint")
        complete = (640, 480, b"complete repaint")
        session = Mock()
        session.shot.side_effect = [partial, complete, complete, complete]
        self.assertEqual(harness.settled_frame(session, Path("focus.ppm")), complete)
        self.assertEqual(session.shot.call_count, 4)
        self.assertEqual(session.drain_serial.call_count, 4)
        self.assertEqual(session.shot.call_args.args[0], Path("focus.settle-03.ppm"))
        session = Mock()
        session.shot.side_effect = [(640, 480, bytes([index])) for index in range(11)]
        with self.assertRaisesRegex(AssertionError, "did not settle"):
            harness.settled_frame(session, Path("focus.ppm"))
        self.assertEqual(session.shot.call_count, 11)
        self.assertEqual(session.drain_serial.call_count, 11)

    def test_minimize_requires_hidden_client_and_exact_restored_retained_pixels(self):
        frame = (640, 480, bytes(640 * 480 * 3))
        pixels = bytearray(frame[2])
        at = (320 * 640 + 500) * 3
        pixels[at:at + 3] = b"\xff\xff\xff"
        hidden = (640, 480, bytes(pixels))
        harness.verify_minimize_restore(frame, hidden, frame)
        for minimized, restored in ((frame, frame), (hidden, hidden),
                                     (hidden, (640, 480, b"truncated")),
                                     ((800, 600, hidden[2]), frame)):
            with self.subTest(minimized=minimized[:2]), self.assertRaises(AssertionError):
                harness.verify_minimize_restore(frame, minimized, restored)
        for bounds in ((-1, 0, 2, 2), (2, 2, 1, 3), (0, 0, 641, 1), (0, 0, 1, 481)):
            with self.assertRaises(AssertionError):
                harness.frame_region(frame, bounds)

    def test_suspended_editor_requires_fresh_exact_refusal_and_no_visual_change(self):
        frame = (640, 480, bytes(640 * 480 * 3))
        marker = b"IndianOS user: desktop Terminal editor suspended outside keyboard focus\n"
        stale = b"older input\n"
        harness.verify_suspended_editor(frame, frame, stale + marker, len(stale))
        harness.verify_suspended_editor(frame, frame, b"z" + marker, 0)
        for output, since in ((stale, len(stale)), (marker, len(marker)),
                              (marker[:-1], 0), (marker + marker, 0),
                              (marker + harness.ACK.encode(), 0),
                              (marker + harness.SHUTDOWN.encode(), 0)):
            with self.subTest(output=output), self.assertRaises(AssertionError):
                harness.verify_suspended_editor(frame, frame, output, since)
        with self.assertRaises(AssertionError):
            harness.verify_suspended_editor(frame, (640, 480, b"changed"), marker, 0)

    def test_surface_geometry_and_actual_debugger_guard_probes(self):
        records = [(base, base + 4096, base + 8192, base + 8192)
                   for base in (0xffff800010000000, 0xffff800010004000)]
        raw = struct.pack("<8Q", *(word for record in records for word in record))
        self.assertEqual(harness.surface_guard_records(raw), records)
        malformed = [raw[:-1], bytes(64), raw[:32] + raw[:32]]
        words = list(struct.unpack("<8Q", raw))
        words[3] += 4096
        malformed.append(struct.pack("<8Q", *words))
        for bad in malformed:
            with self.subTest(raw=bad), self.assertRaises(AssertionError):
                harness.surface_guard_records(bad)
        debugger = Mock()
        debugger.command.return_value = "E14"
        debugger.memory.return_value = b"\0"
        evidence = []
        harness.verify_debug_surface_guards(debugger, records, evidence, "PID4")
        self.assertEqual(debugger.command.call_count, 4)
        self.assertEqual(debugger.memory.call_count, 4)
        self.assertEqual(len(evidence), 2)
        debugger.command.return_value = "00"
        with self.assertRaises(AssertionError):
            harness.verify_debug_surface_guards(debugger, records, [], "PID4")
        debugger.command.return_value = "E14"
        debugger.memory.side_effect = AssertionError("payload unmapped")
        with self.assertRaises(AssertionError):
            harness.verify_debug_surface_guards(debugger, records, [], "PID4")

    def test_unready_services_require_actual_ordered_cleanup_and_bounded_recovery(self):
        verified = b"IndianOS normal desktop: retired session verified restart-safe\n"
        restart = b"IndianOS normal desktop: restarting retired service session\n"
        exhausted = b"IndianOS normal desktop: restart budget exhausted\n"
        recovery = b"IndianOS recovery: reason=desktop-session-failed\n"
        sessions = {
            "premature-compositor": (
                b"IndianOS: R031 scheduler process exit=0x0000000000000000\n"
                b"IndianOS: PID 4 EXITED\nIndianOS: PID 4 REAPED\n"
                b"IndianOS normal desktop: service exited before durable shutdown\n"),
            "unready-compositor": b"IndianOS normal desktop: startup dispatch budget exhausted\n",
        }
        for name, session in sessions.items():
            trace = session + verified + restart + session + verified + exhausted + recovery
            harness.verify_unready_recovery(trace, name)
            for bad in (trace.replace(verified, b"", 1), trace + restart,
                        restart + trace.replace(restart, b"", 1),
                        trace.replace(exhausted, b""), trace + harness.READY.encode(),
                        trace + harness.LIFECYCLE_READY.encode(),
                        trace + harness.DURABLE_SHUTDOWN.encode(), trace + b"FATAL"):
                with self.subTest(name=name, trace=bad), self.assertRaises(AssertionError):
                    harness.verify_unready_recovery(bad, name)
            if name == "premature-compositor":
                with self.assertRaises(AssertionError):
                    harness.verify_unready_recovery(trace + b"PID 4 FAULTED", name)

    def test_premature_exit_oracle_requires_the_exact_failed_role(self):
        verified = b"IndianOS normal desktop: retired session verified restart-safe\n"
        restart = b"IndianOS normal desktop: restarting retired service session\n"
        exhausted = b"IndianOS normal desktop: restart budget exhausted\n"
        recovery = b"IndianOS recovery: reason=desktop-session-failed\n"
        for role, pid in (("init", 1), ("files", 2), ("terminal", 3), ("compositor", 4)):
            session = (b"IndianOS: R031 scheduler process exit=0x0000000000000000\n"
                       + f"IndianOS: PID {pid} EXITED\nIndianOS: PID {pid} REAPED\n".encode()
                       + b"IndianOS normal desktop: service exited before durable shutdown\n")
            trace = session + verified + restart + session + verified + exhausted + recovery
            with self.subTest(role=role):
                harness.verify_unready_recovery(trace, f"premature-{role}")
                for wrong_role in ("init", "files", "terminal", "compositor"):
                    if wrong_role != role:
                        with self.assertRaises(AssertionError):
                            harness.verify_unready_recovery(trace, f"premature-{wrong_role}")
                for bad in (trace.replace(f"PID {pid} REAPED".encode(), b"", 1),
                            trace + b"IndianOS: PID 1 FAULTED\n",
                            trace + harness.READY.encode()):
                    with self.assertRaises(AssertionError):
                        harness.verify_unready_recovery(bad, f"premature-{role}")

    def test_unready_failure_retains_live_monitor_without_weakening_failure(self):
        with tempfile.TemporaryDirectory() as temporary:
            folder = Path(temporary)
            disk = folder / "disk.raw"
            disk.write_bytes(b"unchanged")
            session = Mock()
            session.output = bytearray(b"partial PID2 serial")
            session.until.side_effect = AssertionError("missing recovery marker")
            session.hmp.side_effect = ["VM status: running",
                                       OSError("monitor register query failed"),
                                       "disk backend"]
            process, sock = Mock(), Mock()
            def closed(*args):
                # Diagnostics must be available before the guest is killed.
                self.assertTrue((folder / "unready-compositor.failure-monitor.log").is_file())
            with (patch.object(harness, "spawn", return_value=(process, sock, session)),
                  patch.object(harness, "close", side_effect=closed) as close):
                with self.assertRaisesRegex(AssertionError, "missing recovery marker"):
                    harness.unready_service_boot("qemu", Path("system.iso"),
                        Path("OVMF.fd"), disk, folder, "unready-compositor")
            session.until.assert_called_once_with(
                "IndianOS recovery: reason=desktop-session-failed", 45)
            self.assertEqual([c.args[0] for c in session.hmp.call_args_list],
                             ["info status", "info registers", "info block"])
            diagnostic = (folder / "unready-compositor.failure-monitor.log").read_text()
            for marker in ("missing recovery marker", "VM status: running",
                           "monitor register query failed", "disk backend"):
                self.assertIn(marker, diagnostic)
            close.assert_called_once()
            self.assertEqual(disk.read_bytes(), b"unchanged")

    def test_shutdown_fixture_preflight_preserves_remaining_matrix_and_propagates_failure(self):
        qemu, iso, ovmf, disk = "qemu", Path("normal.iso"), Path("OVMF.fd"), Path("disk.raw")
        artifacts, scratch, fixture = Path("receipts"), Path("scratch"), Path("stall.elf")
        stall = ("shutdown-exhaustion", Path("shutdown-exhaustion.iso"), harness.FAILED_SESSION)
        rest = [("missing-files", Path("missing-files.iso"), "missing"),
                ("unready-compositor", Path("unready-compositor.iso"), harness.FAILED_SESSION)]
        args = (qemu, iso, ovmf, disk, artifacts, scratch, "xorriso", fixture)
        with patch.object(harness, "bad_service_images", side_effect=lambda *a: iter([stall, *rest])) as images,              patch.object(harness, "shutdown_exhaustion_boot") as boot:
            remaining = harness.begin_service_fault_matrix(*args)
            images.assert_called_once_with(iso, scratch, "xorriso", fixture)
            boot.assert_called_once_with(qemu, stall[1], ovmf, disk, artifacts)
            self.assertEqual(list(remaining), rest)

        for failure in (TimeoutError("fixture cannot boot"), AssertionError("wrong shutdown receipt")):
            with patch.object(harness, "bad_service_images", return_value=iter([stall, *rest])),                  patch.object(harness, "shutdown_exhaustion_boot", side_effect=failure) as boot:
                with self.assertRaises(type(failure)) as issued:
                    harness.begin_service_fault_matrix(*args)
                self.assertIs(issued.exception, failure)
                boot.assert_called_once()

        for cases in ([], rest, [(stall[0], stall[1], "wrong recovery")]):
            with patch.object(harness, "bad_service_images", return_value=iter(cases)),                  patch.object(harness, "shutdown_exhaustion_boot") as boot:
                with self.assertRaisesRegex(AssertionError, "missing its leading shutdown fixture"):
                    harness.begin_service_fault_matrix(*args)
                boot.assert_not_called()

        with patch.object(harness, "bad_service_images", return_value=iter(rest)),              patch.object(harness, "shutdown_exhaustion_boot") as boot:
            self.assertEqual(list(harness.begin_service_fault_matrix(*args[:-1], None)), rest)
            boot.assert_not_called()

    def test_shutdown_fixture_generation_order_and_full_main_consumption(self):
        # Exercise the real generator scheduling with an isolated synthetic
        # archive writer, not a guest readiness or shutdown oracle.
        with tempfile.TemporaryDirectory() as temporary:
            scratch = Path(temporary)
            fixture = scratch / "stall.elf"
            fixture.write_bytes(b"shutdown-stall")
            written = []
            def xorriso(command):
                if "-extract" in command:
                    root = Path(command[-1])
                    (root / "boot").mkdir(parents=True)
                    (root / "boot/initramfs.img").write_bytes(b"original")
                else:
                    target = Path(command[-1])
                    written.append(target.stem)
                    self.assertEqual((scratch / "fault-iso-tree/boot/initramfs.img").read_bytes(), b"rewritten")
            with patch.object(harness, "checked_run", side_effect=xorriso),                  patch.object(harness, "rewrite_initramfs", return_value=b"rewritten") as rewrite,                  patch.object(harness, "faulting_service", return_value=b"fault"),                  patch.object(harness, "service_entry_code", return_value=b"entry"):
                cases = harness.bad_service_images(Path("normal.iso"), scratch, "xorriso", fixture)
                self.assertEqual(next(cases)[0], "shutdown-exhaustion")
                self.assertEqual(written, ["shutdown-exhaustion"])
                rewrite.assert_called_once_with(b"original", b"/bin/compositor", b"shutdown-stall")
                self.assertEqual((scratch / "fault-iso-tree/boot/initramfs.img").read_bytes(), b"original")
                remaining = [name for name, _, _ in cases]
                self.assertEqual(remaining, ["missing-files", "invalid-files", "missing-terminal",
                    "invalid-terminal", "missing-compositor", "invalid-compositor", "invalid-selection",
                    "crashed-compositor", "premature-init", "premature-files", "premature-terminal",
                    "premature-compositor", "unready-compositor"])
                self.assertEqual(written, ["shutdown-exhaustion", *remaining])
                self.assertEqual((scratch / "fault-iso-tree/boot/initramfs.img").read_bytes(), b"original")

        main = next(node for node in ast.parse(Path(harness.__file__).read_text()).body
                    if isinstance(node, ast.FunctionDef) and node.name == "main")
        calls = [node for node in ast.walk(main) if isinstance(node, ast.Call)
                 and isinstance(node.func, ast.Name)]
        early, = [node for node in calls if node.func.id == "begin_service_fault_matrix"]
        healthy, = [node for node in calls if node.func.id == "timed_phase" and len(node.args) > 1
                    and isinstance(node.args[1], ast.Name) and node.args[1].id == "healthy_desktop_boots"]
        remaining, = [node for node in ast.walk(main) if isinstance(node, ast.For)
                      and isinstance(node.iter, ast.Name) and node.iter.id == "service_faults"]
        self.assertLess(early.lineno, healthy.lineno)
        self.assertLess(healthy.lineno, remaining.lineno)
        self.assertFalse(any(node.func.id == "bad_service_images" for node in calls))
        self.assertFalse(any(node.func.id == "timed_phase" and len(node.args) > 1
                             and isinstance(node.args[1], ast.Name) and node.args[1].id == "shutdown_exhaustion_boot"
                             for node in calls))

    def test_shutdown_exhaustion_requires_two_armed_attempts_and_one_restart(self):
        attempt = [harness.READY, harness.DURABLE_SHUTDOWN, harness.SHUTDOWN_STALL,
                   harness.SHUTDOWN_EXHAUSTED, harness.RESTART_SAFE]
        sequence = [*attempt, harness.RESTARTING_SESSION, *attempt,
                    harness.RESTART_EXHAUSTED, harness.FAILED_SESSION]
        wire = lambda trace: "\n".join(trace).encode()
        harness.verify_shutdown_exhaustion(wire(sequence))
        for bad in (sequence[1:],
                    [*sequence, harness.RESTARTING_SESSION],
                    [*sequence, harness.STOPPED],
                    [sequence[1], sequence[0], *sequence[2:]],
                    [marker.replace(harness.SHUTDOWN_EXHAUSTED, "startup dispatch budget exhausted")
                     for marker in sequence]):
            with self.assertRaises(AssertionError):
                harness.verify_shutdown_exhaustion(wire(bad))

    def test_normal_boot_timeout_retains_monitor_before_teardown(self):
        with tempfile.TemporaryDirectory() as temporary:
            folder = Path(temporary)
            session = Mock()
            session.output = bytearray(b"partial compositor startup")
            session.until.side_effect = [None, None, AssertionError("missing desktop READY")]
            session.hmp.return_value = "VM status: running"
            diagnostic = folder / "desktop-1.failure-monitor.log"

            def closed(*args):
                self.assertIn("missing desktop READY", diagnostic.read_text())

            with (patch.object(harness, "spawn", return_value=(Mock(), Mock(), session)),
                  patch.object(harness, "close", side_effect=closed) as close):
                with self.assertRaisesRegex(AssertionError, "missing desktop READY"):
                    harness.boot("qemu", Path("system.iso"), Path("OVMF.fd"),
                                 folder / "disk.raw", folder, 1)
            session.until.assert_called_with(harness.READY, 20)
            self.assertEqual([call.args[0] for call in session.hmp.call_args_list],
                             ["info status", "info registers", "info block"])
            close.assert_called_once()

    def test_standalone_unready_diagnostic_reuses_the_strict_oracle(self):
        qemu, iso, ovmf, disk = "qemu", Path("desktop.iso"), Path("ovmf.fd"), Path("scratch.raw")
        artifacts, scratch, modified = Path("report"), Path("work"), Path("fault.iso")
        fixture = [("unready-compositor", modified, "desktop-session-failed")]
        with patch.object(harness, "bad_service_images", return_value=fixture) as images:
            with patch.object(harness, "unready_service_boot", side_effect=TimeoutError("strict")) as boot:
                with self.assertRaises(TimeoutError):
                    harness.unready_compositor_diagnostic(qemu, iso, ovmf, disk, artifacts, scratch, "xorriso")
                images.assert_called_once_with(iso, scratch, "xorriso", only="unready-compositor")
                boot.assert_called_once_with(qemu, modified, ovmf, disk, artifacts, "unready-compositor")

    def test_unready_monitor_diagnostic_write_failure_cannot_mask_acceptance(self):
        with tempfile.TemporaryDirectory() as temporary:
            session = Mock()
            session.output = bytearray()
            session.hmp.return_value = "VM status: running"
            with patch("builtins.print"):
                harness.capture_boot_failure(session, Path(temporary) / "absent",
                    "unready-compositor", AssertionError("missing recovery"))
            self.assertEqual(session.hmp.call_count, 3)

    def test_valid_unready_elf_fixtures_preserve_all_other_bytes(self):
        elf = bytearray(4160)
        elf[:7] = b"\x7fELF\x02\x01\x01"
        struct.pack_into("<HHIQQ", elf, 16, 2, 62, 1, 0x400000, 64)
        struct.pack_into("<HHH", elf, 52, 64, 56, 1)
        struct.pack_into("<IIQQQQQQ", elf, 64, 1, 5, 4096, 0x400000, 0x400000, 64, 64, 4096)
        name = b"/bin/compositor"
        entry = struct.pack("<HHI", len(name), 0, len(elf)) + name + elf
        archive = b"INDRAM01" + struct.pack("<II", 1, 16 + len(entry)) + entry
        for code in (harness.PREMATURE_EXIT, harness.UNREADY_YIELD):
            changed = harness.service_entry_code(archive, name, code)
            self.assertEqual(changed[:4096], elf[:4096])
            self.assertEqual(changed[4096:4096 + len(code)], code)
            self.assertEqual(changed[4096 + len(code):], elf[4096 + len(code):])
        duplicate = b"INDRAM01" + struct.pack("<II", 2, 16 + 2 * len(entry)) + entry + entry
        trailing = bytearray(archive + b"x")
        struct.pack_into("<I", trailing, 12, len(trailing))
        for source, code in ((archive, b""), (archive, bytes(33)),
                             (duplicate, harness.PREMATURE_EXIT),
                             (bytes(trailing), harness.UNREADY_YIELD)):
            with self.assertRaises(AssertionError):
                harness.service_entry_code(source, name, code)

    def test_only_full_desktop_boot_requests_larger_bounded_transcript(self):
        args = ("qemu", Path("system.iso"), Path("OVMF.fd"), Path("disk.raw"),
                Path("artifacts"))
        with patch.object(harness, "spawn", side_effect=RuntimeError("stop before launch")) as spawn:
            with self.assertRaisesRegex(RuntimeError, "stop before launch"):
                harness.boot(*args, 0)
            spawn.assert_called_once_with(*args, "desktop-0", serial_limit=8_000_000)
        self.assertEqual(harness.QemuSession.DEFAULT_SERIAL_LIMIT, 2_000_000)

    def test_qemu_sockets_stay_short_with_long_artifact_paths_and_cleanup_after_close(self):
        with tempfile.TemporaryDirectory() as temporary:
            folder = Path(temporary) / ("long-checkout-" * 8) / ("artifacts-" * 8)
            folder.mkdir(parents=True)
            process = Mock()
            process.poll.return_value = None
            process.communicate.return_value = (b"tail diagnostic\n", None)
            sock = Mock()
            session = SimpleNamespace(selector=Mock(), output=bytearray(b"boot\n"))
            with patch.object(harness.subprocess, "Popen", return_value=process) as popen, \
                    patch.object(harness, "open_monitor", return_value=sock) as monitor, \
                    patch.object(harness, "QemuSession", return_value=session):
                actual_process, actual_sock, actual_session = harness.spawn(
                    "qemu", Path("system.iso"), Path("OVMF.fd"), Path("disk.raw"),
                    folder, "partition-protective-overflow", debugger=True)
            monitor_path = monitor.call_args.args[0]
            self.assertLess(len(str(monitor_path).encode()), 108)
            self.assertLess(len(str(session.debugger_path).encode()), 108)
            self.assertEqual(monitor_path.parent, session.debugger_path.parent)
            self.assertEqual(monitor_path.parent.parent, Path("/tmp"))
            self.assertNotIn(str(folder), str(monitor_path))
            command = popen.call_args.args[0]
            self.assertIn(f"unix:{monitor_path},server=on,wait=off", command)
            self.assertIn(f"unix:{session.debugger_path},server=on,wait=off", command)
            # Only socket files are temporary; diagnostics retain their requested
            # long artifact path and the entire already-read/trailing stream.
            directory = monitor_path.parent
            output = folder / "partition-protective-overflow.serial.log"
            harness.close(actual_process, actual_sock, actual_session, output)
            self.assertFalse(directory.exists())
            self.assertEqual(output.read_bytes(), b"boot\ntail diagnostic\n")
            sock.close.assert_called_once()
            process.terminate.assert_called_once()

    def test_qemu_startup_failure_preserves_stderr_and_removes_socket_directory(self):
        with tempfile.TemporaryDirectory() as temporary:
            folder = Path(temporary)
            process = Mock()
            process.poll.return_value = 1
            diagnostic = b"qemu-system-x86_64: could not open monitor socket\n"
            process.communicate.return_value = (diagnostic, None)
            captured = []
            def refuse_monitor(path, unused_process):
                captured.append(path)
                raise AssertionError("QEMU boot exited before monitor opened")
            with patch.object(harness.subprocess, "Popen", return_value=process), \
                    patch.object(harness, "open_monitor", side_effect=refuse_monitor):
                with self.assertRaisesRegex(AssertionError, "before monitor"):
                    harness.spawn("qemu", Path("system.iso"), Path("OVMF.fd"),
                                  Path("disk.raw"), folder, "failed-start")
            self.assertEqual((folder / "failed-start.serial.log").read_bytes(), diagnostic)
            self.assertFalse(captured[0].parent.exists())
            process.kill.assert_not_called()

    def test_qemu_process_launch_error_still_releases_socket_directory(self):
        with tempfile.TemporaryDirectory() as temporary:
            folder = Path(temporary)
            directory = tempfile.TemporaryDirectory(prefix="indianos-qemu-", dir="/tmp")
            tracked = SimpleNamespace(name=directory.name, cleanup=Mock(side_effect=directory.cleanup))
            with patch.object(harness.tempfile, "TemporaryDirectory", return_value=tracked), \
                    patch.object(harness.subprocess, "Popen", side_effect=OSError("missing QEMU")):
                with self.assertRaisesRegex(OSError, "missing QEMU"):
                    harness.spawn("qemu", Path("system.iso"), Path("OVMF.fd"),
                                  Path("disk.raw"), folder, "failed-launch")
            tracked.cleanup.assert_called_once()
            self.assertFalse(Path(tracked.name).exists())
            self.assertIn(b"missing QEMU", (folder / "failed-launch.serial.log").read_bytes())

    def test_failed_write_requires_fresh_sync_refusal_and_no_success_or_shutdown(self):
        refusal = b"desktop shutdown refused: selected volume sync failed\n"
        stale = harness.NAMED_COMMIT.encode() + b"\n"
        harness.verify_failed_write(stale + refusal, len(stale))
        for bad in (b"", b"no sync proof", refusal + harness.NAMED_COMMIT.encode(),
                    refusal + harness.COMMITTED.encode(), refusal + harness.SHUTDOWN.encode(),
                    refusal + harness.STOPPED.encode()):
            with self.subTest(output=bad), self.assertRaises(AssertionError):
                harness.verify_failed_write(bad, 0)
        with self.assertRaises(AssertionError):
            harness.verify_failed_write(refusal, len(refusal))

    def graphical_field(self, text="A", field="terminal", offset=(0, 0)):
        width, height = 1024, 768
        pixels = bytearray([31, 50, 73] if field == "terminal" else [247, 250, 255]) * (width * height)
        ink = b"\xff\xff\xff" if field == "terminal" else bytes((36, 55, 84))
        frame = (width, height, pixels)
        x, y, _ = harness.text_field_bounds(frame, field)
        x, y = x + offset[0], y + offset[1]
        # Independent pinned A glyph, sufficient for the oracle controls.
        rows_by_char = {
            "A": (14, 17, 17, 31, 17, 17, 17),
            "?": (14, 17, 1, 2, 4, 0, 4),
            ".": (0, 0, 0, 0, 0, 12, 12),
            "S": (15, 16, 16, 14, 1, 1, 30),
            "V": (17, 17, 17, 17, 17, 10, 4),
            "E": (31, 16, 16, 30, 16, 16, 31),
            "D": (30, 17, 17, 17, 17, 17, 30),
        }
        for index, char in enumerate(text):
            rows = rows_by_char[char]
            for row, bits in enumerate(rows):
                for column in range(5):
                    if bits & (1 << (4 - column)):
                        for dy in range(2):
                            for dx in range(2):
                                offset = ((y + row * 2 + dy) * width + x + index * 12 + column * 2 + dx) * 3
                                pixels[offset:offset + 3] = ink
        return width, height, bytes(pixels)

    def test_app_search_clear_oracle_checks_label_and_authored_icon_independently(self):
        import xml.etree.ElementTree as ET
        for width, height in ((640, 480), (1280, 800)):
            ink, bg = bytes((38, 53, 80)), bytes((215, 224, 255))
            for undo, label in [(False, "CLEAR"), (True, "UNDO CLEAR")]:
                pixels = bytearray(bg * (width * height))
                def pixel(x, y, color):
                    at = (y * width + x) * 3
                    pixels[at:at + 3] = color
                for i, char in enumerate(label):
                    for dy in range(14):
                        for dx in range(10):
                            if harness.GLYPHS[char][dy // 2] & (1 << (4 - dx // 2)):
                                pixel(205 + i * 12 + dx, height - 205 + dy, ink)
                if not undo:
                    root = ET.parse(ROOT / "desktop" / "icons" / "erase.svg").getroot()
                    for rect in root:
                        x, y, w, h = (int(rect.attrib[k]) for k in ("x", "y", "width", "height"))
                        for dx in range(w):
                            for dy in range(h):
                                pixel(328 + x + dx, height - 204 + y + dy, ink)
                frame = (width, height, pixels)
                harness.verify_app_search_clear(frame, undo)
                # A stray pixel in final label padding still fails.
                pixel(324, height - 205, ink)
                with self.assertRaises(AssertionError):
                    harness.verify_app_search_clear(frame, undo)
                pixel(324, height - 205, bg)
                # A wrong or unexpected icon pixel is separately rejected.
                pixel(328, height - 204, ink)
                with self.assertRaises(AssertionError):
                    harness.verify_app_search_clear(frame, undo)

    def test_dock_pin_oracle_validates_full_condensed_and_normal_glyphs(self):
        # Independent expected glyph placement: 11px condensed for GUIDED HELP,
        # 12px normal for SETTINGS. A one-pixel defect must still be rejected.
        for width, height in ((640, 480), (1280, 800)):
            for right, label, pitch in ((False, "GUIDED HELP", 11), (True, "SETTINGS", 12)):
                background = bytes((212, 218, 249))
                ink = bytes((38, 53, 80))
                x, y = width - 326 + (158 if right else 13), height - 194
                def fixture(step):
                    pixels = bytearray(background * (width * height))
                    for index, char in enumerate(label):
                        for dy in range(14):
                            for dx in range(10):
                                if harness.GLYPHS[char][dy // 2] & (1 << (4 - dx // 2)):
                                    at = ((y + dy) * width + x + index * step + dx) * 3
                                    pixels[at:at + 3] = ink
                    return pixels
                pixels = fixture(pitch)
                harness.verify_dock_pin_label((width, height, bytes(pixels)), right, label)
                with self.assertRaises(AssertionError):
                    harness.verify_dock_pin_label((width, height, bytes(fixture(23 - pitch))), right, label)
                # Unexpected ink in a trailing cell is still invalid.
                at = (y * width + x + 130) * 3
                pixels[at:at + 3] = ink
                with self.assertRaises(AssertionError):
                    harness.verify_dock_pin_label((width, height, bytes(pixels)), right, label)

    def test_crystal_light_files_rejects_white_ink_and_stray_chrome(self):
        for field in ("files-directory", "files-note", "files-lock"):
            image = self.graphical_field("A", field)
            harness.verify_text_pixels(image, field, "A", require_clear_files_canvas=True)
            x, y, _ = harness.text_field_bounds(image, field)
            for dx, color in ((2, b"\xff\xff\xff"), (0, bytes((247, 159, 60)))):
                corrupt = bytearray(image[2])
                at = (y * image[0] + x + dx) * 3
                corrupt[at:at + 3] = color
                with self.subTest(field=field, dx=dx), self.assertRaises(AssertionError):
                    harness.verify_text_pixels((image[0], image[1], bytes(corrupt)), field, "A",
                                               require_clear_files_canvas=True)

    def test_drag_requires_exact_glyph_translation_not_cursor_or_stale_content(self):
        moved = self.graphical_field("A", "files-note", (40, 20))
        harness.verify_text_pixels(moved, "files-note", "A", (40, 20))
        for image, offset in ((moved, (0, 0)),
                              (self.graphical_field("A", "files-note"), (40, 20)),
                              (moved, (40, 21)), (moved, (2000, 0))):
            with self.subTest(offset=offset), self.assertRaises(AssertionError):
                harness.verify_text_pixels(image, "files-note", "A", offset)

    def test_contrast_decimal_point_is_exact_not_optional(self):
        image = self.graphical_field("A.A")
        harness.verify_text_pixels(image, "terminal", "A.A")
        x, y, _ = harness.text_field_bounds(image, "terminal")
        altered = bytearray(image[2])
        at = ((y + 10) * image[0] + x + 14) * 3
        altered[at:at+3] = bytes((31, 50, 73))
        with self.assertRaises(AssertionError):
            harness.verify_text_pixels((image[0], image[1], bytes(altered)), "terminal", "A.A")

    def test_confirmation_question_mark_requires_exact_pixels(self):
        image = self.graphical_field("A?")
        harness.verify_text_pixels(image, "terminal", "A?")
        for wrong in ("A", "AA", "A!"):
            with self.subTest(wrong=wrong), self.assertRaises(AssertionError):
                harness.verify_text_pixels(image, "terminal", wrong)
        x, y, _ = harness.text_field_bounds(image, "terminal")
        corrupt = bytearray(image[2])
        at = (y * image[0] + x + 14) * 3
        corrupt[at:at + 3] = bytes((31, 50, 73))
        with self.assertRaises(AssertionError):
            harness.verify_text_pixels((image[0], image[1], bytes(corrupt)), "terminal", "A?")

    def test_graphical_readback_requires_exact_glyphs_and_cleared_trailing_cells(self):
        image = self.graphical_field()
        harness.verify_text_pixels(image, "terminal", "a")
        with self.assertRaises(AssertionError):
            harness.verify_text_pixels(image, "terminal", "B")
        with self.assertRaises(AssertionError):
            harness.verify_text_pixels(self.graphical_field("AA"), "terminal", "A")
        with self.assertRaises(AssertionError):
            harness.verify_text_pixels(self.graphical_field(""), "terminal", "A")
        # The success label cannot masquerade as the named file's content.
        # The real two-boot scenario deliberately uses VIOLET, not SAVED.
        with self.assertRaises(AssertionError):
            harness.verify_text_pixels(self.graphical_field("SAVED"), "terminal", harness.G1_PAYLOAD)
        # Even one corrupted foreground/background pixel invalidates readback;
        # a changed frame or a UART success message cannot replace the glyph.
        x, y, _ = harness.text_field_bounds(image, "terminal")
        for dx in (0, 2):
            corrupt = bytearray(image[2])
            at = (y * image[0] + x + dx) * 3
            corrupt[at:at + 3] = b"\xff\xff\xff" if dx == 0 else b"\x80\x80\x80"
            with self.subTest(dx=dx), self.assertRaises(AssertionError):
                harness.verify_text_pixels((image[0], image[1], bytes(corrupt)), "terminal", "A")

    def test_graphical_fields_use_qualified_window_geometry_and_reject_wrong_regions(self):
        image = self.graphical_field(field="files-directory")
        self.assertEqual(harness.text_field_bounds(image, "terminal"), (520, 544, 270))
        self.assertEqual(harness.text_field_bounds(image, "files-directory"), (72, 282, 264))
        self.assertEqual(harness.text_field_bounds(image, "files-note"), (72, 309, 240))
        harness.verify_text_pixels(image, "files-directory", "A")
        with self.assertRaises(AssertionError):
            harness.verify_text_pixels(image, "terminal", "A")
        for field, expected in (("unknown", "A"), ("terminal", ""),
                                ("terminal", "é"), ("terminal", "?"),
                                ("terminal", "A" * 23)):
            with self.subTest(field=field, expected=expected), self.assertRaises(AssertionError):
                harness.verify_text_pixels(image, field, expected)
        with self.assertRaises(AssertionError):
            harness.verify_text_pixels((1024, 768, image[2][:-1]), "files-directory", "A")

    def test_stopped_root_requires_one_real_physical_cr3(self):
        class Monitor:
            def __init__(self, response):
                self.response = response
            def hmp(self, command):
                assert command == "info registers"
                return self.response
        self.assertEqual(harness.stopped_root(Monitor("CR2=0 CR3=0000000000123000 CR4=20")), 0x123000)
        for response in ("", "CR3=garbage", "CR3=0", "CR3=123000 CR3=456000"):
            with self.subTest(response=response), self.assertRaises(AssertionError):
                harness.stopped_root(Monitor(response))

    def test_kernel_guard_symbols_require_aligned_nonoverlapping_complete_objects(self):
        symbols = ("ffff800000100000 0000000000005000 b indianos_kernel_core::interrupts::DF_STACK\n"
                   "ffff800000200000 0000000000084000 b indianos_kernel_core::interrupts::USER_STACKS\n")
        layout = harness.stack_guard_records(symbols)
        self.assertEqual(len(layout), 5)
        self.assertEqual(layout[0], (0xffff800000100000, 0xffff800000101000, 0xffff800000105000))
        self.assertEqual(layout[-1][2] - layout[-1][1], 128 * 1024)
        for bad in (symbols + symbols.splitlines()[0], symbols.splitlines()[0],
                    symbols.replace("00084000", "00084004"),
                    symbols.replace("ffff800000200000", "ffff800000100000"),
                    symbols.replace("ffff800000100000", "ffff800000100001"),
                    symbols.replace("ffff800000100000", "0000000000100000"),
                    symbols.replace("ffff800000100000", "fffffffffffff000")):
            with self.subTest(symbols=bad), self.assertRaises(AssertionError):
                harness.stack_guard_records(bad)

    def test_guest_guard_probe_requires_unreadable_guards_and_readable_stack_neighbors(self):
        records = [(0xffff800000100000, 0xffff800000101000, 0xffff800000105000)]
        class Debugger:
            mapped_guard = False
            missing_stack = False
            def command(self, request):
                self.request = request
                return "00" if self.mapped_guard else "E14"
            def memory(self, address, count):
                if self.missing_stack:
                    raise AssertionError("stack memory missing")
                assert count == 1 and address in (records[0][1], records[0][2] - 1)
                return b"\0"
        debugger = Debugger()
        evidence = []
        harness.verify_debug_stack_guards(debugger, records, evidence, "test")
        self.assertEqual(len(evidence), 1)
        debugger.mapped_guard = True
        with self.assertRaises(AssertionError):
            harness.verify_debug_stack_guards(debugger, records, [], "test")
        debugger.mapped_guard = False
        debugger.missing_stack = True
        with self.assertRaises(AssertionError):
            harness.verify_debug_stack_guards(debugger, records, [], "test")

    def transient_trace(self):
        old = harness.READY.encode() + b"\n"
        lines = [b"IndianOS: fault vector=0x000000000000000e",
                 b"IndianOS: fault CR2=0x0000000060000000",
                 b"IndianOS: PID 4 FAULTED", b"IndianOS: PID 4 REAPED",
                 harness.FRAME_RELEASED, harness.SCRATCH_RELEASED, harness.COMPOSITOR_PREPARED, harness.COMPOSITOR.encode(),
                 harness.FRAME_ALLOCATED, harness.STALE_COMPOSITOR_DENIED, harness.SCRATCH_ALLOCATED, harness.SCRATCH_SHARED, harness.FRAME_PRESENTED,
                 self.frame_cost(), harness.FRAME_PUBLISHED, harness.COMPOSITOR_REPLACED]
        return old + b"\n".join(lines) + b"\n", len(old)

    def test_g4_receipt_requires_both_boots_and_all_recovery_modes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            run = root / "run-fresh"
            run.mkdir()
            denied = b"\n".join(marker for marker, count in zip(harness.G4_ROLE_DENIALS, (1, 2, 1))
                                for _ in range(count)) + b"\n"
            cold = self.pixel_startup() + denied + harness.READY.encode() + b"\n"
            for index in range(2):
                (run / f"desktop-{index}.serial.log").write_bytes(cold)
                session = SimpleNamespace(output=cold, boot_started=1.0, ready_observed=2.0)
                harness.retain_frame_cost(session, run / f"desktop-{index}-startup-cost.json",
                                          (640, 480))
                (run / f"desktop-{index}-initial.ppm").write_bytes(
                    b"P6\n640 480\n255\n" + bytes(640 * 480 * 3))
            prefix = "transient-compositor"
            trace, offset = self.transient_trace()
            diag = f"G4 fault serial boundary: {offset}\n"
            distinct = "G4 process roots PID1 PID2 PID3 PID4: 0x1000 0x2000 0x3000 0x4000\n"
            (run / f"{prefix}.serial.log").write_bytes(trace)
            debugger = run / f"{prefix}-debugger.log"
            debugger.write_text(diag)
            for image in ("private-staging", "restarted", "capture-cancelled", "saved-readback"):
                (run / f"{prefix}-{image}.ppm").write_bytes(b"retained fixture")
            for mode in ("load", "unready", "repeat"):
                (run / f"{prefix}-{mode}.serial.log").write_bytes(trace)
                (run / f"{prefix}-{mode}-debugger.log").write_text(diag)
            with patch.object(harness, "verify_replacement_failure") as fallback:
                with self.assertRaisesRegex(AssertionError, "separation receipt"):
                    harness.verify_g4_retained_evidence(root, "a" * 40)
                for bad_root in ("0x0", "0x1000", "0x2000", "0x3000", "0x4001", "0x10000000000000"):
                    debugger.write_text(diag + distinct.replace("0x4000", bad_root))
                    with self.subTest(bad_root=bad_root), self.assertRaisesRegex(AssertionError, "shared address-space"):
                        harness.verify_g4_retained_evidence(root, "a" * 40)
                debugger.write_text(diag + distinct)
                bad = run / "desktop-1.serial.log"
                bad.write_bytes(cold.replace(harness.G4_ROLE_DENIALS[1] + b"\n", b"", 1))
                with self.assertRaisesRegex(AssertionError, "authority denial"):
                    harness.verify_g4_retained_evidence(root, "a" * 40)
                bad.write_bytes(cold)
                repeat = run / f"{prefix}-repeat.serial.log"
                repeat.unlink()
                with self.assertRaises(FileNotFoundError):
                    harness.verify_g4_retained_evidence(root, "a" * 40)
                repeat.write_bytes(trace)
                fallback.reset_mock()
                receipt = harness.verify_g4_retained_evidence(root, "a" * 40)
                self.assertEqual(json.loads(receipt.read_text())["revision"], "a" * 40)
                self.assertEqual([call.args[2] for call in fallback.call_args_list], ["load", "unready", "repeat"])
                with self.assertRaisesRegex(AssertionError, "already exists"):
                    harness.verify_g4_retained_evidence(root, "a" * 40)

    def test_transient_restart_requires_frame_reclamation_and_reallocation(self):
        trace, since = self.transient_trace()
        for marker in (harness.FRAME_RELEASED, harness.FRAME_ALLOCATED,
                       harness.SCRATCH_RELEASED, harness.SCRATCH_ALLOCATED, harness.SCRATCH_SHARED):
            for bad in (trace.replace(marker + b"\n", b""),
                        trace.replace(marker, marker + b"\n" + marker)):
                with self.subTest(marker=marker), self.assertRaises(AssertionError):
                    harness.verify_transient_restart(bad, since)

    def test_transient_restart_allocation_precedes_stale_token_probe_receipt(self):
        trace, since = self.transient_trace()
        allocation = harness.FRAME_ALLOCATED + b"\n"
        stale = harness.STALE_COMPOSITOR_DENIED + b"\n"
        # Startup obtains/aborts a fresh token before reporting stale-token
        # rejection. It must already own staging at that point.
        late = trace.replace(allocation, b"").replace(stale, stale + allocation)
        with self.assertRaises(AssertionError):
            harness.verify_transient_restart(late, since)

    def test_transient_restart_rejects_sharing_receipt_before_scratch_exists(self):
        trace, since = self.transient_trace()
        shared = harness.SCRATCH_SHARED + b"\n"
        allocation = harness.SCRATCH_ALLOCATED + b"\n"
        premature = trace.replace(shared, b"").replace(allocation, shared + allocation)
        with self.assertRaises(AssertionError):
            harness.verify_transient_restart(premature, since)

    def test_compositor_recovery_cannot_reinitialize_heap_cpu_admission(self):
        trace, since = self.transient_trace()
        marker = harness.COMPOSITOR_PREPARED + b"\n"
        restarted = trace.replace(marker, b"IndianOS: kernel heap BSP admission ready\n" + marker)
        with self.assertRaises(AssertionError):
            harness.verify_transient_restart(restarted, since)

    def test_transient_restart_accepts_fresh_execution_and_later_clean_reap(self):
        trace, since = self.transient_trace()
        harness.verify_transient_restart(trace, since)
        clean = b"IndianOS: PID 4 REAPED\n" + harness.STOPPED.encode() + b"\n"
        harness.verify_transient_restart(trace + clean, since)

    def test_transient_restart_rejects_stale_missing_duplicate_and_wrong_fault_evidence(self):
        trace, since = self.transient_trace()
        for bad in (trace.replace(b"0000000060000000", b"0000000060001000"),
                    trace.replace(b"fault vector=0x000000000000000e", b"fault vector=0x0000000000000006"),
                    trace.replace(b"PID 4 FAULTED", b"PID 3 FAULTED"),
                    trace.replace(b"PID 4 REAPED", b"PID 3 REAPED"),
                    trace.replace(harness.COMPOSITOR_PREPARED, b"unverified"),
                    trace.replace(harness.COMPOSITOR.encode(), b""),
                    trace + b"IndianOS: PID 4 FAULTED\n",
                    trace + harness.READY.encode(), trace + b"FATAL",
                    trace + b"restart budget exhausted", trace + b"reason=desktop-session-failed",
                    trace[:-1], trace.replace(harness.COMPOSITOR_REPLACED, b"prefix " + harness.COMPOSITOR_REPLACED),
                    trace + b"IndianOS: PID 4 REAPED\n",
                    trace + b"IndianOS: PID 4 REAPED\nIndianOS: PID 4 REAPED\n" + harness.STOPPED.encode(),
                    trace.replace(harness.COMPOSITOR_PREPARED, b"IndianOS: PID 2 READY\n" + harness.COMPOSITOR_PREPARED),
                    trace.replace(harness.COMPOSITOR_PREPARED, b"IndianOS normal desktop: restarting retired service session\n" + harness.COMPOSITOR_PREPARED)):
            with self.subTest(trace=bad), self.assertRaises(AssertionError):
                harness.verify_transient_restart(bad, since)
        for stale in (0, len(trace), len(trace) + 1, -1):
            with self.subTest(since=stale), self.assertRaises(AssertionError):
                harness.verify_transient_restart(trace, stale)

    def test_transient_restart_rejects_reordered_fault_and_readiness(self):
        trace, since = self.transient_trace()
        marker = harness.COMPOSITOR_PREPARED + b"\n"
        wrong = trace[:since] + marker + trace[since:].replace(marker, b"")
        with self.assertRaises(AssertionError):
            harness.verify_transient_restart(wrong, since)
        with self.assertRaises(AssertionError):
            harness.verify_transient_restart(trace[:since] + harness.STOPPED.encode() + trace[since:], since)

    def test_launcher_close_fence_drains_complete_followup_frame(self):
        close = b"IndianOS user: R031.1 application launcher CLOSED"
        frame = b"\n".join((harness.FRAME_PRESENTED, self.frame_cost(), harness.FRAME_PUBLISHED)) + b"\n"

        class Session:
            def __init__(self, chunks):
                self.output = bytearray()
                self.chunks = iter(chunks)

            def until(self, marker, _timeout, since=0):
                while marker.encode() not in self.output[since:]:
                    self.output.extend(next(self.chunks))

        initial = frame + close
        chunks = [initial, b"\n" + harness.FRAME_PRESENTED + b"\n",
                  self.frame_cost()[:20], self.frame_cost()[20:] + b"\n",
                  harness.FRAME_PUBLISHED, b"\n"]
        session = Session(chunks)
        harness.await_launcher_close_redraw(session, len(frame))
        self.assertEqual(bytes(session.output), initial + b"\n" + frame)
        for bad in (frame.replace(harness.FRAME_PRESENTED + b"\n", b""),
                    frame.replace(self.frame_cost(), b"prefix " + self.frame_cost())):
            with self.subTest(bad=bad), self.assertRaises(AssertionError):
                harness.await_launcher_close_redraw(Session([initial + b"\n", bad]), len(frame))

    def test_native_utility_journey_parks_clear_of_every_oracle_and_preserves_actions(self):
        # This drives the real harness control sequence with generated
        # acknowledgments. It is a host-only routing/proof-budget check,
        # never evidence that a guest executed the utility or passed a pixel test.
        frame = b"\n".join((harness.FRAME_PRESENTED, self.frame_cost(), harness.FRAME_PUBLISHED)) + b"\n"

        class Session:
            def __init__(self, size):
                self.size = size
                self.image = (*size, bytes(size[0] * size[1] * 3))
                self.position = [size[0] // 2, size[1] // 2]
                self.buttons = 0
                self.output = bytearray()
                self.moves = 0
                self.actions = []
                self.shots = []
            def hmp(self, command):
                fields = command.split()
                if fields[0] == "mouse_move":
                    dx, dy = map(int, fields[1:])
                    if abs(dx) > 100 or abs(dy) > 100:
                        raise AssertionError("unsafe physical packet")
                    self.position[0] += dx
                    self.position[1] += dy
                    self.moves += 1
                elif fields[0] == "mouse_button":
                    self.buttons = int(fields[1])
                    self.actions.append(("button", *self.position, self.buttons))
                elif fields[0] == "sendkey":
                    self.actions.append(("typed", command))
                    self.output.extend(frame + b"desktop Utility key acknowledged\n")
                    return
                else:
                    raise AssertionError("unexpected command")
                x, y = self.position
                self.output.extend(frame + (f"IndianOS user: desktop physical pointer x=0x{x:08x} "
                                           f"y=0x{y:08x} buttons=0x{self.buttons:08x}\n").encode())
            def until(self, marker, timeout, since=0):
                if marker.encode() not in self.output[since:]:
                    raise AssertionError("missing fresh acknowledgment")
            def drain_serial(self, timeout):
                pass
            def shot(self, path):
                if self.buttons:
                    raise AssertionError("shot taken during button press")
                self.shots.append(path.name)
                return self.image

        for size in ((640, 480), (1280, 800)):
            center = size[0] // 2, size[1] // 2
            park = harness.utility_pointer_park(size)
            self.assertGreaterEqual(park[0] - 10, 360)
            def run(point, check_clear, park_between_clicks):
                session = Session(size)
                checks = []
                def key(sess, key, marker=harness.ACK):
                    self.assertIs(sess, session)
                    self.assertEqual(tuple(session.position), point)
                    # Real launcher emits a different acknowledgement for
                    # navigation and activation. The mock must not accept
                    # an impossible marker just because both routes agree.
                    if key in ("tab", "up", "down", "left", "right"):
                        self.assertEqual(marker, "desktop Apps keyboard focus advanced")
                    if key == "ret":
                        self.assertEqual(marker, "desktop Apps keyboard selection acknowledged")
                    sess.actions.append(("key", key, marker))
                    return len(sess.output)
                original_typed = harness.utility_keys
                def typed(sess, *keys):
                    self.assertEqual(tuple(session.position), point)
                    original_typed(sess, *keys)
                def verify(image, field, expected, offset=(0, 0), **kwargs):
                    self.assertEqual(tuple(session.position), point)
                    left, top, span = harness.text_field_bounds(image, field)
                    left, top = left + offset[0], top + offset[1]
                    if check_clear:
                        x, y = point
                        self.assertTrue(x + 10 < left or x - 10 >= left + span
                                        or y + 10 < top or y - 10 >= top + 14,
                                        (size, field, expected, point, (left, top, span)))
                    checks.append((field, expected, offset, kwargs))
                def verify_icon(image, name, *, hub=False):
                    self.assertEqual(tuple(session.position), point)
                    checks.append(("utility-icon", name, hub, {}))
                with patch.object(harness, "utility_pointer_park", return_value=point), \
                     patch.object(harness, "acknowledged_key", side_effect=key), \
                     patch.object(harness, "verify_text_pixels", side_effect=verify), \
                     patch.object(harness, "verify_utility_icon", side_effect=verify_icon), \
                     patch.object(harness, "utility_keys", side_effect=typed):
                    harness.exercise_native_utility_views(session, Path("mock"), size, park_between_clicks=park_between_clicks)
                self.assertEqual(tuple(session.position), center)
                self.assertEqual(session.buttons, 0)
                return session, checks
            old, old_checks = run(center, False, True)
            baseline, baseline_checks = run(park, True, True)
            new, new_checks = run(park, True, False)
            self.assertEqual((new.actions, new.shots, new_checks),
                             (baseline.actions, baseline.shots, baseline_checks))
            self.assertLess(new.moves, baseline.moves)
            self.assertEqual(new.actions, old.actions)
            self.assertEqual(new.shots, old.shots)
            self.assertEqual(new_checks, old_checks)
            # The forward overview adds 26 checks: visible toggle, 15 SI
            # title/input/unit/value checks, and 10 restored binary checks.
            # Bit review adds 6 exact values twice (initial and inert
            # keyboard input) and 3 restored binary fields.
            # Repeat Equal adds 13 exact label, value, operand and status checks.
            # CE adds nine separate label, operand, result and state checks.
            # Forward SI adds 23 checks through exact conversion, overview and restore.
            # The memory subtraction label uses all 12 glyphs and condensed spacing.
            # Direct octal entry adds seven checks, including inert invalid digits.
            # Reverse duration composition preserves Cancel; Undo adds five exact assertions.
            # Byte order adds six exact fields, one inert-input check and
            # all six bit-review fields on return.
            # History replay adds the four staged expression fields and
            # exact retained history after explicit Clear. Keep all earlier
            # checks and require this new ordered sequence independently.
            # Division/remainder adds 33 actual quotient/rational/decimal and return checks.
            # Percentage tools add fourteen review/cancellation/use, fourteen compare-all and eleven value recovery assertions.
            # Third unit page contributes one menu field, eight ordered results
            # and two energy formula fields; every previous check is retained.
            self.assertEqual(sum(check[0] != 'utility-icon' for check in new_checks), 1072)
            # Bit edits add 19 exact preview/cancel/apply/undo/redo fields.
            replay=[("calculator-first","128"),("calculator-operator","DIV"),
                    ("calculator-value","8"),("calculator-status","PRESS EQUAL"),
                    ("calculator-history-result","16")]
            actual=[(check[0],check[1]) for check in new_checks]
            extra=[("settings-title","ADDITIONAL UNITS"),
                   ("unit-review-result","3.527"),("unit-review-result","2834.952"),
                   ("unit-review-result","3.381"),("unit-review-result","2957.352"),
                   ("unit-review-result","1"),("unit-review-result","10000"),
                   ("unit-review-result","360"),("unit-formula-numerator","18"),
                   ("unit-formula-denominator","5"),("unit-review-result","27.777")]
            self.assertTrue(any(actual[i:i+len(extra)+1]==extra+[("decimal-calc-value","100")] for i in range(len(actual))))
            self.assertTrue(any(actual[i:i+5]==replay for i in range(len(actual)-4)))
            for values in [("16","0","16","1","DECIMAL EXACT","16"),
                           ("-4","-1","-9","2","DECIMAL EXACT","-4.5"),
                           ("8","2","42","5","DECIMAL EXACT","8.4"),
                           ("2","1","7","3","DECIMAL TRUNCATED","2.33333333")]:
                division=[("calculator-division-"+field,value) for field,value in zip(
                    ("quotient","remainder","numerator","denominator","decimal-mode","decimal-value"),values)]
                self.assertTrue(any(actual[i:i+len(division)]==division for i in range(len(actual))))
            decimal=[("decimal-calc-value","0.3"),("decimal-calc-status","RESULT")]
            self.assertTrue(any(actual[i:i+len(decimal)]==decimal for i in range(len(actual))))
            blocked=[("decimal-calc-value","0.512"),("decimal-calc-status","THREE PLACES MAX")]
            self.assertEqual(sum(actual[i:i+len(blocked)]==blocked for i in range(len(actual))),2)
            truncated=[("decimal-calc-value","2.333"),("decimal-calc-status","RESULT TRUNCATED")]
            self.assertTrue(any(actual[i:i+len(truncated)]==truncated for i in range(len(actual))))
            history=[("decimal-history-"+field,value) for field,value in
                     (("first","7"),("operator","DIV"),("second","3"),("result","2.333"),("accuracy","TRUNCATED 3 PLACES"))]
            self.assertTrue(any(actual[i:i+len(history)]==history for i in range(len(actual))))
            ratio=[("settings-title","DEC EXACT RATIO"),("decimal-ratio-result","2.333"),
                ("decimal-ratio-numerator","7"),("decimal-ratio-denominator","3"),("decimal-ratio-remainder","1"),
                ("decimal-ratio-remainder-den","3"),("decimal-ratio-accuracy","TRUNCATED 3 PLACES"),
                ("decimal-ratio-units","REM IN .001 UNITS"),("decimal-history-title","DECIMAL ITEM")]
            self.assertTrue(any(actual[i:i+len(ratio)]==ratio for i in range(len(actual))))
            memory=[("decimal-memory-register","EMPTY"),("decimal-memory-input","2.333"),
                    ("decimal-memory-next","2.333"),("decimal-memory-register","2.333"),
                    ("decimal-memory-register","4.666"),("decimal-memory-next","6.999"),
                    ("decimal-memory-register","2.333"),("decimal-memory-register","4.666"),
                    ("decimal-memory-register","4.666"),("decimal-calc-first","9"),
                    ("decimal-calc-value","4.666")]
            relevant=[i for i in actual if i[0].startswith("decimal-memory-") or i in memory[-2:]]
            self.assertTrue(any(relevant[i:i+len(memory)]==memory for i in range(len(relevant))))
            self.assertEqual([entry[1] for entry in actual if entry[0]=="unit-review-result"],
                             ["212","37.777","328.083","62.137","220.462","39.37","26.417","378.541","62.137","1076.391","3.527","2834.952","3.381","2957.352","1","10000","360","27.777"])
            self.assertEqual([entry[1] for entry in actual if entry[0]=="unit-review-accuracy"],
                             ["EXACT CONVERSION","TRUNCATED 3 PLACES"])
            self.assertIn(("decimal-calc-status","CONVERTED EXACT"),actual)
            self.assertEqual([entry[1] for entry in actual if entry[0]=="unit-formula-numerator"],["9","5","125000000","18"])
            self.assertEqual([entry[1] for entry in actual if entry[0]=="unit-formula-denominator"],["5","9","473176473","5"])

            percent=[
                ("settings-title","PERCENT TOOLS"),("settings-title","PERCENT OF"),
                ("percent-review-formula","PENDING EXPRESSION KEPT"),("settings-title","PERCENT OF"),
                ("decimal-calc-first","9"),("settings-title","PERCENT SUMMARY"),("percent-summary-base","200"),("percent-summary-input","15"),
                *[(field,value) for slot,val in enumerate(("30","7.5","-92.5","230","170"))
                   for field,value in ((f"percent-summary-value-{slot}",val),(f"percent-summary-accuracy-{slot}","EXACT"))],
                ("percent-summary-input","15"),("percent-review-base","200"),("percent-review-input","15"),
                ("percent-review-result","30"),("percent-review-accuracy","EXACT RESULT"),
                ("percent-review-formula","BASE X RATE / 100"),("settings-title","PERCENT SUBTRACT"),
                ("percent-review-result","170"),("decimal-calc-value","170"),("decimal-calc-status","PERCENT EXACT"),
                ("settings-title","VALUE RECOVERY"),("transform-recovery-current","170"),
                ("transform-recovery-next-label","UNDO TO"),("transform-recovery-next","15"),
                ("transform-recovery-note","MEMORY AND HISTORY KEPT"),("transform-recovery-current","15"),
                ("transform-recovery-next-label","REDO TO"),("transform-recovery-next","170"),
                ("transform-recovery-current","170"),("transform-recovery-next-label","UNDO TO"),
                ("decimal-calc-value","170"),
            ]
            self.assertTrue(any(actual[i:i+len(percent)]==percent for i in range(len(actual))))
            removal=[("settings-title","REMOVE DEC ITEM"),("decimal-history-result","2.333"),
                     ("decimal-history-accuracy","TRUNCATED 3 PLACES"),("decimal-history-title","DECIMAL ITEM"),
                     ("calculator-history-row-1","2 RESULT 0.3"),("settings-title","REMOVED DEC ITEM"),
                     ("decimal-history-result","2.333"),("decimal-history-accuracy","TRUNCATED 3 PLACES"),
                     ("calculator-history-row-1","2 TRUNC 2.333"),("decimal-calc-first","9"),("decimal-calc-value","1")]
            self.assertTrue(any(actual[i:i+len(removal)]==removal for i in range(len(actual))))
            self.assertIn(("decimal-history-recover-label","RECOVER"),actual)
            self.assertIn(("decimal-history-remove-label","REMOVE"),actual)
            decimal_summary=[("settings-title","DECIMAL SUMMARY"),("decimal-summary-count","3"),
                ("decimal-summary-min","0.3"),("decimal-summary-max","2.333"),("decimal-summary-total","4.966"),
                ("decimal-summary-truncated","2"),("decimal-summary-policy","RECORDED VALUES ONLY"),
                ("settings-title","DEC EXACT STATS"),
                *[(f"decimal-stats-{i}",value) for i,value in enumerate(("1.655","1","3","2.333","0","1"))],
                ("decimal-stats-policy","REM IN .001 UNITS"),("decimal-calc-first","9"),("decimal-calc-value","1")]
            self.assertTrue(any(actual[i:i+len(decimal_summary)]==decimal_summary for i in range(len(actual))))
            record_memory=[("settings-title","DEC RECORD MEMORY"),("decimal-record-memory-register","200"),
                ("decimal-record-memory-record","2.333"),("decimal-record-memory-accuracy","TRUNCATED RECORD"),
                ("decimal-record-memory-note","CURRENT ENTRY KEPT"),("decimal-record-memory-next","2.333"),
                ("decimal-record-memory-register","2.333"),("decimal-record-memory-register","4.666"),
                ("decimal-record-memory-register","2.333"),("decimal-record-memory-next-label","UNDO TO"),
                ("decimal-record-memory-next","4.666"),("decimal-record-memory-register","4.666"),
                ("decimal-record-memory-register","2.333"),("decimal-memory-register","4.666"),
                ("decimal-calc-first","9"),("decimal-calc-value","1")]
            self.assertTrue(any(actual[i:i+len(record_memory)]==record_memory for i in range(len(actual))))
            self.assertTrue(any(actual[i:i+2]==[("decimal-calc-first","9"),("decimal-calc-value","1")] for i in range(len(actual))))



            self.assertEqual([check[1] for check in new_checks if check[0]=="converter-byte-order"],
                ["BYTE ORDER VIEW","BIG ENDIAN","80 00 00 01","LITTLE ENDIAN","01 00 00 80","NO MEMORY READ","80 00 00 01","16 BIT WORD HALVES","HIGH WORD","LOW WORD","SIGNED WORD HALVES","80 00 00 01","SWAP PREVIEW ONLY","80 00 00 01","80 00 00 01"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="converter-word-half-value"],["32768","8000","1","1","-32768","8000","1","1","16777344","1000080","98304","18000"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="converter-bit-position"],
                ["BIT POSITION","0","BIT VALUE","1","MASK HEX","1","1","0","2","1","31","1","80000000","SET BIT HEX","80000001","CLEAR BIT HEX","1","FLIP BIT HEX","1","80000001","31","0","1","1"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="converter-bit-edit"],
                ["EDIT LOCAL BIT","BIT POSITION 31","80000001",
                 "REVIEW BIT EDIT","CLEAR BIT","BIT 31 CURRENT HEX","80000001","PROPOSED HEX","1",
                 "80000001","80000001","1","UNDO BIT EDIT","80000001","80000001",
                 "REDO BIT EDIT","1","1","80000001",
                 "REVIEW EXTRACT","80000001","1","1","UNDO EXTRACT","80000001","80000001",
                 "REDO EXTRACT","1","1","80000001"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="converter-bit-range-title"],
                ["BIT RANGE REVIEW","LOW 31 HIGH 31 WIDTH 01","LOW 00 HIGH 31 WIDTH 32","LOW 00 HIGH 30 WIDTH 31",
                 "LOW 00 HIGH 30 WIDTH 31"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="converter-bit-range-value"],
                ["80000000","1","-1","FFFFFFFF","2147483649","-2147483647","7FFFFFFF","1","1","7FFFFFFF","7FFFFFFF"])


            self.assertEqual([check[1] for check in new_checks if check[0]=="converter-math-heading"],["REVIEW ADD","REVIEW ADD","REVIEW SUB","REVIEW SUB"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="converter-math-value"],
                             ["3661","65","3726","4294967295","1","NONE","4294967295","1","4294967294","0","1","NONE"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="converter-math-status"],["READY TO APPLY","TOTAL OUT OF RANGE","READY TO APPLY","NEGATIVE RESULT"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="converter-math-operand-total"],["1"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="converter-math-policy"],["NO CLOCK READ"]*4)
            self.assertIn(("converter-status","UNDO TO 3661",(0,0),{}),new_checks)
            self.assertIn(("converter-duration-total","0",(0,0),{}),new_checks)
            self.assertIn(("converter-status","UNDO TO 4294967295",(0,0),{}),new_checks)
            self.assertIn(("converter-status", "UNDO TO 4095", (0, 0), {}), new_checks)
            self.assertIn(("converter-status", "REDO TO 4815", (0, 0), {}), new_checks)
            redo_duration=[("converter-input","4095"),("converter-output","1H 8M 15S"),("converter-status","REDO TO 4815"),
                           ("converter-input","4815"),("converter-output","1H 20M 15S"),("converter-status","UNDO TO 4095"),
                           ("converter-input","4095")]
            self.assertTrue(any(actual[i:i+len(redo_duration)]==redo_duration for i in range(len(actual))))
            self.assertIn(("converter-transfer-status","VALUE TOO LARGE",(0,0),{}),new_checks)
            self.assertIn(("converter-transfer-status","TRANSFER READY",(0,0),{}),new_checks)
            self.assertIn(("calculator-status","CONVERSION LOADED",(0,0),{}),new_checks)
            self.assertIn(("converter-compose-total","4815",(0,0),{}),new_checks)
            self.assertIn(("converter-output","1H 20M 15S",(0,0),{}),new_checks)
            self.assertEqual([check[1] for check in new_checks if check[0]=="converter-input" and check[1]=="377"],["377"]*3)
            self.assertIn(("converter-output","2047",(0,0),{}),new_checks)
            self.assertIn(("converter-input-name","OCT INPUT",(0,0),{}),new_checks)
            self.assertEqual([check[1] for check in new_checks if check[0] == "calculator-first-label"], ["REPEAT","REPEAT","FIRST"])
            self.assertIn(("calculator-status","REPEAT RESULT",(0,0),{}),new_checks)
            self.assertIn(("calculator-memory-sub-label", "SUB FROM MEM", (0, 0), {}), new_checks)
            self.assertIn(("calculator-memory-undo-label","ADD TO",(0,0),{}),new_checks)
            self.assertIn(("calculator-memory-undo-value","9",(0,0),{}),new_checks)
            history_store=[("settings-title","MEMORY HISTORY"),("settings-title","STORE RESULT?"),
                           ("calculator-memory-register","EMPTY"),("calculator-memory-current","42"),
                           ("settings-title","MEMORY HISTORY"),("calculator-memory-register","42"),
                           ("calculator-memory-current","2"),("calculator-memory-register","EMPTY")]
            self.assertTrue(any(actual[i:i+len(history_store)]==history_store for i in range(len(actual))))
            history_math=[("calculator-memory-register","2"),("calculator-memory-undo-label","ADD TO"),
                          ("calculator-memory-undo-value","44"),("calculator-memory-register","44"),
                          ("calculator-memory-register","2")]
            self.assertTrue(any(actual[i:i+len(history_math)]==history_math for i in range(len(actual))))

            # Memory Undo adds three exact restored fields and two post-undo checks.
            self.assertIn(("calculator-memory-status", "MEMORY RESTORED", (0, 0), {}), new_checks)
            redo=[("calculator-memory-register","9"),("calculator-memory-undo-label","REDO TO"),
                  ("calculator-memory-undo-value","EMPTY"),("calculator-memory-register","EMPTY"),
                  ("calculator-memory-current","9"),("calculator-memory-status","MEMORY REDONE"),
                  ("calculator-memory-register","9")]
            self.assertTrue(any(actual[i:i+len(redo)]==redo for i in range(len(actual))))

            # Duration inspection adds six values twice and two restored fields.
            self.assertEqual([check[1] for check in new_checks if check[0] == "converter-duration-days"], ["49710"] * 2)
            self.assertEqual([check[1] for check in new_checks if check[0] == "converter-duration-seconds"], ["15"] * 2)
            self.assertEqual([check[1] for check in new_checks if check[0] == "converter-review-signed"], ["-4","-4","-2147483647","-2147483647","-2147483647"])
            self.assertEqual([check[1] for check in new_checks if check[0] == "converter-review-ones"], ["30","30","2","2","2"])
            self.assertEqual([check[1] for check in new_checks if check[0] == "converter-review-zeros"], ["2","2","30","30","30"])
            self.assertEqual([check[1] for check in new_checks if check[0] == "converter-radix-value-2"], ["377","377","377","377","37777777777"])

            self.assertIn(("converter-binary-hi", "1000000000000000", (0, 0), {}), new_checks)
            self.assertEqual([check[1] for check in new_checks if check[0] == "capacity-all-label-0"], ["KB"] * 3)
            self.assertIn(("capacity-all-title", "SI UNITS", (0, 0), {}), new_checks)
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-plan-unit"], ["TIB","GIB","GB","GB"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-plan-count"], ["2","1025","1100"])
            payload=1099511627899
            block_sizes=(512,4096,8192,65536)
            block_counts=[(payload+size-1)//size for size in block_sizes]
            block_pads=[count*size-payload for count,size in zip(block_counts,block_sizes)]
            block_totals=[count*size for count,size in zip(block_counts,block_sizes)]
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-block-plan-title"],["BLOCK PLAN"]*4)
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-block-title"],["BLOCK COMPARE"]*3+["BLOCK FIT","BLOCK LIMIT","BLOCK COMPARE","BLOCK FIT","BLOCK LIMIT"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-block-input"],[str(payload)]*5+["2000000000"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-block-scale"],
                             [str(size) for size in block_sizes]+["65536","65536","65536","65536","1048576","1048576","1048576","65536","65536"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-block-count"],list(map(str,block_counts))+[str((payload+1048575)//1048576)])
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-block-padding"],list(map(str,block_pads))+[str(((payload+1048575)//1048576)*1048576-payload)])
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-block-total"],
                             [f"TOT {value}" for value in block_totals]+[f"TOT {block_totals[-1]}",f"TOT {((payload+1048575)//1048576)*1048576}"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-block-compare-mode"],
                             ["NEEDED BLOCKS","PADDING BYTES","TOTAL BYTES"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-block-compare-size"],list(map(str,block_sizes))*3)
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-block-compare-value"],
                             list(map(str,block_counts+block_pads+block_totals))+[str(block_counts[0])])
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-custom-value"],["65536","104857","104857","1048576","0"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-custom-status"],["UNCHANGED","DEL OR CLR","READY","ZERO INVALID"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-block-fit-fields"],
                ["REVERSE LIMIT","NOT AVAILABLE","FORWARD PADDED",str(block_totals[-1]),"CHECK COUNT INPUT","NO DEVICE READ","CHECK COUNT INPUT",
                 "REVERSE LIMIT","2000000000","FORWARD PADDED",str(block_totals[-1]),"PADDED SHORTFALL",
                 str(block_totals[-1]-2000000000),str(block_totals[-1]-2000000000),"PADDED SHORTFALL"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-block-limit-fields"],
                ["REQUIRED BLOCKS",str(block_counts[-1]),"LIMIT WHOLE BLOCKS","NOT AVAILABLE","LIMIT REM BYTES","NOT AVAILABLE","NOT AVAILABLE",
                 "REQUIRED BLOCKS",str(block_counts[-1]),"LIMIT WHOLE BLOCKS",str(2000000000//65536),"LIMIT REM BYTES",str(2000000000%65536),str(2000000000%65536)])
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-block-gap-title"],["COMPARE FIT"]*2)
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-block-gap-heading"],["PRESET BLOCK BYTES"]*2)
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-block-gap-mode"],["SPARE / - SHORT BYTES"]*2)
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-block-gap-size"],list(map(str,block_sizes))*2)
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-block-gap-value"],
                ["CHECK COUNT INPUT"]*4+[f"{2000000000-total:d}" for total in block_totals]+[f"{2000000000-block_totals[-1]:d}"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-fit-status"],["CHECK COUNT INPUT","CHECK COUNT INPUT","SHORTFALL B","SHORTFALL B","SHORTFALL B"])
            self.assertEqual([check[1] for check in new_checks if check[0]=="capacity-fit-limit"],["NOT AVAILABLE","2000000000","2000000000"])
            usage=[("capacity-unit-counts",v) for v in ["USED FLOOR PERCENT","OVER CAPACITY","SHORTFALL B",str(1099511627899-2000000000),"COVERAGE FLOOR PERCENT","0"]]
            self.assertTrue(any(actual[i:i+len(usage)]==usage for i in range(len(actual))))
            self.assertIn(("capacity-mode", "GB COUNT", (0, 0), {}), new_checks)
            self.assertIn(("capacity-remainder", "99511627899", (0, 0), {}), new_checks)
            self.assertEqual([check[1] for check in new_checks if check[0] == "capacity-forward-family"], ["TO IEC", "TO SI"])
            self.assertIn(("capacity-whole", "2000000000", (0, 0), {}), new_checks)
            for value in ("18446744073709550592", "18014398509481983000"):
                self.assertIn(("capacity-whole", value, (0, 0), {}), new_checks)
            self.assertEqual(sum(check[0] == 'utility-icon' for check in new_checks), 6)
            self.assertGreater(len(new.shots), 40)
            if size == (1280, 800):
                # Compare to the original center-only round trips, even
                # excluding the old additional far park for the hub shot.
                self.assertLess(new.moves, old.moves * 0.65)
            print(f"utility route {size[0]}x{size[1]}: {old.moves} -> {baseline.moves} -> {new.moves} "
                  f"acknowledged motion packets, {len(new.actions)} unchanged actions, "
                  f"{len(new_checks)} unchanged pixel checks")
        for size in ((639, 480), (640, 479)):
            with self.assertRaises(AssertionError):
                harness.utility_pointer_park(size)

    def test_command_search_journey_parks_clear_without_changing_actions_or_assertions(self):
        # Host routing only: the same physical sequence, frame-ack fences,
        # exact oracle arguments and screenshot names run at both sizes.
        frame = b"\n".join((harness.FRAME_PRESENTED, self.frame_cost(), harness.FRAME_PUBLISHED)) + b"\n"
        class Session:
            def __init__(self, size):
                self.image = (*size, bytes(size[0]*size[1]*3))
                self.position = [size[0]//2,size[1]//2]
                self.buttons = 0
                self.output = bytearray()
                self.moves = 0
                self.actions = []
                self.shots = []
            def hmp(self, command):
                fields = command.split()
                if fields[0] == "mouse_move":
                    dx,dy = map(int,fields[1:])
                    if abs(dx)>100 or abs(dy)>100:
                        raise AssertionError("unsafe packet")
                    self.position[0]+=dx;self.position[1]+=dy;self.moves+=1
                elif fields[0] == "mouse_button":
                    self.buttons=int(fields[1]);self.actions.append(("button",*self.position,self.buttons))
                else:
                    raise AssertionError("unexpected physical command")
                x,y=self.position
                self.output.extend(frame + (f"IndianOS user: desktop physical pointer x=0x{x:08x} "
                                            f"y=0x{y:08x} buttons=0x{self.buttons:08x}\n").encode())
            def until(self, marker, timeout, since=0):
                if marker.encode() not in self.output[since:]:
                    raise AssertionError("missing fresh acknowledgment")
            def drain_serial(self, timeout):
                pass
            def shot(self,path):
                if self.buttons:
                    raise AssertionError("button down at screenshot")
                self.shots.append(path.name)
                return self.image

        for size in ((640,480),(1280,800)):
            center=(size[0]//2,size[1]//2)
            park=harness.command_search_pointer_park(size)
            def run(point, optimized):
                session=Session(size)
                checks=[]
                def key(sess, key, marker=harness.ACK):
                    session.actions.append(("key",key,marker))
                    return len(sess.output)
                def cursor(sess, key, marker):
                    session.actions.append(("cursor",key,marker))
                def digit(sess, value):
                    session.actions.append(("digit",value))
                def verify(image, field, expected, offset=(0,0), **kwargs):
                    left,top,span=harness.text_field_bounds(image,field)
                    left+=offset[0];top+=offset[1]
                    if optimized and (size[0]>=1000 or session.position==[size[0]-8,size[1]//2]):
                        x,y=session.position
                        self.assertTrue(x+10<left or x-10>=left+span or y+10<top or y-10>=top+14,
                                        (size, field, expected, (x,y), (left,top,span)))
                    checks.append(("text",field,expected,offset,kwargs))
                def caret(image, *, command, position):
                    checks.append(("caret",command,position))
                def focus(image,x,y):
                    checks.append(("focus",x,y));return True
                with patch.object(harness,"acknowledged_key",side_effect=key), \
                     patch.object(harness,"query_cursor_key",side_effect=cursor), \
                     patch.object(harness,"query_digit_key",side_effect=digit), \
                     patch.object(harness,"utility_keys",side_effect=lambda session,*keys:session.actions.extend(("utility",k) for k in keys)), \
                     patch.object(harness,"verify_text_pixels",side_effect=verify), \
                     patch.object(harness,"verify_query_caret",side_effect=caret), \
                     patch.object(harness,"verify_hindi_files",side_effect=lambda image:checks.append(("hindi-files",))), \
                     patch.object(harness,"verify_hindi_apps_files",side_effect=lambda image:checks.append(("hindi-apps",))), \
                     patch.object(harness,"verify_hindi_search_rows",side_effect=lambda image,names:checks.append(("hindi-search",names))), \
                     patch.object(harness,"verify_hindi_command_rows",side_effect=lambda image,names:checks.append(("hindi-command",names))), \
                     patch.object(harness,"verify_hindi_review",side_effect=lambda image,name:checks.append(("hindi-review",name))), \
                     patch.object(harness,"verify_hindi_title",side_effect=lambda image,app,enabled:checks.append(("hindi-title",app,enabled))), \
                     patch.object(harness,"verify_hindi_switcher",side_effect=lambda image,enabled:checks.append(("hindi-switcher",enabled))), \
                     patch.object(harness,"launcher_has_focus",side_effect=focus):
                    harness.exercise_app_command_palette_search(session,Path("mock"),size,park=point)
                self.assertEqual(tuple(session.position),center)
                self.assertEqual(session.buttons,0)
                return session,checks
            old,old_checks=run(center,False)
            new,new_checks=run(park,True)
            self.assertEqual(new.actions,old.actions)
            self.assertEqual(new.shots,old.shots)
            self.assertEqual(new_checks,old_checks)
            # Exact overflow evidence must remain in the same physical
            # sequence with both the original and optimized pointer parks.
            overflow_checks=[
                ("text","search-files","QUERY TOO LONG",(0,-80),{}),
                ("text","search-files","BACKSPACE TO FIX",(0,-61),{}),
                ("text","palette-overflow-hint","BS FIX",(0,0),{}),
                ("text","settings-title","COMMAND PALETTE",(0,-35),{}),
                ("text","settings-title","COMMAND PALETTE",(0,-35),{}),
                ("text","palette-visibility-result","WINDOW VISIBILITY",(0,0),{}),
            ]
            start=new_checks.index(overflow_checks[0])
            self.assertEqual(new_checks[start:start+len(overflow_checks)],overflow_checks)
            self.assertEqual(len(new.actions),311)
            self.assertEqual(len(new_checks),167)
            unit_checks=[
                ("text","search-files","UNIT CONVERSIONS",(0,-85),{}),
                ("text","settings-title","UNIT CONVERTER",(0,0),{}),
                ("text","decimal-calc-title","DECIMAL CALC",(0,0),{}),
                ("text","decimal-calc-unit-entry","UNITS",(0,0),{}),
                ("text","settings-title","UNIT CONVERTER",(0,0),{}),
                ("text","unit-review-result","212",(0,0),{}),
                ("text","decimal-calc-title","DECIMAL CALC",(0,0),{}),
                ("text","decimal-calc-unit-entry","UNITS",(0,0),{}),
                ("text","decimal-calc-value","100",(0,0),{}),
            ]
            self.assertEqual(new_checks[-len(unit_checks):],unit_checks)
            bilingual_checks=[
                ("text","search-title","APP SEARCH",(0,0),{}),
                ("text","search-files","FILES",(0,0),{}),
                ("text","search-terminal","TERMINAL",(0,0),{}),
                ("text","search-notes","NOTES",(0,0),{}),
                ("hindi-search",("FILES","TERMINAL","NOTES")),
                ("text","app-search-count","1 APP ",(0,0),{}),
                ("text","search-files","NOTES",(0,0),{}),
                ("hindi-search",("NOTES",)),
                ("text","settings-title","COMMAND PALETTE",(0,-35),{}),
                ("text","hindi-command-english","OPEN NOTES",(0,0),{}),
                ("text","hindi-command-category","APP",(0,0),{}),
                ("hindi-command",("NOTES",)),
                ("text","settings-title","COMMAND REVIEW",(0,-35),{}),
                ("text","search-query","OPEN NOTES",(0,-81),{}),
                ("hindi-review","NOTES"),
                ("text","settings-title","COMMAND REVIEW",(0,-35),{}),
                ("text","settings-title","REVIEW RESULTS",(0,-35),{}),
                ("hindi-command",("NOTES",)),
                ("text","search-title","APP SEARCH",(0,0),{}),
                ("text","search-files","NOTES",(0,0),{}),
                ("hindi-search",("NOTES",)),
                ("text","launcher-title","APPS",(0,0),{}),
            ]
            start=new_checks.index(bilingual_checks[0], new_checks.index(("hindi-apps",)))
            self.assertEqual(new_checks[start:start+len(bilingual_checks)],bilingual_checks)
            expected_keys=[("key",key,"desktop Apps search query acknowledged")
                           for key in (*"visibility", *("spc",)*6,"x")]
            first=new.actions.index(expected_keys[0],new.actions.index(("digit","9")))
            self.assertEqual(new.actions[first:first+len(expected_keys)],expected_keys)
            self.assertEqual(new.actions[first+len(expected_keys)],
                             ("key","ret","desktop Apps keyboard selection acknowledged"))
            if size==(1280,800):
                self.assertLess(new.moves,old.moves*0.75)
            else:
                self.assertEqual(new.moves,old.moves)
            print(f"command search route {size[0]}x{size[1]}: {old.moves} -> {new.moves} "
                  f"acknowledged motion packets, {len(new.actions)} unchanged actions, "
                  f"{len(new_checks)} unchanged oracle checks")

    def test_early_native_pilot_retains_distinct_read_only_captures_and_rejects_input_leak(self):
        for size in ((640,480),(1280,800)):
            image=(*size,b"")
            session=SimpleNamespace(output=bytearray(),shot=Mock(return_value=image))
            keys=[]
            def key(sess,k,marker):
                keys.append((k,marker))
                sess.output.extend(marker.encode()+b"\n")
            with patch.object(switcher_harness,"acknowledged_key",side_effect=key), \
                 patch.object(switcher_harness,"move_pointer"),patch.object(switcher_harness,"pointer_button"), \
                 patch.object(switcher_harness,"utility_keys") as utility, \
                 patch.object(switcher_harness,"verify_hindi_title") as title, \
                 patch.object(switcher_harness,"verify_hindi_switcher") as switcher, \
                 patch.object(switcher_harness,"verify_text_pixels") as text:
                receipt=switcher_harness.verify_native_pilot(session,Path("mock"),size,(10,60))
                captures=receipt["captures"]
                self.assertEqual(receipt["serial_range"],[0,len(session.output)])
                self.assertEqual(receipt["serial_sha256"],__import__("hashlib").sha256(session.output).hexdigest())
                self.assertEqual(captures,["pilot-language-settings.ppm","pilot-files-title.ppm","pilot-window-switcher.ppm",
                    "pilot-terminal-title.ppm","pilot-english-restored.ppm","pilot-calculator-clear-entry.ppm",
                    "pilot-calculator-clear-pointer.ppm","pilot-calculator-result.ppm","pilot-files-return.ppm"])
                self.assertEqual(len({c.args[0].name for c in session.shot.call_args_list}),len(captures))
                self.assertEqual([c.args[1] for c in title.call_args_list],["FILES","TERMINAL","FILES"])
                self.assertEqual([c.kwargs["enabled"] for c in title.call_args_list],[True,True,False])
                switcher.assert_called_once_with(image,enabled=True)
                self.assertIn(("calculator-value","15"),[c.args[1:] for c in text.call_args_list])
                self.assertEqual(utility.call_count,3)
                self.assertNotIn("q",[k for k,m in keys])
                # A real leak marker must remain a failure, never merely a
                # successful screenshot or an accepted synthetic receipt.
                def leak(sess,k,marker):sess.output.extend(harness.NAMED_COMMIT.encode())
                with patch.object(switcher_harness,"acknowledged_key",side_effect=leak):
                    with self.assertRaisesRegex(AssertionError,"forwarded app input"):
                        switcher_harness.verify_native_pilot(session,Path("mock"),size,(10,60))

    def test_native_utility_icon_oracle_rejects_wrong_silhouette_and_missing_padding(self):
        # Independent authored asset source, not the harness's expected masks.
        import importlib.util
        spec=importlib.util.spec_from_file_location("utility_icon_source",ROOT/"tools"/"generate_desktop_icons.py")
        module=importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        rows=module.rows
        for width, height in ((640,480),(1280,800)):
            for name, bottom in (("calculator",214),("converter",164),("data-size",114)):
                pattern=rows(ROOT/"desktop"/"icons"/(name+".svg"))
                for hub in (False,True):
                    x, top=(328,height-bottom+6) if hub else (268,height-222+8)
                    background=bytes((215,224,255))
                    ink=bytes((38,53,80))
                    pixels=bytearray(background*(width*height))
                    for dy,bits in enumerate(pattern):
                        for dx in range(12):
                            if bits&(1<<dx):
                                at=((top+dy)*width+x+dx)*3
                                pixels[at:at+3]=ink
                    harness.verify_utility_icon((width,height,bytes(pixels)), name, hub=hub)
                    # A different typed utility must fail, not just any visible glyph.
                    if not hub:
                        wrong="converter" if name=="calculator" else "calculator"
                        with self.assertRaises(AssertionError):
                            harness.verify_utility_icon((width,height,bytes(pixels)),wrong)
                    at=(top*width+x)*3
                    pixels[at:at+3]=ink # Clear padding is also evidence.
                    with self.assertRaises(AssertionError):
                        harness.verify_utility_icon((width,height,bytes(pixels)),name,hub=hub)

    def test_pointer_ack_requires_fresh_complete_target_state_after_presented_frame(self):
        frame = b"\n".join((harness.FRAME_PRESENTED, self.frame_cost(), harness.FRAME_PUBLISHED)) + b"\n"
        marker = b"IndianOS user: desktop physical pointer x=0x00000064 y=0x0000005a buttons=0x00000001"
        good = frame + marker + b"\n"
        harness.verify_pointer_ack(good, 0, 100, 90, 1)
        for bad in (good[:-1], marker + b"\n", good + marker + b"\n",
                    good.replace(marker, b"prefix " + marker),
                    good.replace(b"x=0x00000064", b"x=0x00000065"),
                    good.replace(b"y=0x0000005a", b"y=0x0000005b"),
                    good.replace(b"buttons=0x00000001", b"buttons=0x00000000"),
                    marker + b"\n" + frame):
            with self.assertRaises(AssertionError):
                harness.verify_pointer_ack(bad, 0, 100, 90, 1)
        for since in (1, len(frame), len(good), -1):
            with self.assertRaises(AssertionError):
                harness.verify_pointer_ack(good, since, 100, 90, 1)

    def test_pointer_ack_validates_inflight_previous_frame_but_requires_a_new_frame(self):
        # A real client refresh may start before host input and finish after
        # it. Retain its original ordered evidence, then require a second
        # exact presentation/metrics/publication for the pointer.
        frame = b"\r\n".join((harness.FRAME_PRESENTED, self.frame_cost(), harness.FRAME_PUBLISHED)) + b"\r\n"
        marker = b"IndianOS user: desktop physical pointer x=0x00000064 y=0x0000005a buttons=0x00000001\r\n"
        for boundary in (1, len(harness.FRAME_PRESENTED) + 2, len(frame) - 1, len(frame)):
            with self.subTest(boundary=boundary):
                harness.verify_pointer_ack(frame + frame + marker, boundary, 100, 90, 1)
                with self.assertRaises(AssertionError):
                    harness.verify_pointer_ack(frame + marker, boundary, 100, 90, 1)
        boundary = len(harness.FRAME_PRESENTED) + 2
        for bad in (
            frame.replace(self.frame_cost(), self.frame_cost(cycles=0)) + frame + marker,
            frame.replace(harness.FRAME_PUBLISHED + b"\r\n", b"") + frame + marker,
            frame + frame.replace(harness.FRAME_PRESENTED + b"\r\n", b"") + marker,
            frame + frame.replace(harness.FRAME_PUBLISHED + b"\r\n", b"") + marker,
            frame + frame + b"prefix " + marker,
        ):
            with self.subTest(trace=bad), self.assertRaises(AssertionError):
                harness.verify_pointer_ack(bad, boundary, 100, 90, 1)

    def test_physical_pointer_helpers_await_move_press_and_release_without_fixed_delays(self):
        frame = b"\n".join((harness.FRAME_PRESENTED, self.frame_cost(), harness.FRAME_PUBLISHED)) + b"\n"
        class Session:
            def __init__(self):
                self.output = bytearray(); self.position = [200, 200]; self.buttons = 0; self.commands = []
            def hmp(self, command):
                self.commands.append(command); fields = command.split()
                if fields[0] == "mouse_move":
                    self.position[0] += int(fields[1]); self.position[1] += int(fields[2])
                else:
                    self.buttons = int(fields[1])
                x, y = self.position
                self.output.extend(frame + (f"IndianOS user: desktop physical pointer x=0x{x:08x} "
                                           f"y=0x{y:08x} buttons=0x{self.buttons:08x}\n").encode())
                if self.buttons == 1:
                    self.output.extend(b"IndianOS user: desktop physical focus: Files\n")
            def until(self, marker, timeout, since=0):
                if marker.encode() not in self.output[since:]:
                    raise AssertionError("helper waited for a state that was never presented")
        session = Session()
        self.assertEqual(harness.physical_focus(session, (200, 200), (100, 90), "Files"), (100, 90))
        self.assertEqual(session.commands, ["mouse_move -100 -100", "mouse_move 0 -10", "mouse_button 1", "mouse_button 0"])
        self.assertEqual(session.buttons, 0)
        session.commands.clear()
        harness.move_pointer(session, (100, 90), (1180, 650))
        self.assertEqual(session.position, [1180, 650])
        self.assertEqual(len(session.commands), 11)
        for command in session.commands:
            _, x, y = command.split()
            self.assertLessEqual(abs(int(x)), 100)
            self.assertLessEqual(abs(int(y)), 100)

        # Guest observations during a drag retain the pressed button.
        # Release only after the exact held-coordinate acknowledgment.
        session.commands.clear()
        harness.pointer_button(session, (1180, 650), 1)
        harness.move_pointer(session, (1180, 650), (1100, 600), buttons=1)
        self.assertEqual(session.buttons, 1)
        harness.pointer_button(session, (1100, 600), 0)
        self.assertEqual(session.position, [1100, 600])
        self.assertEqual(session.commands, ["mouse_button 1", "mouse_move -80 -50", "mouse_button 0"])
        self.assertEqual(session.buttons, 0)

    def test_native_organizer_all_five_held_drag_paths_wait_for_pressed_state(self):
        source = ast.parse((ROOT / "tools/test_normal_desktop_qemu.py").read_text())
        organizer = next(node for node in source.body if isinstance(node, ast.FunctionDef)
                         and node.name == "exercise_window_organizer")
        held = []
        for call in ast.walk(organizer):
            if (isinstance(call, ast.Call) and isinstance(call.func, ast.Name)
                    and call.func.id == "move_pointer" and len(call.args) >= 3
                    and isinstance(call.args[1], ast.Name) and call.args[1].id == "start_drag"
                    and isinstance(call.args[2], ast.Name)
                    and call.args[2].id in ("end_drag", "near_edge", "axis_near")):
                held.append(call.args[2].id)
                pressed = next((kw.value for kw in call.keywords if kw.arg == "buttons"), None)
                self.assertIsInstance(pressed, ast.Constant, f"held drag at line {call.lineno}")
                self.assertEqual(pressed.value, 1)
        self.assertCountEqual(held, ["end_drag", "near_edge", "axis_near", "axis_near", "end_drag"])

    def test_compositor_source_storage_handles_verified_scalar_split_without_guessing(self):
        pointer = 0xffff800000400000
        class Debugger:
            def memory(self, address, count):
                self_outer.assertEqual(count, 8)
                return struct.pack("<Q", {0x1000: 40000, 0x2000: pointer}[address])
        self_outer = self
        split = "1000 8 b indianos_kernel_core::user_runtime::COMPOSITOR_ELF\n2000 8 b indianos_kernel_core::user_runtime::COMPOSITOR_ELF\n"
        self.assertEqual(harness.compositor_source_words(split), (0x1000, 0x2000))
        self.assertEqual(harness.compositor_source_extent(Debugger(), (0x1000, 0x2000), 40000), (pointer, 40000))
        self.assertEqual(harness.compositor_source_words("1000 10 b indianos_kernel_core::user_runtime::COMPOSITOR_ELF"), (0x1000, 0x1008))
        for bad in ["", split + split, split.replace("2000 8", "1000 8"), split.replace("1000 8", "1000 4")]:
            with self.assertRaises(AssertionError): harness.compositor_source_words(bad)
        with self.assertRaises(AssertionError): harness.compositor_source_extent(Debugger(), (0x1000, 0x2000), 30000)

    def test_debugger_large_receipts_use_bounded_reads_and_private_pixel_fixture_changes_color(self):
        class Debugger:
            def __init__(self): self.calls = []
            def memory(self, address, count):
                self.calls.append((address, count))
                if count > 64: raise AssertionError("unbounded debugger read")
                return bytes(count)
        debugger = Debugger()
        self.assertEqual(harness.bounded_debugger_read(debugger, 0x400000, 72), bytes(72))
        self.assertEqual(debugger.calls, [(0x400000, 64), (0x400040, 8)])
        self.assertEqual(harness.bounded_debugger_read(debugger, 0x400000, 128), bytes(128))
        for count in (0, 129, -1):
            with self.assertRaises(AssertionError): harness.bounded_debugger_read(debugger, 0x400000, count)
        for value in (1, 0x0c142b, 0xff000000, 0xffffffff):
            replacement = harness.private_stage_pixel(value)
            self.assertNotEqual(replacement, value); self.assertEqual(replacement & ~value, 0)
        for value in (0, -1, 1 << 32):
            with self.assertRaises(AssertionError): harness.private_stage_pixel(value)

    def test_full_frame_publication_requires_fresh_ordered_measured_native_work(self):
        good = b"\n".join((harness.FRAME_PRESENTED, self.frame_cost(), harness.FRAME_PUBLISHED)) + b"\n"
        self.assertEqual(harness.verify_frame_publication(good, geometry=(640, 480)),
                         [dict(cycles=1000, calls=500, pixels=640 * 480)])
        for marker in (harness.FRAME_PRESENTED, self.frame_cost(), harness.FRAME_PUBLISHED):
            for bad in (good.replace(marker + b"\n", b""), good + marker + b"\n",
                        good.replace(marker, b"prefix " + marker), good[:-1]):
                with self.subTest(trace=bad), self.assertRaises(AssertionError):
                    harness.verify_frame_publication(bad)
        for cost in (self.frame_cost(cycles=0), self.frame_cost(calls=0),
                     self.frame_cost(calls=999999), self.frame_cost(pixels=1),
                     self.frame_cost(pixels=1600 * 1600 + 1)):
            with self.assertRaises(AssertionError):
                harness.verify_frame_publication(good.replace(self.frame_cost(), cost))
        with self.assertRaises(AssertionError):
            harness.verify_frame_publication(good, geometry=(800, 600))
        for since in (1, len(harness.FRAME_PRESENTED) + 1, len(good), -1):
            with self.assertRaises(AssertionError):
                harness.verify_frame_publication(good, since)
        with self.assertRaises(AssertionError):
            harness.verify_frame_publication(b"\n".join((self.frame_cost(), harness.FRAME_PRESENTED,
                                                        harness.FRAME_PUBLISHED)) + b"\n")

    def test_pending_row_receipt_pins_real_geometry_token_epoch_and_sequence(self):
        packet = bytearray(128); packet[:4] = b"IFR1"
        struct.pack_into("<4HI5Q", packet, 4, 640, 480, 1, 640, 1, 7, 2, 0x410000, 2560, 3)
        self.assertEqual(harness.pending_frame_record(bytes(packet), (640, 480)), (1, 7, 2, 3))
        for offset in (0, 4, 6, 10, 12, 40, 56, 64, 127):
            bad = packet.copy(); bad[offset] ^= 0xff
            with self.subTest(offset=offset), self.assertRaises(AssertionError):
                harness.pending_frame_record(bytes(bad), (640, 480))
        for offset in (16, 24, 32, 48):
            bad = packet.copy(); bad[offset:offset + 8] = bytes(8)
            with self.assertRaises(AssertionError):
                harness.pending_frame_record(bytes(bad), (640, 480))
        with self.assertRaises(AssertionError):
            harness.pending_frame_record(bytes(packet[:-1]), (640, 480))

    def test_recovery_receipts_require_same_live_clients_and_one_fresh_pid4(self):
        clients = struct.pack("<9Q", 1, 0x1000, 7, 2, 0x2000, 8, 3, 0x3000, 0)
        roles = struct.pack("<4Q", 1, 2, 3, 4)
        fresh = struct.pack("<4Q", 1, 2, 3, 5)
        harness.verify_preserved_clients(clients, clients, roles, fresh)
        for index in range(9):
            words = list(struct.unpack("<9Q", clients)); words[index] += 1
            with self.subTest(word=index), self.assertRaises(AssertionError):
                harness.verify_preserved_clients(clients, struct.pack("<9Q", *words), roles, fresh)
        for other in (roles, struct.pack("<4Q", 1, 9, 3, 5), bytes(32), fresh[:-1]):
            with self.assertRaises(AssertionError):
                harness.verify_preserved_clients(clients, clients, roles, other)
        with self.assertRaises(AssertionError):
            harness.client_incarnation_records(clients[:-1])

    def test_replacement_patch_changes_only_bounded_future_image_bytes(self):
        elf = b"\x7fELF" + bytes(124)
        self.assertEqual(harness.replacement_patch(elf, bytes(128), "load"), (0, b"\x00"))
        changed = elf[:80] + b"\x0f\x0b" + elf[82:]
        self.assertEqual(harness.replacement_patch(elf, changed, "repeat"), (80, b"\x0f\x0b"))
        for replacement in (elf, bytes(127), b"changed" + bytes(121)):
            with self.assertRaises(AssertionError):
                harness.replacement_patch(elf, replacement, "repeat")
        with self.assertRaises(AssertionError):
            harness.replacement_patch(elf, changed, "unknown")

    def test_live_replacement_failures_require_bounded_actual_failure_and_readonly_fallback(self):
        for failure in ("load", "unready", "repeat"):
            old = harness.READY.encode() + b"\n"
            records = [b"IndianOS: fault vector=0x000000000000000e",
                       b"IndianOS: fault CR2=0x0000000060000000",
                       b"IndianOS: PID 4 FAULTED", b"IndianOS: PID 4 REAPED"]
            records += ([b"IndianOS: G4 compositor-only replacement failed; full-session recovery required"]
                        if failure == "load" else [harness.COMPOSITOR_PREPARED])
            if failure == "unready": records += [b"IndianOS normal desktop: compositor readiness budget exhausted"]
            if failure == "repeat": records += [b"IndianOS: PID 4 FAULTED", b"IndianOS: PID 4 REAPED"]
            records += [b"IndianOS recovery: read-only serial console ready"]
            trace = old + b"\n".join(records) + b"\n"
            harness.verify_replacement_failure(trace, len(old), failure)
            for bad in (trace[:-1], trace.replace(records[-1], b"prefix " + records[-1]),
                        trace + harness.READY.encode(), trace + harness.COMPOSITOR_REPLACED,
                        trace.replace(b"fault CR2=0x0000000060000000", b"wrong fault"),
                        trace.replace(records[-1], b"no recovery"),
                        trace + b"IndianOS: PID 2 FAULTED\n", trace + harness.COMPOSITOR_PREPARED):
                with self.subTest(failure=failure), self.assertRaises(AssertionError):
                    harness.verify_replacement_failure(bad, len(old), failure)

    def test_recovered_original_clients_must_complete_durable_shutdown(self):
        healthy, shutdown = self.trace()
        replacement, since = self.transient_trace()
        restored = replacement[since:]
        trace = healthy[:shutdown] + restored + healthy[shutdown:]
        final_shutdown = shutdown + len(restored)
        harness.verify_recovered_shutdown(trace, shutdown, final_shutdown)
        for bad in (trace.replace(b"desktop selected volume synchronized", b"missing barrier"),
                    trace.replace(b"IndianOS: PID 2 EXITED", b"missing exit"),
                    trace.replace(b"IndianOS: PID 3 REAPED", b"missing reap"),
                    trace.replace(harness.STOPPED.encode(), b"not stopped")):
            with self.assertRaises(AssertionError):
                harness.verify_recovered_shutdown(bad, shutdown, final_shutdown)
        with self.assertRaises(AssertionError):
            harness.verify_recovered_shutdown(trace, shutdown, shutdown)

    def test_startup_wall_measurement_is_separate_from_guest_frame_cycles(self):
        frame = b"\n".join((harness.FRAME_PRESENTED, self.frame_cost(), harness.FRAME_PUBLISHED)) + b"\n"
        session = SimpleNamespace(output=frame, boot_started=12.5, ready_observed=15.75)
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "cost.json"
            harness.retain_frame_cost(session, path, (640, 480))
            result = __import__("json").loads(path.read_text())
            self.assertEqual(result["startup_seconds"], 3.25)
            self.assertEqual(result["frames"][0]["cycles"], 1000)
            session.ready_observed = 12.5
            with self.assertRaises(AssertionError):
                harness.retain_frame_cost(session, path, (640, 480))

    def test_startup_cost_replays_exact_preinput_serial_and_geometry(self):
        frame = self.pixel_startup() + harness.READY.encode() + b"\n"
        session = SimpleNamespace(output=frame, boot_started=1.0, ready_observed=4.5)
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "cost.json"
            harness.retain_frame_cost(session, path, (640, 480))
            cost = json.loads(path.read_text())
        suffix = harness.PHYSICAL.encode() + b"\n"
        harness.verify_retained_startup_cost(cost, frame + suffix, (640, 480))
        for patch in ({"schema": 1}, {"serial_bytes": True}, {"serial_bytes": len(frame) + 100},
                      {"serial_sha256": "0" * 64}, {"startup_seconds": float("nan")},
                      {"startup_seconds": float("inf")}, {"startup_seconds": True},
                      {"startup_seconds": 0}, {"viewport": [1280, 800]},
                      {"frames": [{"cycles": 999, "calls": 500, "pixels": 307200}]},
                      {"frames": []}):
            with self.subTest(patch=patch), self.assertRaises(AssertionError):
                harness.verify_retained_startup_cost({**cost, **patch}, frame + suffix, (640, 480))
        with self.assertRaises(AssertionError):
            harness.verify_retained_startup_cost(cost, frame, (1280, 800))
        with self.assertRaises(AssertionError):
            harness.verify_retained_startup_cost(cost, frame.replace(b"00000000000003e8", b"00000000000003e9"), (640, 480))
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "cost.json"
            session.output = frame + suffix
            harness.retain_frame_cost(session, path, (640, 480))
            with self.assertRaisesRegex(AssertionError, "before physical input"):
                harness.verify_retained_startup_cost(json.loads(path.read_text()),
                                                     session.output, (640, 480))

    def test_debugger_inspects_only_file_backed_executable_bytes(self):
        elf = bytearray(4098)
        elf[:7] = b"\x7fELF\x02\x01\x01"
        struct.pack_into("<Q", elf, 32, 64)
        struct.pack_into("<HH", elf, 54, 56, 1)
        struct.pack_into("<IIQQQQQQ", elf, 64, 1, 5, 4096, 0x400000, 0x400000, 2, 2, 4096)
        elf[-2:] = b"\x90\xc3"
        self.assertEqual(harness.executable_bytes(elf, 0x400000, 2), b"\x90\xc3")
        for source, address, count in ((elf, 0x400001, 2), (elf, 0x400000, 0),
                                       (elf[:100], 0x400000, 1), (b"bad", 0, 1)):
            with self.assertRaises(AssertionError):
                harness.executable_bytes(source, address, count)
        struct.pack_into("<I", elf, 68, 4)
        with self.assertRaises(AssertionError):
            harness.executable_bytes(elf, 0x400000, 1)

    def test_debugger_protocol_rejects_wrong_checksums_disconnects_and_oversized_packets(self):
        class Wire:
            def __init__(self, data):
                self.data = data
                self.sent = []
            def recv(self, count):
                result, self.data = self.data[:count], self.data[count:]
                return result
            def sendall(self, data):
                self.sent.append(data)
        debugger = harness.GuestDebugger.__new__(harness.GuestDebugger)
        debugger.sock = Wire(b"+$OK#9a")
        self.assertEqual(debugger.command("?"), "OK")
        self.assertEqual(debugger.sock.sent, [b"$?#3f", b"+"])
        for invalid in (b"-$OK#9a", b"+$OK#00", b"", b"$" + b"x" * 16385):
            debugger.sock = Wire(invalid)
            with self.subTest(packet=invalid[:32]), self.assertRaises(AssertionError):
                debugger.response()

    def test_service_restart_requires_two_ordered_faults_and_exactly_one_retry(self):
        fault = (b"IndianOS: PID 4 FAULTED\nIndianOS: PID 4 REAPED\n"
                 b"IndianOS normal desktop: retired session verified restart-safe\n")
        restart = b"IndianOS normal desktop: restarting retired service session\n"
        exhausted = b"IndianOS normal desktop: restart budget exhausted\n"
        recovery = b"IndianOS recovery: reason=desktop-session-failed\n"
        trace = fault + restart + fault + exhausted + recovery
        harness.verify_bounded_restart(trace)
        for bad in (fault + recovery, trace + fault, trace + restart,
                    restart + fault + fault + exhausted + recovery,
                    trace.replace(exhausted, b""), trace + harness.READY.encode(),
                    trace + b"FATAL", trace.replace(b"PID 4 REAPED", b"PID 3 REAPED", 1)):
            with self.subTest(trace=bad), self.assertRaises(AssertionError):
                harness.verify_bounded_restart(bad)

    def test_fault_fixture_changes_only_executable_entry_bytes(self):
        elf = bytearray(4098)
        elf[:7] = b"\x7fELF\x02\x01\x01"
        struct.pack_into("<HHIQQ", elf, 16, 2, 62, 1, 0x400000, 64)
        struct.pack_into("<HHH", elf, 52, 64, 56, 1)
        struct.pack_into("<IIQQQQQQ", elf, 64, 1, 5, 4096, 0x400000, 0x400000, 2, 2, 4096)
        elf[4096:] = b"\x90\xc3"
        name = b"/bin/compositor"
        entry = struct.pack("<HHI", len(name), 0, len(elf)) + name + elf
        archive = b"INDRAM01" + struct.pack("<II", 1, 16 + len(entry)) + entry
        changed = harness.faulting_service(archive, name)
        self.assertEqual(changed[:-2], elf[:-2])
        self.assertEqual(changed[-2:], b"\x0f\x0b")
        self.assertEqual(len(changed), len(elf))
        with self.assertRaisesRegex(AssertionError, "missing"):
            harness.faulting_service(archive, b"/bin/absent")
        bad = archive.replace(b"\x7fELF", b"FAIL", 1)
        with self.assertRaisesRegex(AssertionError, "not a native ELF"):
            harness.faulting_service(bad, name)

    def test_named_listing_requires_fresh_complete_exact_records(self):
        line = b"IndianOS user: R055 Terminal directory: f:readme f:a d:docs\r\n"
        harness.verify_listing(line, 0, {"f:readme", "f:a", "d:docs"})
        for output, since in ((line, len(line)), (line.rstrip(b"\r\n"), 0),
                              (line.replace(b"f:a", b"f:b"), 0),
                              (line.replace(b"d:docs", b"f:a"), 0)):
            with self.assertRaises(AssertionError):
                harness.verify_listing(output, since, {"f:readme", "f:a", "d:docs"})

    def test_positioned_offsets_use_only_fixed_physical_digit_tokens(self):
        class Session:
            output = bytearray()
            tokens = []
            def hmp(self, command):
                self.tokens.append(command)
            def until(self, marker, timeout, since):
                self.output.extend(marker.encode() + b"\n")
        session = Session()
        harness.type_named_command(session, "0123456789=")
        self.assertEqual(session.tokens, [f"sendkey {digit} 80" for digit in "0123456789"] +
                         ["sendkey equal 80"])

    def test_named_input_rejects_unsafe_tokens_before_any_injection(self):
        class Session:
            def hmp(self, command):
                raise AssertionError("unsafe input reached HMP")
        for command in ("", "cat ../a", "put a=x;quit", "cat a\n", "cat A"):
            with self.assertRaisesRegex(AssertionError, "unsupported physical"):
                harness.type_named_command(Session(), command)

    def trace(self):
        lines = [f"IndianOS: PID {pid} {state}" for pid in (1, 2, 3, 4)
                 for state in ("READY", "DISPATCHED")]
        prefix = ("\n".join(lines + [harness.COMPOSITOR] +
                            [marker.decode("ascii") for marker in harness.TERMINAL_AUTHORITY] +
                            [harness.READY]) + "\n").encode()
        tail = (harness.DURABLE_SHUTDOWN + "\ndesktop selected volume synchronized\n" + harness.SHUTDOWN + "\n" +
                "\n".join(f"IndianOS: PID {pid} {state}" for pid in (1, 2, 3, 4)
                          for state in ("EXITED", "REAPED")) +
                "\n" + harness.STOPPED + "\n").encode()
        prefix = self.measured(prefix)
        return prefix + tail, len(prefix)

    def test_actual_four_process_execution_sync_and_reaping_are_required(self):
        trace, shutdown_at = self.trace()
        harness.verify_runtime(trace, shutdown_at)
        for pid in (1, 2, 3, 4):
            for state in ("READY", "DISPATCHED", "EXITED", "REAPED"):
                missing = trace.replace(f"IndianOS: PID {pid} {state}".encode(), b"absent")
                with self.subTest(pid=pid, state=state), self.assertRaises(AssertionError):
                    harness.verify_runtime(missing, shutdown_at)

    def test_healthy_lifecycle_rejects_replays_partial_records_and_premature_retirement(self):
        trace, shutdown_at = self.trace()
        harness.verify_runtime(trace.replace(harness.DURABLE_SHUTDOWN.encode(),
                                            b"q" + harness.DURABLE_SHUTDOWN.encode()), shutdown_at)
        for marker in (harness.COMPOSITOR, harness.LIFECYCLE_READY, harness.READY,
                       harness.DURABLE_SHUTDOWN, harness.STOPPED):
            for bad in (trace + marker.encode() + b"\n",
                        trace.replace(marker.encode(), b"containing " + marker.encode()),
                        trace.replace(marker.encode() + b"\n", marker.encode() + b" incomplete\n")):
                with self.subTest(marker=marker), self.assertRaises(AssertionError):
                    harness.verify_runtime(bad, shutdown_at)
        for marker in (b"IndianOS: PID 2 EXITED", b"IndianOS: PID 2 REAPED"):
            moved = marker + b"\n" + trace.replace(marker + b"\n", b"")
            with self.assertRaises(AssertionError):
                harness.verify_runtime(moved, shutdown_at + len(marker) + 1)
        for suffix in (b"IndianOS: PID 2 FAULTED\n",
                       b"IndianOS normal desktop: service exited before durable shutdown\n"):
            with self.assertRaises(AssertionError):
                harness.verify_runtime(trace + suffix, shutdown_at)

    def test_terminal_authority_controls_must_execute_before_fresh_readiness(self):
        trace, shutdown_at = self.trace()
        for marker in harness.TERMINAL_AUTHORITY:
            for bad in (trace.replace(marker, b"missing"),
                        trace.replace(marker, b"missing") + marker):
                with self.subTest(marker=marker), self.assertRaises(AssertionError):
                    harness.verify_runtime(bad, shutdown_at)

    def test_late_compositor_stale_sync_and_reordered_shutdown_are_rejected(self):
        trace, offset = self.trace()
        # Evidence received only after shutdown cannot establish startup.
        moved = trace.replace(harness.COMPOSITOR.encode(), b"") + harness.COMPOSITOR.encode()
        with self.assertRaises(AssertionError):
            harness.verify_runtime(moved, offset)
        for bad in (trace.replace(b"desktop selected volume synchronized", b"no barrier"),
                    trace.replace(harness.DURABLE_SHUTDOWN.encode(), b"not armed"),
                    trace.replace(b"desktop selected volume synchronized\n" + harness.SHUTDOWN.encode(),
                                  harness.SHUTDOWN.encode() + b"\ndesktop selected volume synchronized")):
            with self.assertRaises(AssertionError):
                harness.verify_runtime(bad, offset)
        # A valid older trace cannot authorize a later empty shutdown attempt.
        with self.assertRaises(AssertionError):
            harness.verify_runtime(trace, len(trace))

    def test_provisioning_console_and_fatal_routes_do_not_count_as_desktop(self):
        trace, offset = self.trace()
        for marker in (*harness.FORBIDDEN, b"FATAL",
                       b"restarting retired service session", b"restart budget exhausted"):
            with self.subTest(marker=marker), self.assertRaises(AssertionError):
                harness.verify_runtime(trace + marker, offset)

    def test_uart_cannot_masquerade_as_physical_input_or_visual_action(self):
        frame = (640, 480, bytes(640 * 480 * 3))
        harness.verify_uart_ignored(frame, frame, b"old physical marker", 19)
        for marker in harness.UART_ACTIONS:
            with self.assertRaises(AssertionError):
                harness.verify_uart_ignored(frame, frame, marker, 0)
        changed = bytearray(frame[2]); changed[0] = 1
        with self.assertRaises(AssertionError):
            harness.verify_uart_ignored(frame, (640, 480, bytes(changed)), b"", 0)

    def test_only_explicit_partition_bytes_may_change(self):
        original = bytes(harness.TOTAL * 512)
        changed = bytearray(original); changed[harness.START * 512] = 1
        harness.verify_guard(original, bytes(changed))
        for offset in (0, harness.START * 512 - 1,
                       (harness.START + harness.COUNT) * 512, len(original) - 1):
            bad = bytearray(original); bad[offset] = 1
            with self.subTest(offset=offset), self.assertRaises(AssertionError):
                harness.verify_guard(original, bytes(bad))
        with self.assertRaises(AssertionError):
            harness.verify_guard(original, original[:-1])

    def test_rotated_guid_fixture_has_valid_header_checksums_and_unchanged_neighbors(self):
        original = bytes(harness.TOTAL * 512)
        changed = harness.rotate_guid(original)
        for lba in (1, 255):
            header = bytearray(changed[lba * 512:lba * 512 + 92])
            self.assertEqual(header[56:72], bytes([0x99]) * 16)
            checksum = int.from_bytes(header[16:20], "little")
            header[16:20] = bytes(4)
            self.assertEqual(checksum, zlib.crc32(header))
        for lba in range(harness.TOTAL):
            if lba not in (1, 255):
                self.assertEqual(changed[lba * 512:(lba + 1) * 512], bytes(512))

    @staticmethod
    def archive(entries):
        body = b"".join(struct.pack("<HHI", len(name), 0, len(payload)) + name + payload
                        for name, payload in entries)
        return b"INDRAM01" + struct.pack("<II", len(entries), 16 + len(body)) + body

    def test_failure_fixture_changes_only_requested_archive_entry(self):
        entries = [(b"/bin/init", b"init bytes"), (b"/bin/compositor", b"ELF compositor"),
                   (b"/etc/desktop-volume", bytes(64))]
        original = self.archive(entries)
        self.assertEqual(harness.retained_service(original, b"/bin/compositor"), b"ELF compositor")
        self.assertEqual(harness.rewrite_initramfs(original, b"/bin/compositor", None),
                         self.archive([entries[0], entries[2]]))
        self.assertEqual(harness.rewrite_initramfs(original, b"/bin/compositor", b"bad"),
                         self.archive([entries[0], (b"/bin/compositor", b"bad"), entries[2]]))
        with self.assertRaises(AssertionError):
            harness.rewrite_initramfs(original, b"/bin/missing", None)

    def test_invalid_source_archive_is_not_used_to_produce_false_failure_evidence(self):
        valid = self.archive([(b"/bin/init", b"payload")])
        for bad in (b"", valid + b"trailing", valid[:-1],
                    b"BROKEN!!" + valid[8:], self.archive([(b"/bin/init", b"one"),
                                                          (b"/bin/init", b"two")])):
            with self.assertRaises(AssertionError):
                harness.rewrite_initramfs(bad, b"/bin/init", b"new")


if __name__ == "__main__":
    unittest.main()
