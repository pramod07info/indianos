#!/usr/bin/env python3
"""Normal-profile four-service desktop on explicitly provisioned GPT storage.

Requires the production DESKTOP_SESSION image, not the opt-in R031 ISO. All
desktop input uses emulated physical PS/2 devices. UART input is explicitly
injected as a negative control and must not operate the desktop.
The supplied fixture is copied before use and never modified in place.
"""
from __future__ import annotations

import argparse
import contextlib
import hashlib
import multiprocessing
import math
import os
import json
from pathlib import Path
import re
import socket
import shutil
import subprocess
import struct
import tempfile
import time
import traceback
import zlib

from test_r029_desktop_qemu import QemuSession, open_monitor, check_two_windows, check_compact_windows, color_at, differences, parse_ppm
from test_boot_recovery_qemu import checked_run
from test_r031_files_gui_qemu import physical_key, PHYSICAL
from test_m1_terminal_persistence_qemu import (
    acknowledged_key, type_command, changed, files_repainted, exact_terminal_line,
    ACK, COMMITTED, DISPLAYED, PERSISTED, READBACK, PAYLOAD, SHUTDOWN,
)

START = 40
COUNT = 100
TOTAL = 256
READY = "IndianOS user: normal desktop READY: PID1 broker PID2 Files PID3 Terminal PID4 compositor"
COMPOSITOR = "IndianOS user: desktop compositor PID4 ready"
STOPPED = "IndianOS normal desktop: services stopped and resources reclaimed"
LIFECYCLE_READY = "IndianOS normal desktop: lifecycle READY verified"
DURABLE_SHUTDOWN = "IndianOS normal desktop: durable shutdown armed"
SURFACES_GUARDED = "IndianOS: desktop private surface guards verified"
BOOT_STACK = b"IndianOS normal desktop: explicit 256 KiB boot stack acknowledged"
IRQ_INGRESS = (b"IndianOS: G5 normal IRQ1 delivered",
               b"IndianOS: G5 normal IRQ12 delivered",
               b"IndianOS: G5 normal IRQ keyboard data queued",
               b"IndianOS: G5 normal IRQ mouse packet queued")
RECOVERY = "IndianOS recovery: reason=desktop-storage-unavailable"
FORBIDDEN = (b"PID1 provisioned", b"R027 blank disk", b"normal PID1 ready:")
UART_ACTIONS = (PHYSICAL.encode(), SHUTDOWN.encode(), b"application launcher",
                b"user switched to", b"Terminal physical input acknowledged")
NAMED_COMMIT = "desktop broker committed named selected-volume mutation and refreshed Files"
LEASE_ACQUIRED = b"IndianOS user: desktop Files read lease acquired"
LEASE_REFRESH = b"IndianOS user: desktop Files retained read lease verified after refresh"
LEASE_CURSOR = b"IndianOS user: desktop Files positioned read preserved cursor"
POSITIONED_WRITE = b"IndianOS user: desktop broker positioned write committed"
DESCRIPTOR_SYNC = b"IndianOS user: desktop broker native descriptor fsync completed"
POSITIONED_DENIED = b"IndianOS user: desktop Terminal denied direct positioned filesystem IO"
LEASE_RELEASED = b"IndianOS user: desktop Files read lease released"
LEASE_DENIED = b"IndianOS user: desktop Terminal filesystem request failed"
LEASE_CONTROL_ACK = "desktop Files read lease control acknowledged"
NAMED_READBACK = "IndianOS user: R051 Terminal readback: saved"
G1_PAYLOAD = "violet"  # Visually distinct from the success status SAVED.
G1_DRAFT = "violex"  # Visually distinct from the final text read after reboot.
G1_READBACK = "IndianOS user: R051 Terminal readback: " + G1_PAYLOAD
COMPOSITOR_SNAPSHOT = b"IndianOS user: desktop PID4 composed a private row from committed client snapshots"
FRAME_ALLOCATED = b"IndianOS: kernel frame buffer allocated"
FRAME_RELEASED = b"IndianOS: kernel frame buffer released"
SCRATCH_ALLOCATED = b"IndianOS: kernel compositor scratch allocated"
SCRATCH_RELEASED = b"IndianOS: kernel compositor scratch released"
SCRATCH_SHARED = b"IndianOS: kernel heap descriptor shares scratch arena"
FRAME_PRESENTED = b"IndianOS: G4 complete PID4 frame presented"
FRAME_PUBLISHED = b"IndianOS user: desktop PID4 full frame published"
FRAME_METRICS = b"IndianOS user: desktop PID4 frame metrics "
COMPOSITOR_PREPARED = b"IndianOS: G4 compositor-only replacement prepared"
COMPOSITOR_REPLACED = b"IndianOS: G4 compositor-only replacement ready"
STALE_COMPOSITOR_DENIED = b"IndianOS user: desktop PID4 stale frame authority denied"
PIXEL_APP_EVIDENCE = tuple(
    marker
    for pid, app in ((2, "Files"), (3, "Terminal"))
    for marker in (
        f"IndianOS: PID {pid} PIXEL_GUARDS_READY".encode(),
        f"IndianOS user: desktop {app} private pixel scratch guards verified".encode(),
        f"IndianOS user: desktop {app} pixel authority and transaction denials verified".encode(),
        f"IndianOS user: desktop {app} ring3 raster pixels committed".encode(),
    )
) + (
    b"IndianOS user: desktop broker denied app pixel authority",
    b"IndianOS user: desktop compositor denied app pixel authority",
    COMPOSITOR_SNAPSHOT,
    b"IndianOS: kernel heap BSP admission ready",
    b"IndianOS: kernel noncontiguous virtual arena ready",
    b"IndianOS: kernel shared zero page ready",
    b"IndianOS: desktop broker image limit 64 pages enforced",
    b"IndianOS: desktop private frame budget 512 enforced",
    b"IndianOS: desktop supervisor direct map shared with ownership receipt",
    FRAME_ALLOCATED, SCRATCH_ALLOCATED, SCRATCH_SHARED,
    FRAME_PRESENTED, FRAME_PUBLISHED,
)
TERMINAL_AUTHORITY = PIXEL_APP_EVIDENCE + (
    POSITIONED_DENIED,
    b"IndianOS user: R117 QEMU PID2 stack guard and crossing descriptor pointers denied",
    b"IndianOS user: R114 PID2 ring3 invalid pointer, private path and denied write blocked",
    b"IndianOS user: R114 Terminal PID3 denied direct Files handles and directory syscall",
    b"IndianOS user: desktop PID1 denied compositor window authority",
    b"IndianOS user: desktop app denied compositor and physical input authority",
    b"IndianOS user: desktop compositor denied input and filesystem authority",
    LIFECYCLE_READY.encode(),
    SURFACES_GUARDED.encode(),
    b"IndianOS: desktop retained pixel surface guards verified",
    b"IndianOS user: desktop Files verified filesystem ABI and owned range-lock lifecycle",
    b"IndianOS user: desktop Files denied unauthorized permission mutation",
)

# Independent expected raster contract for the qualified normal desktop.
# Do not import the production renderer: a shared rendering bug must not make
# the image and its oracle agree. Lowercase intentionally uses uppercase glyphs.
GLYPHS = {
    "A": (14,17,17,31,17,17,17), "B": (30,17,17,30,17,17,30),
    "C": (14,17,16,16,16,17,14), "D": (30,17,17,17,17,17,30),
    "E": (31,16,16,30,16,16,31), "F": (31,16,16,30,16,16,16),
    "G": (14,17,16,23,17,17,14), "H": (17,17,17,31,17,17,17),
    "I": (31,4,4,4,4,4,31), "J": (7,2,2,2,18,18,12),
    "K": (17,18,20,24,20,18,17), "L": (16,16,16,16,16,16,31),
    "M": (17,27,21,21,17,17,17), "N": (17,25,21,19,17,17,17),
    "O": (14,17,17,17,17,17,14), "P": (30,17,17,30,16,16,16),
    "Q": (14,17,17,17,21,18,13), "R": (30,17,17,30,20,18,17),
    "S": (15,16,16,14,1,1,30), "T": (31,4,4,4,4,4,4),
    "U": (17,17,17,17,17,17,14), "V": (17,17,17,17,17,10,4),
    "W": (17,17,17,21,21,21,10), "X": (17,17,10,4,10,17,17),
    "Y": (17,17,10,4,4,4,4), "Z": (31,1,2,4,8,16,31),
    "0": (14,17,19,21,25,17,14), "1": (4,12,4,4,4,4,14),
    "2": (14,17,1,2,4,8,31), "3": (30,1,1,14,1,1,30),
    "4": (2,6,10,18,31,2,2), "5": (31,16,30,1,1,17,14),
    "6": (6,8,16,30,17,17,14), "7": (31,1,2,4,8,8,8),
    "8": (14,17,17,14,17,17,14), "9": (14,17,17,15,1,2,12),
    " ": (0,0,0,0,0,0,0), ":": (0,4,4,0,4,4,0), ".": (0,0,0,0,0,12,12),
    "?": (14,17,1,2,4,0,4),
    "[": (14,8,8,8,8,8,14), "]": (14,2,2,2,2,2,14),
    ">": (16,8,4,2,4,8,16), "/": (1,1,2,4,8,16,16), "-": (0,0,0,31,0,0,0),
}

# Exact printable case-sensitive reference for the private longer Notes
# renderer. The legacy shell verifier still folds its labels to uppercase.
DOCUMENT_GLYPHS = {**GLYPHS,
    "_": (0,0,0,0,0,0,31), "!": (4,4,4,4,4,0,4), "=": (0,31,0,31,0,0,0),
    "a": (0,0,14,1,15,17,15), "b": (16,16,30,17,17,17,30),
    "c": (0,0,14,16,16,17,14), "d": (1,1,15,17,17,17,15),
    "e": (0,0,14,17,31,16,14), "f": (6,9,8,28,8,8,8),
    "g": (0,0,15,17,15,1,14), "h": (16,16,30,17,17,17,17),
    "i": (4,0,12,4,4,4,14), "j": (2,0,6,2,2,18,12),
    "k": (16,16,18,20,24,20,18), "l": (12,4,4,4,4,4,14),
    "m": (0,0,26,21,21,21,21), "n": (0,0,30,17,17,17,17),
    "o": (0,0,14,17,17,17,14), "p": (0,0,30,17,30,16,16),
    "q": (0,0,15,17,15,1,1), "r": (0,0,22,25,16,16,16),
    "s": (0,0,15,16,14,1,30), "t": (8,8,30,8,8,9,6),
    "u": (0,0,17,17,17,19,13), "v": (0,0,17,17,17,10,4),
    "w": (0,0,17,17,21,21,10), "x": (0,0,17,10,4,10,17),
    "y": (0,0,17,17,15,1,14), "z": (0,0,31,2,4,8,31),
    '"': (10,10,10,0,0,0,0), "#": (10,10,31,10,31,10,10),
    "$": (4,15,20,14,5,30,4), "%": (25,26,2,4,8,11,19),
    "&": (12,18,20,8,21,18,13), "'": (4,4,8,0,0,0,0),
    "(": (2,4,8,8,8,4,2), ")": (8,4,2,2,2,4,8),
    "*": (0,21,14,31,14,21,0), "+": (0,4,4,31,4,4,0),
    ",": (0,0,0,0,0,4,8), ";": (0,4,4,0,4,4,8),
    "<": (1,2,4,8,4,2,1), "@": (14,17,23,21,23,16,14),
    "\\": (16,16,8,4,2,1,1), "^": (4,10,17,0,0,0,0),
    "`": (8,4,2,0,0,0,0), "{": (2,4,4,8,4,4,2),
    "|": (4,4,4,4,4,4,4), "}": (8,4,4,2,4,4,8),
    "~": (0,0,9,22,0,0,0),
}


def verify_utility_family_large(image) -> None:
    height = image[1]
    verify_text_pixels(image, "capacity-forward-family", "TO IEC")
    verify_large_capacity_primary(image,"0","GB","0","REM","0")
    if (color_at(image, 300, height - 222) != bytes((105, 216, 255)) or
            color_at(image, 300, height - 202) != bytes((105, 216, 255))):
        raise AssertionError("Short utility label obscured the focus edges")


def verify_calculator_large(image, label: str, operand: str, value: str, operator: str, status: str,
                            ink: bytes = bytes((38, 53, 80))) -> None:
    verify_large_native_fields(image, (
        (42,266,76,label),(124,266,146,operand),
        (42,244,76,"VALUE"),(124,244,136,value),(268,244,80,operator),
        (42,223,232,status)), ink)


def verify_large_native_fields(image, fields, ink: bytes = bytes((38, 53, 80))) -> None:
    """Independently inspect all 21 rows of each enlarged native utility field."""
    height = image[1]
    for x, off, span, text in fields:
        scale = 3 if len(text) * 18 <= span else 2
        pitch = 6 * scale if len(text) * 6 * scale <= span else 5 * scale + 1
        if text and (len(text)-1)*pitch+5*scale > span:
            raise AssertionError("expected native utility text does not fit")
        for dy in range(21):
            for dx in range(span):
                cell, local = divmod(dx, pitch)
                lit = cell < len(text) and local < 5*scale and GLYPHS[text[cell]][dy//3] & (1 << (4-local//scale))
                if (color_at(image,x+dx,height-off+dy)==ink) != bool(lit):
                    raise AssertionError(f"Enlarged native utility field clipped or obscured: {text!r} at {dx},{dy}")


def verify_large_theme_compare(image, live: bool) -> None:
    ink=bytes((236,246,255)) if live else bytes((38,53,80))
    verify_large_native_fields(image,((42,254,145,"BASELINE"),(205,254,145,"CANDIDATE"),
        (42,231,100,"LIGHT"),(205,231,100,"DARK")),ink)
    for x,colors in ((42,((219,231,252),(247,249,255),(83,65,145))),
                     (205,((13,21,42),(20,30,52),(57,80,153)))):
        for i,color in enumerate(colors):
            if color_at(image,x+101+15*i,image[1]-220)!=bytes(color):
                raise AssertionError("Theme comparison swatch does not match its exact palette token")
    if color_at(image,image[0]-6,4)!=bytes((20,30,52) if live else (247,249,255)):
        raise AssertionError("Theme comparison did not keep applied and preview states separate")


def verify_large_theme_gallery(image, live: bool) -> None:
    ink=bytes((242,249,248)) if live else bytes((38,53,80))
    verify_large_native_fields(image,((42,254,306,"DARK FAMILY"),(42,231,105,"FOCUS"),
        (42,82,306,"GALLERY PREVIEW" if live else "APPLIED THEME SHOWN")),ink)
    for i,color in enumerate(((38,49,54),(53,66,70),(25,34,38),(32,101,104),(242,249,248))):
        if color_at(image,154+i*39,image[1]-220)!=bytes(color):
            raise AssertionError("Enlarged theme swatch does not match candidate token")
    if color_at(image,image[0]-6,4)!=bytes((25,34,38) if live else (247,249,255)):
        raise AssertionError("Gallery preview changed applied state or failed to show actual candidate")


def verify_large_layout_fields(image, page: str) -> None:
    """Read exact geometry and edge gaps with the enlarged native labels."""
    width,height=image[:2]
    ww=min(max(width*49//100,338),786,width-80)
    wh=min(max(height*50//100,294),822,height-110)
    origins=((45,75),(width-ww-36,height-wh-65))
    fields=[]
    for slot,(app,state) in enumerate((("FILES","ACTIVE"),("TERMINAL","VISIBLE"))):
        offset=262-slot*(22 if page=="guide" else 46)
        fields.extend(((42,offset,144,app),(190,offset,156,state)))
        x,y=origins[slot]
        if page=="details":
            fields.extend(((42,offset-23,144,f"X{x} Y{y}"),(190,offset-23,156,f"W{ww} H{wh}")))
        elif page=="gaps":
            fields.extend(((42,offset-23,144,f"L{x} R{width-ww-x}"),
                           (190,offset-23,156,f"T{y-48} B{height-42-y-wh}")))
    if page=="guide":
        fields.append((42,218,304,"TILING AVAILABLE" if width>=2*ww else "TILING NEEDS MORE SPACE"))
    elif page=="gaps":
        fields.append((42,170,304,"DISTANCES IN PX"))
    verify_large_native_fields(image,fields)


def verify_large_display_fields(image, page: str) -> None:
    """Independent enlarged text oracle for live aids, preview and rear area."""
    if page=="home":
        fields=[(42,260,144,"GRID OFF"),(190,260,156,"SPOT OFF"),(42,237,144,"AREA OFF"),(190,237,156,"SESSION ONLY")]
        # A prior, unrelated valid Undo receipt may survive this route.
        fields=fields[:3]
    elif page=="review":
        fields=[(42,260,304,"FOCUS WORK"),(138,237,90,"NOW"),(238,237,108,"NEXT"),
                (42,214,90,"GRID"),(138,214,90,"OFF"),(238,214,108,"OFF"),
                (42,191,90,"SPOT"),(138,191,90,"OFF"),(238,191,108,"ON"),
                (42,168,90,"AREA"),(138,168,90,"OFF"),(238,168,108,"ON"),
                (42,145,304,"NO WINDOW MOVEMENT")]
    elif page=="overlap":
        width,height=image[:2]
        ww=min(max(width*49//100,338),786,width-80)
        wh=min(max(height*50//100,294),822,height-110)
        tx,ty=width-ww-36,height-wh-65
        covered=max(0,min(45+ww,tx+ww)-max(45,tx))*max(0,min(75+wh,ty+wh)-max(75,ty))
        fields=[(42,260,144,"FRONT"),(190,260,156,"FILES"),(42,237,144,"REAR"),(190,237,156,"TERMINAL"),
                (42,214,144,"COVERED"),(190,214,156,str(covered)),(42,191,144,"UNCOVERED"),(190,191,156,str(ww*wh-covered)),
                (42,168,144,"REAR TOTAL"),(190,168,156,str(ww*wh)),(42,145,304,"PIXELS OF WINDOW BOUNDS")]
    else:raise AssertionError("unknown enlarged display page")
    verify_large_native_fields(image,fields)


def verify_calculator_large_history(image) -> None:
    verify_large_native_fields(image, (
        (42,250,124,"FIRST"),(174,250,174,"15"),
        (42,226,124,"OPERATOR"),(174,226,174,"ADD"),
        (42,202,124,"SECOND"),(174,202,174,"3"),
        (42,178,124,"RESULT"),(174,178,174,"18"),
        (42,150,306,"USE RESULT TO START"),(42,126,145,"COPY ONLY")))


def verify_calculator_large_memory(image, *, restored: bool) -> None:
    fields = [(42,249,124,"REGISTER"),(174,249,174,"18" if restored else "EMPTY"),
              (42,226,124,"CURRENT"),(174,226,174,"18")]
    fields += [(42,203,306,"MEMORY RESTORED"),(42,181,306,"RECALL READY")] if restored else [
        (42,203,124,"UNDO TO"),(174,203,174,"18"),(42,181,306,"STORE A VALUE")]
    verify_large_native_fields(image, fields)


def verify_large_capacity_primary(image, amount: str, unit: str, whole: str, tail: str, remainder: str = "") -> None:
    fields=[(42,266,300,amount),(42,244,60,unit),(102,244,240,whole)]
    if remainder:
        fields.extend(((42,223,60,tail),(102,223,144,remainder)))
    else:
        fields.append((42,223,182,tail))
    verify_large_native_fields(image,fields)


def verify_large_converter_primary(image, mode: str, value: int, *, invalid: bool=False) -> None:
    if mode=="BIN":
        bits=format(value,"032b")
        fields=[(42,258,48,"HI"),(90,258,252,bits[:16]),(42,236,48,"LO"),(90,236,252,bits[16:])]
        fields.extend([(42,214,300,"OUT OF RANGE DEL OR CLR")] if invalid else
                      [(42,214,48,"DEC"),(90,214,192,str(value))])
    else:
        title={"DEC":"DEC INPUT","HEX":"HEX INPUT","OCT":"OCT INPUT","TIME":"SECONDS"}[mode]
        entered=format(value,"X") if mode=="HEX" else format(value,"o") if mode=="OCT" else str(value)
        kind="HEX" if mode=="DEC" else "TIME" if mode=="TIME" else "DEC"
        result=(format(value,"X") if mode=="DEC" else f"{value//3600}H {value//60%60}M {value%60}S"
                if mode=="TIME" else str(value))
        fields=[(42,258,132,title),(174,258,168,entered),(42,236,72,kind),
                (114,236,228,"NONE" if invalid else result),
                (42,214,230 if mode=="HEX" and not invalid else 300,
                 "OUT OF RANGE DEL OR CLR" if invalid else "LIVE U32 CONVERSION")]
    verify_large_native_fields(image,fields)


def verify_capacity_decimal(image, byte_count: int, transfer_label: str = "BINARY KIB TO TIB") -> None:
    verify_text_pixels(image, "capacity-all-title", "SI UNITS")
    verify_text_pixels(image, "capacity-bytes", str(byte_count))
    verify_text_pixels(image, "capacity-transfer", transfer_label)
    for row, (label, scale) in enumerate(zip(("KB", "MB", "GB", "TB"), (1000, 10**6, 10**9, 10**12))):
        whole, remainder = divmod(byte_count, scale)
        verify_text_pixels(image, f"capacity-all-label-{row}", label)
        verify_text_pixels(image, f"capacity-all-whole-{row}", str(whole))
        verify_text_pixels(image, f"capacity-all-rem-{row}", str(remainder))


def verify_display_preset(image, name: str, now: tuple[str, str, str], proposed: tuple[str, str, str]) -> None:
    verify_text_pixels(image,"settings-title","DISPLAY REVIEW")
    verify_text_pixels(image,"display-preset-name",name)
    for i,(before,after) in enumerate(zip(now,proposed)):
        verify_text_pixels(image,f"display-preset-now-{i}",before)
        verify_text_pixels(image,f"display-preset-next-{i}",after)
    verify_text_pixels(image,"display-preset-scope","NO WINDOW MOVEMENT")


def verify_hindi_files(image) -> None:
    height=image[1]
    shaped=(0x6e000000,0x58000000,0x10000000,0x30000000,0x7fffffff,0x100c3062,0x100fb062,0x1fc0b1e2,
            0x1640b262,0x124fb266,0x1048327c,0x10883360,0x1107b066,0xe0000,0)
    settings=(0,0x67838,0xcc60,0x18440,0x304c0,0x3ffffffff,0x88420c88,0x88420c88,0x8e438c8e,0xfe60ccfe,0x86604c86,0x84004c84,0x9800cc98,0x90078c90,0)
    for x,offset,width,mask in ((160,154,31,shaped),(205,114,34,settings)):
        for dy,bits in enumerate(mask):
            for dx in range(width):
                if (color_at(image,x+dx,height-offset+dy)==bytes((38,53,80)))!=bool(bits&(1<<dx)):
                    raise AssertionError("Native Hindi pilot did not render the exact shaped app label")


def verify_hindi_apps_files(image) -> None:
    height=image[1]
    mask=(0x6e000000,0x58000000,0x10000000,0x30000000,0x7fffffff,0x100c3062,0x100fb062,0x1fc0b1e2,
          0x1640b262,0x124fb266,0x1048327c,0x10883360,0x1107b066,0xe0000,0)
    for dy,bits in enumerate(mask):
        for dx in range(31):
            if (color_at(image,210+dx,height-169+dy)==bytes((38,53,80)))!=bool(bits&(1<<dx)):
                raise AssertionError("Opt-in Hindi label did not render on actual Apps Files control")
    terminal=(0x73e00,0x1e300,0x18100,0x10100,0x1fffffffff,0x403022310,0x403022310,0x7f302231c,0x593f3f306,0x493323302,0x413022302,0x423020306,0x44302033c,0)
    notes=(0x1c0,0x300,0x200,0x200,0xfffffff,0x2208660,0x2208660,0x238e660,0x3f8367e,0x2181666,0x2101660,0x2603660,0x241e660,0,0x38000,0x60000,0x80000,0)
    for x,offset,width,shape in ((240,132,37,terminal),(302,97,28,notes)):
        for dy,bits in enumerate(shape):
            for dx in range(width):
                if (color_at(image,x+dx,height-offset+dy)==bytes((38,53,80)))!=bool(bits&(1<<dx)):
                    raise AssertionError("Opt-in Hindi Terminal or Notes label differs from the shaped asset")
    settings=(0,0x67838,0xcc60,0x18440,0x304c0,0x3ffffffff,0x88420c88,0x88420c88,0x8e438c8e,0xfe60ccfe,0x86604c86,0x84004c84,0x9800cc98,0x90078c90,0)
    for dy,bits in enumerate(settings):
        for dx in range(34):
            if (color_at(image,169+dx,height-208+dy)==bytes((255,255,255)))!=bool(bits&(1<<dx)):
                raise AssertionError("Opt-in Hindi label did not render on actual Settings header")


HINDI_TITLE_MASKS={
        "FILES": (31,(0x6e000000,0x58000000,0x10000000,0x30000000,0x7fffffff,0x100c3062,0x100fb062,
                     0x1fc0b1e2,0x1640b262,0x124fb266,0x1048327c,0x10883360,0x1107b066,0xe0000,0)),
        "TERMINAL": (37,(0x73e00,0x1e300,0x18100,0x10100,0x1fffffffff,0x403022310,0x403022310,
                         0x7f302231c,0x593f3f306,0x493323302,0x413022302,0x423020306,0x44302033c,0)),
}


HINDI_APP_MASKS={**HINDI_TITLE_MASKS, "NOTES":(28,(0x1c0,0x300,0x200,0x200,0xfffffff,
    0x2208660,0x2208660,0x238e660,0x3f8367e,0x2181666,0x2101660,0x2603660,
    0x241e660,0,0x38000,0x60000,0x80000,0))}


def verify_hindi_result_rows(image,names:tuple[str,...],x:int,geometry:tuple[tuple[int,int],...]) -> None:
    # Existing licensed static masks; match the actual visible result rows.
    height=image[1]
    for name,(bottom,rows) in zip(names,geometry):
        width,mask=HINDI_APP_MASKS[name]
        top=height-bottom+(rows-len(mask))//2
        for dy,bits in enumerate(mask):
            for dx in range(width):
                if (color_at(image,x+dx,top+dy)==bytes((38,53,80)))!=bool(bits&(1<<dx)):
                    raise AssertionError(f"Hindi result label differs from shaped {name} asset")


def verify_hindi_search_rows(image,names:tuple[str,...]) -> None:
    verify_hindi_result_rows(image,names,258,((141,32),(104,32),(69,24)))


def verify_hindi_command_rows(image,names:tuple[str,...]) -> None:
    verify_hindi_result_rows(image,names,216,((222,28),(190,28),(158,28),(126,28)))

def verify_hindi_review(image,name:str) -> None:
    verify_hindi_result_rows(image,(name,),280,((249,24),))


def verify_drag_lock_pin(before, locked, files_width: int) -> None:
    """Only the reserved title pin glyph may differ in a locked desktop."""
    width,height,pixels=before
    if locked[:2]!=(width,height):
        raise AssertionError("drag-lock viewport changed")
    pin=(0x000,0x1f8,0x088,0x090,0x090,0x090,0x108,0x3fc,0x020,0x020,0x020,0x000)
    expected=bytearray(pixels)
    x,y=45+files_width-76,87
    for dy,bits in enumerate(pin):
        for dx in range(12):
            if bits&(1<<dx):
                at=((y+dy)*width+x+dx)*3
                expected[at:at+3]=bytes((38,53,80))
    if locked[2]!=bytes(expected):
        raise AssertionError("Drag lock changed pixels beyond the exact native title pin")


def verify_hindi_title(image, app: str, *, enabled: bool) -> None:
    """Locate the actual focused English title; verify the adjacent complete mask."""
    width,height,raw=image
    ink=bytes((38,53,80))
    background=bytes((215,224,255))
    span,shape=HINDI_TITLE_MASKS[app]
    # The original ASCII title is an independent exact anchor, not a
    # guessed window origin. The focused Crystal Light fill excludes app
    # content, inactive title bars and the dock.
    rows=[]
    for y in range(7):
        row=b"".join(b"".join((ink if GLYPHS[c][y]&(1<<(4-bit)) else background)*2
                              for bit in range(5))+background*2 for c in app)
        rows.extend((row,row))
    found=[]
    offset=0
    while (pos:=raw.find(rows[0],offset))>=0:
        offset=pos+1
        if pos%3:continue
        y,x=divmod(pos//3,width)
        if y<59 or y+24>=height-42 or x+12*len(app)+12+span>width:continue
        if all(raw[((y+dy)*width+x)*3:((y+dy)*width+x)*3+len(row)]==row for dy,row in enumerate(rows)):
            found.append((x,y))
    if len(found)!=1:
        raise AssertionError(f"Expected one focused English {app} title, found {len(found)}")
    x,y=found[0]; x+=12*len(app)+12; y+=-9+(32-len(shape))//2
    for dy,bits in enumerate(shape):
        for dx in range(span):
            want=ink if enabled and bits&(1<<dx) else background
            if color_at(image,x+dx,y+dy)!=want:
                raise AssertionError(f"Hindi title {app}: exact mask or restored English-only fill differs at {dx},{dy}")


def verify_hindi_switcher(image, *, enabled: bool, selected: int=2) -> None:
    width,height=image[:2]
    left,top=(width-432)//2,(height-176)//2
    for i,app in enumerate(("FILES","TERMINAL")):
        span,shape=HINDI_TITLE_MASKS[app]
        x=left+23+12*(len(app)+2)+12
        y=top+48+i*42+1+(16-len(shape))//2
        ink=bytes((255,255,255)) if i+1==selected else bytes((38,53,80))
        background=bytes((83,65,145)) if i+1==selected else bytes((236,241,253))
        for dy,bits in enumerate(shape):
            for dx in range(span):
                want=ink if enabled and bits&(1<<dx) else background
                if color_at(image,x+dx,y+dy)!=want:
                    raise AssertionError(f"Window Switcher Hindi {app} mask differs at {dx},{dy}")


def verify_converter_bit_review(image, value: int) -> None:
    verify_text_pixels(image, "converter-review-title", "32 BIT READ ONLY")
    signed = value if value < 2**31 else value - 2**32
    for field, expected in (("unsigned", str(value)), ("signed", str(signed)),
                            ("hex", format(value, "X")), ("ones", str(value.bit_count())),
                            ("zeros", str(32 - value.bit_count()))):
        verify_text_pixels(image, "converter-review-" + field, expected)


def verify_converter_duration_review(image, value: int) -> None:
    days, remainder = divmod(value, 86400)
    hours, remainder = divmod(remainder, 3600)
    minutes, seconds = divmod(remainder, 60)
    verify_text_pixels(image, "converter-review-title", "DURATION REVIEW")
    for field, expected in zip(("total", "days", "hours", "minutes", "seconds"),
                               (value, days, hours, minutes, seconds)):
        verify_text_pixels(image, "converter-duration-" + field, str(expected))


def verify_converter_radix_review(image, value: int) -> None:
    verify_text_pixels(image,"converter-review-title","ALL RADICES")
    bits=format(value,"032b")
    for index,(name,expected) in enumerate(zip(("DEC","HEX","OCT","BIN HI","BIN LO"),
        (str(value),format(value,"X"),format(value,"o"),bits[:16],bits[16:]))):
        verify_text_pixels(image,f"converter-radix-label-{index}",name)
        verify_text_pixels(image,f"converter-radix-value-{index}",expected)


def text_field_bounds(image: tuple[int, int, bytes], field: str) -> tuple[int, int, int]:
    width, height, pixels = image
    if width < 640 or height < 480 or len(pixels) != width * height * 3:
        raise AssertionError("invalid qualified framebuffer geometry")
    window_width = min(max(width * 49 // 100, 338), 786, width - 80)
    window_height = min(max(height * 50 // 100, 294), 822, height - 110)
    if field == "terminal":
        x, y, count = width - window_width - 36 + 9 + 24, height - window_height - 65 + 44 + 181, 270
    elif field == "files-directory":
        x, y, count = 45 + 9 + 18, 75 + 44 + 163, 264
    elif field == "files-note":
        x, y, count = 45 + 9 + 18, 75 + 44 + 190, 240
    elif field in tuple(f"files-browser-{i}" for i in range(7)):
        row = int(field[-1])
        # Include the two intentional gutters without changing glyph matching.
        x, y, count = 45 + 9 + 18, 75 + 44 + (0, 16, 32, 48, 64, 80, 96)[row], 264
    elif field == "files-lock":
        x, y, count = 45 + 9 + 18, 75 + 44 + 211, 240
    elif field == "files-browse-button":
        x, y, count = 45 + 9 + 18, 75 + 44 + 115, 240
    elif field in ("appearance-light", "appearance-dark"):
        x, y, count = (42 if field == "appearance-light" else 205), height - 95, 104
    elif field in ("appearance-prism", "appearance-workgrid"):
        x, y, count = (42 if field == "appearance-prism" else 205), height - 205, 104
    elif field == "appearance-pearl":
        x, y, count = 42, height - 132, 228
    elif field == "desktop-resolution":
        count = 12 * len(f"{width} X {height}")
        x, y = (width - count) // 2, 18
    elif field == "switcher-title":
        x, y, count = (width - 432) // 2 + 18, (height - 176) // 2 + 13, 192
    elif field == "switcher-footer":
        x, y, count = (width - 432) // 2 + 18, (height - 176) // 2 + 144, 396
    elif field in ("switcher-files-geometry-selected", "switcher-files-geometry-open",
                   "switcher-terminal-geometry-selected", "switcher-terminal-geometry-open"):
        row = 1 if "terminal" in field else 0
        x = (width - 432) // 2 + 23
        y, count = (height - 176) // 2 + 66 + row * 42, 372
    elif field == "desktop-active-app":
        x, y, count = width - 205, 18, 192
    elif field == "dock-apps":
        x, y, count = 30, height - 29, 72
    elif field == "dock-terminal":
        x, y, count = 261, height - 29, 120
    elif field == "appearance-aurora":
        x, y, count = 42, height - 168, 228
    elif field.startswith("layout-details-"):
        name = field.removeprefix("layout-details-")
        slot, kind = name.split("-")
        top = height - 252 + (50 if slot == "terminal" else 0)
        x, y, count = {"state": (150, top, 108), "size": (102, top+32, 240), "pos": (42, top+16, 300)}[kind]
    elif field.startswith("layout-gap-"):
        slot, edge = field.removeprefix("layout-gap-").split("-")
        top = height - 252 + (50 if slot == "terminal" else 0)
        x, y, count = (195 if edge in ("r", "b") else 42), top + (32 if edge in ("t", "b") else 16), 144
    elif field.startswith("overlap-detail-"):
        name = field.removeprefix("overlap-detail-")
        x, offset, count = {"front": (138,248,180), "rear": (138,228,180),
                            "covered": (186,210,144), "uncovered": (186,190,144),
                            "total": (186,170,144), "units": (42,150,294)}[name]
        y = height - offset
    elif field.startswith("workspace-usage-"):
        suffix=field.removeprefix("workspace-usage-")
        x, offset, count = {"area": (186,248,156), "used": (186,223,156), "free": (186,198,156),
                            "percent": (186,173,156), "units": (42,150,304)}[suffix]
        y=height-offset
    elif field == "favorite-order-undo":
        x, y, count = 42, height - 225, 144
    elif field == "style-compare-changes":
        x, y, count = 42, height - 126, 144
    elif field.startswith("accent-detail-"):
        x,offset,count={"candidate":(165,231,96),"focus":(165,175,96),"reason":(42,150,300)}[field.removeprefix("accent-detail-")]
        y=height-offset
    elif field == "favorite-order-position":
        x, y, count = 150, height - 225, 36
    elif field == "favorite-toggle":
        x, y, count = 205, height - 281, 120
    elif field == "favorite-undo":
        x, y, count = 205, height - 63, 132
    elif field == "layout-guide-mode":
        x, y, count = 42, height - 216, 300
    elif field == "settings-title":
        x, y, count = 36, height - 281, 252
    elif field == "access-preset-name":
        x, y, count = 42, height - 249, 276
    elif field == "access-preset-group":
        x, y, count = 42, height - 229, 240
    elif field == "access-preset-page":
        x, y, count = 286, height - 229, 36
    elif field.startswith("access-preset-state-"):
        slot = int(field.rsplit("-",1)[1])
        if not 0 <= slot < 4:
            raise AssertionError("invalid preset review row")
        x, y, count = 224, height - 205 + slot * 20, 108
    elif field == "dock-pins-title":
        # Verify the title independently of the two compact header actions.
        x, y, count = width - 326 + 9, height - 247 + 6, 138
    elif field == "dock-preset-title":
        x,y,count=width-326+9,height-247+6,174
    elif field == "dock-pins-swap":
        x,y,count=width-326+159,height-247+7,48
    elif field.startswith("dock-pins-swap-"):
        side,state=field.removeprefix("dock-pins-swap-").split("-")
        if side not in ("left","right") or state not in ("now","next"):
            raise AssertionError("invalid swap slot")
        x=width-326+(9 if side=="left" else 154)
        y,count=height-247+(46 if state=="now" else 96),139
    elif field == "dock-pins-redo":
        x, y, count = width - 326 + 235, height - 247 + 7, 48
    elif field == "settings-about-contrast-title":
        x, y, count = 36, height - 281, 252
    elif field == "settings-accessibility-contrast-title":
        # Width of the actual title, excluding the white ADVANCED action.
        x, y, count = 36, height - 281, 156
    elif field == "settings-shortcuts-contrast-hint":
        x, y, count = 42, height - 249, 240
    elif field.startswith("help-access-detail-"):
        row = int(field.rsplit("-",1)[1])
        if not 0 <= row < 5:
            raise AssertionError("invalid access detail row")
        x, y, count = 42, height - 245 + row * 26, 306
    elif field.startswith("help-key-reference-"):
        row = int(field.rsplit("-",1)[1])
        if not 0 <= row < 7:
            raise AssertionError("invalid key guide row")
        x, y, count = 42, height - 249 + row * 20, 300
    elif field.startswith("help-shortcuts-key-"):
        x, count = {"tab": (38, 96), "enter": (143, 96), "exit": (247, 84)}[field.rsplit("-", 1)[1]]
        y = height - 249
    elif field.startswith("help-tour-index-"):
        suffix = field.removeprefix("help-tour-index-")
        if suffix == "page":
            x, y, count = 42, height - 60, 144
        elif suffix == "entry":
            x, y, count = 204, height - 65, 132
        else:
            kind, row = suffix.rsplit("-", 1)
            row = int(row)
            if kind not in ("lesson", "status") or not 0 <= row < 5:
                raise AssertionError("invalid lesson index field")
            x, count = (42, 252) if kind == "lesson" else (300, 48)
            y = height - 250 + row * 32 + 5
    elif field.startswith("help-tour-"):
        offset = {"help-tour-title": 250, "help-tour-detail": 212,
                  "help-tour-progress": 64}[field]
        # Progress now has its own lane; the adjacent new list entry is
        # separately verified, including its complete label.
        x, y, count = (32, height - offset, 162) if field == "help-tour-progress" else (42, height - offset, 300)
    elif field.startswith("help-"):
        offset, count = {"help-feedback": (245, 300), "help-front": (205, 264),
                         "help-terminal": (185, 264), "help-window-layout": (165, 264),
                         "help-files": (145, 264),
                         "help-pointer-access": (245, 264)}[field]
        x, y = 42, height - offset
    elif field.startswith("placement-map-"):
        x, offset, count = {"live": (42,269,144), "proposed": (338,269,192), "empty": (338,218,204), "legend": (42,82,252), "status": (42,104,370), "free-live": (36,171,276), "free-proposed": (332,171,276)}[field.removeprefix("placement-map-")]
        y = height - offset
    elif field in ("organizer-drag-snap-off","organizer-drag-snap-on"):
        x,y,count=234,height-80,144 if field.endswith("-on") else 156
    elif field.startswith("drag-settings-"):
        x,off,count={
            "snap-off":(42,261,156), "snap-on":(42,261,144),
            "range":(234,261,120),"scope":(426,261,108),"axis":(42,224,108),
            "files-free":(234,224,156),"files-locked":(234,224,144),
            "term-free":(426,224,144),"term-locked":(426,224,132),
        }[field.removeprefix("drag-settings-")]
        y=height-off
    elif field == "organizer-drag-reset":
        x,y,count=426,height-80,120
    elif field in ("organizer-drag-lock-files-on","organizer-drag-lock-files-off"):
        x,y,count=42,height-80,144 if field.endswith("-on") else 156
    elif field == "organizer-drag-axis":
        x,y,count=426,height-187,108
    elif field == "organizer-drag-scope":
        x,y,count=234,height-187,108
    elif field == "organizer-drag-strength":
        x,y,count=426,height-80,120
    elif field in ("organizer-visibility-undo-files","organizer-visibility-undo-term","organizer-visibility-redo-files","organizer-visibility-redo-term"):
        x=180 if field.endswith("-files") else 420
        y=height-(198 if "-undo-" in field else 175)
        count=108
    elif field == "organizer-visibility-history-status":
        x,y,count=270,height-127,336
    elif field == "organizer-visibility-files-state":
        x,y,count=150,height-149,108
    elif field == "organizer-visibility-term-state":
        x,y,count=420,height-149,108
    elif field == "organizer-title":
        x, y, count = 36, height - 298, 252
    elif field in ("organizer-review-title", "organizer-review-session", "organizer-review-map-button"):
        x, offset, count = {
            "organizer-review-title": (36, 298, 216),
            "organizer-review-session": (254, 298, 144),
            "organizer-review-map-button": (426, 303, 132),
        }[field]
        y = height - offset
    elif field == "organizer-memory":
        x, y, count = 42, height - 104, 320
    elif field == "converter-word-half-value":
        x, y, count = 138, height - 206, 204
    elif field in ("converter-byte-order", "converter-bit-position", "converter-bit-edit", "converter-bit-range-title"):
        x, y, count = 42, height - 254, 306
    elif field == "converter-bit-range-value":
        x, y, count = 138, height - 208, 204
    elif field.startswith("converter-"):
        suffix = field.removeprefix("converter-")
        if suffix.startswith("radix-"):
            _,kind,slot=suffix.split("-")
            index=int(slot)
            if kind not in ("label","value") or not 0<=index<5:
                raise AssertionError("invalid radix review field")
            x,offset,count=(42,226-28*index,96) if kind=="label" else (138,226-28*index,192)
        else:
            x, offset, count = {"title": (36, 281, 108), "input-name": (42, 254, 132),
                            "input": (174, 254, 132), "output-name": (42, 236, 72),
                            "output": (114, 236, 228), "status": (42, 218, 300), "hex-bases": (282,218,56),
                            "binary-hi": (90, 254, 192), "binary-lo": (90, 236, 192),
                            "binary-dec": (90, 218, 120),
                            "transfer-status": (42, 91, 300), "review-title": (42, 254, 300), "review-unsigned": (150, 226, 144),
                            "review-signed": (150, 198, 144), "review-hex": (150, 170, 144),
                            "review-ones": (150, 142, 144), "review-zeros": (150, 114, 144),
                            "compose-total": (138, 218, 192),
                            "math-heading": (42, 254, 300), "math-value": (174, 231, 168), "math-status": (42, 162, 300),
                            "math-policy": (42, 139, 300), "math-operand-total": (138, 218, 204),
                            "duration-total": (150, 226, 144), "duration-days": (150, 198, 144),
                            "duration-hours": (150, 170, 144), "duration-minutes": (150, 142, 144),
                            "duration-seconds": (150, 114, 144)}[suffix]
        y = height - offset
    elif field.startswith("capacity-"):
        suffix = field.removeprefix("capacity-")
        if suffix.startswith(("all-whole-", "all-rem-", "all-label-")):
            category, index = suffix.removeprefix("all-").split("-")
            row = int(index)
            if not 0 <= row < 4:
                raise AssertionError("invalid Data Size overview row")
            x, offset, count = (42 if category == "label" else 102), 214 - 35 * row - (15 if category == "rem" else 0), (60 if category == "label" else 240)
        else:
            x, offset, count = {"title": (36, 281, 120), "bytes": (42, 254, 300),
                                "plan-title": (162, 281, 96), "plan-input": (42, 231, 300), "plan-fit-button": (150, 71, 45),
                                "plan-unit": (138, 208, 204), "plan-count": (138, 185, 204),
                                "plan-padding": (138, 162, 204), "plan-total": (42, 139, 300),
                                "block-title": (162, 281, 156), "block-plan-title": (162, 281, 120), "block-input": (42, 231, 300),
                                "block-scale-label": (42, 208, 96), "block-scale": (138, 208, 204),
                                "block-count": (138, 185, 204), "block-padding": (138, 162, 204),
                                "block-total": (42, 139, 300), "block-compare-heading": (42, 254, 300),
                                "block-compare-mode": (42, 231, 300), "block-compare-size": (42, 208, 96),
                                "block-compare-value": (138, 208, 204), "block-fit-fields": (42, 254, 300), "block-limit-fields": (42, 254, 300),
                                "block-gap-title": (162, 281, 156), "block-gap-heading": (42, 254, 300),
                                "block-gap-mode": (42, 231, 300), "block-gap-size": (42, 208, 66),
                                "block-gap-value": (108, 208, 234),
                                "custom-title": (162, 281, 144), "custom-value": (174, 254, 168),
                                "custom-range": (42, 230, 144), "custom-status": (186, 230, 156),
                                "unit-counts": (42, 254, 300), "fit-title": (222, 281, 108), "fit-required": (42, 231, 300), "fit-limit": (42, 185, 300),
                                "fit-status": (42, 162, 300), "fit-amount": (42, 139, 300),
                                "calculator-value": (42, 226, 300), "calculator-status": (42, 170, 300), "unit": (42, 236, 60), "whole": (102, 236, 240),
                                "remainder": (102, 218, 144), "mode": (162, 281, 108),
                                "status": (42, 218, 180), "family": (240, 218, 96), "forward-family": (260, 218, 84), "copy": (282, 281, 48),
                                "shortcuts": (36, 62, 84), "all-title": (222, 281, 108), "transfer": (42, 71, 204)}[suffix]
        y = height - offset
    elif field.startswith("calculator-memory-"):
        suffix = field.removeprefix("calculator-memory-")
        x, offset, count = {"title": (36, 281, 132), "register": (174, 249, 132),
                            "current": (174, 226, 132), "status": (42, 203, 300),
                            "policy": (42, 181, 300), "sub-label": (205, 113, 133), "undo-label": (42, 203, 132), "undo-value": (174, 203, 132)}[suffix]
        y = height - offset
    elif field.startswith("calculator-stats-"):
        index=int(field.removeprefix("calculator-stats-"))
        if not 0<=index<6:
            raise AssertionError("invalid exact statistics field")
        x,y,count=174,height-249+23*index,174
    elif field.startswith("calculator-summary-"):
        suffix = field.removeprefix("calculator-summary-")
        x, offset, count = (174,{"count":249,"min":226,"max":203,"total":180}[suffix],174)
        y=height-offset
    elif field.startswith("unit-formula-"):
        suffix=field.removeprefix("unit-formula-")
        if suffix=="policy":x,offset,count=42,157,306
        else:x,offset,count=174,{"before":249,"numerator":226,"denominator":203,"after":180}[suffix],174
        y=height-offset
    elif field.startswith("transform-recovery-"):
        suffix=field.removeprefix("transform-recovery-")
        x,offset,count={"current":(174,249,174),"next":(174,203,174),
                        "next-label":(42,203,124),"note":(42,157,306)}[suffix]
        y=height-offset
    elif field.startswith("percent-summary-"):
        suffix=field.removeprefix("percent-summary-")
        if suffix in ("base","input"):
            x,offset,count=150,{"base":249,"input":226}[suffix],132
        else:
            kind,slot=suffix.split("-")
            index=int(slot)
            if not 0<=index<5 or kind not in ("value","accuracy"):
                raise AssertionError("invalid percentage summary field")
            x,count=(150,132) if kind=="value" else (286,62)
            offset=203-index*23
        y=height-offset
    elif field.startswith("percent-review-"):
        suffix=field.removeprefix("percent-review-")
        x,offset,count={"base":(174,249,174),"input":(174,226,174),
                        "result":(174,203,174),"accuracy":(42,180,306),
                        "formula":(42,157,306)}[suffix]
        y=height-offset
    elif field.startswith("unit-review-"):
        suffix=field.removeprefix("unit-review-")
        x,offset,count=42,{"source":249,"input":226,"destination":203,"result":180,"accuracy":157}[suffix],306
        y=height-offset
    elif field.startswith("decimal-memory-"):
        suffix=field.removeprefix("decimal-memory-")
        x,offset,count={"register":(174,249,174),"input":(174,226,174),"next":(174,203,174),
                        "next-label":(42,203,124),"status":(42,203,306)}[suffix]
        y=height-offset
    elif field.startswith("decimal-ratio-"):
        suffix=field.removeprefix("decimal-ratio-")
        x,offset,count={"result":(174,249,174),"numerator":(174,226,174),"denominator":(174,203,174),
                        "remainder":(174,180,174),"remainder-den":(174,157,174),
                        "accuracy":(42,134,306),"units":(42,111,306)}[suffix]
        y=height-offset
    elif field.startswith("decimal-record-memory-"):
        suffix=field.removeprefix("decimal-record-memory-")
        x,offset,count={"register":(174,249,174),"record":(174,226,174),"next":(174,203,174),
                        "accuracy":(42,180,306),"note":(42,157,306),"next-label":(42,203,124)}[suffix]
        y=height-offset
    elif field.startswith("decimal-summary-"):
        suffix=field.removeprefix("decimal-summary-")
        if suffix=="policy":x,offset,count=42,134,306
        else:x,offset,count=174,{"count":249,"min":226,"max":203,"total":180,"truncated":157}[suffix],174
        y=height-offset
    elif field.startswith("decimal-stats-"):
        suffix=field.removeprefix("decimal-stats-")
        if suffix=="policy":x,offset,count=42,111,306
        else:
            index=int(suffix)
            if not 0<=index<6:raise AssertionError("invalid decimal exact statistic")
            x,offset,count=174,249-index*23,174
        y=height-offset
    elif field=="decimal-history-title":
        x,y,count=36,height-281,204
    elif field in ("decimal-history-recover-label","decimal-history-remove-label"):
        x,y,count=258,height-284,80
    elif field.startswith("decimal-history-"):
        suffix=field.removeprefix("decimal-history-")
        if suffix=="accuracy":
            x,offset,count=42,157,306
        else:
            x,offset,count=174,{"first":249,"operator":226,"second":203,"result":180}[suffix],174
        y=height-offset
    elif field.startswith("decimal-calc-"):
        suffix=field.removeprefix("decimal-calc-")
        x,offset,count={"title":(36,281,144),"first":(124,254,136),"operator":(268,254,80),
                        "value":(124,236,136),"status":(42,218,232),"point":(122,71,56),"unit-entry":(204,285,60)}[suffix]
        y=height-offset
    elif field.startswith("calculator-division-"):
        suffix=field.removeprefix("calculator-division-")
        if suffix in ("quotient","remainder","numerator","denominator"):
            x,offset,count=174,{"quotient":249,"remainder":226,"numerator":203,"denominator":180}[suffix],174
        else:
            x,offset,count={"decimal-mode":(42,157,306),"decimal-value":(42,134,306)}[suffix]
        y=height-offset
    elif field.startswith("calculator-history-"):
        suffix = field.removeprefix("calculator-history-")
        if suffix.startswith("row-"):
            row = int(suffix[4:])
            if not 0 <= row < 4:
                raise AssertionError("invalid calculator history row")
            x, offset, count = 42, 245 - 34 * row, 296
        else:
            x, offset, count = {"detail-title": (36, 281, 204), "first": (174, 250, 132), "operator": (174, 226, 132),
                                "second": (174, 202, 132), "result": (174, 178, 132),
                                "status": (42, 143, 300), "copy-policy": (42, 123, 132), "convert": (205, 123, 132), "empty": (42, 247, 300),
                                "confirm": (42, 249, 300), "retained": (42, 226, 300), "remove-record": (42, 226, 300), "remove-undo": (42, 65, 132),
                                "entry": (288, 280, 48)}[suffix]
        y = height - offset
    elif field.startswith("calculator-"):
        suffix = field.removeprefix("calculator-")
        x, offset, count = {"title": (36, 281, 120), "hint": (162, 281, 108), "mode": (168, 285, 92),
                            "first-label": (42, 254, 72), "first": (114, 254, 132), "operator": (260, 254, 84),
                            "value": (114, 236, 132), "status": (42, 218, 232), "clear-entry": (288, 218, 48)}[suffix]
        y = height - offset
    elif field.startswith("command-pin-"):
        x, offset, count = {"target": (42,249,300), "left": (42,192,144),
                            "right": (205,192,144), "effect": (42,108,300)}[field.removeprefix("command-pin-")]
        y = height - offset
    elif field.startswith("organizer-focus-"):
        suffix=field.removeprefix("organizer-focus-")
        x,offset,count={
            "files-live":(174,200,168),"term-live":(174,177,168),
            "files-next":(350,200,132),"term-next":(350,177,132),
            "files-state":(496,200,120),"term-state":(496,177,120),
            "status":(270,127,336),
        }[suffix]
        y=height-offset
    elif field.startswith("organizer-pair-"):
        suffix = field.removeprefix("organizer-pair-")
        x, offset, count = {
            "files-live": (174, 201, 168), "term-live": (174, 178, 168),
            "files-next": (368, 201, 192), "term-next": (368, 178, 192),
            "status": (42, 104, 336),
        }[suffix]
        y = height - offset
    elif field.startswith("organizer-placement-"):
        suffix = field.removeprefix("organizer-placement-")
        x, offset, count = {"live": (102, 104, 168), "next": (342, 104, 156),
                            "status": (42, 82, 360)}[suffix]
        y = height - offset
    elif field in ("organizer-review-live", "organizer-review-saved", "organizer-review-apply"):
        x = {"organizer-review-live": 174, "organizer-review-saved": 323,
             "organizer-review-apply": 472}[field]
        y, count = height - 246, 132
    elif field in ("recipe-slot-a", "recipe-slot-b"):
        x, y, count = (42 if field.endswith("-a") else 205), height - 231, 72
    elif field.startswith("recipe-compare-"):
        side,part=field.removeprefix("recipe-compare-").split("-")
        if side not in ("a","b"):
            raise AssertionError("invalid recipe comparison side")
        left=42 if side=="a" else 205
        dx,offset,count={"theme":(68,229,72),"accent":(48,209,60),
                         "wall":(0,189,144),"chrome":(0,169,144),
                         "dock":(0,149,144),"status":(0,108,132)}[part]
        x,y=left+dx,height-offset
    elif field.startswith("recipe-token-"):
        side, index = field.removeprefix("recipe-token-").split("-")
        if side not in ("a","b") or index not in tuple(map(str,range(6))):
            raise AssertionError("invalid recipe token field")
        x, y, count = (162 if side=="a" else 264), height-220+20*int(index), 72
    elif field.startswith("contrast-detail-"):
        side, part = field.removeprefix("contrast-detail-").split("-")
        if side not in ("base", "next"):
            raise AssertionError("invalid contrast detail side")
        x, y, count = (42 if side == "base" else 205), height - {"ink": 164, "fill": 145, "ratio": 126}[part], {"ink": 120, "fill": 132, "ratio": 72}[part]
    elif field.startswith("contrast-delta-"):
        suffix = field.removeprefix("contrast-delta-")
        if suffix == "header":
            x, y, count = 42, height - 249, 306
        else:
            part, index = suffix.split("-")
            x, count = {"role":(42,120),"value":(168,96),"pass":(266,82)}[part]
            y = height - 203 + 23 * int(index)
    elif field.startswith("contrast-summary-"):
        side, part = field.removeprefix("contrast-summary-").split("-")
        if side not in ("base", "next"):
            raise AssertionError("invalid contrast summary side")
        x, y, count = (42 if side == "base" else 205), height - {"count": 180, "role": 134, "ratio": 111}[part], 145
    elif field.startswith("contrast-review-"):
        suffix = field.removeprefix("contrast-review-")
        if suffix in ("scope", "threshold"):
            x, y, count = (42, height - 249, 192) if suffix == "scope" else (42, height - 96, 264)
        else:
            side, slot = suffix.split("-")
            if side not in ("base", "next") or not slot.isdigit() or not 0 <= int(slot) < 5:
                raise AssertionError("invalid contrast review cell")
            x, y, count = (180 if side == "base" else 266), height - 194 + 18 * int(slot), 72
    elif field == "appearance-session":
        x, y, count = 198, height - 281, 144
    elif field == "wallpaper-mode":
        x,y,count=205,height-231,105
    elif field == "wallpaper-position":
        x,y,count=310,height-231,36
    elif field == "palette-count":
        x, y, count = 42, height - 62, 180
    elif field == "palette-recent-detail":
        x, y, count = 42, height - 249, 300
    elif field == "palette-match-reason":
        x, y, count = 164, height - 190, 184
    elif field == "palette-review-effect":
        x, y, count = 42, height - 218, 300
    elif field == "palette-recovery-count":
        x, y, count = 42, height - 193, 300
    elif field == "palette-recovery-label":
        x, y, count = 42, height - 174, 300
    elif field == "status-tray-title":
        x, y, count = width - 418, 73, 300
    elif field in ("status-tray-detail", "status-tray-detail-wide"):
        x, y, count = width - 418, 110, (396 if field.endswith("-wide") else 300)
    elif field == "status-tray-badge":
        x, y, count = width - 108, 73, 58
    elif field in ("palette-refine-left", "palette-refine-right"):
        return (42 if field.endswith("left") else 205), height - 429, 144
    elif field.startswith("display-preset-"):
        suffix=field.removeprefix("display-preset-")
        if suffix in ("name","scope"):
            x,offset,count=(42,251,240) if suffix=="name" else (42,130,300)
        else:
            column,index=suffix.split("-")
            row=int(index)
            if column not in ("now","next") or not 0<=row<3:
                raise AssertionError("invalid display preset field")
            x,offset,count=(138 if column=="now" else 228),205-24*row,72
        y=height-offset
    elif field == "display-tools-grid":
        x, y, count = 42, height - 251, 108
    elif field == "display-tools-spot":
        x,y,count=162,height-251,132
    elif field == "display-tools-area":
        x,y,count=42,height-229,144
    elif field == "display-tools-undo":
        x, y, count = 198, height - 229, 144
    elif field == "display-tools-hint":
        x,y,count=42,height-213,216
    elif field == "display-tools-presets-label":
        x,y,count=42,height-62,180

    elif field == "app-search-clear":
        # Label ends at x=325; the separately checked Erase icon occupies
        # x=328..339 only when the shorter CLEAR label leaves room.
        x, y, count = 205, height - 205, 120
    elif field == "app-search-count":
        x, y, count = 260, height - 168, 72
    elif field == "app-search-no-match-hint":
        x, y, count = 42, height - 109, 300
    elif field == "app-query-cursor-hint":
        x, y, count = 236, height - 168, 24
    elif field == "palette-query-cursor-hint":
        x, y, count = 248, height - 249, 84
    elif field == "tour-search-back":
        x,y,count=42,height-205,48
    elif field == "palette-overflow-hint":
        x, y, count = 240, height - 249, 108
    elif field == "palette-visibility-result":
        x,y,count=42,height-217,204
    elif field in ("hindi-command-english","hindi-command-category"):
        x,y,count=(42,height-217,168) if field=="hindi-command-english" else (286,height-217,60)
    elif field in ("search-query", "search-files", "search-terminal"):
        search_y = {"search-query": 168, "search-files": 132, "search-terminal": 95}[field]
        x, y, count = 42, height - search_y, 192
    elif field == "launcher-tools":
        x, y, count = 274, height - 64, 60
    elif field.startswith("utility-"):
        x, y, count = {
            "utility-scope": (42, height - 251, 276),
            "utility-calculator": (42, height - 209, 144),
            "utility-calculator-description": (42, height - 187, 300),
            "utility-converter": (42, height - 159, 108),
            "utility-converter-description": (42, height - 137, 300),
            "utility-data-size": (42, height - 109, 108),
            "utility-data-size-description": (42, height - 87, 300),
            "utility-clear-policy": (42, height - 234, 300),
        }[field]
    elif field == "launcher-notes":
        x, y, count = 205, height - 95, 72
    elif field == "search-notes":
        x, y, count = 42, height - 64, 72
    elif field in ("launcher-title", "appearance-title", "search-title"):
        if field == "appearance-title":
            x, y, count = 36, height - 281, 156
        else:
            x, y, count = 36, height - (207 if field == "launcher-title" else 244), 168
    else:
        raise AssertionError("unknown graphical text field")
    if x < 0 or y < 0 or x + count > width or y + 14 > height:
        raise AssertionError("graphical text field exceeds framebuffer")
    return x, y, count


def verify_text_pixels(image: tuple[int, int, bytes], field: str, expected: str,
                       offset: tuple[int, int] = (0, 0), *,
                       require_clear_files_canvas: bool = False, document_face: bool = False) -> None:
    """Require exact glyph pixels and cleared trailing cells in a fresh shot.

    Callers acquire the shot only after a fresh physical-key acknowledgement.
    Comparing just changed pixels or a SAVED label cannot prove file readback.
    """
    x, y, count = text_field_bounds(image, field)
    x, y = x + offset[0], y + offset[1]
    if x < 0 or y < 0 or x + count > image[0] or y + 14 > image[1]:
        raise AssertionError("translated graphical text field exceeds framebuffer")
    pitch = 11 if field in ("calculator-memory-sub-label","converter-hex-bases","decimal-history-recover-label") else 12
    if not expected or not expected.isascii() or ((len(expected) - 1) * pitch + 10 if pitch == 11 else len(expected) * 12) > count:
        raise AssertionError("unsupported graphical text expectation")
    if document_face and (field!="terminal" or offset not in ((0,-58),(0,-38),(0,-19))):
        raise AssertionError("case-sensitive document face outside permitted rows")
    text = expected if document_face else expected.upper()
    glyphs = DOCUMENT_GLYPHS if document_face else GLYPHS
    if any(char not in glyphs for char in text):
        raise AssertionError("unsupported graphical glyph expectation")
    width, _, pixels = image
    white_ink = field in ("terminal", "files-browse-button", "dock-apps", "dock-terminal", "appearance-light", "appearance-dark",
                          "appearance-pearl", "appearance-aurora", "appearance-prism", "appearance-workgrid",
                          "settings-accessibility-contrast-title", "settings-about-contrast-title",
                          "settings-shortcuts-contrast-hint", "switcher-files-geometry-selected",
                          "switcher-terminal-geometry-selected", "organizer-drag-snap-on", "organizer-drag-lock-files-on", "drag-settings-snap-on", "drag-settings-files-locked", "drag-settings-term-locked")
    foreground = bytes((255, 255, 255) if white_ink else (36, 55, 84))
    if field.startswith(("dock-pins-swap-", "accent-detail-", "display-preset-", "overlap-detail-", "workspace-usage-", "layout-gap-", "layout-details-", "help-", "palette-refine-", "access-preset-", "organizer-placement-", "organizer-pair-", "organizer-focus-", "command-pin-", "calculator-", "decimal-calc-", "decimal-ratio-", "decimal-record-memory-", "decimal-summary-", "decimal-stats-", "decimal-history-", "decimal-memory-", "unit-review-", "unit-formula-", "percent-review-", "percent-summary-", "transform-recovery-", "converter-", "capacity-", "utility-", "placement-map-", "recipe-compare-", "recipe-token-", "contrast-review-", "contrast-detail-", "contrast-summary-", "contrast-delta-")) or field in (
            "launcher-title", "launcher-notes", "launcher-tools", "search-notes", "appearance-title", "tour-search-back",
            "appearance-session", "wallpaper-mode", "wallpaper-position", "style-compare-changes", "desktop-active-app",
            "desktop-resolution", "search-title", "search-query", "search-files", "search-terminal", "palette-visibility-result",
            "favorite-toggle", "favorite-undo", "favorite-order-position", "favorite-order-undo", "display-tools-grid", "display-tools-spot", "display-tools-area", "display-tools-undo", "display-tools-hint", "display-tools-presets-label", "app-search-clear", "app-search-count", "app-search-no-match-hint", "app-query-cursor-hint", "palette-query-cursor-hint", "palette-overflow-hint", "hindi-command-english", "hindi-command-category", "settings-title",
            "organizer-drag-snap-off", "organizer-drag-lock-files-off", "organizer-drag-reset", "drag-settings-snap-off", "drag-settings-range", "drag-settings-scope", "drag-settings-axis", "drag-settings-files-free", "drag-settings-term-free", "organizer-drag-strength", "organizer-drag-scope", "organizer-drag-axis", "organizer-visibility-files-state", "organizer-visibility-term-state", "organizer-visibility-history-status", "organizer-visibility-undo-files", "organizer-visibility-undo-term", "organizer-visibility-redo-files", "organizer-visibility-redo-term", "organizer-title", "organizer-review-title", "organizer-review-session", "organizer-review-map-button", "organizer-memory", "switcher-title", "switcher-footer",
            "switcher-files-geometry-open", "switcher-terminal-geometry-open", "layout-guide-mode",
            "palette-count", "palette-recent-detail", "palette-review-effect", "palette-match-reason", "palette-recovery-count", "palette-recovery-label", "status-tray-title", "status-tray-detail", "status-tray-detail-wide", "status-tray-badge", "organizer-review-live",
            "dock-pins-title", "dock-preset-title", "dock-pins-redo", "dock-pins-swap", "recipe-slot-a", "recipe-slot-b",
            "organizer-review-saved", "organizer-review-apply"):
        foreground = bytes((38, 53, 80))  # Crystal Light shell ink.
    files_canvas = bytes((247, 250, 255))
    for row in range(14):
        for column in range(count):
            character, inside = divmod(column, pitch)
            ink = (character < len(text) and inside < 10 and
                   glyphs[text[character]][row // 2] & (1 << (4 - inside // 2)) != 0)
            offset = ((y + row) * width + x + column) * 3
            pixel = pixels[offset:offset + 3]
            if (pixel == foreground) != ink:
                raise AssertionError(f"{field} pixels do not display exact {expected!r}")
            if require_clear_files_canvas and field != "terminal" and not ink and pixel != files_canvas:
                raise AssertionError(f"{field} has a stray pixel on the Crystal Light canvas")


def verify_document_text_pixels(image, expected: str, offset: tuple[int,int]) -> None:
    verify_text_pixels(image,"terminal",expected,offset,document_face=True)


DOCUMENT_SELECTION_RGB = bytes((40,85,122))

def verify_document_selection(image, expected: str, offset: tuple[int,int], mask:int) -> None:
    """Check every background pixel as well as the exact native glyphs."""
    verify_document_text_pixels(image,expected,offset)
    if mask<0 or mask>>22 or mask&1:
        raise AssertionError("invalid document selection expectation")
    x,y,_=text_field_bounds(image,"terminal")
    x+=offset[0];y+=offset[1]
    for col in range(22):
        glyph=DOCUMENT_GLYPHS[expected[col]] if col<len(expected) else [0]*7
        for dy in range(14):
            for dx in range(12):
                ink=dx<10 and glyph[dy//2]&(1<<(4-dx//2))
                if ink:continue
                selected=bool(mask&(1<<col))
                if (color_at(image,x+col*12+dx,y+dy)==DOCUMENT_SELECTION_RGB)!=selected:
                    raise AssertionError(f"document selection pixels differ at column {col+1}")


def verify_session_entry_title(image: tuple[int, int, bytes],
                               listing: tuple[int, int, bytes],
                               title: str, slot: int) -> None:
    """Bind the detail ordinal to the contiguous numbered rows of its list."""
    x, y, _ = text_field_bounds(listing, "status-tray-detail")
    ink = bytes((38, 53, 80))
    total = 0
    for i in range(4):
        glyph = GLYPHS[str(i + 1)]
        numbered = all(
            (color_at(listing, x + dx, y + i * 23 + dy) == ink)
            == bool(dx < 10 and glyph[dy // 2] & (1 << (4 - dx // 2)))
            for dy in range(14) for dx in range(12)
        )
        if numbered:
            if total != i:
                raise AssertionError("session history numbering has a gap")
            total += 1
    if not 1 <= slot <= total:
        raise AssertionError("session detail has no matching retained list entry")
    verify_text_pixels(image, "status-tray-title", f"{title}  ENTRY {slot}/{total}")


def free_work_area_pixels(width: int, height: int, rectangles: tuple) -> int:
    """Independent map oracle: clipped visible union, excluding shell chrome."""
    if width <= 0 or height <= 90 or len(rectangles) != 2:
        raise ValueError("invalid work-area geometry")
    clipped = []
    for x, y, w, h, minimized in rectangles:
        if w < 0 or h < 0:
            raise ValueError("negative window extent")
        if minimized:
            continue
        left, top = max(0, x), max(48, y)
        right, bottom = min(width, x + w), min(height - 42, y + h)
        if right > left and bottom > top:
            clipped.append((left, top, right, bottom))
    occupied = sum((r - l) * (b - t) for l, t, r, b in clipped)
    if len(clipped) == 2:
        a, b = clipped
        occupied -= max(0, min(a[2], b[2]) - max(a[0], b[0])) * max(0, min(a[3], b[3]) - max(a[1], b[1]))
    return width * (height - 90) - occupied


def verify_map_free(image, live: tuple, proposed: tuple | None) -> None:
    w, h = image[:2]
    for side, rectangles in (("live", live), ("proposed", proposed)):
        value = "NONE" if rectangles is None else str(free_work_area_pixels(w, h, rectangles))
        verify_text_pixels(image, "placement-map-free-" + side, "FREE PX " + value)


def verify_layout_review_header(image: tuple[int,int,bytes]) -> None:
    # The session badge now shares the header with the new map button.
    # Check all three independent text fields, including trailing title cells.
    verify_text_pixels(image, "organizer-review-title", "LAYOUT REVIEW")
    verify_text_pixels(image, "organizer-review-session", "SESSION ONLY")
    verify_text_pixels(image, "organizer-review-map-button", "COMPARE MAP")


def verify_dock_pin_label(frame: tuple[int, int, bytes], right: bool, label: str) -> None:
    """Check every glyph and trailing cell within the real 139px pin lane.

    Native pins have four pixels of padding on each side. A label whose
    normal 12px pitch exceeds the 131px usable width uses 11px condensed
    pitch, with the same 10px-wide glyph and 14px height. Do not accept
    truncated labels or merely a changed frame.
    """
    width, height, _ = frame
    x, y = width - 326 + (158 if right else 13), height - 194
    usable = 139 - 8
    if not label or any(char not in GLYPHS for char in label):
        raise AssertionError("unsupported dock pin glyph expectation")
    pitch = 12 if len(label) * 12 <= usable else 11
    if (len(label) - 1) * pitch + 10 > usable:
        raise AssertionError("dock pin label does not fit its hit target")
    for dy in range(14):
        for dx in range(132):  # Preserve all original checked trailing pixels.
            index, local = divmod(dx, pitch)
            lit = index < len(label) and local < 10 and GLYPHS[label[index]][dy // 2] & (1 << (4 - local // 2))
            if (color_at(frame, x + dx, y + dy) == bytes((38, 53, 80))) != bool(lit):
                raise AssertionError(f"dock pin text does not display {label!r}")


def type_named_command(session: QemuSession, command: str) -> None:
    # Every HMP token comes from this fixed map; reject the entire string
    # before injecting anything. '=' is needed by the bounded put command.
    if not command or any(c not in "abcdefghijklmnopqrstuvwxyz0123456789 =" for c in command):
        raise AssertionError("unsupported physical named-file command")
    for char in command:
        if char in "=0123456789":
            start = len(session.output)
            session.hmp(f"sendkey {'equal' if char == '=' else char} 80")
            session.until(ACK, 20, since=start)
            if SHUTDOWN.encode() in session.output[start:]:
                raise AssertionError("named editor input escaped into shutdown")
        else:
            acknowledged_key(session, "spc" if char == " " else char)


def verify_listing(output: bytes, since: int, expected: set[str]) -> None:
    prefix = b"IndianOS user: R055 Terminal directory: "
    lines = output[since:].replace(b"\r", b"").split(b"\n")[:-1]
    for line in lines:
        if line.startswith(prefix):
            tokens = line[len(prefix):].decode("ascii").split(" ")
            if len(tokens) == len(expected) and set(tokens) == expected:
                return
    raise AssertionError("no fresh complete selected-directory result")


def verify_guard(original: bytes, actual: bytes) -> None:
    if len(original) != TOTAL * 512 or len(actual) != len(original):
        raise AssertionError("GPT desktop fixture geometry changed")
    begin, end = START * 512, (START + COUNT) * 512
    if actual[:begin] != original[:begin] or actual[end:] != original[end:]:
        raise AssertionError("desktop wrote outside the explicitly selected partition")


def verify_boot_stack(output: bytes) -> None:
    lines = output.replace(b"\r", b"").split(b"\n")[:-1]
    if lines.count(BOOT_STACK) != 1:
        raise AssertionError("boot lacks one complete stack-request acknowledgment")


def verify_irq_ingress(output: bytes, since: int) -> None:
    if not 0 <= since < len(output):
        raise AssertionError("invalid fresh physical ingress boundary")
    lines = output[since:].replace(b"\r", b"").split(b"\n")[:-1]
    if any(lines.count(marker) != 1 for marker in IRQ_INGRESS):
        raise AssertionError("physical desktop lacks fresh IRQ1/IRQ12 queued-input evidence")
    for delivered, queued in ((IRQ_INGRESS[0], IRQ_INGRESS[2]),
                              (IRQ_INGRESS[1], IRQ_INGRESS[3])):
        if lines.index(delivered) >= lines.index(queued):
            raise AssertionError("decoded physical input preceded its real interrupt")


def verify_frame_publication(output: bytes, since: int = 0,
                             geometry: tuple[int, int] | None = None) -> list[dict[str, int]]:
    """Require ordered native commit, measured work and ring-3 publication.

    These records are mandatory alongside independent screenshot oracles. They
    do not substitute for pixels, and a containing diagnostic is never evidence.
    """
    if not 0 <= since < len(output):
        raise AssertionError("invalid frame publication boundary")
    lines = output[since:].replace(b"\r", b"").split(b"\n")[:-1]
    state = 0
    measurements = []
    metric = re.compile(rb"IndianOS user: desktop PID4 frame metrics cycles=0x([0-9a-f]{16}) "
                        rb"calls=0x([0-9a-f]{16}) pixels=0x([0-9a-f]{16})")
    for line in lines:
        if FRAME_PRESENTED in line:
            if line != FRAME_PRESENTED or state != 0:
                raise AssertionError("frame presentation is prefixed, duplicated or out of order")
            state = 1
        elif FRAME_METRICS in line:
            match = metric.fullmatch(line)
            if match is None or state != 1:
                raise AssertionError("frame cost lacks exact fresh native measurements")
            cycles, calls, pixels = (int(value, 16) for value in match.groups())
            if (cycles == 0 or calls == 0 or not 640 * 480 <= pixels <= 1600 * 1600
                    or calls > 1600 * 32 + 128):
                raise AssertionError("frame cost has impossible work or unbounded call count")
            if geometry is not None:
                width, height = geometry
                if not 640 <= width <= 1600 or not 480 <= height <= 1600 or pixels != width * height:
                    raise AssertionError("frame cost does not cover the actual framebuffer")
                if calls > height * 32 + 128:
                    raise AssertionError("frame transport exceeded its bounded per-row cost")
            measurements.append(dict(cycles=cycles, calls=calls, pixels=pixels))
            state = 2
        elif FRAME_PUBLISHED in line:
            if line != FRAME_PUBLISHED or state != 2:
                raise AssertionError("ring-3 publication preceded complete measured presentation")
            state = 0
    if not measurements or state != 0:
        raise AssertionError("frame publication is missing, stale or incomplete")
    return measurements


def retain_frame_cost(session: QemuSession, path: Path,
                      geometry: tuple[int, int]) -> None:
    output = bytes(session.output)
    records = verify_frame_publication(output, 0, geometry)
    seconds = session.ready_observed - session.boot_started
    if not math.isfinite(seconds) or seconds <= 0:
        raise AssertionError("startup wall-clock sample is invalid")
    path.write_text(json.dumps(dict(schema=2, startup_seconds=seconds,
                                    viewport=list(geometry), serial_bytes=len(output),
                                    serial_sha256=hashlib.sha256(output).hexdigest(),
                                    frames=records), indent=2) + "\n")


def verify_retained_startup_cost(cost: dict, output: bytes,
                                 geometry: tuple[int, int]) -> None:
    """Replay the measured frame list from the exact pre-input serial prefix.

    The wall-clock time is a host observation, not a guest cycle conversion
    or a bare-metal benchmark. A prefix digest binds the measurement to this
    boot's retained serial log; the screenshot supplies independent geometry.
    """
    if not isinstance(cost, dict) or cost.get("schema") != 2:
        raise AssertionError("startup cost schema is missing or obsolete")
    seconds = cost.get("startup_seconds")
    if type(seconds) not in (int, float) or not math.isfinite(seconds) or seconds <= 0:
        raise AssertionError("startup wall-clock sample is invalid")
    boundary = cost.get("serial_bytes")
    if type(boundary) is not int or not 0 < boundary <= len(output):
        raise AssertionError("startup cost has invalid serial boundary")
    prefix = output[:boundary]
    if cost.get("serial_sha256") != hashlib.sha256(prefix).hexdigest():
        raise AssertionError("startup cost serial prefix digest differs")
    lines = prefix.replace(b"\r", b"").split(b"\n")[:-1]
    if lines.count(READY.encode()) != 1 or PHYSICAL.encode() in prefix:
        raise AssertionError("startup cost must be measured after readiness and before physical input")
    if cost.get("viewport") != list(geometry):
        raise AssertionError("startup cost viewport differs from initial screenshot")
    records = verify_frame_publication(prefix, 0, geometry)
    frames = cost.get("frames")
    if (not isinstance(frames, list) or any(
            not isinstance(frame, dict) or any(type(value) is not int for value in frame.values())
            for frame in frames) or frames != records):
        raise AssertionError("startup cost frames differ from exact serial measurements")


def verify_runtime(output: bytes, shutdown_at: int) -> None:
    if not 0 < shutdown_at < len(output):
        raise AssertionError("invalid normal-desktop shutdown evidence boundary")
    # Require complete records: a truncated line or a containing diagnostic is
    # not evidence that a native service actually reached the transition.
    lines = output.replace(b"\r", b"").split(b"\n")[:-1]
    # The physical console echoes Q before the shutdown syscall logs its
    # result. Accept that single known echo, never an arbitrary log prefix.
    lines = [line[1:] if line == b"q" + DURABLE_SHUTDOWN.encode() else line for line in lines]
    for marker in (COMPOSITOR, LIFECYCLE_READY, READY, DURABLE_SHUTDOWN, STOPPED):
        if lines.count(marker.encode()) != 1:
            raise AssertionError("desktop lifecycle lacks an exact one-shot transition")
    if b"FATAL" in output or any(marker in output for marker in FORBIDDEN):
        raise AssertionError("normal desktop used a provisioning or console profile")
    if (b"restarting retired service session" in output or
            b"restart budget exhausted" in output):
        raise AssertionError("healthy desktop unexpectedly restarted")
    if COMPOSITOR.encode() not in output or READY.encode() not in output:
        raise AssertionError("normal desktop did not start four independent services")
    prefix = output[:shutdown_at]
    verify_frame_publication(prefix)
    if (COMPOSITOR.encode() not in prefix or READY.encode() not in prefix or
            prefix.find(COMPOSITOR.encode()) > prefix.find(READY.encode())):
        raise AssertionError("desktop advertised ready before compositor service")
    startup = prefix[:prefix.find(READY.encode())]
    lifecycle = startup.find(LIFECYCLE_READY.encode())
    if not 0 <= startup.find(COMPOSITOR.encode()) < lifecycle:
        raise AssertionError("kernel readiness preceded compositor readiness")
    if any(marker not in startup for marker in TERMINAL_AUTHORITY):
        raise AssertionError("Terminal startup lacks actual syscall authority negative controls")
    verify_pixel_startup(startup)
    for pid in (1, 2, 3, 4):
        for state in ("READY", "DISPATCHED"):
            if f"IndianOS: PID {pid} {state}".encode() not in prefix:
                raise AssertionError("desktop readiness lacks actual process execution")
        if startup.find(f"IndianOS: PID {pid} DISPATCHED".encode()) > lifecycle:
            raise AssertionError("kernel readiness preceded actual service execution")
    tail = output[shutdown_at:]
    synced = tail.find(b"desktop selected volume synchronized")
    armed = tail.find(DURABLE_SHUTDOWN.encode())
    shutdown = tail.find(SHUTDOWN.encode())
    if armed < 0 or synced < 0 or shutdown < 0 or not armed < synced < shutdown:
        raise AssertionError("desktop shutdown preceded a verified storage barrier")
    for pid in (1, 2, 3, 4):
        exited = f"IndianOS: PID {pid} EXITED".encode()
        reaped = f"IndianOS: PID {pid} REAPED".encode()
        if lines.count(exited) != 1 or lines.count(reaped) != 1:
            raise AssertionError("normal desktop did not reclaim every service")
        if not armed < tail.find(exited) < tail.find(reaped) < tail.find(STOPPED.encode()):
            raise AssertionError("normal desktop exited outside its durable shutdown sequence")
    if b"FAULTED" in output or b"service exited before durable shutdown" in output:
        raise AssertionError("healthy desktop contained a critical service failure")


def verify_suspended_editor(before: tuple[int, int, bytes], after: tuple[int, int, bytes],
                            output: bytes, since: int) -> None:
    marker = b"IndianOS user: desktop Terminal editor suspended outside keyboard focus"
    if not 0 <= since < len(output):
        raise AssertionError("invalid suspended-editor evidence boundary")
    lines = output[since:].replace(b"\r", b"").split(b"\n")[:-1]
    lines = [line[1:] if line == b"z" + marker else line for line in lines]
    if lines.count(marker) != 1:
        raise AssertionError("Files focus did not suspend Terminal keyboard delivery")
    if ACK.encode() in output[since:] or SHUTDOWN.encode() in output[since:]:
        raise AssertionError("unfocused editor received a key or initiated shutdown")
    if before != after:
        raise AssertionError("unfocused editor input changed the framebuffer")


def verify_editor_authority(output: bytes, since: int) -> None:
    if not 0 <= since < len(output):
        raise AssertionError("invalid editor-authority evidence boundary")
    tail = output[since:]
    lines = tail.replace(b"\r", b"").split(b"\n")[:-1]
    for marker in (b"IndianOS user: desktop Terminal unsolicited filesystem mutation denied",
                   b"IndianOS user: desktop broker denied filesystem request outside submitted Enter"):
        if lines.count(marker) != 1:
            raise AssertionError("editor startup lacks fresh unsolicited-mutation denial")
    if any(marker in tail for marker in (COMMITTED.encode(), NAMED_COMMIT.encode(), PERSISTED.encode())):
        raise AssertionError("unsolicited editor startup mutation was committed")


def verify_pointer_ack(output: bytes, since: int, x: int, y: int, buttons: int) -> None:
    if (not all(isinstance(value, int) for value in (x, y, buttons)) or
            not 0 <= x < 1600 or not 0 <= y < 1600 or buttons not in range(4) or
            not 0 <= since < len(output)):
        raise AssertionError("invalid physical pointer acknowledgment boundary")
    expected = (f"IndianOS user: desktop physical pointer x=0x{x:08x} "
                f"y=0x{y:08x} buttons=0x{buttons:08x}").encode()
    lines = output[since:].replace(b"\r", b"").split(b"\n")[:-1]
    if lines.count(expected) != 1 or any(expected in line and line != expected for line in lines):
        raise AssertionError("physical pointer lacks one fresh exact presented state")
    # An asynchronous client repaint can already be in flight when HMP
    # samples the serial byte boundary. Validate its entire ordered receipt
    # as context, but never count that earlier presentation as input evidence.
    # The pointer's own complete frame must BEGIN at or after this boundary.
    receipt = output.index(expected, since)
    if receipt and output[receipt - 1:receipt] != b"\n":
        raise AssertionError("physical pointer acknowledgment is not an exact serial line")
    before = output[:receipt]
    prior = before.rfind(FRAME_PRESENTED, 0, since)
    start = before.rfind(b"\n", 0, prior if prior >= 0 else since) + 1
    verify_frame_publication(before, start)
    fresh = before.find(FRAME_PRESENTED, since)
    if fresh < 0 or (fresh and before[fresh - 1:fresh] != b"\n"):
        raise AssertionError("physical pointer lacks a fresh frame presentation")


def await_pointer(session: QemuSession, x: int, y: int, buttons: int, since: int) -> None:
    # This is the production broker's post-presentation input observation,
    # not a timing estimate. Wait for the exact final packet before another
    # button transition or screendump can race it.
    expected = (f"IndianOS user: desktop physical pointer x=0x{x:08x} "
                f"y=0x{y:08x} buttons=0x{buttons:08x}")
    session.until(expected, 20, since=since)
    end = bytes(session.output).find(expected.encode(), since) + len(expected)
    session.until("\n", 20, since=end)
    verify_pointer_ack(bytes(session.output), since, x, y, buttons)


def move_pointer(session: QemuSession, previous: tuple[int, int], target: tuple[int, int],
                 buttons: int = 0) -> None:
    # Keep each emulated physical transfer within a signed Set-1 mouse
    # packet's range. Large HMP batches can exhaust the device queue before
    # the guest has presented all intermediate packets.
    x, y = previous
    while (x, y) != target:
        dx = max(-100, min(100, target[0] - x))
        dy = max(-100, min(100, target[1] - y))
        since = len(session.output)
        session.hmp(f"mouse_move {dx} {dy}")
        x, y = x + dx, y + dy
        await_pointer(session, x, y, buttons, since)


def verify_app_search_clear(image: tuple[int, int, bytes], undo: bool) -> None:
    """Check both the complete text lane and the independent trailing icon."""
    verify_text_pixels(image, "app-search-clear", "UNDO CLEAR" if undo else "CLEAR")
    # First-party erase.svg has this fixed 12x12 authored mask. The longer
    # Undo Clear label leaves no icon lane; require all-clear padding then.
    erase = (0x000, 0x000, 0x040, 0x0a0, 0x310, 0x418,
             0x224, 0x1c2, 0x184, 0x078, 0x780, 0x000)
    ink, background = bytes((38, 53, 80)), bytes((215, 224, 255))
    for dy, bits in enumerate(erase):
        for dx in range(12):
            expected = ink if not undo and bits & (1 << dx) else background
            if color_at(image, 328 + dx, image[1] - 204 + dy) != expected:
                raise AssertionError("App Search Clear/Undo Clear trailing glyph mismatch")


def utility_pointer_park(size: tuple[int, int]) -> tuple[int, int]:
    """Adjacent free space for the native command/utility panel pixel checks."""
    width, height = size
    if width < 640 or height < 480:
        raise AssertionError("unsupported native utility framebuffer")
    # The command and utility panels end at x=360; leave twenty pixels of
    # margin for the normal ten-pixel cursor arms. Stay clear of the top
    # active-app label and bottom dock. No button is pressed here.
    return 380, height - 140


def verify_utility_icon(image: tuple[int, int, bytes], name: str, *, hub: bool = False) -> None:
    """Require the entire native glyph, including its clear padding."""
    patterns = {
        "calculator": (214, (0x000,0x3fc,0x204,0x2f4,0x204,0x3fc,0x294,0x204,0x294,0x204,0x3fc,0x000)),
        "converter": (164, (0x000,0x080,0x100,0x7fc,0x100,0x080,0x010,0x008,0x3fe,0x008,0x010,0x000)),
        "data-size": (114, (0x000,0x01e,0x012,0x01e,0x0fe,0x082,0x0fe,0x000,0x7fe,0x402,0x7fe,0x000)),
    }
    if name not in patterns:
        raise AssertionError("unknown native utility icon")
    bottom, rows = patterns[name]
    x, top = (328, image[1] - bottom + 6) if hub else (268, image[1] - 222 + 8)
    ink, background = bytes((38, 53, 80)), bytes((215, 224, 255))
    for dy, bits in enumerate(rows):
        for dx in range(12):
            if color_at(image, x + dx, top + dy) != (ink if bits & (1 << dx) else background):
                raise AssertionError(f"native {name} icon did not match the selected utility")


def pointer_button(session: QemuSession, position: tuple[int, int], buttons: int) -> None:
    since = len(session.output)
    session.hmp(f"mouse_button {buttons}")
    await_pointer(session, position[0], position[1], buttons, since)


def physical_focus(session: QemuSession, previous: tuple[int, int], target: tuple[int, int],
                   app: str) -> tuple[int, int]:
    # HMP relative motion enters the emulated 8042 auxiliary port. The guest
    # must route it through PID1 IPC and PID4's hit testing before acknowledging.
    start = len(session.output)
    move_pointer(session, previous, target)
    pointer_button(session, target, 1)
    pointer_button(session, target, 0)
    session.until("IndianOS user: desktop physical focus: " + app, 20, since=start)
    return target


def frame_region(image: tuple[int, int, bytes], bounds: tuple[int, int, int, int]) -> bytes:
    width, height, pixels = image
    left, top, right, bottom = bounds
    if (len(pixels) != width * height * 3 or
            not 0 <= left < right <= width or not 0 <= top < bottom <= height):
        raise AssertionError("invalid framebuffer evidence region")
    return b"".join(pixels[(y * width + left) * 3:(y * width + right) * 3]
                    for y in range(top, bottom))


def verify_minimize_restore(before: tuple[int, int, bytes], minimized: tuple[int, int, bytes],
                            restored: tuple[int, int, bytes]) -> None:
    if before[:2] != minimized[:2] or before[:2] != restored[:2]:
        raise AssertionError("window lifecycle changed framebuffer dimensions")
    width, height = before[:2]
    # This client strip is outside Files, titlebars and the stationary pointer.
    bounds = (width - 160, height - 180, width - 80, height - 100)
    original = frame_region(before, bounds)
    if frame_region(minimized, bounds) == original:
        raise AssertionError("minimized Terminal still occupies its client region")
    if frame_region(restored, bounds) != original:
        raise AssertionError("restored Terminal did not recover its retained client pixels")


def pointer_window_acceptance(session: QemuSession, folder: Path, index: int,
                              initial: tuple[int, int, bytes]) -> None:
    width, height = initial[:2]
    expected = "HELLO INDIANOS" if index == 0 else PAYLOAD
    physical_key(session, "2", "R031.1 user switched to Terminal app",
                 folder, index, 20, initial, True)
    # Capture Files' titlebar, move it, release, then move without a press.
    # Exact translated file glyphs prove window movement rather than cursor
    # repaint; their stable position after release proves capture ended.
    physical_focus(session, (width // 2, height // 2), (100, 90), "Files")
    pointer_button(session, (100, 90), 1)
    move_pointer(session, (100, 90), (140, 110), 1)
    pointer_button(session, (140, 110), 0)
    moved = session.shot(folder / f"desktop-{index}-pointer-drag.ppm")
    verify_text_pixels(moved, "files-note", expected, (40, 20))
    move_pointer(session, (140, 110), (180, 150))
    released = session.shot(folder / f"desktop-{index}-pointer-release.ppm")
    verify_text_pixels(released, "files-note", expected, (40, 20))
    move_pointer(session, (180, 150), (140, 110))
    pointer_button(session, (140, 110), 1)
    move_pointer(session, (140, 110), (100, 90), 1)
    pointer_button(session, (100, 90), 0)
    center = (width // 2, height // 2)
    move_pointer(session, (100, 90), center)
    restored = session.shot(folder / f"desktop-{index}-pointer-drag-restored.ppm")
    verify_text_pixels(restored, "files-note", expected)
    # The native Files title now has its own minimize control while the
    # existing rightmost tile action stays in the same hit rectangle.
    files_width = min(max(width * 49 // 100, 338), 786, width - 80)
    minimize_files=(45 + files_width - 45, 91)
    move_pointer(session, center, minimize_files)
    hovered=session.shot(folder / f"desktop-{index}-files-title-hover.ppm")
    if color_at(hovered,minimize_files[0]-7,97)!=bytes((247,159,60)):
        raise AssertionError("Released pointer did not show the native Files title-control cue")
    verify_text_pixels(hovered,"desktop-active-app","FILES ACTIVE")
    verify_action_tooltip(hovered,max(8,min(minimize_files[0]-120,width-248)),110,"MINIMIZE FILES")
    move_pointer(session,minimize_files,center)
    if session.shot(folder / f"desktop-{index}-files-title-hover-cleared.ppm")!=restored:
        raise AssertionError("Leaving the title control changed the actual Files desktop")
    move_pointer(session,center,minimize_files)
    pointer_button(session, minimize_files, 1)
    pointer_button(session, minimize_files, 0)
    files_hidden=session.shot(folder / f"desktop-{index}-files-title-minimized.ppm")
    verify_text_pixels(files_hidden,"desktop-active-app","TERMINAL ACTIVE")
    if color_at(files_hidden,49,76)==color_at(restored,49,76):
        raise AssertionError("Files title minimize did not remove the Files frame")
    files_dock=(145,height-25)
    physical_focus(session,minimize_files,files_dock,"Files")
    move_pointer(session,files_dock,center)
    files_visible=session.shot(folder / f"desktop-{index}-files-title-restored.ppm")
    if files_visible!=restored:
        raise AssertionError("Files Dock restore did not recover the exact prior desktop and client")
    acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
    visible = session.shot(folder / f"desktop-{index}-before-minimize.ppm")
    terminal_height = min(max(height * 50 // 100, 294), 822, height - 110)
    title = (width - 100, height - terminal_height - 50)
    move_pointer(session, center, title)
    pointer_button(session, title, 1)
    acknowledged_key(session, "m", "R031.1 Terminal minimized")
    # Minimize cancels the captured title drag, even with the button held.
    displaced = (title[0] + 40, title[1] + 20)
    move_pointer(session, title, displaced, 1)
    minimized = session.shot(folder / f"desktop-{index}-minimized.ppm")
    verify_text_pixels(minimized, "files-note", expected)
    pointer_button(session, displaced, 0)
    acknowledged_key(session, "r", "R031.1 Terminal restored")
    restored = session.shot(folder / f"desktop-{index}-restored.ppm")
    verify_minimize_restore(visible, minimized, restored)
    if index == 0:
        files_tile = (145, height - 25)
        terminal_tile = (280, height - 25)
        physical_focus(session, displaced, files_tile, "Files")
        minimize = (width - 57, height - terminal_height - 49)
        move_pointer(session, files_tile, minimize)
        pointer_button(session, minimize, 1)
        pointer_button(session, minimize, 0)
        dock_minimized = session.shot(folder / "desktop-0-dock-minimized.ppm")
        physical_focus(session, minimize, terminal_tile, "Terminal")
        dock_restored = session.shot(folder / "desktop-0-dock-restored.ppm")
        verify_minimize_restore(visible, dock_minimized, dock_restored)
        apps_tile = (65, height - 25)
        move_pointer(session, terminal_tile, apps_tile)
        probe = (25, height - 222)
        closed_color = color_at(dock_restored, *probe)
        pointer_button(session, apps_tile, 1)
        pointer_button(session, apps_tile, 0)
        move_pointer(session, apps_tile, center)
        apps_open = session.shot(folder / "desktop-0-apps-click-open.ppm")
        if color_at(apps_open, *probe) != bytes((247, 249, 255)) or color_at(apps_open, *probe) == closed_color:
            raise AssertionError("dock Apps click did not render the launcher panel")
        verify_text_pixels(apps_open, "dock-apps", "CLOSE")
        marker = (23, height - 11)
        if color_at(apps_open, *marker) != bytes((255, 255, 255)):
            raise AssertionError("Open launcher is not marked on the dock")
        move_pointer(session, center, apps_tile)
        pointer_button(session, apps_tile, 1)
        pointer_button(session, apps_tile, 0)
        move_pointer(session, apps_tile, center)
        apps_closed = session.shot(folder / "desktop-0-apps-click-closed.ppm")
        if color_at(apps_closed, *probe) != closed_color:
            raise AssertionError("second dock Apps click did not dismiss the launcher panel")
        verify_text_pixels(apps_closed, "dock-apps", "A APPS")
        if color_at(apps_closed, *marker) != bytes((83, 65, 145)):
            raise AssertionError("Dismissed launcher kept a dock marker")
        for app, tile in (("Files", files_tile), ("Terminal", terminal_tile)):
            acknowledged_key(session, "a", "R031.1 application launcher OPEN")
            physical_focus(session, center, tile, app)
            move_pointer(session, tile, center)
            focused = session.shot(folder / f"desktop-0-apps-dock-{app.lower()}-dismiss.ppm")
            if color_at(focused, *probe) != closed_color:
                raise AssertionError(f"Dock selection of {app} left the Apps panel open")
            verify_text_pixels(focused, "dock-apps", "A APPS")
            verify_text_pixels(focused, "desktop-active-app", f"{app.upper()} ACTIVE")
            verify_text_pixels(focused, "desktop-resolution", f"{width} X {height}")
            px, py = center
            if (color_at(focused, px, py) != bytes((255, 255, 255)) or
                    color_at(focused, px + 8, py) != bytes((247, 159, 60)) or
                    color_at(focused, px + 8, py + 3) != bytes((16, 19, 28))):
                raise AssertionError("Desktop pointer lost its visible outline or hit point")
        if width >= 720:
            exercise_tiled_windows(session, folder, center, expected, focused, terminal_height)
    else:
        move_pointer(session, displaced, center)


def exercise_tiled_windows(session: QemuSession, folder: Path, center: tuple[int, int],
                           note: str, baseline: tuple[int, int, bytes], terminal_height: int) -> None:
    width, height = baseline[:2]
    floating_w = min(max(width * 49 // 100, 338), 786, width - 80)
    terminal_x, terminal_y = width - floating_w - 36, height - terminal_height - 65
    files_button = (45 + floating_w - 21, 91)
    left_x = (width - 2 * floating_w - 12) // 2
    right_x = left_x + floating_w + 12
    terminal_restore = (right_x + floating_w - 45, 76)
    terminal_client = frame_region(baseline, (terminal_x + 90, terminal_y + 70,
                                              terminal_x + 150, terminal_y + 98))

    # One physical round trip covers both title controls. The reciprocal
    # Terminal-to-tile / Files-to-restore path is also exercised by Rust tests.
    move_pointer(session, center, files_button)
    since = len(session.output)
    pointer_button(session, files_button, 1)
    # Move while holding the original title control. Neither new window
    # may drift or be toggled a second time from the held button.
    move_pointer(session, files_button, center, 1)
    pointer_button(session, center, 0)
    tiled = session.shot(folder / "desktop-0-files-tile.ppm")
    if b"PID 4 EXITED" in session.output[since:]:
        raise AssertionError("Tile caused the compositor to restart")
    verify_text_pixels(tiled, "files-note", note, (left_x - 45, -15))
    if terminal_client != frame_region(tiled, (right_x + 90, 130, right_x + 150, 158)):
        raise AssertionError("Tiling changed Terminal's native client pixels")
    if color_at(tiled, left_x, 61) != bytes((255, 255, 255)):
        raise AssertionError("Files did not use the bounded left tile")
    if color_at(tiled, right_x, 61) != bytes((255, 255, 255)):
        raise AssertionError("Terminal did not use the bounded right tile")
    if color_at(tiled, right_x - 1, 61) == bytes((255, 255, 255)):
        raise AssertionError("The tiled title bars overlap their reserved gap")
    move_pointer(session, center, terminal_restore)
    pointer_button(session, terminal_restore, 1)
    pointer_button(session, terminal_restore, 0)
    move_pointer(session, terminal_restore, center)
    restored = session.shot(folder / "desktop-0-terminal-tile-restored.ppm")
    verify_text_pixels(restored, "files-note", note, require_clear_files_canvas=True)
    for bounds in ((45, 75, 45 + floating_w, 110),
                   (terminal_x, terminal_y, terminal_x + floating_w, terminal_y + 35)):
        if frame_region(restored, bounds) != frame_region(baseline, bounds):
            raise AssertionError("Restoring tile layout did not recover the exact title bounds")


def pointer_focus_acceptance(session: QemuSession, folder: Path, index: int,
                             editing: tuple[int, int, bytes]) -> tuple[int, int, bytes]:
    # Keep CAT pending while Files owns focus. An erroneously delivered Z
    # changes the command to CATZ and cannot produce the exact readback below.
    type_command(session, "cat")
    width, height = editing[:2]
    pointer = physical_focus(session, (width // 2, height // 2), (100, 135), "Files")
    focused = settled_frame(session, folder / f"desktop-{index}-pointer-files.ppm")
    changed(editing, focused, "physical pointer Files focus")
    since = len(session.output)
    session.hmp("sendkey z 80")
    session.until("desktop Terminal editor suspended outside keyboard focus", 20, since=since)
    blocked = settled_frame(session, folder / f"desktop-{index}-pointer-key-blocked.ppm")
    verify_suspended_editor(focused, blocked, bytes(session.output), since)
    physical_focus(session, pointer, (width - 100, height - 150), "Terminal")
    restored = session.shot(folder / f"desktop-{index}-pointer-terminal.ppm")
    changed(blocked, restored, "physical pointer Terminal focus")
    submitted = acknowledged_key(session, "ret")
    expected = "HELLO INDIANOS" if index == 0 else PAYLOAD
    readback = "IndianOS user: R051 Terminal readback: " + expected
    session.until(readback, 20, since=submitted)
    session.drain_serial(0.1)
    exact_terminal_line(bytes(session.output), submitted, readback)
    result = session.shot(folder / f"desktop-{index}-pointer-pending-readback.ppm")
    verify_text_pixels(result, "terminal", expected)
    verify_text_pixels(result, "files-note", expected)
    return result



NOTES_HELP_TOPICS = (
    ("NOTES HELP 1 OF 6 BACK", "N NEW B BROWSE", "O OPEN BY NAME"),
    ("NOTES HELP 2 OF 6 BACK", "R RECENT P FAVORITES", "ENTER OPENS CHOSEN"),
    ("NOTES HELP 3 OF 6 BACK", "ENTER SAVES CHANGES", "UP COPIES OPEN NOTE"),
    ("NOTES HELP 4 OF 6 BACK", "DOWN REVIEWS CHANGES", "REVIEW T OPENS TOOLS"),
    ("NOTES HELP 5 OF 6 BACK", "TAB THEN S SHELVES", "S SHELF SESSION ONLY"),
    ("NOTES HELP 6 OF 6 BACK", "V REVIEW SAVED TEXT", "ENTER CHECKS READBACK"),
)


def verify_notes_help_topic(frame, topic: int) -> None:
    if not 1 <= topic <= len(NOTES_HELP_TOPICS):
        raise AssertionError("unknown Notes Help topic")
    for label, offset in zip(NOTES_HELP_TOPICS[topic-1], (-58, -38, -19)):
        verify_text_pixels(frame, "terminal", label, (0, offset))


def exercise_notes_help_topics(session: QemuSession, shot) -> None:
    """Check every physical digit shortcut using the existing fixed digit map."""
    for topic in range(2, len(NOTES_HELP_TOPICS)+1):
        key = str(topic)
        type_named_command(session, key)
        verify_notes_help_topic(shot("help-topic-"+key), topic)


def exercise_graphical_notes(session: QemuSession, folder: Path, boot_index: int) -> None:
    """Create a real named note on disk, then reopen it in the form after reboot."""
    def shot(state: str) -> tuple[int, int, bytes]:
        return settled_frame(session, folder / f"desktop-{boot_index}-notes-{state}.ppm")

    if boot_index == 0:
        type_named_command(session, "help notes")
        acknowledged_key(session, "ret")
        verify_text_pixels(shot("terminal-entry-help"), "terminal", "TYPE NOTES FOR EDITOR")
    acknowledged_key(session, "tab")  # Leave the existing command line intact until explicitly closed.
    verify_text_pixels(shot("idle-notes-shortcut"), "terminal", "TERMINAL READY N NOTES")
    starting = acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    if boot_index == 0:
        acknowledged_key(session, "up", "desktop Apps keyboard focus advanced")  # Tools
        acknowledged_key(session, "up", "desktop Apps keyboard focus advanced")  # Notes
        visible = shot("apps-entry")
        verify_text_pixels(visible, "launcher-notes", "NOTES")
        if not launcher_has_focus(visible, 203, visible[1] - 104):
            raise AssertionError("Apps did not focus the Notes entry")
    else:
        acknowledged_key(session, "s", "desktop Apps search opened")
        for key in "not":
            acknowledged_key(session, key, "desktop Apps search query acknowledged")
        listing = shot("apps-search")
        verify_text_pixels(listing, "search-query", "NOT")
        verify_text_pixels(listing, "search-files", "NOTES")
    launched = acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    session.until("desktop Notes opened from launcher", 20, since=launched)
    verify_text_pixels(shot("menu"), "terminal", "HOME CANVAS NOTES", (0, -58))
    for forbidden in (NAMED_COMMIT.encode(), b"desktop Notes received complete shared names",
                      b"desktop broker read named selected-volume file"):
        if forbidden in session.output[starting:]:
            raise AssertionError("Launching Notes read or modified storage before explicit input")
    if boot_index == 0:
        acknowledged_key(session, "h")
        verify_text_pixels(shot("help-first"), "terminal", "NOTES HELP 1 OF 6 BACK", (0, -58))
        # Actual digits jump directly while arrows remain available. The
        # reference must never dispatch a filesystem or editor transaction.
        help_start=len(session.output)
        exercise_notes_help_topics(session, shot)
        acknowledged_key(session, "down")
        verify_text_pixels(shot("help-last"), "terminal", "NOTES HELP 6 OF 6 BACK", (0,-58))
        acknowledged_key(session, "up")
        verify_text_pixels(shot("help-copy"), "terminal", "NOTES HELP 5 OF 6 BACK", (0,-58))
        acknowledged_key(session, "1")
        verify_text_pixels(shot("help-first-again"), "terminal", "NOTES HELP 1 OF 6 BACK", (0,-58))
        acknowledged_key(session, "ret")
        verify_text_pixels(shot("help-returned"), "terminal", "HOME CANVAS NOTES", (0,-58))
        for forbidden in (NAMED_COMMIT.encode(), b"desktop Notes received complete shared names",
                          b"desktop broker read named selected-volume file"):
            if forbidden in session.output[help_start:]:
                raise AssertionError("Notes Help dispatched storage while browsing")
    else:
        acknowledged_key(session, "r")
        verify_text_pixels(shot("recents-empty-after-reboot"), "terminal", "NO RECENT NOTES", (0, -38))
        acknowledged_key(session, "tab")
        acknowledged_key(session, "p")
        verify_text_pixels(shot("favorites-empty-after-reboot"), "terminal", "NO FAVORITE NOTES", (0, -38))
        acknowledged_key(session, "tab")
    if boot_index == 0:
        acknowledged_key(session, "n")
        type_named_command(session, "tmp")
    else:
        listed = b"desktop Notes received complete shared names"
        acknowledged_key(session, "b")
        verify_text_pixels(shot("browse-confirm"), "terminal", "BROWSE SHARED FILES", (0, -58))
        if listed in session.output[starting:]:
            raise AssertionError("Opening Notes or choosing Browse listed before physical Enter")
        listing = acknowledged_key(session, "ret")
        session.until(listed.decode(), 20, since=listing)
        catalog = shot("catalog")
        verify_text_pixels(catalog, "terminal", "FIND SHARED NOTES BACK", (0, -58))
        verify_text_pixels(catalog, "terminal", "a", (0, -38))
        acknowledged_key(session, "i")
        verify_text_pixels(shot("catalog-options"), "terminal", "BROWSE OPTIONS", (0, -58))
        acknowledged_key(session, "s")
        verify_text_pixels(shot("catalog-reversed"), "terminal", "02 OF 02", (0, -38))
        acknowledged_key(session, "ret")  # Options must never read a note.
        acknowledged_key(session, "tab")
        verify_text_pixels(shot("catalog-selection-kept"), "terminal", "a", (0, -38))
        acknowledged_key(session, "h")
        verify_text_pixels(shot("catalog-first"), "terminal", "readme", (0, -38))
        acknowledged_key(session, "e")
        verify_text_pixels(shot("catalog-last"), "terminal", "a", (0, -38))
        for key in ("f", "e", "a", "ret", "i", "m"):
            acknowledged_key(session, key)
        verify_text_pixels(shot("catalog-prefix-empty"), "terminal", "00 OF 00", (0, -38))
        acknowledged_key(session, "q")
        verify_text_pixels(shot("catalog-active-rules"), "terminal", "ACTIVE BROWSE RULES", (0, -58))
        verify_text_pixels(shot("catalog-active-filter"), "terminal", "ea", (0, -38))
        # Prior contains search selects readme; reviewing is not opening.
        acknowledged_key(session, "p")
        previous_rules = shot("catalog-prior-rules")
        verify_text_pixels(previous_rules, "terminal", "PRIOR BROWSE RULES", (0, -58))
        verify_text_pixels(previous_rules, "terminal", "ea", (0, -38))
        verify_text_pixels(previous_rules, "terminal", "CONTAINS Z TO A", (0, -19))
        acknowledged_key(session, "d")
        previous_target = shot("catalog-prior-target")
        verify_text_pixels(previous_target, "terminal", "BROWSE RESTORE TARGET", (0, -58))
        verify_text_pixels(previous_target, "terminal", "readme", (0, -38))
        verify_text_pixels(previous_target, "terminal", "01 OF 01", (0, -19))
        acknowledged_key(session, "ret")
        verify_text_pixels(shot("catalog-prior-inert"), "terminal", "readme", (0, -38))
        acknowledged_key(session, "tab")
        verify_text_pixels(shot("catalog-prior-cancel"), "terminal", "PREFIX Z TO A", (0, -19))
        acknowledged_key(session, "c")
        verify_text_pixels(shot("catalog-default-rules"), "terminal", "NO NAME FILTER", (0, -38))
        for key in ("p", "d"):
            acknowledged_key(session, key)
        empty_target = shot("catalog-prior-empty-target")
        verify_text_pixels(empty_target, "terminal", "NO MATCHING FILES", (0, -38))
        verify_text_pixels(empty_target, "terminal", "00 OF 00", (0, -19))
        acknowledged_key(session, "u")
        verify_text_pixels(shot("catalog-prior-applied"), "terminal", "ea", (0, -38))
        # Preserve the existing direct reset and undo journey too.
        for key in ("c", "u"):
            acknowledged_key(session, key)
        verify_text_pixels(shot("catalog-undo-filter"), "terminal", "ea", (0, -38))
        acknowledged_key(session, "tab")
        verify_text_pixels(shot("catalog-undo-no-match"), "terminal", "00 OF 00", (0, -38))
        for key in ("m", "s", "tab", "c"):
            acknowledged_key(session, key)
        acknowledged_key(session, "f")
        for key in ("e", "a", "ret"):
            acknowledged_key(session, key)
        filtered = shot("catalog-filtered")
        verify_text_pixels(filtered, "terminal", "FIND SHARED NOTES BACK", (0, -58))
        verify_text_pixels(filtered, "terminal", "readme", (0, -38))
        for key in ("i", "q", "p", "x"):
            acknowledged_key(session, key)
        verify_text_pixels(shot("catalog-prior-forgotten"), "terminal", "PRIOR RULES FORGOT")
        for key in ("u", "tab", "tab"):
            acknowledged_key(session, key)
        verify_text_pixels(shot("catalog-forget-keeps-filter"), "terminal", "readme", (0, -38))
        for key in ("f", "backspace", "backspace", "z", "z", "ret"):
            acknowledged_key(session, key)
        missing = shot("catalog-no-match")
        verify_text_pixels(missing, "terminal", "NO MATCHING FILES", (0, -38))
        acknowledged_key(session, "o")
        verify_text_pixels(shot("catalog-open-by-name"), "terminal", "OPEN NOTE NAME", (0, -58))
        acknowledged_key(session, "a")
        acknowledged_key(session, "tab")
        verify_text_pixels(shot("catalog-return"), "terminal", "NO MATCHING FILES", (0, -38))
        acknowledged_key(session, "c")
        verify_text_pixels(shot("catalog-restored"), "terminal", "a", (0, -38))
        acknowledged_key(session, "o")
        verify_text_pixels(shot("catalog-name-retry"), "terminal", "OPEN NOTE NAME", (0, -58))
        acknowledged_key(session, "a")  # The next physical Enter opens saved note A.
        if session.output[starting:].count(listed) != 1:
            raise AssertionError("Local search must not send another directory request")
        named_read = b"desktop broker read named selected-volume file"
        if named_read in session.output[starting:]:
            raise AssertionError("Browsing or filtering opened a note without physical Enter")
    start = acknowledged_key(session, "ret")
    if boot_index != 0:
        session.until(named_read.decode(), 20, since=start)
    field = shot("editor")
    verify_text_pixels(field, "terminal", "NOTE TEXT", (0, -58))
    if boot_index == 0:
        if NAMED_COMMIT.encode() in session.output[start:]:
            raise AssertionError("Accepting the draft name wrote a file before Save")
        # Exercise the new editor through real keyboard events without
        # replacing the separate physical-Enter storage acceptance below.
        type_named_command(session, "viole")
        acknowledged_key(session, "down")
        verify_text_pixels(shot("workbench"), "terminal", "NOTES EDIT TOOLS", (0, -58))
        for key in ("h", "i", "x", "tab"):
            acknowledged_key(session, key)
        verify_text_pixels(shot("workbench-insert"), "terminal", "xviole", (0, -38))
        acknowledged_key(session, "u")
        verify_text_pixels(shot("workbench-undo"), "terminal", "viole", (0, -38))
        acknowledged_key(session, "y")
        verify_text_pixels(shot("workbench-redo"), "terminal", "xviole", (0, -38))
        acknowledged_key(session, "u")
        review_start = len(session.output)
        acknowledged_key(session, "j")
        unavailable = shot("history-no-undo")
        verify_text_pixels(unavailable, "terminal", "UNDO DRAFT PREVIEW", (0, -58))
        verify_text_pixels(unavailable, "terminal", "NO SNAPSHOT", (0, -38))
        acknowledged_key(session, "ret")  # Missing snapshot is inert.
        acknowledged_key(session, "y")
        preview = shot("history-redo-preview")
        verify_text_pixels(preview, "terminal", "REDO DRAFT PREVIEW", (0, -58))
        verify_text_pixels(preview, "terminal", "xviole", (0, -38))
        acknowledged_key(session, "d")
        compare = shot("history-redo-difference")
        verify_text_pixels(compare, "terminal", "REDO DRAFT DIFFERENCE", (0, -58))
        verify_text_pixels(compare, "terminal", "viole", (0, -38))
        verify_text_pixels(compare, "terminal", "xviole", (0, -19))
        verify_text_pixels(compare, "terminal", "FIRST DIFF COL 01  I")
        acknowledged_key(session, "i")
        inspected = shot("history-inspect-first")
        verify_text_pixels(inspected, "terminal", "HISTORY DIFF INSPECT", (0, -58))
        verify_text_pixels(inspected, "terminal", "DIFF 01/06 COL 01", (0, -38))
        verify_text_pixels(inspected, "terminal", "CUR 76 TARGET 78 HEX", (0, -19))
        acknowledged_key(session, "e")
        last_diff = shot("history-inspect-last")
        verify_text_pixels(last_diff, "terminal", "DIFF 06/06 COL 06", (0, -38))
        verify_text_pixels(last_diff, "terminal", "CUR -- TARGET 65 HEX", (0, -19))
        acknowledged_key(session, "ret")
        verify_text_pixels(shot("history-inspect-inert"), "terminal", "DIFF 06/06 COL 06", (0, -38))
        acknowledged_key(session, "tab")
        acknowledged_key(session, "ret")  # Diff never applies an edit.
        verify_text_pixels(shot("history-difference-inert"), "terminal", "REDO DRAFT DIFFERENCE", (0, -58))
        for key in ("tab", "tab"):
            acknowledged_key(session, key)
        verify_text_pixels(shot("history-canceled"), "terminal", "viole", (0, -38))
        for key in ("j", "y", "ret"):
            acknowledged_key(session, key)
        verify_text_pixels(shot("history-redone"), "terminal", "xviole", (0, -38))
        for key in ("j", "f", "d"):
            acknowledged_key(session, key)
        verify_text_pixels(shot("history-entry-difference"), "terminal", "ENTRY DRAFT DIFFERENCE", (0, -58))
        for key in ("tab", "ret"):  # Explicitly apply the original entry draft.
            acknowledged_key(session, key)
        verify_text_pixels(shot("history-entry-restored"), "terminal", "viole", (0, -38))
        if NAMED_COMMIT.encode() in session.output[review_start:]:
            raise AssertionError("Draft history preview/apply submitted storage")
        acknowledged_key(session, "2")
        verify_text_pixels(shot("workbench-cleanup"), "terminal", "UPPERCASE PREVIEW", (0, -58))
        acknowledged_key(session, "tab")
        type_named_command(session, "3")
        verify_text_pixels(shot("workbench-counts"), "terminal", "USED 05 FREE 15", (0, -38))
        acknowledged_key(session, "down")
        verify_text_pixels(shot("workbench-composition"), "terminal", "LETTERS 05 DIGITS 00", (0, -38))
        acknowledged_key(session, "tab")
        find_started = len(session.output)
        type_named_command(session, "5")
        type_named_command(session, "abcdefghijklmnopqrstu")
        rejected = shot("find-overflow")
        verify_text_pixels(rejected, "terminal", "FIND IN DRAFT", (0, -58))
        verify_text_pixels(rejected, "terminal", "abcdefghijklmnopqrst", (0, -38))
        verify_text_pixels(rejected, "terminal", "MAX 20 USE BACKSPACE")
        acknowledged_key(session, "ret")
        verify_text_pixels(shot("find-overflow-enter"), "terminal", "MAX 20 USE BACKSPACE")
        acknowledged_key(session, "backspace")
        restored_query = shot("find-overflow-recovered")
        verify_text_pixels(restored_query, "terminal", "abcdefghijklmnopqrst", (0, -38))
        verify_text_pixels(restored_query, "terminal", "ENTER FIND TAB BACK")
        acknowledged_key(session, "tab")
        verify_text_pixels(shot("find-overflow-cancel"), "terminal", "viole", (0, -38))
        type_named_command(session, "5")
        type_named_command(session, "io")
        query = shot("find-query")
        verify_text_pixels(query, "terminal", "FIND IN DRAFT", (0, -58))
        verify_text_pixels(query, "terminal", "io", (0, -38))
        acknowledged_key(session, "ret")
        results = shot("find-result")
        verify_text_pixels(results, "terminal", "FIND RESULTS", (0, -58))
        verify_text_pixels(results, "terminal", "01/01 COL 02 CI", (0, -19))
        acknowledged_key(session, "c")
        verify_text_pixels(shot("find-case"), "terminal", "01/01 COL 02 CS", (0, -19))
        acknowledged_key(session, "ret")
        cursor = shot("find-cursor")
        verify_text_pixels(cursor, "terminal", "COL 02 USED 05/20", (0, -19))
        verify_text_pixels(cursor, "terminal", "viole", (0, -38))
        for key in ("i", "x", "tab"):
            acknowledged_key(session, key)
        verify_text_pixels(shot("find-insert"), "terminal", "vxiole", (0, -38))
        acknowledged_key(session, "u")
        verify_text_pixels(shot("find-undo"), "terminal", "viole", (0, -38))
        # Copy and cut are private to Edit Tools; paste is separately undoable.
        type_named_command(session, "6")
        acknowledged_key(session, "down")
        acknowledged_key(session, "down")
        selection = shot("clip-selection")
        verify_text_pixels(selection, "terminal", "SELECT DRAFT RANGE", (0, -58))
        verify_text_pixels(selection, "terminal", "io", (0, -38))
        verify_text_pixels(selection, "terminal", "COL 02-03 LEN 02", (0, -19))
        acknowledged_key(session, "i")
        counts=shot("clip-selection-counts")
        verify_text_pixels(counts,"terminal","RANGE WORDS 01",(0,-58))
        verify_text_pixels(counts,"terminal","LETTERS 02 DIGITS 00",(0,-38))
        verify_text_pixels(counts,"terminal","SPACES 00 SYMBOLS 00",(0,-19))
        acknowledged_key(session,"tab")
        verify_text_pixels(shot("clip-selection-counts-return"),"terminal","COL 02-03 LEN 02",(0,-19))
        acknowledged_key(session, "x")
        verify_text_pixels(shot("clip-cut"), "terminal", "vle", (0, -38))
        acknowledged_key(session, "u")
        type_named_command(session, "6")
        acknowledged_key(session, "down")
        acknowledged_key(session, "down")
        acknowledged_key(session, "y")
        acknowledged_key(session, "v")
        pasted = shot("clip-pasted")
        verify_text_pixels(pasted, "terminal", "vioiole", (0, -38))
        verify_text_pixels(pasted, "terminal", "PASTED INTO DRAFT")
        acknowledged_key(session, "u")
        verify_text_pixels(shot("clip-undo"), "terminal", "viole", (0, -38))
        acknowledged_key(session,"c")
        paste_preview=shot("clip-paste-preview")
        verify_text_pixels(paste_preview,"terminal","PASTE DRAFT PREVIEW",(0,-58))
        verify_text_pixels(paste_preview,"terminal","vioiole",(0,-38))
        verify_text_pixels(paste_preview,"terminal","CLIP 02 AT COL 04",(0,-19))
        acknowledged_key(session,"tab")
        verify_text_pixels(shot("clip-paste-preview-cancel"),"terminal","viole",(0,-38))
        for key in ("c","ret"):
            acknowledged_key(session,key)
        verify_text_pixels(shot("clip-paste-preview-applied"),"terminal","vioiole",(0,-38))
        acknowledged_key(session,"u")
        verify_text_pixels(shot("clip-paste-preview-undo"),"terminal","viole",(0,-38))
        # A valid whole-draft replacement of 20 characters must not appear
        # in the preview if the user actually typed a twenty-first byte.
        type_named_command(session, "5")
        type_named_command(session, "viole")
        for key in ("ret","a"):acknowledged_key(session,key)
        type_named_command(session,"abcdefghijklmnopqrstu")
        rejected_replace=shot("replace-all-overflow")
        verify_text_pixels(rejected_replace,"terminal","REPLACE ALL MATCHES",(0,-58))
        verify_text_pixels(rejected_replace,"terminal","abcdefghijklmnopqrst",(0,-38))
        verify_text_pixels(rejected_replace,"terminal","MAX 20 USE BACKSPACE")
        acknowledged_key(session,"ret")
        verify_text_pixels(shot("replace-all-overflow-enter"),"terminal","MAX 20 USE BACKSPACE")
        acknowledged_key(session,"backspace")
        recovered_replace=shot("replace-all-overflow-recovered")
        verify_text_pixels(recovered_replace,"terminal","abcdefghijklmnopqrst",(0,-38))
        verify_text_pixels(recovered_replace,"terminal","ENTER PREVIEW TAB BACK")
        acknowledged_key(session,"ret")
        recovered_preview=shot("replace-all-overflow-preview")
        verify_text_pixels(recovered_preview,"terminal","REPLACE ALL PREVIEW",(0,-58))
        verify_text_pixels(recovered_preview,"terminal","abcdefghijklmnopqrst",(0,-38))
        for key in ("tab","tab","tab"):acknowledged_key(session,key)
        verify_text_pixels(shot("replace-all-overflow-cancel"),"terminal","viole",(0,-38))
        # Replace just the selected match; preview and cancel must not edit or save.
        type_named_command(session, "5")
        type_named_command(session, "io")
        for key in ("ret", "r"):
            acknowledged_key(session, key)
        type_named_command(session, "ea")
        acknowledged_key(session, "ret")
        preview = shot("replace-preview")
        verify_text_pixels(preview, "terminal", "REPLACEMENT PREVIEW", (0, -58))
        verify_text_pixels(preview, "terminal", "veale", (0, -38))
        verify_text_pixels(preview, "terminal", "DRAFT ONLY NOT SAVED")
        for key in ("tab", "tab", "tab"):
            acknowledged_key(session, key)
        verify_text_pixels(shot("replace-cancel"), "terminal", "viole", (0, -38))
        type_named_command(session, "5")
        type_named_command(session, "io")
        for key in ("ret", "r"):
            acknowledged_key(session, key)
        type_named_command(session, "ea")
        for key in ("ret", "ret"):
            acknowledged_key(session, key)
        applied = shot("replace-applied")
        verify_text_pixels(applied, "terminal", "NOTES EDIT TOOLS", (0, -58))
        verify_text_pixels(applied, "terminal", "veale", (0, -38))
        verify_text_pixels(applied, "terminal", "MATCH REPLACED")
        acknowledged_key(session, "u")
        verify_text_pixels(shot("replace-undo"), "terminal", "viole", (0, -38))
        # Match inspection, edge navigation and replace-all are draft-only.
        # Create two separated occurrences in the temporary draft.
        for key in ("e", "i"):
            acknowledged_key(session, key)
        type_named_command(session, " io")
        acknowledged_key(session, "tab")
        type_named_command(session, "5")
        type_named_command(session, "io")
        acknowledged_key(session, "ret")
        acknowledged_key(session, "w")
        verify_text_pixels(shot("find-whole-word"), "terminal", "01/01 COL 07 CI W", (0, -19))
        acknowledged_key(session, "w")
        for key in ("l", "m"):
            acknowledged_key(session, key)
        match = shot("find-match-inspect")
        verify_text_pixels(match, "terminal", "SELECTED DRAFT MATCH", (0, -58))
        verify_text_pixels(match, "terminal", "io", (0, -38))
        verify_text_pixels(match, "terminal", "02/02 COL 07 CI", (0, -19))
        acknowledged_key(session,"s")
        selected_match=shot("find-match-range")
        verify_text_pixels(selected_match,"terminal","SELECT DRAFT RANGE",(0,-58))
        verify_text_pixels(selected_match,"terminal","io",(0,-38))
        verify_text_pixels(selected_match,"terminal","COL 07-08 LEN 02",(0,-19))
        acknowledged_key(session,"tab")
        match_return=shot("find-match-range-cancel")
        verify_text_pixels(match_return,"terminal","SELECTED DRAFT MATCH",(0,-58))
        verify_text_pixels(match_return,"terminal","02/02 COL 07 CI",(0,-19))
        for key in ("tab", "h", "a"):
            acknowledged_key(session, key)
        type_named_command(session, "ea")
        acknowledged_key(session, "ret")
        preview_all = shot("replace-all-preview")
        verify_text_pixels(preview_all, "terminal", "REPLACE ALL PREVIEW", (0, -58))
        verify_text_pixels(preview_all, "terminal", "veale ea", (0, -38))
        verify_text_pixels(preview_all, "terminal", "02 MATCHES NOT SAVED", (0, -19))
        acknowledged_key(session, "tab")
        verify_text_pixels(shot("replace-all-cancel"), "terminal", "REPLACE ALL MATCHES", (0, -58))
        acknowledged_key(session, "ret")
        acknowledged_key(session, "ret")
        verify_text_pixels(shot("replace-all-applied"), "terminal", "ALL MATCHES REPLACED")
        acknowledged_key(session, "u")
        verify_text_pixels(shot("replace-all-undo"), "terminal", "viole io", (0, -38))
        # Restore original draft before continuing existing tests.
        acknowledged_key(session, "e")
        for _ in range(3):
            acknowledged_key(session, "b")
        verify_text_pixels(shot("replace-all-restored"), "terminal", "viole", (0, -38))
        def edit_key(key: str) -> None:
            # Reuse the fixed physical digit mapping and require a fresh Terminal ACK.
            if key in ("0", "3", "6", "7", "8", "9"):
                type_named_command(session, key)
            else:
                acknowledged_key(session, key)

        # Preview and restore a private checkpoint after making a new edit.
        for key in ("h", "7", "s"):
            edit_key(key)
        checkpoint = shot("checkpoint-kept")
        verify_text_pixels(checkpoint, "terminal", "DRAFT CHECKPOINT", (0, -58))
        verify_text_pixels(checkpoint, "terminal", "viole", (0, -38))
        verify_text_pixels(checkpoint, "terminal", "COL 01 USED 05/20", (0, -19))
        for key in ("tab", "i", "x", "tab", "7", "tab"):
            edit_key(key)
        verify_text_pixels(shot("checkpoint-cancel"), "terminal", "xviole", (0, -38))
        for key in ("7", "ret"):
            edit_key(key)
        restored = shot("checkpoint-restored")
        verify_text_pixels(restored, "terminal", "NOTES EDIT TOOLS", (0, -58))
        verify_text_pixels(restored, "terminal", "viole", (0, -38))
        verify_text_pixels(restored, "terminal", "CHECKPOINT RESTORED")
        acknowledged_key(session, "u")
        verify_text_pixels(shot("checkpoint-undo"), "terminal", "xviole", (0, -38))
        acknowledged_key(session, "y")
        # Word actions preview the effect before touching the draft.
        for key in ("h", "8", "d"):
            edit_key(key)
        duplicate = shot("word-duplicate-preview")
        verify_text_pixels(duplicate, "terminal", "DUPLICATE WORD PREVIEW", (0, -58))
        verify_text_pixels(duplicate, "terminal", "viole viole", (0, -38))
        acknowledged_key(session, "tab")
        canceled = shot("word-duplicate-canceled")
        verify_text_pixels(canceled, "terminal", "DRAFT WORD TOOLS", (0, -58))
        for key in ("d", "ret"):
            acknowledged_key(session, key)
        applied = shot("word-duplicated")
        verify_text_pixels(applied, "terminal", "viole viole", (0, -38))
        verify_text_pixels(applied, "terminal", "WORD DUPLICATED")
        for key in ("9","e"):
            edit_key(key)
        last=shot("word-navigation-last")
        verify_text_pixels(last,"terminal","WORD 02 OF 02 COL 07",(0,-19))
        acknowledged_key(session,"h")
        first=shot("word-navigation-first")
        verify_text_pixels(first,"terminal","WORD 01 OF 02 COL 01",(0,-19))
        acknowledged_key(session,"tab")
        verify_text_pixels(shot("word-navigation-edge-cancel"),"terminal","viole viole",(0,-38))
        for key in ("u", "8", "x"):
            edit_key(key)
        verify_text_pixels(shot("word-delete-preview"), "terminal", "DELETE WORD PREVIEW", (0, -58))
        acknowledged_key(session, "ret")
        verify_text_pixels(shot("word-deleted"), "terminal", "WORD DELETED")
        acknowledged_key(session, "u")
        verify_text_pixels(shot("word-undo"), "terminal", "viole", (0, -38))
        for key in ("h", "9"):
            edit_key(key)
        navigator = shot("word-navigator")
        verify_text_pixels(navigator, "terminal", "DRAFT WORD NAVIGATOR", (0, -58))
        verify_text_pixels(navigator, "terminal", "WORD 01 OF 01 COL 01", (0, -19))
        acknowledged_key(session, "s")
        word_selection = shot("word-navigation-selected")
        verify_text_pixels(word_selection, "terminal", "SELECT DRAFT RANGE", (0, -58))
        verify_text_pixels(word_selection, "terminal", "viole", (0, -38))
        acknowledged_key(session, "tab")
        verify_text_pixels(shot("word-navigation-selection-cancel"), "terminal", "WORD 01 OF 01 COL 01", (0, -19))
        acknowledged_key(session, "ret")
        verify_text_pixels(shot("word-navigation-jump"), "terminal", "CURSOR AT WORD")
        for key in ("0", "3"):
            edit_key(key)
        separator = shot("separator-preview")
        verify_text_pixels(separator, "terminal", "SEPARATOR PREVIEW", (0, -58))
        verify_text_pixels(separator, "terminal", ": viole", (0, -38))
        for key in ("ret", "u", "h", "i"):
            acknowledged_key(session, key)
        type_named_command(session, "two ")
        for key in ("tab", "h", "8", "s"):
            edit_key(key)
        swap = shot("word-swap-preview")
        verify_text_pixels(swap, "terminal", "SWAP WORDS PREVIEW", (0, -58))
        verify_text_pixels(swap, "terminal", "viole two", (0, -38))
        acknowledged_key(session, "ret")
        verify_text_pixels(shot("word-swap-applied"), "terminal", "WORDS SWAPPED")
        for key in ("u", "h", "8", "x", "ret"):
            edit_key(key)
        verify_text_pixels(shot("word-swap-restored-draft"), "terminal", "viole", (0, -38))
        # Delete a selected range without touching the session clipboard.
        for key in ("e","6","up","up","d"):
            edit_key(key)
        delete=shot("range-delete-preview")
        verify_text_pixels(delete,"terminal","DELETE RANGE PREVIEW",(0,-58))
        verify_text_pixels(delete,"terminal","vio",(0,-38))
        edit_key("tab")
        verify_text_pixels(shot("range-delete-cancel"),"terminal","le",(0,-38))
        for key in ("d","ret"):
            edit_key(key)
        verify_text_pixels(shot("range-delete-applied"),"terminal","vio",(0,-38))
        edit_key("u")
        verify_text_pixels(shot("range-delete-undo"),"terminal","viole",(0,-38))
        # Range edits are previews until accepted and must stay in the draft.
        for key in ("e", "6", "h", "u"):
            edit_key(key)
        range_case = shot("range-uppercase-preview")
        verify_text_pixels(range_case, "terminal", "RANGE UPPERCASE", (0, -58))
        verify_text_pixels(range_case, "terminal", "VIOLE", (0, -38))
        for key in ("ret", "u", "h", "i"):
            edit_key(key)
        type_named_command(session, "  ")
        for key in ("tab", "6", "h", "s"):
            edit_key(key)
        range_space = shot("range-compact-preview")
        verify_text_pixels(range_space, "terminal", "RANGE COMPACT SPACES", (0, -58))
        verify_text_pixels(range_space, "terminal", " viole", (0, -38))
        for key in ("ret", "u", "h", "x", "x", "i", "x", "tab", "7", "d"):
            edit_key(key)
        checkpoint_diff = shot("checkpoint-difference")
        verify_text_pixels(checkpoint_diff, "terminal", "CHECKPOINT DIFFERENCE", (0, -58))
        verify_text_pixels(checkpoint_diff, "terminal", "xviole", (0, -38))
        verify_text_pixels(checkpoint_diff, "terminal", "viole", (0, -19))
        verify_text_pixels(checkpoint_diff, "terminal", "FIRST DIFF COL 01  I")
        edit_key("i")
        checkpoint_inspect = shot("checkpoint-inspect-first")
        verify_text_pixels(checkpoint_inspect, "terminal", "CHECKPOINT DIFF LIST", (0, -58))
        verify_text_pixels(checkpoint_inspect, "terminal", "DIFF 01/06 COL 01", (0, -38))
        verify_text_pixels(checkpoint_inspect, "terminal", "CUR 78 TARGET 76 HEX", (0, -19))
        edit_key("e")
        checkpoint_last = shot("checkpoint-inspect-last")
        verify_text_pixels(checkpoint_last, "terminal", "DIFF 06/06 COL 06", (0, -38))
        verify_text_pixels(checkpoint_last, "terminal", "CUR 65 TARGET -- HEX", (0, -19))
        edit_key("ret")
        verify_text_pixels(shot("checkpoint-inspect-inert"), "terminal", "DIFF 06/06 COL 06", (0, -38))
        edit_key("tab")
        for key in ("ret", "u"):
            edit_key(key)
        verify_text_pixels(shot("range-and-diff-restored-draft"), "terminal", "viole", (0, -38))
        if NAMED_COMMIT.encode() in session.output[find_started:]:
            raise AssertionError("Notes edit tools submitted storage before the separate Save")
        for key in ("e", "i", "x", "tab", "ret"):
            acknowledged_key(session, key)
        draft = shot("unsaved")
        verify_text_pixels(draft, "terminal", G1_DRAFT, (0, -38))
        verify_text_pixels(draft, "files-directory", "f:readme ")
        shelf_start = acknowledged_key(session, "tab")
        acknowledged_key(session, "s")
        verify_text_pixels(shot("draft-shelved"), "terminal", "DRAFT SHELVED")
        acknowledged_key(session, "s")
        shelf = shot("draft-shelf-preview")
        verify_text_pixels(shelf, "terminal", "DRAFT SHELF       BACK", (0, -58))
        verify_text_pixels(shelf, "terminal", G1_DRAFT, (0, -38))
        verify_text_pixels(shelf, "terminal", "tmp", (0, -19))
        acknowledged_key(session, "ret")  # Preview is not a read or save.
        acknowledged_key(session, "c")
        clear_shelf = shot("draft-shelf-clear-confirm")
        verify_text_pixels(clear_shelf, "terminal", "CLEAR DRAFT SHELF", (0, -58))
        verify_text_pixels(clear_shelf, "terminal", G1_DRAFT, (0, -38))
        verify_text_pixels(clear_shelf, "terminal", "tmp", (0, -19))
        acknowledged_key(session, "tab")
        verify_text_pixels(shot("draft-shelf-clear-cancel"), "terminal", "CLEAR CANCELED")
        # Compare an occupied shelf and a second draft without any I/O.
        for key in ("tab", "n"):
            acknowledged_key(session, key)
        type_named_command(session, "tmp2")
        acknowledged_key(session, "ret")
        type_named_command(session, G1_DRAFT + "x")
        for key in ("tab", "s", "i"):
            acknowledged_key(session, key)
        old_shelf = shot("draft-shelf-current-review")
        verify_text_pixels(old_shelf, "terminal", "CURRENT DRAFT SHELF", (0, -58))
        verify_text_pixels(old_shelf, "terminal", G1_DRAFT, (0, -38))
        verify_text_pixels(old_shelf, "terminal", "tmp", (0, -19))
        acknowledged_key(session, "down")
        incoming = shot("draft-shelf-incoming-review")
        verify_text_pixels(incoming, "terminal", "INCOMING DRAFT", (0, -58))
        verify_text_pixels(incoming, "terminal", G1_DRAFT + "x", (0, -38))
        verify_text_pixels(incoming, "terminal", "tmp2", (0, -19))
        acknowledged_key(session, "ret")
        verify_text_pixels(shot("draft-shelf-review-inert"), "terminal", "INCOMING DRAFT", (0, -58))
        acknowledged_key(session, "r")
        verify_text_pixels(shot("draft-shelf-replace-confirm"), "terminal", "REPLACE DRAFT SHELF", (0, -58))
        acknowledged_key(session, "tab")
        verify_text_pixels(shot("draft-shelf-replace-cancel"), "terminal", "INCOMING DRAFT", (0, -58))
        acknowledged_key(session, "up")
        verify_text_pixels(shot("draft-shelf-old-retained"), "terminal", G1_DRAFT, (0, -38))
        for key in ("r", "y", "s"):
            acknowledged_key(session, key)
        replaced = shot("draft-shelf-replaced")
        verify_text_pixels(replaced, "terminal", G1_DRAFT + "x", (0, -38))
        verify_text_pixels(replaced, "terminal", "tmp2", (0, -19))
        acknowledged_key(session, "e")
        resume_name = shot("draft-shelf-resume-name")
        verify_text_pixels(resume_name, "terminal", "NEW NOTE NAME", (0, -58))
        verify_text_pixels(resume_name, "terminal", "tmp2", (0, -38))
        for key in ("backspace", "ret", "backspace"):
            acknowledged_key(session, key)
        verify_text_pixels(shot("draft-shelf-resumed"), "terminal", G1_DRAFT, (0, -38))
        if (NAMED_COMMIT.encode() in session.output[shelf_start:]
                or b"desktop broker read named selected-volume file" in session.output[shelf_start:]):
            raise AssertionError("Shelving or resuming created a file or read it")
        before_cancel = acknowledged_key(session, "tab")
        verify_text_pixels(shot("discard-confirm"), "terminal", "DISCARD THIS DRAFT", (0, -58))
        acknowledged_key(session, "ret")
        kept = shot("kept-draft")
        verify_text_pixels(kept, "terminal", G1_DRAFT, (0, -38))
        verify_text_pixels(kept, "files-directory", "f:readme ")
        if NAMED_COMMIT.encode() in session.output[before_cancel:]:
            raise AssertionError("Canceling draft discard committed the note")
        committed = acknowledged_key(session, "ret")
        session.until(NAMED_COMMIT, 20, since=committed)
        saved = shot("saved")
        verify_text_pixels(saved, "terminal", "NOTE SAVED", (0, -58))
        verify_text_pixels(saved, "terminal", "SAVED V VERIFY")
        read_marker = "desktop broker read named selected-volume file"
        preview = acknowledged_key(session, "v")
        verify_text_pixels(shot("verify-save-prompt"), "terminal", "VERIFY SAVED TEXT", (0, -58))
        acknowledged_key(session, "tab")
        verify_text_pixels(shot("verify-save-canceled"), "terminal", "NOTE SAVED", (0, -58))
        if read_marker.encode() in session.output[preview:] or NAMED_COMMIT.encode() in session.output[preview:]:
            raise AssertionError("Preview or cancellation performed file I/O")
        acknowledged_key(session, "v")
        verified = acknowledged_key(session, "ret")
        session.until(read_marker, 20, since=verified)
        verify_text_pixels(shot("verify-saved-match"), "terminal", "EXACT TEXT MATCH")
        acknowledged_key(session, "tab")
        if NAMED_COMMIT.encode() in session.output[verified:]:
            raise AssertionError("Verifying saved text wrote to storage")
        verify_text_pixels(saved, "files-directory", "f:readme f:tmp ")
        # Prove an edit on the writable boot only. The cold reboot keeps
        # the existing byte-for-byte read-only disk invariant.
        acknowledged_key(session, "ret")  # Saved → Notes menu.
        acknowledged_key(session, "s")
        verify_text_pixels(shot("draft-shelf-consumed"), "terminal", "NO SHELVED DRAFT", (0, -38))
        acknowledged_key(session, "tab")
        acknowledged_key(session, "b")
        catalog = acknowledged_key(session, "ret")
        session.until("desktop Notes received complete shared names", 20, since=catalog)
        acknowledged_key(session, "f")
        for key in ("t", "m", "p", "ret"):
            acknowledged_key(session, key)
        verify_text_pixels(shot("writable-catalog-filtered"), "terminal", "tmp", (0, -38))
        if b"desktop broker read named selected-volume file" in session.output[catalog:]:
            raise AssertionError("Filtering the writable picker opened a file without Enter")
        opened = acknowledged_key(session, "ret")
        session.until("desktop broker read named selected-volume file", 20, since=opened)
        verify_text_pixels(shot("reopened-before-edit"), "terminal", G1_DRAFT, (0, -38))
        back = acknowledged_key(session, "tab")
        returned = shot("browse-return-after-read")
        verify_text_pixels(returned, "terminal", "FIND SHARED NOTES BACK", (0, -58))
        verify_text_pixels(returned, "terminal", "tmp", (0, -38))
        if any(mark in session.output[back:] for mark in (
                b"desktop broker read named selected-volume file", NAMED_COMMIT.encode(),
                b"desktop Notes received complete shared names")):
            raise AssertionError("Returning to Browse touched storage")
        opened_again = acknowledged_key(session, "ret")
        session.until("desktop broker read named selected-volume file", 20, since=opened_again)
        verify_text_pixels(shot("browse-reopen-after-return"), "terminal", G1_DRAFT, (0, -38))
        if NAMED_COMMIT.encode() in session.output[opened:]:
            raise AssertionError("Opening the initial draft made a mutation")
        acknowledged_key(session, "backspace")
        type_named_command(session, "z")
        restore = acknowledged_key(session, "down")
        saved_preview = shot("saved-preview")
        verify_text_pixels(saved_preview, "terminal", "SAVED TEXT PREVIEW", (0, -58))
        verify_text_pixels(saved_preview, "terminal", G1_DRAFT, (0, -38))
        acknowledged_key(session, "down")
        draft_preview = shot("draft-preview")
        verify_text_pixels(draft_preview, "terminal", "DRAFT TEXT PREVIEW", (0, -58))
        verify_text_pixels(draft_preview, "terminal", "violez", (0, -38))
        acknowledged_key(session, "r")
        restored = shot("restored")
        verify_text_pixels(restored, "terminal", G1_DRAFT, (0, -38))
        verify_text_pixels(restored, "terminal", "SAVED TEXT RESTORED")
        if NAMED_COMMIT.encode() in session.output[restore:]:
            raise AssertionError("Restoring saved text wrote to storage")

        # A copy must preserve the original and commit only the edited draft
        # to an unused name. Clear the extra fixture before the cold boot.
        acknowledged_key(session, "backspace")
        type_named_command(session, "z")
        copy_prompt = acknowledged_key(session, "up")
        verify_text_pixels(shot("save-copy"), "terminal", "SAVE NOTE COPY", (0, -58))
        type_named_command(session, "tmp")
        acknowledged_key(session, "ret")
        verify_text_pixels(shot("copy-name-rejected"), "terminal", "USE A DIFFERENT NAME")
        if NAMED_COMMIT.encode() in session.output[copy_prompt:]:
            raise AssertionError("Save Copy modified the original")
        for _ in range(3):
            acknowledged_key(session, "backspace")
        type_named_command(session, "fork")
        copied = acknowledged_key(session, "ret")
        session.until(NAMED_COMMIT, 20, since=copied)
        copy_saved = shot("copy-saved")
        verify_text_pixels(copy_saved, "terminal", "NOTE COPY SAVED", (0, -58))
        verify_text_pixels(copy_saved, "terminal", "COPY SAVED V VERIFY")
        acknowledged_key(session, "v")
        verify_text_pixels(shot("verify-copy-name"), "terminal", "fork", (0, -19))
        copy_check = acknowledged_key(session, "ret")
        session.until(read_marker, 20, since=copy_check)
        verify_text_pixels(shot("verify-copy-match"), "terminal", "EXACT TEXT MATCH")
        acknowledged_key(session, "tab")
        if NAMED_COMMIT.encode() in session.output[copy_check:]:
            raise AssertionError("Verifying the saved copy wrote to storage")
        acknowledged_key(session, "tab")
        acknowledged_key(session, "ret")
        type_named_command(session, "cat fork")
        copy_read = acknowledged_key(session, "ret")
        copy_readback = "IndianOS user: R051 Terminal readback: violez"
        session.until(copy_readback, 20, since=copy_read)
        session.drain_serial(0.1)
        exact_terminal_line(bytes(session.output), copy_read, copy_readback)
        verify_text_pixels(shot("copy-independent-readback"), "terminal", "violez")
        type_named_command(session, "rm fork")
        cleanup = acknowledged_key(session, "ret")
        session.until(NAMED_COMMIT, 20, since=cleanup)
        verify_text_pixels(shot("copy-cleanup"), "files-directory", "f:readme f:tmp ")
        type_named_command(session, "notes")
        acknowledged_key(session, "ret")
        acknowledged_key(session, "r")
        recent = shot("recent-copies")
        verify_text_pixels(recent, "terminal", "RECENT NOTES      BACK", (0, -58))
        verify_text_pixels(recent, "terminal", "fork", (0, -38))
        local_list_start = acknowledged_key(session, "i")
        verify_text_pixels(shot("recent-options"), "terminal", "RECENT OPTIONS", (0, -58))
        acknowledged_key(session, "e")
        acknowledged_key(session, "h")
        acknowledged_key(session, "ret")  # Options never dispatches a read.
        acknowledged_key(session, "tab")
        verify_text_pixels(shot("recent-options-return"), "terminal", "fork", (0, -38))
        if read_marker.encode() in session.output[local_list_start:]:
            raise AssertionError("Recent Options unexpectedly read note contents")
        pin_start = acknowledged_key(session, "v")
        verify_text_pixels(shot("favorite-inspection"), "terminal", "NOTE PIN STATUS", (0, -58))
        acknowledged_key(session, "p")
        verify_text_pixels(shot("favorite-inspected-pin"), "terminal", "NOTE PINNED")
        acknowledged_key(session, "g")
        jump=shot("favorite-inspected-go")
        verify_text_pixels(jump,"terminal","FAVORITE NOTES    BACK",(0,-58))
        verify_text_pixels(jump,"terminal","fork",(0,-38))
        acknowledged_key(session,"tab")
        back=shot("favorite-inspected-go-return")
        verify_text_pixels(back,"terminal","NOTE PIN STATUS",(0,-58))
        verify_text_pixels(back,"terminal","fork",(0,-38))
        acknowledged_key(session, "u")
        verify_text_pixels(shot("favorite-inspected-unpin"), "terminal", "FAVORITE REMOVED")
        acknowledged_key(session, "tab")
        verify_text_pixels(shot("favorite-inspected-return"), "terminal", "fork", (0, -38))
        acknowledged_key(session, "p")
        verify_text_pixels(shot("favorite-from-recent"), "terminal", "NOTE PINNED")
        acknowledged_key(session, "p")
        verify_text_pixels(shot("favorite-duplicate"), "terminal", "ALREADY FAVORITE")
        if b"desktop broker read named selected-volume file" in session.output[pin_start:]:
            raise AssertionError("Pinning read note contents without physical Enter")
        stale = acknowledged_key(session, "ret")
        verify_text_pixels(shot("recent-stale"), "terminal", "COULD NOT OPEN NOTE")
        acknowledged_key(session, "d")
        verify_text_pixels(shot("recent-after-forget"), "terminal", "tmp", (0, -38))
        acknowledged_key(session, "p")
        verify_text_pixels(shot("favorite-second"), "terminal", "NOTE PINNED")
        acknowledged_key(session, "c")
        verify_text_pixels(shot("recent-clear-dialog"), "terminal", "CLEAR RECENT NOTES", (0, -58))
        acknowledged_key(session, "ret")
        acknowledged_key(session, "c")
        acknowledged_key(session, "y")
        verify_text_pixels(shot("recent-cleared"), "terminal", "NO RECENT NOTES", (0, -38))
        recovery_start = acknowledged_key(session, "i")
        acknowledged_key(session, "u")
        history = shot("recent-recovery-preview")
        verify_text_pixels(history, "terminal", "RECENT RECOVERY", (0, -58))
        verify_text_pixels(history, "terminal", "tmp", (0, -38))
        acknowledged_key(session, "ret")  # Preview must not dispatch or restore.
        acknowledged_key(session, "u")
        restored = shot("recent-recovery-restored")
        verify_text_pixels(restored, "terminal", "HISTORY RESTORED")
        verify_text_pixels(restored, "terminal", "tmp", (0, -38))
        acknowledged_key(session, "tab")
        acknowledged_key(session, "c")
        acknowledged_key(session, "y")
        acknowledged_key(session, "i")
        acknowledged_key(session, "u")
        acknowledged_key(session, "x")
        verify_text_pixels(shot("recent-recovery-forgotten"), "terminal", "RECOVERY FORGOTTEN")
        if read_marker.encode() in session.output[recovery_start:] or NAMED_COMMIT.encode() in session.output[recovery_start:]:
            raise AssertionError("Recent recovery performed storage I/O")
        acknowledged_key(session, "tab")
        acknowledged_key(session, "tab")
        acknowledged_key(session, "tab")
        acknowledged_key(session, "p")
        verify_text_pixels(shot("favorites-after-clear"), "terminal", "fork", (0, -38))
        favorite_options_start = acknowledged_key(session, "i")
        options = shot("favorite-options-first")
        verify_text_pixels(options, "terminal", "FAVORITE OPTIONS", (0, -58))
        verify_text_pixels(options, "terminal", "01 OF 02", (0, -19))
        acknowledged_key(session, "r")
        later = shot("favorite-options-later")
        verify_text_pixels(later, "terminal", "fork", (0, -38))
        verify_text_pixels(later, "terminal", "02 OF 02", (0, -19))
        acknowledged_key(session, "l")
        verify_text_pixels(shot("favorite-options-earlier"), "terminal", "01 OF 02", (0, -19))
        acknowledged_key(session, "u")
        prior = shot("favorite-recovery-preview")
        verify_text_pixels(prior, "terminal", "FAVORITE RECOVERY", (0, -58))
        verify_text_pixels(prior, "terminal", "02 OF 02 UP DOWN", (0, -19))
        acknowledged_key(session, "up")
        preview_first = shot("favorite-recovery-first")
        verify_text_pixels(preview_first, "terminal", "tmp", (0, -38))
        verify_text_pixels(preview_first, "terminal", "01 OF 02 UP DOWN", (0, -19))
        acknowledged_key(session, "ret")  # Inspecting does not open or restore.
        acknowledged_key(session, "u")
        restored_pins = shot("favorite-recovery-restored")
        verify_text_pixels(restored_pins, "terminal", "PINS RESTORED")
        verify_text_pixels(restored_pins, "terminal", "fork", (0, -38))
        verify_text_pixels(restored_pins, "terminal", "02 OF 02", (0, -19))
        acknowledged_key(session, "l")  # Return to original order for the remaining journey.
        acknowledged_key(session, "c")
        verify_text_pixels(shot("favorite-options-clear-confirm"), "terminal", "CLEAR FAVORITES", (0, -58))
        acknowledged_key(session, "ret")
        verify_text_pixels(shot("favorite-options-clear-cancel"), "terminal", "CLEAR CANCELED")
        acknowledged_key(session, "tab")
        verify_text_pixels(shot("favorite-options-return"), "terminal", "fork", (0, -38))
        if (read_marker.encode() in session.output[favorite_options_start:]
                or NAMED_COMMIT.encode() in session.output[favorite_options_start:]):
            raise AssertionError("Favorite Options performed storage I/O")
        acknowledged_key(session, "ret")
        verify_text_pixels(shot("favorite-stale"), "terminal", "COULD NOT OPEN NOTE")
        acknowledged_key(session, "down")
        acknowledged_key(session, "m")
        verify_text_pixels(shot("favorite-priority"), "terminal", "tmp", (0, -38))
        acknowledged_key(session, "down")
        acknowledged_key(session, "d")
        verify_text_pixels(shot("favorite-unpinned"), "terminal", "tmp", (0, -38))
        acknowledged_key(session, "ret")
        verify_text_pixels(shot("original-after-copy"), "terminal", G1_DRAFT, (0, -38))
        if NAMED_COMMIT.encode() in session.output[stale:]:
            raise AssertionError("Recent Notes reopened or forgot a name by writing to disk")

        acknowledged_key(session, "backspace")
        type_named_command(session, "t")
        verify_text_pixels(shot("edited"), "terminal", G1_PAYLOAD, (0, -38))
        committed = acknowledged_key(session, "ret")
        session.until(NAMED_COMMIT, 20, since=committed)
        verify_text_pixels(shot("edit-saved"), "terminal", "SAVED V VERIFY")
        acknowledged_key(session, "tab")
        favorite_return = shot("favorite-return-after-save")
        verify_text_pixels(favorite_return, "terminal", "FAVORITE NOTES    BACK", (0, -58))
        verify_text_pixels(favorite_return, "terminal", "tmp", (0, -38))
        clear_pins_start = acknowledged_key(session, "i")
        acknowledged_key(session, "c")
        acknowledged_key(session, "y")
        cleared_pins = shot("favorite-options-cleared")
        verify_text_pixels(cleared_pins, "terminal", "NO FAVORITE NOTES", (0, -38))
        verify_text_pixels(cleared_pins, "terminal", "00 OF 00", (0, -19))
        acknowledged_key(session, "tab")
        acknowledged_key(session, "tab")
        acknowledged_key(session, "r")
        verify_text_pixels(shot("recent-survives-pin-clear"), "terminal", "tmp", (0, -38))
        acknowledged_key(session, "tab")
        acknowledged_key(session, "tab")
        if (read_marker.encode() in session.output[clear_pins_start:]
                or NAMED_COMMIT.encode() in session.output[clear_pins_start:]):
            raise AssertionError("Clearing Favorite pins performed storage I/O")
    else:
        verify_text_pixels(field, "terminal", G1_PAYLOAD, (0, -38))
        acknowledged_key(session, "ret")
        verify_text_pixels(shot("unchanged"), "terminal", "NO CHANGES TO SAVE")
        type_named_command(session, "x")
        acknowledged_key(session, "tab")
        verify_text_pixels(shot("discard-reboot-draft"), "terminal", "DISCARD THIS DRAFT", (0, -58))
        acknowledged_key(session, "d")
        discarded = shot("discarded-to-browse")
        verify_text_pixels(discarded, "terminal", "FIND SHARED NOTES BACK", (0, -58))
        verify_text_pixels(discarded, "terminal", "a", (0, -38))
        verify_text_pixels(discarded, "terminal", "DRAFT DISCARDED")
        acknowledged_key(session, "tab")
        acknowledged_key(session, "tab")
        if NAMED_COMMIT.encode() in session.output[starting:]:
            raise AssertionError("The read-only Notes checks made a mutation")
    acknowledged_key(session, "ret")
    verify_text_pixels(shot("back-to-terminal"), "terminal", "> ")


def exercise_terminal_local_tools(session: QemuSession, folder: Path) -> None:
    prefix = "desktop-0-terminal-local-"
    def shot(label: str) -> tuple[int, int, bytes]:
        return session.shot(folder / (prefix + label + ".ppm"))

    def submit(command: str, label: str, expected: str) -> None:
        type_named_command(session, command)
        acknowledged_key(session, "ret")
        verify_text_pixels(shot(label), "terminal", expected)

    # The preceding real Files/Terminal focus scenario submitted one CAT.
    # Prefix recall and Down must round-trip the unsent draft, pixel-for-pixel.
    type_named_command(session, "ca")
    draft = shot("draft")
    acknowledged_key(session, "up")
    recalled = shot("recall")
    verify_text_pixels(recalled, "terminal", "CAT", (24, 0))
    acknowledged_key(session, "down")
    restored = shot("restore")
    if restored != draft:
        raise AssertionError("Terminal history failed to restore the unsent draft")
    acknowledged_key(session, "backspace")
    session.drain_serial(0.1)
    acknowledged_key(session, "backspace")

    start = len(session.output)
    submit("help keys", "help-keys", "UP DOWN HIST TAB EXIT")
    submit("review write sketch", "review", "SYNTAX OK: WRITE")
    submit("history", "history-count", "READ HISTORY: 1")
    submit("history last", "history-last", "CAT")
    submit("echo local", "echo", "LOCAL")
    submit("history first", "history-first", "CAT")
    submit("history 1", "history-indexed", "CAT")
    submit("history find at", "history-find", "CAT")
    submit("history matches", "history-matches", "HISTORY MATCHES 1")
    submit("history next", "history-no-older", "NO OLDER MATCH")
    submit("history back", "history-no-newer", "NO NEWER MATCH")
    submit("history show", "history-selected", "CAT")
    type_named_command(session, "history load")
    acknowledged_key(session, "ret")
    verify_text_pixels(shot("history-match-staged"), "terminal", "CAT", (24, 0))
    for _ in "cat":
        acknowledged_key(session, "backspace")
    submit("history reset", "history-reset", "HISTORY SEARCH RESET")
    submit("history load", "history-selection-cleared", "NO HISTORY SELECTION")
    submit("history drop", "history-dropped", "LATEST ENTRY REMOVED")
    submit("history undo", "history-restored", "HISTORY DROP UNDONE")
    submit("history last", "history-restored-entry", "CAT")
    type_named_command(session, "history load 1")
    acknowledged_key(session, "ret")
    verify_text_pixels(shot("history-index-staged"), "terminal", "CAT", (24, 0))
    for _ in "cat":
        acknowledged_key(session, "backspace")
    submit("draft save cat", "draft-saved", "DRAFT SAVED")
    submit("draft append  readme", "draft-appended", "DRAFT APPENDED")
    submit("draft show", "draft-shown", "CAT README")
    submit("draft undo", "draft-undo", "DRAFT CHANGE UNDONE")
    submit("draft check", "draft-syntax", "SYNTAX OK: READ")
    submit("draft redo", "draft-redo", "DRAFT CHANGE REDONE")
    type_named_command(session, "draft load")
    acknowledged_key(session, "ret")
    verify_text_pixels(shot("draft-loaded"), "terminal", "CAT README", (24, 0))
    # Erase it without submitting a read: loading is preparation, not execution.
    for _ in "cat readme":
        acknowledged_key(session, "backspace")
    submit("help guide", "guide-help", "GUIDE ALL FIND COUNT")
    submit("guide find list", "guide-list", "LS")
    submit("guide why", "guide-explanation", "LIST SHARED FILES")
    type_named_command(session, "guide load")
    before_stage = acknowledged_key(session, "ret")
    verify_text_pixels(settled_frame(session, folder / (prefix + "guide-staged.ppm")),
                       "terminal", "LS", (24, 0))
    if any(marker.encode() in session.output[before_stage:] for marker in
           (COMMITTED, NAMED_COMMIT, READBACK, SHUTDOWN, "R055 Terminal directory: ")):
        raise AssertionError("Staging a guide example triggered a side effect")
    for _ in "ls":
        acknowledged_key(session, "backspace")
    submit("guide find remove", "guide-remove", "RM NOTE")
    submit("guide load", "guide-read-only", "READ EXAMPLES ONLY")
    submit("help pin", "guide-pin-help", "GUIDE PIN USE UNPIN")
    submit("guide pinned", "guide-pin-empty", "NO PINNED EXAMPLE")
    submit("guide find list", "guide-pin-list", "LS")
    submit("guide pin", "guide-pin-kept", "EXAMPLE PINNED")
    submit("guide find stat", "guide-pin-other", "STAT")
    submit("guide pinned", "guide-pin-recalled", "LS")
    submit("guide find remove", "guide-pin-write-example", "RM NOTE")
    submit("guide pin", "guide-pin-write-denied", "READ EXAMPLES ONLY")
    type_named_command(session, "guide use")
    before_pin_stage = acknowledged_key(session, "ret")
    staged = settled_frame(session, folder / (prefix + "guide-pin-staged.ppm"))
    verify_text_pixels(staged, "terminal", "LS", (24, 0))
    if any(marker.encode() in session.output[before_pin_stage:] for marker in
           (COMMITTED, NAMED_COMMIT, READBACK, SHUTDOWN, "R055 Terminal directory: ")):
        raise AssertionError("Staging a pinned guide example triggered a side effect")
    for _ in "ls":
        acknowledged_key(session, "backspace")
    submit("guide unpin", "guide-pin-cleared", "EXAMPLE UNPINNED")
    submit("guide use", "guide-pin-cleared-empty", "NO PINNED EXAMPLE")
    submit("guide all", "guide-reset", "CAT")
    submit("guide read", "guide-scope-read", "CAT")
    submit("guide last", "guide-scope-last", "STAT")
    submit("guide pos", "guide-read-position", "GUIDE 04 OF 04")
    submit("guide change", "guide-scope-change", "WRITE TEXT")
    submit("guide kind", "guide-reference-only", "REFERENCE ONLY")
    submit("guide load", "guide-change-load-denied", "READ EXAMPLES ONLY")
    submit("guide undo", "guide-rules-restored", "GUIDE SEARCH RESTORED")
    submit("guide show", "guide-selection-restored", "STAT")
    submit("guide pick 2", "guide-direct-pick", "CAT README")
    submit("guide pick 5", "guide-pick-out-of-range", "NO SUCH GUIDE RESULT")
    submit("guide pin", "guide-pin-catalog", "EXAMPLE PINNED")
    submit("guide unpin", "guide-pin-removed", "EXAMPLE UNPINNED")
    submit("guide pinprev", "guide-pin-preview", "CAT README")
    submit("guide pinundo", "guide-pin-restored", "GUIDE PIN RESTORED")
    submit("guide pinned", "guide-pin-exact-restored", "CAT README")
    submit("guide unpin", "guide-pin-finally-cleared", "EXAMPLE UNPINNED")
    submit("guide pinforget", "guide-pin-recovery-forgotten", "PIN RECOVERY CLEARED")
    submit("help tools", "utility-help", "CHECKNAME CALC MEASURE")
    submit("checkname readme", "filename-preflight", "VALID SHARED NAME")
    submit("checkedit abcd", "filename-edit-limit-ok", "VALID EDIT NAME")
    submit("checkedit abcde", "filename-edit-limit-refused", "EDIT NAME TOO LONG")
    submit("calc 128 div 8", "calculator", "RESULT 16")
    submit("calc 1 div 0", "calculator-zero", "DIVIDE BY ZERO")
    submit("measure hello world", "text-meter", "BYTES 11 WORDS 2")
    submit("radix 255", "radix-hex", "HEX FF")
    submit("radix 0xff", "radix-decimal", "DEC 255")
    submit("duration 3661", "duration", "1H 1M 1S")
    submit("locate an=banana", "literal-locate", "FIRST 2 HITS 2")
    submit("draft clear", "draft-cleared", "DRAFT CLEARED")
    submit("history clear", "history-cleared", "HISTORY CLEARED")
    submit("history undo", "history-clear-expired-undo", "NO HISTORY UNDO")
    acknowledged_key(session, "up")
    final = shot("history-empty")
    verify_text_pixels(final, "terminal", "NO READ HISTORY")
    verify_text_pixels(final, "files-note", "HELLO INDIANOS")
    if any(marker.encode() in session.output[start:] for marker in (COMMITTED, NAMED_COMMIT, READBACK, SHUTDOWN)):
        raise AssertionError("A local Terminal helper dispatched work to the filesystem or desktop")


def settled_frame(session: QemuSession, path: Path) -> tuple[int, int, bytes]:
    """Capture identical consecutive real frames before a strict identity check.

    PS/2 press and release are distinct packets. The focus acknowledgment can
    precede repaint for the queued release; QEMU screendump does not fence the
    guest's CPU stores. Retain every sample so a timeout remains diagnosable.
    This never permits changed pixels in verify_suspended_editor.
    """
    session.drain_serial(0.2)
    previous = session.shot(path)
    equal = 0
    for attempt in range(1, 11):
        session.drain_serial(0.15)
        sample = path.with_name(f"{path.stem}.settle-{attempt:02d}{path.suffix}")
        current = session.shot(sample)
        equal = equal + 1 if current == previous else 0
        if equal == 2:
            print(f"Stable framebuffer {path.name}: {attempt + 1} retained samples", flush=True)
            return current
        previous = current
    raise AssertionError("framebuffer did not settle before strict editor isolation comparison")


def verify_uart_ignored(before: tuple[int, int, bytes], after: tuple[int, int, bytes],
                        output: bytes, since: int) -> None:
    if any(marker in output[since:] for marker in UART_ACTIONS):
        raise AssertionError("UART injection operated the physical-only desktop")
    if before[:2] != after[:2] or differences(before, after):
        raise AssertionError("UART injection changed the desktop framebuffer")


def spawn(qemu: str, iso: Path, ovmf: Path, disk: Path, folder: Path, name: str,
          debugger: bool = False, *, write_fault: Path | None = None,
          disk_backend: str | None = None, no_network: bool = False,
          serial_limit: int = QemuSession.DEFAULT_SERIAL_LIMIT):
    if write_fault is not None and disk_backend is not None:
        raise ValueError("choose one fault backend")
    # AF_UNIX paths include the whole checkout/artifact prefix. GitHub's
    # longer prefix made partition-protective-overflow.sock exceed 108 bytes.
    # Keep both sockets private and short, independent of artifact names.
    socket_directory = tempfile.TemporaryDirectory(prefix="indianos-qemu-", dir="/tmp")
    monitor = Path(socket_directory.name) / "monitor.sock"
    debugger_path = Path(socket_directory.name) / "gdb.sock"
    image = disk_backend or (f"blkdebug:{write_fault}:{disk}" if write_fault is not None else str(disk))
    command = [qemu, "-machine", "pc", "-m", "256M", "-smp", "1",
               "-display", "none", "-vga", "std", "-serial", "stdio",
               "-monitor", f"unix:{monitor},server=on,wait=off", "-no-reboot",
               "-no-shutdown", "-boot", "d",
               "-drive", f"if=pflash,format=raw,readonly=on,file={ovmf}",
               "-cdrom", str(iso),
               "-drive", f"if=ide,index=0,media=disk,format=raw,file={image}"]
    if no_network:
        command.extend(["-nic", "none"])
    if debugger:
        command.extend(["-gdb", f"unix:{debugger_path},server=on,wait=off"])
    process = None
    sock = None
    try:
        started = time.monotonic()
        process = subprocess.Popen(command, stdin=subprocess.PIPE,
                                   stdout=subprocess.PIPE, stderr=subprocess.STDOUT, bufsize=0)
        sock = open_monitor(monitor, process)
        session = QemuSession(process, sock, serial_limit=serial_limit)
        session.socket_directory = socket_directory
        session.boot_started = started
        session.debugger_path = debugger_path
        return process, sock, session
    except BaseException as error:
        output = b""
        try:
            if sock is not None:
                sock.close()
            if process is not None:
                if process.poll() is None:
                    process.kill()
                output, _ = process.communicate(timeout=5)
            # Startup diagnostics used to disappear behind the generic
            # monitor assertion. Preserve QEMU's actual error even here.
            (folder / f"{name}.serial.log").write_bytes(
                output or f"QEMU startup failed: {error}\n".encode())
        finally:
            socket_directory.cleanup()
        raise


def close(process, sock, session: QemuSession, output: Path) -> None:
    try:
        session.selector.close()
        sock.close()
        if process.poll() is None:
            process.terminate()
        try:
            remaining, _ = process.communicate(timeout=3)
        except subprocess.TimeoutExpired:
            process.kill()
            remaining, _ = process.communicate(timeout=3)
        if remaining:
            session.output.extend(remaining)
        # Preserve trailing fault diagnostics before removing socket files.
        output.write_bytes(session.output)
    finally:
        session.socket_directory.cleanup()


def verify_crystal_light(frame: tuple[int, int, bytes]) -> None:
    if frame[0] < 6 or frame[1] < 56:
        raise AssertionError("desktop screenshot too small for Crystal Light verification")
    # Read representative non-text pixels from the actual PID4 desktop.
    width, height, _ = frame
    for y, rgb in ((4, (247, 249, 255)), (47, (155, 171, 204)),
                   (height - 8, (236, 241, 253))):
        actual = color_at(frame, width - 6, y)
        if actual != bytes(rgb):
            raise AssertionError(f"Crystal Light chrome mismatch at row {y}: {actual!r}")


def verify_crystal_dark(frame: tuple[int, int, bytes]) -> None:
    width, height, _ = frame
    if width < 6 or height < 56:
        raise AssertionError("desktop screenshot too small for Crystal Dark verification")
    for y, rgb in ((4, (20, 30, 52)), (47, (88, 111, 151)),
                   (height - 8, (28, 39, 66))):
        if color_at(frame, width - 6, y) != bytes(rgb):
            raise AssertionError(f"Crystal Dark chrome mismatch at row {y}")


def verify_appearance_swatches(frame: tuple[int, int, bytes]) -> None:
    height = frame[1]
    for x, bottom, expected in (
        (151, 214, ((33, 24, 63), (30, 24, 48), (102, 65, 157))),
        (314, 214, ((38, 49, 54), (25, 34, 38), (32, 101, 104))),
        (314, 177, ((207, 237, 223), (237, 252, 243), (36, 102, 80))),
        (314, 141, ((244, 240, 230), (255, 253, 247), (106, 77, 44))),
        (151, 104, ((219, 231, 252), (247, 249, 255), (83, 65, 145))),
        (314, 104, ((13, 21, 42), (20, 30, 52), (57, 80, 153))),
    ):
        actual = tuple(color_at(frame, x + 10 * i, height - bottom + 14)
                       for i in range(3))
        if actual != tuple(bytes(rgb) for rgb in expected):
            raise AssertionError(f"Appearance card at {x},{bottom} shows the wrong swatches")


def verify_aurora(frame: tuple[int, int, bytes]) -> None:
    width, height = frame[:2]
    for y, expected in ((4, (237, 252, 243)), (47, (102, 150, 132)),
                        (height - 8, (226, 245, 233))):
        if color_at(frame, width - 6, y) != bytes(expected):
            raise AssertionError("Aurora Nature did not paint the expected shell chrome")
    verify_text_pixels(frame, "appearance-aurora", "AURORA NATURE ON")
    verify_text_pixels(frame, "files-note", "HELLO INDIANOS", require_clear_files_canvas=True)


def verify_compact_preview(frame: tuple[int, int, bytes], name: str) -> None:
    width, height = frame[:2]
    expected, label = {
        "prism": (((30, 24, 48), (113, 95, 159), (39, 30, 61)), "PRISM ON"),
        "workgrid": (((25, 34, 38), (97, 125, 132), (31, 42, 46)), "FOCUS ON"),
    }[name]
    if tuple(color_at(frame, width - 6, y) for y in (4, 47, height - 8)) != tuple(bytes(c) for c in expected):
        raise AssertionError(f"{name} preview did not render its palette")
    verify_text_pixels(frame, f"appearance-{name}", label)
    verify_appearance_swatches(frame)


def exercise_appearance_preview(session: QemuSession, folder: Path) -> None:
    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    acknowledged_key(session, "t", "desktop physical appearance preview acknowledged")
    acknowledged_key(session, "a", "R031.1 application launcher CLOSED")
    dark = session.shot(folder / "desktop-0-crystal-dark.ppm")
    verify_crystal_dark(dark)
    verify_text_pixels(dark, "files-note", "HELLO INDIANOS",
                       require_clear_files_canvas=True)
    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    acknowledged_key(session, "t", "desktop physical appearance preview acknowledged")
    acknowledged_key(session, "a", "R031.1 application launcher CLOSED")
    light = session.shot(folder / "desktop-0-crystal-light-restored.ppm")
    verify_crystal_light(light)
    verify_text_pixels(light, "files-note", "HELLO INDIANOS",
                       require_clear_files_canvas=True)

    # Repeat with a real PS/2 click on the visible preview option. Keep the
    # keyboard flow above as an independent check of its existing shortcut.
    width, height = light[:2]
    center = (width // 2, height // 2)
    dark_option = (250, height - 89)
    light_option = (100, height - 89)
    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    move_pointer(session, center, light_option)
    pointer_button(session, light_option, 1)
    pointer_button(session, light_option, 0)
    view = session.shot(folder / "desktop-0-appearance-mouse-open.ppm")
    verify_text_pixels(view, "appearance-title", "APPEARANCE")
    move_pointer(session, light_option, dark_option)
    pointer_button(session, dark_option, 1)
    pointer_button(session, dark_option, 0)
    mouse_dark = session.shot(folder / "desktop-0-crystal-dark-click.ppm")
    verify_crystal_dark(mouse_dark)
    if (color_at(mouse_dark, 201, height - 100) != bytes((57, 80, 153)) or
            color_at(mouse_dark, 38, height - 100) != bytes((47, 62, 100))):
        raise AssertionError("Dark preview does not mark exactly the Dark choice active")
    move_pointer(session, dark_option, light_option)
    pointer_button(session, light_option, 1)
    pointer_button(session, light_option, 0)
    mouse_light = session.shot(folder / "desktop-0-crystal-light-click.ppm")
    verify_crystal_light(mouse_light)
    if (color_at(mouse_light, 38, height - 100) != bytes((83, 65, 145)) or
            color_at(mouse_light, 201, height - 100) != bytes((215, 224, 255))):
        raise AssertionError("Light preview does not mark exactly the Light choice active")
    aurora = (100, height - 163)
    move_pointer(session, light_option, aurora)
    pointer_button(session, aurora, 1)
    pointer_button(session, aurora, 0)
    move_pointer(session, aurora, center)
    verify_aurora(session.shot(folder / "desktop-0-appearance-aurora-click.ppm"))
    acknowledged_key(session, "t", "desktop physical appearance preview acknowledged")
    verify_crystal_light(session.shot(folder / "desktop-0-appearance-aurora-reset.ppm"))
    for name, option in (("prism", (100, height - 199)), ("workgrid", (250, height - 199))):
        move_pointer(session, center, option)
        pointer_button(session, option, 1)
        pointer_button(session, option, 0)
        move_pointer(session, option, center)
        verify_compact_preview(session.shot(folder / f"desktop-0-appearance-{name}-click.ppm"), name)
    acknowledged_key(session, "t", "desktop physical appearance preview acknowledged")
    verify_crystal_light(session.shot(folder / "desktop-0-appearance-compact-reset.ppm"))
    back = (100, height - 242)
    move_pointer(session, center, back)
    pointer_button(session, back, 1)
    pointer_button(session, back, 0)
    # Use the same pointer-neutral sample as the keyboard Apps view.
    move_pointer(session, back, center)
    returned = session.shot(folder / "desktop-0-appearance-mouse-back.ppm")
    verify_text_pixels(returned, "launcher-title", "APPLICATIONS")
    acknowledged_key(session, "a", "R031.1 application launcher CLOSED")


def exercise_launcher_app_rows(session: QemuSession, folder: Path, size: tuple[int, int]) -> None:
    width, height = size
    center = (width // 2, height // 2)
    probe = (25, height - 222)
    original = session.shot(folder / "desktop-0-launcher-rows-baseline.ppm")
    expected = color_at(original, *probe)
    previous = center
    for app, offset in (("Terminal", 132), ("Files", 168)):
        acknowledged_key(session, "a", "R031.1 application launcher OPEN")
        if app == "Terminal":
            icons = session.shot(folder / "desktop-0-native-launcher-icons.ppm")
            verify_text_pixels(icons, "launcher-title", "APPLICATIONS")
            for tile in (20,120,252,412,528,582):
                if color_at(icons,tile,height-34)!=bytes((236,241,253)):
                    raise AssertionError("Native dock corner did not retain the dock background")
            if color_at(icons,22,height-34)!=bytes((83,65,145)) or color_at(icons,22,height-10)!=bytes((255,255,255)):
                raise AssertionError("Rounded dock button or active indicator lost its interior")
            # The native rounded outline preserves the underlying exact
            # pixels outside its top corners and its full border within.
            top = height - 225
            for x in (*range(20, 24), *range(356, 360)):
                if color_at(icons, x, top) != color_at(original, x, top):
                    raise AssertionError("Rounded launcher corner did not preserve underlying pixels")
            for x in (24, 100, 355):
                if color_at(icons, x, top) != bytes((155, 171, 204)):
                    raise AssertionError("Rounded launcher top border is missing")
            # At local row two, the folder has a short tab, while Terminal
            # has a complete top edge. Require the clear padding as well.
            ink, background = bytes((38, 53, 80)), bytes((215, 224, 255))
            for bottom, top_stroke in ((177, "011110000000"), (141, "011111111110")):
                actual = [color_at(icons, 328 + i, height - bottom + 12)
                          for i in range(12)]
                if actual != [ink if pixel == "1" else background for pixel in top_stroke]:
                    raise AssertionError("Native launcher icon pixels did not match the app action")
        previous = physical_focus(session, previous, (100, height - offset), app)
        frame = session.shot(folder / f"desktop-0-launcher-{app.lower()}-click.ppm")
        if color_at(frame, *probe) != expected:
            raise AssertionError(f"launcher did not dismiss after selecting {app}")
        verify_text_pixels(frame, "files-note", "HELLO INDIANOS")
    move_pointer(session, previous, center)
    acknowledged_key(session,"a","R031.1 application launcher OPEN")
    acknowledged_key(session,"tab","desktop Apps keyboard focus advanced")
    park=(width-8,100);target=(100,height-130)
    move_pointer(session,center,park)
    verify_launcher_hover(session.shot(folder/"desktop-0-launcher-hover-before.ppm"),False)
    move_pointer(session,park,target)
    verify_launcher_hover(session.shot(folder/"desktop-0-launcher-hover-terminal.ppm"),True)
    move_pointer(session,target,park)
    verify_launcher_hover(session.shot(folder/"desktop-0-launcher-hover-cleared.ppm"),False)
    move_pointer(session,park,target)
    acknowledged_key(session,"ret","desktop Apps keyboard selection acknowledged")
    verify_text_pixels(session.shot(folder/"desktop-0-launcher-hover-keyboard-files.ppm"),"desktop-active-app","FILES ACTIVE")
    move_pointer(session,target,center)
    dock=(320,height-25)
    move_pointer(session,center,dock)
    dock_hover=session.shot(folder/"desktop-0-dock-hover-terminal.ppm")
    verify_dock_hover(dock_hover,True)
    verify_dock_tooltip(dock_hover,(252,150),"SWITCH TO TERMINAL")
    move_pointer(session,dock,center)
    verify_dock_hover(session.shot(folder/"desktop-0-dock-hover-cleared.ppm"),False)


def verify_action_tooltip(frame,left:int,top:int,expected:str,large:bool=False,contrast:bool=False) -> None:
    ink=bytes((255,255,255) if contrast else (38,53,80))
    if large:
        verify_large_native_fields(frame,((left+10,frame[1]-top-3,220,expected),),ink)
    else:
        for dy in range(14):
            for dx in range(220):
                cell,bit=divmod(dx,12)
                lit=cell<len(expected) and bit<10 and GLYPHS[expected[cell]][dy//2]&(1<<(4-bit//2))
                if (color_at(frame,left+10+dx,top+6+dy)==ink)!=bool(lit):
                    raise AssertionError("Action tooltip did not show the complete exact label")


def verify_dock_tooltip(frame,tile:tuple[int,int],expected:str,large:bool=False,contrast:bool=False) -> None:
    width,height=frame[:2]
    left=max(8,min(tile[0]+tile[1]//2-120,width-248))
    verify_action_tooltip(frame,left,height-73,expected,large,contrast)


def verify_dock_hover(frame,hovered:bool) -> None:
    height=frame[1]
    if color_at(frame,272,height-14)!=bytes((247,159,60) if hovered else (247,249,255)):
        raise AssertionError("Dock released-pointer cue changed independently of its hover target")
    if color_at(frame,140,height-11)!=bytes((255,255,255)):
        raise AssertionError("Dock hover displaced the actual active application marker")
    verify_text_pixels(frame,"desktop-active-app","FILES ACTIVE")


def verify_launcher_hover(frame,hovered:bool) -> None:
    height=frame[1]
    if color_at(frame,34,height-130)!=bytes((247,159,60) if hovered else (215,224,255)):
        raise AssertionError("Released launcher pointer cue did not match the hovered row")
    if not launcher_has_focus(frame,40,height-177):
        raise AssertionError("Released launcher pointer motion changed keyboard focus")
    verify_text_pixels(frame,"desktop-active-app","FILES ACTIVE")


def launcher_has_focus(frame: tuple[int, int, bytes], x: int, y: int) -> bool:
    return (color_at(frame, x, y) == bytes((247, 159, 60)) and
            color_at(frame, x, y + 3) == bytes((16, 19, 28)))


def exercise_launcher_keyboard(session: QemuSession, folder: Path, size: tuple[int, int]) -> None:
    _, height = size
    tab = "desktop Apps keyboard focus advanced"
    enter = "desktop Apps keyboard selection acknowledged"
    open_menu = "R031.1 application launcher OPEN"
    probe = (25, height - 222)
    baseline = session.shot(folder / "desktop-0-apps-keyboard-baseline.ppm")
    acknowledged_key(session, "a", open_menu)
    for _ in range(3):
        acknowledged_key(session, "tab", tab)
        session.drain_serial(0.1)
    acknowledged_key(session, "ret", enter)
    view = session.shot(folder / "desktop-0-appearance-keyboard-open.ppm")
    verify_text_pixels(view, "appearance-title", "APPEARANCE")
    verify_appearance_swatches(view)
    verify_text_pixels(view, "appearance-session", "SESSION ONLY")
    verify_text_pixels(view, "dock-apps", "CLOSE")
    dock_marker = (23, height - 11)
    if color_at(view, *dock_marker) != bytes((255, 255, 255)):
        raise AssertionError("Keyboard-open launcher is not marked on the dock")
    for _ in range(9):
        acknowledged_key(session, "tab", tab)
        session.drain_serial(0.1)  # Allow the 80 ms sendkey hold to release.
    focused = session.shot(folder / "desktop-0-apps-keyboard-focus.ppm")
    if not launcher_has_focus(focused, 203, height - 104):
        raise AssertionError("Apps does not show the keyboard focus on Dark")
    acknowledged_key(session, "ret", enter)
    dark = session.shot(folder / "desktop-0-apps-keyboard-dark.ppm")
    verify_crystal_dark(dark)
    verify_text_pixels(dark, "appearance-dark", "DARK ON")
    verify_text_pixels(dark, "dock-apps", "CLOSE")
    if color_at(dark, *dock_marker) != bytes((82, 105, 153)):
        raise AssertionError("Dark Appearance preview lost its dock marker")
    if not launcher_has_focus(dark, 203, height - 104):
        raise AssertionError("Activating Dark erased the independent focus marker")
    # Wrap from Dark through Theme Studio and Back to Revert without the mouse.
    for _ in range(3):
        acknowledged_key(session, "tab", tab)
        session.drain_serial(0.1)
    acknowledged_key(session, "ret", enter)
    reverted = session.shot(folder / "desktop-0-appearance-keyboard-revert.ppm")
    verify_crystal_light(reverted)
    verify_text_pixels(reverted, "appearance-title", "APPEARANCE")
    verify_text_pixels(reverted, "appearance-light", "LIGHT ON")
    if not launcher_has_focus(reverted, 148, height - 251):
        raise AssertionError("Revert erased the independent keyboard focus")
    # Default and both compact presets must be reachable before Aurora.
    acknowledged_key(session, "tab", tab)
    default = session.shot(folder / "desktop-0-appearance-keyboard-default-focus.ppm")
    if not launcher_has_focus(default, 256, height - 251):
        raise AssertionError("Default is not reachable by keyboard")
    for name, x in (("prism", 40), ("workgrid", 203)):
        acknowledged_key(session, "tab", tab)
        acknowledged_key(session, "ret", enter)
        selected = session.shot(folder / f"desktop-0-appearance-{name}-keyboard.ppm")
        verify_compact_preview(selected, name)
        if not launcher_has_focus(selected, x, height - 214):
            raise AssertionError(f"{name} selection lost its keyboard focus marker")
    acknowledged_key(session, "tab", tab)
    acknowledged_key(session, "ret", enter)
    aurora = session.shot(folder / "desktop-0-appearance-aurora-keyboard.ppm")
    verify_aurora(aurora)
    verify_appearance_swatches(aurora)
    if not launcher_has_focus(aurora, 40, height - 177):
        raise AssertionError("Keyboard focus did not follow the Aurora option")
    acknowledged_key(session, "tab", tab)
    acknowledged_key(session, "ret", enter)
    keyboard_pearl = session.shot(folder / "desktop-0-appearance-keyboard-pearl.ppm")
    verify_text_pixels(keyboard_pearl, "appearance-pearl", "MINIMAL PEARL ON")
    if not launcher_has_focus(keyboard_pearl, 40, height - 141):
        raise AssertionError("Keyboard focus is not visible with Minimal Pearl active")
    if launcher_has_focus(keyboard_pearl, 148, height - 251):
        raise AssertionError("The previous Revert button kept a keyboard focus marker")
    acknowledged_key(session, "tab", tab)
    acknowledged_key(session, "ret", enter)
    light = session.shot(folder / "desktop-0-apps-keyboard-light.ppm")
    verify_crystal_light(light)
    verify_text_pixels(light, "appearance-light", "LIGHT ON")
    for _ in range(3):
        acknowledged_key(session, "tab", tab)
        session.drain_serial(0.1)
    acknowledged_key(session, "ret", enter)
    returned = session.shot(folder / "desktop-0-appearance-keyboard-back.ppm")
    verify_text_pixels(returned, "launcher-title", "APPLICATIONS")
    if not launcher_has_focus(returned, 40, height - 104):
        raise AssertionError("Back did not restore focus to the Appearance row")
    for _ in range(4):  # Appearance → Notes → Tools → Files → Terminal.
        acknowledged_key(session, "tab", tab)
        session.drain_serial(0.1)  # Allow the 80 ms sendkey hold to release.
    acknowledged_key(session, "ret", enter)
    terminal = session.shot(folder / "desktop-0-apps-keyboard-terminal.ppm")
    verify_text_pixels(terminal, "dock-apps", "A APPS")
    if color_at(terminal, *dock_marker) != bytes((83, 65, 145)):
        raise AssertionError("Keyboard app selection left a stale dock marker")
    if color_at(terminal, *probe) != color_at(baseline, *probe):
        raise AssertionError("Keyboard selection did not close Apps")
    # Reopen Apps over Terminal: Enter with no selection must not start its editor.
    acknowledged_key(session, "a", open_menu)
    since = acknowledged_key(session, "ret", enter)
    if b"R051 Terminal physical input acknowledged" in session.output[since:]:
        raise AssertionError("Launcher Enter leaked into Terminal")
    acknowledged_key(session, "tab", tab)
    acknowledged_key(session, "ret", enter)
    files = session.shot(folder / "desktop-0-apps-keyboard-files.ppm")
    changed(terminal, files, "keyboard application focus")
    if color_at(files, *probe) != color_at(baseline, *probe):
        raise AssertionError("Keyboard Files selection did not close Apps")
    verify_text_pixels(files, "files-note", "HELLO INDIANOS")


def exercise_launcher_arrows(session: QemuSession, folder: Path, size: tuple[int, int]) -> None:
    _, height = size
    focus = "desktop Apps keyboard focus advanced"
    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    acknowledged_key(session, "up", focus)  # Wrap to Tools.
    session.drain_serial(0.1)
    acknowledged_key(session, "up", focus)  # Notes.
    session.drain_serial(0.1)
    acknowledged_key(session, "up", focus)  # Back to Appearance.
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    session.drain_serial(0.1)
    for key, x, bottom, name in (("up", 40, 69, "studio"), ("up", 203, 104, "dark"),
                                 ("down", 40, 69, "studio-forward"), ("down", 40, 251, "back"),
                                 ("up", 40, 69, "studio-wrapped"), ("up", 203, 104, "wrapped")):
        acknowledged_key(session, key, focus)
        session.drain_serial(0.1)  # Let the physical sendkey hold release.
        frame = session.shot(folder / f"desktop-0-apps-arrows-{name}.ppm")
        if not launcher_has_focus(frame, x, height - bottom):
            raise AssertionError(f"Apps did not move keyboard focus to {name}")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    dark = session.shot(folder / "desktop-0-apps-arrows-dark-selected.ppm")
    verify_crystal_dark(dark)
    verify_text_pixels(dark, "appearance-dark", "DARK ON")
    acknowledged_key(session, "t", "desktop physical appearance preview acknowledged")
    acknowledged_key(session, "a", "R031.1 application launcher CLOSED")


def verify_recipe_comparison_swatches(frame: tuple[int,int,bytes]) -> None:
    height = frame[1]
    # Stored recipes use the wallpaper top/bottom and shell/dock/button
    # tokens respectively. The actual top bar uses shell, not top.
    for x, values in (
        (47, ((219,231,252),(246,233,248),(247,249,255),(236,241,253),(83,65,145))),
        (210, ((13,21,42),(27,38,68),(20,30,52),(28,39,66),(57,80,153))),
    ):
        for i, expected in enumerate(values):
            if color_at(frame,x+i*26,height-122) != bytes(expected):
                raise AssertionError(f"Recipe comparison swatch {i} at {x} differs from stored palette")


def exercise_theme_workshop(session: QemuSession, folder: Path, size: tuple[int, int]) -> None:
    width, height = size
    center = (width // 2, height // 2)
    pointer = center

    def click(x: int, bottom: int) -> None:
        nonlocal pointer
        target = (x, height - bottom)
        move_pointer(session, pointer, target)
        pointer_button(session, target, 1)
        pointer_button(session, target, 0)
        pointer = target

    def shot(label: str):
        nonlocal pointer
        move_pointer(session, pointer, center)
        pointer = center
        return session.shot(folder / f"desktop-0-theme-workshop-{label}.ppm")

    focus = "desktop Apps keyboard focus advanced"
    select = "desktop Apps keyboard selection acknowledged"
    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    for _ in range(3):  # Apps wraps through Tools and Notes to Appearance.
        acknowledged_key(session, "up", focus)
        session.drain_serial(0.1)
    acknowledged_key(session, "ret", select)  # Appearance.
    acknowledged_key(session, "up", focus)
    acknowledged_key(session, "ret", select)  # Theme Studio.
    click(245, 102)  # Style Studio.
    click(86, 76)    # Recipes.
    frame = shot("recipes-empty")
    verify_text_pixels(frame, "appearance-title", "THEME RECIPES")
    verify_text_pixels(frame, "appearance-session", "SESSION ONLY")
    click(86, 157)   # Save the running Light look to A.
    click(245, 184)  # Select B.
    click(245, 157)  # Save candidate Dark plus current style draft to B.
    click(86, 130)   # Preview B.
    if color_at(shot("recipe-preview"), width - 6, 4) != bytes((20, 30, 52)):
        raise AssertionError("Saved Dark recipe did not actually repaint the desktop")
    click(245, 130)  # Stop preview without applying.
    stopped = shot("recipe-preview-stopped")
    if color_at(stopped, width - 6, 4) != bytes((247, 249, 255)):
        raise AssertionError("Recipe preview wrote the applied theme")
    verify_text_pixels(stopped, "recipe-slot-a", "LIGHT")
    verify_text_pixels(stopped, "recipe-slot-b", "DARK")
    click(245, 210)  # Recovery.
    click(86, 102)    # Compare stored A and B without applying.
    compared = shot("recipe-slot-comparison")
    verify_text_pixels(compared, "appearance-title", "SLOT COMPARE")
    for side, theme, state in (("a","LIGHT","APPLIED"),("b","DARK","DIFFERS")):
        for part,value in (("theme",theme),("accent","AMBER"),("wall","WALL GRAD"),
                           ("chrome","CHROME STD"),("dock","DOCK STD"),("status",state)):
            verify_text_pixels(compared, f"recipe-compare-{side}-{part}", value)
    verify_recipe_comparison_swatches(compared)
    if color_at(compared,width-6,4)!=bytes((247,249,255)):
        raise AssertionError("Comparing stored recipes applied a theme")
    click(245, 76)   # Exact RGB token details.
    tokens = shot("recipe-rgb-tokens")
    verify_text_pixels(tokens, "appearance-title", "RECIPE TOKENS")
    for side,values in (("a",("DBE7FC","F6E9F8","F7F9FF","ECF1FD","534191","F79F3C")),
                        ("b",("0D152A","1B2644","141E34","1C2742","395099","F79F3C"))):
        for i,value in enumerate(values):
            verify_text_pixels(tokens, f"recipe-token-{side}-{i}", value)
    if color_at(tokens,width-6,4)!=bytes((247,249,255)):
        raise AssertionError("Inspecting exact recipe RGB tokens changed the applied theme")
    click(86, 76)    # Back to comparison.
    verify_text_pixels(shot("recipe-tokens-back"), "appearance-title", "SLOT COMPARE")
    click(86, 76)    # Back to Recovery.
    verify_text_pixels(shot("recipe-compare-back"), "appearance-title", "RECIPE UNDO")
    click(86, 130)   # Back to Recipes.
    click(86, 76)    # Clear B.
    click(245, 210)  # Recipe recovery.
    frame = shot("recipe-recovery")
    verify_text_pixels(frame, "appearance-title", "RECIPE UNDO")
    verify_text_pixels(frame, "appearance-session", "SESSION ONLY")
    click(86, 157)   # Undo the clear. It must not apply the palette.
    if color_at(shot("recipe-undo"), width - 6, 4) != bytes((247, 249, 255)):
        raise AssertionError("Recipe undo altered the applied theme")
    click(86, 130)   # Back.
    click(86, 130)   # Restored B can be previewed again.
    if color_at(shot("recipe-restored-preview"), width - 6, 4) != bytes((20, 30, 52)):
        raise AssertionError("Recipe undo did not restore B")
    acknowledged_key(session, "a", "R031.1 application launcher CLOSED")
    verify_crystal_light(shot("recipe-closed"))
    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    click(86, 89)    # Appearance.
    click(86, 57)    # Theme Studio.
    click(245, 102)  # Style.
    click(86, 76)    # Recipes.
    click(245, 184)  # Select B again.
    click(86, 130)
    if color_at(shot("recipe-reopened-preview"), width - 6, 4) != bytes((20, 30, 52)):
        raise AssertionError("Recipe shelf was lost when Apps closed")
    click(245, 210)  # Recovery cancels preview.
    click(245, 157)  # Redo clear.
    click(86, 130)   # Back.
    click(86, 130)   # Empty B cannot preview.
    empty = shot("recipe-redo-empty")
    verify_text_pixels(empty, "recipe-slot-a", "LIGHT")
    verify_text_pixels(empty, "recipe-slot-b", "EMPTY")
    if color_at(empty, width - 6, 4) != bytes((247, 249, 255)):
        raise AssertionError("Recipe redo did not clear B")
    click(86, 210)   # Back to Style Studio.
    click(245, 76)   # Gallery.
    frame = shot("gallery-light")
    verify_text_pixels(frame, "appearance-title", "THEME GALLERY")
    verify_text_pixels(frame, "appearance-session", "SESSION ONLY")
    click(245, 157)  # Dark family.
    click(245, 184)  # Prism.
    click(86, 130)   # Preview Prism.
    if color_at(shot("gallery-prism"), width - 6, 4) != bytes((30, 24, 48)):
        raise AssertionError("Gallery preview did not show selected Prism shell chrome")
    click(245, 130)  # Set candidate, not applied theme.
    frame = shot("gallery-candidate")
    verify_text_pixels(frame, "appearance-title", "THEME STUDIO")
    verify_text_pixels(frame, "appearance-session", "SESSION ONLY")
    acknowledged_key(session, "a", "R031.1 application launcher CLOSED")
    verify_crystal_light(shot("closed"))


def exercise_theme_studio(session: QemuSession, folder: Path, size: tuple[int, int]) -> None:
    width, height = size
    focus = "desktop Apps keyboard focus advanced"
    enter = "desktop Apps keyboard selection acknowledged"

    def move(key: str, n: int = 1) -> None:
        for _ in range(n):
            acknowledged_key(session, key, focus)
            session.drain_serial(0.1)

    def choose() -> None:
        acknowledged_key(session, "ret", enter)
        session.drain_serial(0.1)

    def screen(name: str):
        return session.shot(folder / f"desktop-0-theme-studio-{name}.ppm")

    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    move("up", 3)  # Apps wraps through Tools and Notes to Appearance.
    choose()  # Appearance.
    move("up")
    choose()  # Theme Studio, while the Gallery's original theme remains applied.
    compare = screen("compare")
    if color_at(compare, 43, height - 211) != bytes((219, 231, 252)):
        raise AssertionError("Theme Studio did not sample the live Crystal Light baseline")
    if color_at(compare, 206, height - 211) != bytes((13, 21, 42)):
        raise AssertionError("Theme Studio did not sample the actual Crystal Dark candidate")
    move("up")  # Ratio is the new final choice, without changing the theme.
    choose()
    ratios = screen("contrast-review")
    verify_text_pixels(ratios, "appearance-title", "CONTRAST")
    verify_text_pixels(ratios, "contrast-review-scope", "TOKEN PAIRS ONLY")
    verify_text_pixels(ratios, "contrast-review-threshold", "4.50 MIN P PASS F FAIL")
    for slot, (base, candidate) in enumerate((("11.68P", "15.17P"), ("10.87P", "13.53P"),
                                               ("09.37P", "09.63P"), ("10.48P", "12.15P"),
                                               ("08.29P", "07.55P"))):
        verify_text_pixels(ratios, f"contrast-review-base-{slot}", base)
        verify_text_pixels(ratios, f"contrast-review-next-{slot}", candidate)
    if color_at(ratios, width - 6, 4) != bytes((247, 249, 255)):
        raise AssertionError("Contrast review applied a theme instead of inspecting it")
    move("tab")
    choose()  # Select the Shell role, not a theme change.
    details = screen("contrast-shell-detail")
    verify_text_pixels(details, "appearance-title", "ROLE DETAIL")
    for field, label in (("contrast-detail-base-ink", "INK 263550"), ("contrast-detail-base-fill", "FILL F7F9FF"),
                         ("contrast-detail-base-ratio", "11.68P"), ("contrast-detail-next-ink", "INK ECF6FF"),
                         ("contrast-detail-next-fill", "FILL 141E34"), ("contrast-detail-next-ratio", "15.17P")):
        verify_text_pixels(details, field, label)
    if color_at(details, 43, height - 206) != bytes((247, 249, 255)) or color_at(details, 206, height - 206) != bytes((20, 30, 52)):
        raise AssertionError("Contrast role sample does not use the actual palette token fill")
    move("tab")
    choose()  # Back to selected Shell row.
    verify_text_pixels(screen("contrast-role-returned"), "appearance-title", "CONTRAST")
    move("up", 2)
    choose()  # Token-only summary; no theme application.
    summary = screen("contrast-summary")
    for side, ratio in (("base", "08.29P"), ("next", "07.55P")):
        verify_text_pixels(summary, f"contrast-summary-{side}-count", "5/5")
        verify_text_pixels(summary, f"contrast-summary-{side}-role", "ACTION")
        verify_text_pixels(summary, f"contrast-summary-{side}-ratio", ratio)
    move("tab",2)
    choose()  # Directly open the lowest base role.
    minimum = screen("contrast-summary-base-detail")
    verify_text_pixels(minimum,"appearance-title","ROLE DETAIL")
    verify_text_pixels(minimum,"contrast-detail-base-ratio","08.29P")
    verify_text_pixels(minimum,"contrast-detail-next-ratio","07.55P")
    move("tab")
    choose()
    verify_text_pixels(screen("contrast-summary-base-return"),"contrast-summary-base-role","ACTION")
    move("tab",2)
    choose()  # Back to Summary focus.
    move("up")  # CHANGE is before Summary; both read-only routes preserve the candidate.
    choose()
    delta=screen("contrast-delta")
    verify_text_pixels(delta,"appearance-title","RATIO CHANGES")
    verify_text_pixels(delta,"contrast-delta-header","NEXT MINUS BASE")
    for i,(role,value) in enumerate(zip(("SHELL","DOCK","ACTIVE","INACTIVE","ACTION"),("UP 03.49","UP 02.66","UP 00.26","UP 01.67","DN 00.74"))):
        verify_text_pixels(delta,f"contrast-delta-role-{i}",role)
        verify_text_pixels(delta,f"contrast-delta-value-{i}",value)
        verify_text_pixels(delta,f"contrast-delta-pass-{i}","SAME")
    move("tab")
    choose()
    move("tab",2)
    choose()  # Return to same comparison, Ratio focused.

    verify_text_pixels(screen("contrast-returned"), "appearance-title", "THEME STUDIO")
    move("tab", 3)
    choose()  # Inspect the candidate on the real desktop.
    preview = screen("candidate-preview")
    if color_at(preview, width - 6, 4) != bytes((20, 30, 52)):
        raise AssertionError("Candidate preview did not change the live desktop chrome")
    acknowledged_key(session, "a", "R031.1 application launcher CLOSED")
    verify_crystal_light(screen("discarded-preview"))

    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    move("up", 3)  # Apps wraps through Tools and Notes to Appearance.
    choose()
    move("up")
    choose()
    move("up", 4)
    choose()  # Dedicated Style page.
    move("tab", 2)
    choose()  # Next Accent, from amber to mint.
    styled = screen("mint-focus")
    if color_at(styled, 203, height - 195) != bytes((105, 215, 193)):
        raise AssertionError("Live Style preview changed its sample rather than its real keyboard focus")
    move("tab")
    choose()  # Accent gallery, preserves the Mint draft.
    verify_text_pixels(screen("accent-gallery"),"appearance-title","ACCENT COLORS")
    move("tab",5)
    choose()  # Teal, preview only.
    gallery=screen("accent-gallery-teal")
    if color_at(gallery,43,height-230)!=bytes((105,215,193)) or color_at(gallery,206,height-230)!=bytes((38,181,184)):
        raise AssertionError("Accent gallery failed to distinguish the draft from live candidate")
    if color_at(gallery,225,height-174)!=bytes((38,181,184)):
        raise AssertionError("Accent gallery Teal swatch does not match its actual preview token")
    move("tab",8)
    choose()  # Read-only token and effective focus inspector.
    detail=screen("accent-gallery-detail")
    verify_text_pixels(detail,"appearance-title","ACCENT DETAIL")
    verify_text_pixels(detail,"accent-detail-candidate","26B5B8")
    verify_text_pixels(detail,"accent-detail-focus","26B5B8")
    verify_text_pixels(detail,"accent-detail-reason","DRAFT TOKEN ACTIVE")
    move("tab");choose()
    move("tab")
    choose()  # Cancel returns to the exact prior Mint draft.
    returned=screen("accent-gallery-canceled")
    verify_text_pixels(returned,"appearance-title","STYLE STUDIO")
    if color_at(returned,43,height-230)!=bytes((105,215,193)):
        raise AssertionError("Cancel changed the Style draft")
    move("down")  # Style Edits, separate from applied style and recipes.
    choose()
    history=screen("style-history-before")
    verify_text_pixels(history,"appearance-title","STYLE HISTORY")
    if color_at(history,43,height-230)!=bytes((105,215,193)) or color_at(history,206,height-230)!=bytes((247,159,60)):
        raise AssertionError("Style history did not show current Mint and previous Amber")
    move("tab");choose()  # Undo only the private draft.
    undone_style=screen("style-history-undone")
    if color_at(undone_style,43,height-230)!=bytes((247,159,60)):
        raise AssertionError("Style history undo did not restore the exact prior draft")
    move("tab");choose()  # Redo the private Mint draft.
    redone_style=screen("style-history-redone")
    if color_at(redone_style,43,height-230)!=bytes((105,215,193)):
        raise AssertionError("Style history redo did not restore the exact draft")
    move("tab",2);choose()  # Applied-vs-draft comparison.
    compared=screen("style-compare")
    verify_text_pixels(compared,"appearance-title","STYLE COMPARE")
    verify_text_pixels(compared,"style-compare-changes","1 CHANGED")
    if color_at(compared,43,height-230)!=bytes((247,159,60)) or color_at(compared,206,height-230)!=bytes((105,215,193)):
        raise AssertionError("Applied-vs-draft comparison confused session and draft tokens")
    move("tab");choose()  # Return to History compare slot.
    move("up");choose()  # Back, focus restored to Style Edits.
    move("up",2) # Next Accent, then preserve the original Apply route.
    move("up", 2)
    choose()  # Apply Style and return to comparison.
    move("tab", 7);choose()  # Applied recovery, separate from draft undo.
    applied=screen("applied-recovery")
    verify_text_pixels(applied,"appearance-title","APPLIED UNDO")
    if color_at(applied,43,height-209)!=bytes((105,215,193)) or color_at(applied,206,height-209)!=bytes((247,159,60)):
        raise AssertionError("Applied recovery did not show exact current and previous styles")
    move("up");choose()  # Toggle a private live preview.
    preview_history=screen("applied-recovery-preview")
    if color_at(preview_history,240,height-65)!=bytes((247,159,60)) or color_at(preview_history,43,height-209)!=bytes((105,215,193)):
        raise AssertionError("Live recovery preview applied the historical value or failed to preview its accent")
    choose()  # Stop preview, leave the original applied style.
    restored_preview=screen("applied-recovery-preview-stopped")
    if color_at(restored_preview,240,height-65)!=bytes((105,215,193)):
        raise AssertionError("Stopped recovery preview did not return to the real applied accent")
    move("tab");choose()
    undone=screen("applied-recovery-undone")
    if color_at(undone,43,height-209)!=bytes((247,159,60)):
        raise AssertionError("Recovery did not restore the preceding applied style")
    move("tab");choose()
    redone=screen("applied-recovery-redone")
    if color_at(redone,43,height-209)!=bytes((105,215,193)):
        raise AssertionError("Recovery did not restore the redone applied style")
    move("tab");choose()
    acknowledged_key(session, "a", "R031.1 application launcher CLOSED")
    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    move("up", 3)  # Apps wraps through Tools and Notes to Appearance.
    retained = screen("mint-retained")
    if color_at(retained, 42, height - 104) != bytes((105, 215, 193)):
        raise AssertionError("Applied accent was not retained outside the Studio")
    choose()  # Appearance.
    move("up")
    choose()  # Theme Studio.
    move("up", 4)
    choose()  # Style.
    move("up", 3)
    choose()  # Reset the draft only.
    move("down", 2)
    choose()  # Apply the reset.
    acknowledged_key(session, "a", "R031.1 application launcher CLOSED")
    verify_crystal_light(screen("reset"))

    # The real applied style reset is the newest Session Changes event.
    # Inspect both retained applied states; this must not reapply a draft
    # or reopen Style Studio. Restore pointer and leave the desktop intact.
    center = (width // 2, height // 2)
    panel, status = width - 434, (width - 90, 22)
    pointer = center

    def history_click(target: tuple[int, int]) -> None:
        nonlocal pointer
        move_pointer(session, pointer, target)
        pointer_button(session, target, 1)
        pointer_button(session, target, 0)
        pointer = target

    history_click(status)
    history_click((panel + 78, 339))  # Diagnostics
    history_click((panel + 78, 339))  # Session Changes
    changes = screen("applied-style-session-history")
    verify_text_pixels(changes, "status-tray-title", "SESSION CHANGES")
    verify_text_pixels(changes, "status-tray-detail", "1 STYLE APPLIED")
    verify_text_pixels(changes, "status-tray-detail", "2 STYLE APPLIED", (0, 23))
    history_click((panel + 247, 262))  # latest accepted reset
    detail = screen("applied-style-reset-detail")
    verify_session_entry_title(detail, changes, "STYLE CHANGE", 1)
    for row, label in enumerate(("ACCENT MINT TO AMBER", "WALL GRAD TO WALL GRAD",
                                 "CHROME STD TO CHROME STD", "DOCK STD TO DOCK STD")):
        verify_text_pixels(detail, "status-tray-detail", label, (0, row * 23))
    history_click((panel + 78, 226))
    history_click((panel + 78, 302))  # preceding accepted redo
    earlier = screen("applied-style-redo-detail")
    verify_session_entry_title(earlier, changes, "STYLE CHANGE", 2)
    verify_text_pixels(earlier, "status-tray-detail", "ACCENT AMBER TO MINT")
    history_click(status)
    move_pointer(session, pointer, center)
    verify_crystal_light(screen("style-detail-closed"))


def verify_wallpaper_profile(frame, mode: str, *, style_ui: bool=True) -> None:
    """Exact original Crystal Light gradient stops and independent row oracle."""
    w,h=frame[:2];span=h-1
    top=(219,231,252);bottom=(246,233,248)
    for y in (65,h//3,h//2-1,h//2,h-66):
        distance=min(y,span-y)
        if mode=="HORIZON":weight=distance*span//(span//2)
        elif mode=="GLOW":weight=span-distance*span//(span//2)
        elif mode=="GRADIENT":weight=y
        else:raise AssertionError("unknown native wallpaper profile")
        expected=bytes((a*(span-weight)+b*weight)//span for a,b in zip(top,bottom))
        if color_at(frame,w-2,y)!=expected:
            raise AssertionError(f"wallpaper {mode} actual row {y} differs from exact stop interpolation")
    if style_ui:
        verify_text_pixels(frame,"wallpaper-mode",mode)
        verify_text_pixels(frame,"wallpaper-position",{"GRADIENT":"1/5","HORIZON":"4/5","GLOW":"5/5"}[mode])


def exercise_wallpaper_profiles(session: QemuSession, folder: Path, size: tuple[int,int]) -> None:
    """Actual physical native style previews, then cancel to the original theme."""
    width,height=size;pointer=(width//2,height//2);park=(width//2,height-12)
    def click(target):
        nonlocal pointer
        move_pointer(session,pointer,target)
        pointer_button(session,target,1);pointer_button(session,target,0)
        pointer=target
    def shot(name):
        nonlocal pointer
        move_pointer(session,pointer,park);pointer=park
        return session.shot(folder/f"desktop-0-style-wallpaper-{name}.ppm")
    acknowledged_key(session,"a","R031.1 application launcher OPEN")
    click((84,height-90));click((84,height-57));click((245,height-102))
    verify_wallpaper_profile(shot("baseline"),"GRADIENT")
    for _ in range(3):click((100,height-157))
    verify_wallpaper_profile(shot("horizon"),"HORIZON")
    click((100,height-157));verify_wallpaper_profile(shot("glow"),"GLOW")
    click((100,height-102))
    verify_wallpaper_profile(shot("canceled"),"GRADIENT",style_ui=False)
    acknowledged_key(session,"a","R031.1 application launcher CLOSED")
    # The following Theme Workshop starts at center; do not leave the
    # physical pointer parked over the dock after the canceled preview.
    move_pointer(session, pointer, (width//2, height//2))


def exercise_minimal_pearl(session: QemuSession, folder: Path, size: tuple[int, int]) -> None:
    width, height = size
    center = (width // 2, height // 2)
    pearl = (100, height - 126)
    focus = "desktop Apps keyboard focus advanced"
    enter = "desktop Apps keyboard selection acknowledged"
    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    for _ in range(3):  # Apps wraps through Tools and Notes to Appearance.
        acknowledged_key(session, "up", focus)
        session.drain_serial(0.1)
    acknowledged_key(session, "ret", enter)
    move_pointer(session, center, pearl)
    pointer_button(session, pearl, 1)
    pointer_button(session, pearl, 0)
    move_pointer(session, pearl, center)
    selected = session.shot(folder / "desktop-0-appearance-pearl-selected.ppm")
    verify_text_pixels(selected, "appearance-pearl", "MINIMAL PEARL ON")
    for y, rgb in ((4, (255, 253, 247)), (47, (167, 151, 122)),
                   (height - 8, (246, 241, 230))):
        if color_at(selected, width - 6, y) != bytes(rgb):
            raise AssertionError("Minimal Pearl did not paint the expected shell chrome")
    verify_text_pixels(selected, "files-note", "HELLO INDIANOS", require_clear_files_canvas=True)
    # Reenter with Pearl selected, preview Dark, then restore Pearl by mouse.
    # Separate Back and Revert hit regions must keep the pointer interaction
    # inside Appearance, with the selected palette and Files content intact.
    back, appearance = (100, height - 242), (100, height - 89)
    dark, revert, default = (250, height - 89), (180, height - 242), (280, height - 242)
    previous = center
    for target in (back, appearance, dark, default, revert):
        move_pointer(session, previous, target)
        pointer_button(session, target, 1)
        pointer_button(session, target, 0)
        if target == dark:
            verify_crystal_dark(session.shot(folder / "desktop-0-appearance-before-revert.ppm"))
        if target == default:
            verify_crystal_light(session.shot(folder / "desktop-0-appearance-default.ppm"))
        previous = target
    move_pointer(session, previous, center)
    reverted = session.shot(folder / "desktop-0-appearance-mouse-revert.ppm")
    verify_text_pixels(reverted, "appearance-pearl", "MINIMAL PEARL ON")
    if color_at(reverted, width - 6, 4) != bytes((255, 253, 247)):
        raise AssertionError("Revert did not restore the non-default entry theme")
    verify_text_pixels(reverted, "files-note", "HELLO INDIANOS", require_clear_files_canvas=True)
    acknowledged_key(session, "a", "R031.1 application launcher CLOSED")
    closed = session.shot(folder / "desktop-0-appearance-pearl-closed.ppm")
    if color_at(closed, width - 6, 4) != bytes((255, 253, 247)):
        raise AssertionError("Minimal Pearl preview vanished after closing Apps")
    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    acknowledged_key(session, "t", "desktop physical appearance preview acknowledged")
    acknowledged_key(session, "a", "R031.1 application launcher CLOSED")
    verify_crystal_light(session.shot(folder / "desktop-0-appearance-pearl-reset.ppm"))




def verify_query_caret(frame: tuple[int, int, bytes], *, command: bool, position: int) -> None:
    if not 0 <= position <= 16:
        raise AssertionError("invalid bounded insertion position")
    _, height, _ = frame
    top = height - (233 if command else 152)
    left = 41 + 12 * position
    ink = bytes((38, 53, 80))
    for y in range(top, top + 3):
        for x in range(40, 236):
            if (color_at(frame, x, y) == ink) != (left <= x < left + 3):
                raise AssertionError("search insertion marker is misplaced or leaves stray ink")


def query_cursor_key(session: QemuSession, key: str, marker: str) -> None:
    if key not in ("bracket_left", "bracket_right", "shift-bracket_left", "shift-bracket_right"):
        raise AssertionError("unapproved physical search cursor key")
    boundary = len(session.output)
    session.hmp(f"sendkey {key} 80")
    session.until(marker, 20, since=boundary)
    verify_frame_publication(bytes(session.output), boundary)


def query_digit_key(session: QemuSession, digit: str) -> None:
    """One physical desktop search digit, not an expanded Terminal command."""
    if len(digit) != 1 or digit not in "0123456789":
        raise AssertionError("unapproved physical search digit")
    boundary = len(session.output)
    session.hmp(f"sendkey {digit} 80")
    session.until("desktop Apps search query acknowledged", 20, since=boundary)
    verify_frame_publication(bytes(session.output), boundary)


def files_digit_key(session: QemuSession, digit: str) -> None:
    """Inject one fixed physical digit only in the foreground Files browser."""
    if len(digit) != 1 or digit not in "0123456789":
        raise AssertionError("unapproved physical Files digit")
    boundary = len(session.output)
    session.hmp(f"sendkey {digit} 80")
    session.until("desktop Files browser action acknowledged", 20, since=boundary)
    verify_frame_publication(bytes(session.output), boundary)


def exercise_app_search(session: QemuSession, folder: Path, size: tuple[int, int]) -> None:
    width, height = size
    center = (width // 2, height // 2)
    query = "desktop Apps search query acknowledged"
    open_apps = "R031.1 application launcher OPEN"
    acknowledged_key(session, "a", open_apps)
    acknowledged_key(session, "s", "desktop Apps search opened")
    opened = session.shot(folder / "desktop-0-app-search-open.ppm")
    verify_text_pixels(opened, "search-title", "APP SEARCH")
    verify_text_pixels(opened, "search-query", "TYPE TO FILTER")
    verify_text_pixels(opened, "app-search-count", "3 APPS")
    verify_text_pixels(opened, "search-files", "FILE MANAGER")
    verify_text_pixels(opened, "search-terminal", "TERMINAL")
    verify_text_pixels(opened, "search-notes", "NOTES")
    cut = acknowledged_key(session, "q", query)
    empty = session.shot(folder / "desktop-0-app-search-no-match.ppm")
    verify_text_pixels(empty, "search-query", "Q")
    verify_text_pixels(empty, "search-files", "NO MATCH")
    verify_text_pixels(empty, "app-search-count", "0 APPS")
    verify_text_pixels(empty, "search-terminal", "FIND IN COMMANDS")
    if SHUTDOWN.encode() in session.output[cut:]:
        raise AssertionError("Search key escaped into the desktop shutdown path")
    acknowledged_key(session, "backspace", query)
    query_digit_key(session, "9")
    no_match = session.shot(folder / "desktop-0-app-search-no-view-match.ppm")
    verify_text_pixels(no_match, "app-search-no-match-hint", "TRY BROWSE OR JOURNAL")
    acknowledged_key(session, "backspace", query)
    reset = session.shot(folder / "desktop-0-app-search-backspace.ppm")
    verify_text_pixels(reset, "search-query", "TYPE TO FILTER")
    verify_text_pixels(reset, "app-search-count", "3 APPS")
    # Aliases share the command index; ordinary Search never opens a Settings
    # action or a non-app route. Ambiguous Enter must remain inert.
    def clear_query(previous: str) -> None:
        button = (260, height - 202)
        move_pointer(session, center, button)
        pointer_button(session, button, 1)
        pointer_button(session, button, 0)
        move_pointer(session, button, center)
        verify_text_pixels(session.shot(folder / f"desktop-0-app-search-{previous}-cleared.ppm"),
                           "app-search-count", "3 APPS")

    # A rejected 17th character must not launch the valid 16-byte prefix.
    for key in ("j", "o", "u", "r", "n", "a", "l", *("spc",) * 9, "x"):
        if key == "spc":
            session.drain_serial(0.1)
        acknowledged_key(session, key, query)
    overflow = session.shot(folder / "desktop-0-app-search-overflow.ppm")
    verify_text_pixels(overflow, "app-search-count", "0 APPS")
    verify_text_pixels(overflow, "search-files", "QUERY TOO LONG")
    verify_text_pixels(overflow, "app-search-no-match-hint", "BACKSPACE TO FIX")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    verify_text_pixels(session.shot(folder / "desktop-0-app-search-overflow-enter.ppm"),
                       "search-title", "APP SEARCH")
    old_row = (100, height - 120)
    move_pointer(session, center, old_row)
    pointer_button(session, old_row, 1)
    pointer_button(session, old_row, 0)
    move_pointer(session, old_row, center)
    verify_text_pixels(session.shot(folder / "desktop-0-app-search-overflow-pointer.ppm"),
                       "search-title", "APP SEARCH")
    acknowledged_key(session, "backspace", query)
    recovered = session.shot(folder / "desktop-0-app-search-overflow-recovered.ppm")
    verify_text_pixels(recovered, "app-search-count", "1 APP ")
    verify_text_pixels(recovered, "search-files", "NOTES")
    clear_query("overflow")

    # A real view match is discoverable from app-only Search, but does not
    # launch on bare Enter. Explicitly widen to the existing review palette.
    for char in "math":
        acknowledged_key(session, char, query)
    suggestion = session.shot(folder / "desktop-0-app-search-find-views.ppm")
    verify_text_pixels(suggestion, "app-search-count", "0 APPS")
    verify_text_pixels(suggestion, "search-terminal", "FIND IN COMMANDS")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    verify_text_pixels(session.shot(folder / "desktop-0-app-search-find-views-inert.ppm"),
                       "search-title", "APP SEARCH")
    acknowledged_key(session, "up", "desktop Apps keyboard focus advanced")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    widened = session.shot(folder / "desktop-0-app-search-widened.ppm")
    verify_text_pixels(widened, "settings-title", "REVIEW RESULTS", (0, -35))
    verify_text_pixels(widened, "search-query", "MATH", (0, -81))
    verify_text_pixels(widened, "search-files", "CALCULATOR", (0, -85))
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    preview = session.shot(folder / "desktop-0-app-search-view-preview.ppm")
    verify_text_pixels(preview, "settings-title", "COMMAND REVIEW", (0, -35))
    verify_text_pixels(preview, "search-query", "NO ACTION TAKEN", (0, 44))
    # Search owns printable input, including A. Dismiss via backdrop, then
    # start fresh without activating the reviewed view.
    backdrop = (width - 40, 100)
    move_pointer(session, center, backdrop)
    pointer_button(session, backdrop, 1)
    pointer_button(session, backdrop, 0)
    move_pointer(session, backdrop, center)
    acknowledged_key(session, "a", open_apps)
    acknowledged_key(session, "s", "desktop Apps search opened")

    # Correct a missed character in the middle; do not erase the suffix.
    for char in "brwse":
        acknowledged_key(session, char, query)
    typo = session.shot(folder / "desktop-0-app-search-typo.ppm")
    verify_text_pixels(typo, "search-query", "BRWSE")
    verify_query_caret(typo, command=False, position=5)
    point = (66, height - 164)  # Insertion after BR.
    move_pointer(session, center, point)
    pointer_button(session, point, 1)
    pointer_button(session, point, 0)
    move_pointer(session, point, center)
    acknowledged_key(session, "o", query)
    corrected = session.shot(folder / "desktop-0-app-search-caret-corrected.ppm")
    verify_text_pixels(corrected, "search-query", "BROWSE")
    verify_text_pixels(corrected, "search-files", "FILE MANAGER")
    verify_text_pixels(corrected, "app-search-count", "1 APP")
    verify_query_caret(corrected, command=False, position=3)
    verify_text_pixels(corrected, "app-query-cursor-hint", "[]")
    recovery=(150,height-202)
    move_pointer(session,center,recovery);pointer_button(session,recovery,1);pointer_button(session,recovery,0);move_pointer(session,recovery,center)
    undo_edit=session.shot(folder/"desktop-0-app-search-edit-undone.ppm")
    verify_text_pixels(undo_edit,"search-query","BRWSE")
    verify_query_caret(undo_edit,command=False,position=2)
    move_pointer(session,center,recovery);pointer_button(session,recovery,1);pointer_button(session,recovery,0);move_pointer(session,recovery,center)
    redo_edit=session.shot(folder/"desktop-0-app-search-edit-redone.ppm")
    verify_text_pixels(redo_edit,"search-query","BROWSE")
    verify_text_pixels(redo_edit,"search-files","FILE MANAGER")
    verify_query_caret(redo_edit,command=False,position=3)
    query_cursor_key(session, "bracket_left", query)
    moved = session.shot(folder / "desktop-0-app-search-caret-left.ppm")
    verify_text_pixels(moved, "search-query", "BROWSE")
    verify_query_caret(moved, command=False, position=2)
    clear_query("cursor-recovery")
    cleared = session.shot(folder / "desktop-0-app-search-undo-clear.ppm")
    verify_app_search_clear(cleared, undo=True)
    button = (260, height - 202)
    move_pointer(session, center, button)
    pointer_button(session, button, 1)
    pointer_button(session, button, 0)
    move_pointer(session, button, center)
    restored = session.shot(folder / "desktop-0-app-search-restored-query.ppm")
    verify_app_search_clear(restored, undo=False)
    verify_text_pixels(restored, "search-query", "BROWSE")
    verify_text_pixels(restored, "app-search-count", "1 APP")
    verify_query_caret(restored, command=False, position=2)
    query_cursor_key(session, "shift-bracket_right", query)
    end = session.shot(folder / "desktop-0-app-search-caret-end.ppm")
    verify_text_pixels(end, "search-files", "FILE MANAGER")
    verify_query_caret(end, command=False, position=6)
    clear_query("corrected")
    for char in "browse":
        acknowledged_key(session, char, query)
    alias = session.shot(folder / "desktop-0-app-search-browse-alias.ppm")
    verify_text_pixels(alias, "search-query", "BROWSE")
    verify_text_pixels(alias, "app-search-count", "1 APP")
    verify_text_pixels(alias, "search-files", "FILE MANAGER")
    clear_query("browse")
    for char in "documents":
        acknowledged_key(session, char, query)
    documents = session.shot(folder / "desktop-0-app-search-documents-alias.ppm")
    verify_text_pixels(documents, "search-query", "DOCUMENTS")
    verify_text_pixels(documents, "app-search-count", "1 APP")
    verify_text_pixels(documents, "search-files", "FILE MANAGER")
    clear_query("documents")
    for char in "open":
        acknowledged_key(session, char, query)
    ambiguous = session.shot(folder / "desktop-0-app-search-ambiguous.ppm")
    verify_text_pixels(ambiguous, "app-search-count", "3 APPS")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    verify_text_pixels(session.shot(folder / "desktop-0-app-search-ambiguous-inert.ppm"),
                       "search-title", "APP SEARCH")
    clear_query("open")
    for char in "console":
        acknowledged_key(session, char, query)
    console = session.shot(folder / "desktop-0-app-search-console-alias.ppm")
    verify_text_pixels(console, "app-search-count", "1 APP")
    verify_text_pixels(console, "search-files", "TERMINAL")
    verify_text_pixels(console, "search-terminal", " ")
    old_row = (100, height - 90)
    move_pointer(session, center, old_row)
    pointer_button(session, old_row, 1)
    pointer_button(session, old_row, 0)
    move_pointer(session, old_row, center)
    verify_text_pixels(session.shot(folder / "desktop-0-app-search-compact-blank-inert.ppm"),
                       "search-files", "TERMINAL")
    clear_query("console")
    # MI remains the original partial match unique to Terminal.
    acknowledged_key(session, "m", query)
    acknowledged_key(session, "i", query)
    match = session.shot(folder / "desktop-0-app-search-terminal-match.ppm")
    verify_text_pixels(match, "search-query", "MI")
    verify_text_pixels(match, "search-files", "TERMINAL")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    terminal = session.shot(folder / "desktop-0-app-search-keyboard-selected.ppm")
    verify_text_pixels(terminal, "dock-apps", "A APPS")
    if color_at(terminal, 280, height - 32) != bytes((83, 65, 145)):
        raise AssertionError("Selecting the unique result did not focus Terminal")

    # Start an editor, then open Search by pointer while the editor is pending.
    session.drain_serial(0.1)  # Release the preceding physical Enter before resending it.
    first_edit_at = acknowledged_key(session, "ret")
    # This scenario is the first editor activation on the initial desktop boot.
    verify_editor_authority(bytes(session.output), first_edit_at)
    acknowledged_key(session, "c")
    pending = session.shot(folder / "desktop-0-notes-launch-pending-command.ppm")
    dock, header, files = (60, height - 25), (280, height - 200), (100, height - 126)
    move_pointer(session, center, dock)
    pointer_button(session, dock, 1)
    pointer_button(session, dock, 0)
    move_pointer(session, dock, header)
    pointer_button(session, header, 1)
    pointer_button(session, header, 0)
    move_pointer(session, header, center)
    cut = acknowledged_key(session, "f", query)
    acknowledged_key(session, "i", query)
    filtered = session.shot(folder / "desktop-0-app-search-files-match.ppm")
    verify_text_pixels(filtered, "search-query", "FI")
    verify_text_pixels(filtered, "search-files", "FILE MANAGER")
    if ACK.encode() in session.output[cut:]:
        raise AssertionError("Search text leaked into the pending Terminal editor")
    physical_focus(session, center, files, "Files")
    move_pointer(session, files, center)
    closed = session.shot(folder / "desktop-0-app-search-mouse-selected.ppm")
    verify_text_pixels(closed, "dock-apps", "A APPS")
    verify_text_pixels(closed, "files-note", "HELLO INDIANOS")
    notes = (235, height - 89)
    def click_notes():
        move_pointer(session, center, dock)
        pointer_button(session, dock, 1)
        pointer_button(session, dock, 0)
        move_pointer(session, dock, notes)
        pointer_button(session, notes, 1)
        pointer_button(session, notes, 0)
        move_pointer(session, notes, center)
    since = len(session.output)
    click_notes()
    session.until("desktop Notes launcher kept active Terminal work", 20, since=since)
    restored = session.shot(folder / "desktop-0-notes-launch-busy-preserved.ppm")
    x, y, span = text_field_bounds(restored, "terminal")
    for row in range(y, y + 14):
        offset = (row * width + x) * 3
        if restored[2][offset:offset+span*3] != pending[2][offset:offset+span*3]:
            raise AssertionError("Selecting Notes replaced the pending Terminal input")
    if b"desktop Notes opened from launcher" in session.output[since:]:
        raise AssertionError("Notes opened over an active Terminal command")
    # A pointer in an ordinary Terminal edit row is not a Notes
    # action and must never insert or submit an editor character.
    px,py,_=text_field_bounds(restored,"terminal");point=(px+30,py+7)
    move_pointer(session,center,point);start=len(session.output)
    pointer_button(session,point,1);pointer_button(session,point,0);move_pointer(session,point,center)
    same=settled_frame(session,folder/"desktop-0-terminal-notes-pointer-ignored.ppm")
    if frame_region(same,(x,y,x+span,y+14))!=frame_region(pending,(x,y,x+span,y+14)):
        raise AssertionError("Notes pointer candidate altered ordinary Terminal input")
    if b"desktop Notes menu pointer acknowledged" in session.output[start:]:
        raise AssertionError("Ordinary Terminal admitted a Notes menu action")
    acknowledged_key(session, "tab")  # Explicitly discard the unsubmitted editor line.
    since = len(session.output)
    click_notes()
    session.until("desktop Notes opened from launcher", 20, since=since)
    verify_text_pixels(session.shot(folder / "desktop-0-notes-mouse-open.ppm"),
                       "terminal", "HOME CANVAS NOTES", (0, -58))
    if NAMED_COMMIT.encode() in session.output[since:]:
        raise AssertionError("Pointer launch submitted a storage command")
    # Click the menu's visible N New label; the action only changes the
    # Notes page. A second press on the old location cannot type into it.
    menu=settled_frame(session,folder/"desktop-0-notes-menu-pointer-before.ppm")
    tx,ty,tw=text_field_bounds(menu,"terminal");point=(tx+30,ty+7)
    move_pointer(session,center,point);start=len(session.output)
    pointer_button(session,point,1)
    session.until("desktop Notes menu pointer acknowledged",20,since=start)
    pointer_button(session,point,0);move_pointer(session,point,center)
    new_note=settled_frame(session,folder/"desktop-0-notes-menu-pointer-new.ppm")
    verify_text_pixels(new_note,"terminal","NEW NOTE NAME",(0,-58))
    move_pointer(session,center,point);ignored=len(session.output)
    pointer_button(session,point,1);pointer_button(session,point,0);move_pointer(session,point,center)
    unchanged=settled_frame(session,folder/"desktop-0-notes-menu-pointer-context-inert.ppm")
    if frame_region(new_note,(tx,ty-38,tx+tw,ty+14))!=frame_region(unchanged,(tx,ty-38,tx+tw,ty+14)):
        raise AssertionError("Stale Notes-menu pointer typed into the name form")
    if any(mark in session.output[ignored:] for mark in
           (b"desktop Notes menu pointer acknowledged",NAMED_COMMIT.encode(),b"desktop broker read named selected-volume file")):
        raise AssertionError("Stale Notes pointer navigation dispatched a read or write")
    acknowledged_key(session, "tab")  # Close the empty new-note form.
    start=len(session.output);click_notes()
    session.until("desktop Notes opened from launcher",20,since=start)
    point=(tx+8*12+25,ty-38+7)
    move_pointer(session,center,point);start=len(session.output)
    pointer_button(session,point,1)
    session.until("desktop Notes menu pointer acknowledged",20,since=start)
    pointer_button(session,point,0);move_pointer(session,point,center)
    help_page=settled_frame(session,folder/"desktop-0-notes-menu-pointer-help.ppm")
    verify_text_pixels(help_page,"terminal","NOTES HELP 1 OF 6 BACK",(0,-58))
    verify_text_pixels(help_page,"terminal","PREV  NEXT   1-6 KEYS")
    help_start=len(session.output)
    for col,topic,label in ((6,2,"next"),(0,1,"prev"),(0,1,"first-boundary")):
        point=(tx+col*12+20,ty+7)
        move_pointer(session,center,point);start=len(session.output)
        pointer_button(session,point,1)
        session.until("desktop Notes menu pointer acknowledged",20,since=start)
        pointer_button(session,point,0);move_pointer(session,point,center)
        page=settled_frame(session,folder/f"desktop-0-notes-help-pointer-{label}.ppm")
        verify_text_pixels(page,"terminal",f"NOTES HELP {topic} OF 6 BACK",(0,-58))
    if any(marker in session.output[help_start:] for marker in
           (NAMED_COMMIT.encode(),b"desktop broker read named selected-volume file")):
        raise AssertionError("Help navigation touched storage")
    point=(tx+18*12+20,ty-58+7)
    move_pointer(session,center,point);start=len(session.output)
    pointer_button(session,point,1)
    session.until("desktop Notes menu pointer acknowledged",20,since=start)
    pointer_button(session,point,0);move_pointer(session,point,center)
    verify_text_pixels(settled_frame(session,folder/"desktop-0-notes-menu-pointer-back.ppm"),
                       "terminal","HOME CANVAS NOTES",(0,-58))
    # Browse's filter controls operate on already received names only.
    acknowledged_key(session,"b")
    listing_start=acknowledged_key(session,"ret")
    session.until("desktop Notes received complete shared names",20,since=listing_start)
    before_filter=settled_frame(session,folder/"desktop-0-notes-pointer-catalog.ppm")
    verify_text_pixels(before_filter,"terminal","F FILTER I OPT V PIN",(0,-19))
    def catalog_pointer(col):
        p=(tx+col*12+18,ty-19+7)
        move_pointer(session,center,p);since=len(session.output)
        pointer_button(session,p,1)
        session.until("desktop Notes menu pointer acknowledged",20,since=since)
        pointer_button(session,p,0);move_pointer(session,p,center)
    catalog_pointer(0)
    verify_text_pixels(settled_frame(session,folder/"desktop-0-notes-pointer-filter.ppm"),
                       "terminal","FILTER NOTE NAMES",(0,-58))
    for key in ("z","z","z","ret"):
        acknowledged_key(session,key)
    missing=settled_frame(session,folder/"desktop-0-notes-pointer-filter-empty.ppm")
    verify_text_pixels(missing,"terminal","NO MATCHING FILES",(0,-38))
    verify_text_pixels(missing,"terminal","C CLEAR  F FILTER",(0,-19))
    catalog_pointer(9)
    verify_text_pixels(settled_frame(session,folder/"desktop-0-notes-pointer-filter-reopen.ppm"),
                       "terminal","FILTER NOTE NAMES",(0,-58))
    acknowledged_key(session,"tab")
    catalog_pointer(0)
    restored=settled_frame(session,folder/"desktop-0-notes-pointer-filter-clear.ppm")
    verify_text_pixels(restored,"terminal","F FILTER I OPT V PIN",(0,-19))
    if frame_region(restored,(tx,ty-38,tx+tw,ty-24))!=frame_region(before_filter,(tx,ty-38,tx+tw,ty-24)):
        raise AssertionError("Clearing the filter failed to restore the original selected name")
    if session.output[listing_start:].count(b"desktop Notes received complete shared names")!=1 or any(
        marker in session.output[listing_start:] for marker in
        (NAMED_COMMIT.encode(),b"desktop broker read named selected-volume file")):
        raise AssertionError("Pointer-only filter controls issued unexpected storage requests")
    acknowledged_key(session,"tab")
    point=(tx+15*12+18,ty-38+7)
    move_pointer(session,center,point);start=len(session.output)
    pointer_button(session,point,1)
    session.until("desktop Notes menu pointer closed",20,since=start)
    pointer_button(session,point,0);move_pointer(session,point,center)
    verify_text_pixels(settled_frame(session,folder/"desktop-0-notes-menu-pointer-close.ppm"),
                       "terminal","TERMINAL READY N NOTES")
    if any(marker in session.output[start:] for marker in
           (NAMED_COMMIT.encode(),b"desktop broker read named selected-volume file")):
        raise AssertionError("Menu close touched storage")
    acknowledged_key(session, "1", "R031.1 user switched to Files app")
    # Use the ordinary Apps Search alias; the existing Notes launcher gate
    # remains responsible for the actual editor opening.
    session.drain_serial(0.1)
    acknowledged_key(session, "a", open_apps)
    acknowledged_key(session, "s", "desktop Apps search opened")
    for char in "journal":
        acknowledged_key(session, char, query)
    journal = session.shot(folder / "desktop-0-app-search-journal-alias.ppm")
    verify_text_pixels(journal, "search-query", "JOURNAL")
    verify_text_pixels(journal, "app-search-count", "1 APP")
    verify_text_pixels(journal, "search-files", "NOTES")
    since = acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    session.until("desktop Notes opened from launcher", 20, since=since)
    verify_text_pixels(session.shot(folder / "desktop-0-app-search-journal-open.ppm"),
                       "terminal", "HOME CANVAS NOTES", (0, -58))
    if NAMED_COMMIT.encode() in session.output[since:]:
        raise AssertionError("Opening Notes from a search alias wrote storage")
    acknowledged_key(session, "tab")
    acknowledged_key(session, "1", "R031.1 user switched to Files app")
    acknowledged_key(session, "a", open_apps)
    acknowledged_key(session, "s", "desktop Apps search opened")
    for char in "journal":
        acknowledged_key(session, char, query)
    # The first compact row, not Notes' former unfiltered slot, is now its
    # pointer target. The existing one-shot Notes admission remains required.
    first = (100, height - 126)
    since = len(session.output)
    move_pointer(session, center, first)
    pointer_button(session, first, 1)
    pointer_button(session, first, 0)
    move_pointer(session, first, center)
    session.until("desktop Notes opened from launcher", 20, since=since)
    verify_text_pixels(session.shot(folder / "desktop-0-app-search-compact-pointer-notes.ppm"),
                       "terminal", "HOME CANVAS NOTES", (0, -58))
    if NAMED_COMMIT.encode() in session.output[since:]:
        raise AssertionError("Compact pointer launch wrote storage")
    acknowledged_key(session, "tab")
    acknowledged_key(session, "1", "R031.1 user switched to Files app")


def verify_files_browser_spacing(frame: tuple[int, int, bytes]) -> None:
    """Check every inter-row gutter and the full margin that hid stale header ink."""
    x, top, width = text_field_bounds(frame, "files-browser-0")
    bg = bytes((247, 250, 255))
    left = x - 18
    for before_row, after_row in zip(range(6), range(1, 7)):
        _, row_y, _ = text_field_bounds(frame, f"files-browser-{before_row}")
        _, next_y, _ = text_field_bounds(frame, f"files-browser-{after_row}")
        gutter_y = row_y + 14
        if next_y - gutter_y != 2:
            raise AssertionError("Files row gutter must be two pixels high")
        if frame_region(frame, (left, gutter_y, left + 320, next_y)) != bg * 640:
            raise AssertionError("Files gutter contains ink, stale pixels, or missing fill")
    # The compositor's fallback header starts left of the text field.
    if frame_region(frame, (left, top, x, top + 110)) != bg * (18 * 110):
        raise AssertionError("Files overlay left margin contains stale header pixels")


def click_rejected_files_filter(session: QemuSession, rejected: tuple[int, int, bytes]) -> None:
    # The preceding desktop journeys may leave the physical pointer parked
    # away from center. Start from the latest complete, released guest
    # receipt rather than calculating relative HMP motion from an assumption.
    marker = b"IndianOS user: desktop physical pointer "
    output = bytes(session.output)
    start = output.rfind(marker)
    end = output.find(b"\n", start)
    match = re.fullmatch(
        rb"IndianOS user: desktop physical pointer x=0x([0-9a-f]{8}) y=0x([0-9a-f]{8}) buttons=0x00000000\r?",
        output[start:end] if start >= 0 and end >= 0 and (start == 0 or output[start-1:start] == b"\n") else b"")
    if not match:
        raise AssertionError("Missing complete released physical pointer before rejected Files filter click")
    previous = tuple(int(value, 16) for value in match.groups())
    if not (0 <= previous[0] < rejected[0] and 0 <= previous[1] < rejected[1]):
        raise AssertionError("Physical pointer is outside the current Files framebuffer")
    x,y,_=text_field_bounds(rejected,"files-browser-0")
    target=(x+17*12+4,y+7)
    move_pointer(session,previous,target)
    pointer_button(session,target,1);pointer_button(session,target,0)
    move_pointer(session,target,previous)


def exercise_files_browser(session: QemuSession, folder: Path) -> None:
    """Prove browsing the real GPT-backed /shared through physical input."""
    opened = "desktop Files browser opened"
    action = "desktop Files browser action acknowledged"
    closed = "desktop Files browser closed"

    def shot(label: str) -> tuple[int, int, bytes]:
        return session.shot(folder / f"desktop-0-files-browser-{label}.ppm")

    def expect(frame: tuple[int, int, bytes], row: int, text: str) -> None:
        verify_text_pixels(frame, f"files-browser-{row}", text)

    def expect_spacing(frame: tuple[int, int, bytes], baseline: tuple[int, int, bytes]) -> None:
        verify_files_browser_spacing(frame)
        x, top, _ = text_field_bounds(frame, "files-browser-0")
        badge = (x, top + 110, x + 250, top + 134)
        if frame_region(frame, badge) != frame_region(baseline, badge):
            raise AssertionError("Files overlay changed the adjacent service badge")

    acknowledged_key(session, "1", "R031.1 user switched to Files app")
    baseline = shot("baseline")
    before = acknowledged_key(session, "v", opened)
    disk_order = shot("open")
    expect_spacing(disk_order, baseline)
    expect(disk_order, 0, "SHARED FILES    F FIND")
    expect(disk_order, 1, "DISK ORDER  1/3")
    expect(disk_order, 2, "> FILE README")
    expect(disk_order, 3, "  FILE A")
    expect(disk_order, 4, "  DIR DOCS")

    # Copy the first saved view into the empty slot and explicitly undo
    # that copy before the independent second save.
    for key in ("w","s","k"):
        acknowledged_key(session,key,action)
    copied=shot("saved-view-copy-new")
    expect(copied,2,"  2 SAVED")
    expect(copied,5,"VIEW COPIED")
    for key in ("o","r"):
        acknowledged_key(session,key,action)
    expect(shot("saved-view-copy-undo-review"),3,"SLOT WILL BE EMPTY")
    acknowledged_key(session,"u",action)
    expect(shot("saved-view-copy-undo"),5,"EMPTY SLOT RESTORED")
    for key in ("tab","tab"):
        acknowledged_key(session,key,action)
    expect(shot("saved-view-copy-undo-return"),2,"> 2 EMPTY")
    # Save two independent criteria on the real /shared listing.
    for key in ("up","tab", "s", "2", "k", "f", "r", "e", "a", "d", "tab", "w", "down", "s"):
        acknowledged_key(session, key, action)
    saved = settled_frame(session, folder / "desktop-0-files-saved-views.ppm")
    expect(saved, 0, "FILES SAVED VIEWS")
    expect(saved, 1, "  1 SAVED")
    expect(saved, 2, "> 2 SAVED")
    expect(saved, 3, "FILES A-Z PREFIX")
    expect(saved, 4, "FIND READ")
    expect(saved, 5, "VIEW SAVED")
    for key in ("o","x"):
        acknowledged_key(session,key,action)
    swapped=shot("saved-view-swap")
    expect(swapped,1,"> 1 SAVED")
    expect(swapped,3,"FILES A-Z PREFIX")
    expect(swapped,4,"FIND READ")
    for key in ("o","r"):
        acknowledged_key(session,key,action)
    review=shot("saved-view-swap-undo-review")
    expect(review,2,"U UNDO SLOT SWAP")
    expect(review,3,"NO VIEW WILL APPLY")
    acknowledged_key(session,"u",action)
    expect(shot("saved-view-swap-undo"),5,"VIEW SWAP UNDONE")
    for key in ("tab","tab"):
        acknowledged_key(session,key,action)
    restored=shot("saved-view-swap-restored")
    expect(restored,2,"> 2 SAVED")
    expect(restored,3,"FILES A-Z PREFIX")
    expect(restored,4,"FIND READ")
    for key in ("up", "ret", "w", "down", "ret"):
        acknowledged_key(session, key, action)
    applied = settled_frame(session, folder / "desktop-0-files-saved-view-applied.ppm")
    expect(applied, 0, "SHARED FILES    F FIND")
    expect(applied, 1, "NAME A TO Z 1/1")
    expect(applied, 2, "> FILE README")
    expect(applied, 3, " ")
    expect(applied, 5, "VIEW APPLIED")
    for key in ("w","ret","w","o","r","j"):
        acknowledged_key(session,key,action)
    original=shot("saved-view-noop-return")
    expect(original,1,"DISK ORDER  1/3")
    expect(original,2,"> FILE README")
    expect(original,5,"PREVIOUS VIEW RETURNED")
    # Review the actual two sets of rules without applying or updating a slot.
    for key in ("w","p","i","c","d"):
        acknowledged_key(session,key,action)
    values=shot("saved-view-exact-rules")
    expect(values,0,"VIEW ORDER AND SCOPE")
    expect(values,2,"NOW ALL DISK")
    expect(values,3,"SAVED FILES NAME A-Z")
    expect(values,4,"NOW MATCH CONTAINS")
    expect(values,5,"SAVED MATCH PREFIX")
    acknowledged_key(session,"ret",action)
    expect(shot("saved-view-rule-enter-inert"),0,"VIEW ORDER AND SCOPE")
    acknowledged_key(session,"p",action)
    names=shot("saved-view-exact-name-rules")
    expect(names,0,"VIEW NAME AND EXT")
    expect(names,2,"NOW ANY NAME")
    expect(names,3,"SAVED READ")
    expect(names,4,"NOW EXT ANY")
    expect(names,5,"SVD EXT ANY")
    acknowledged_key(session,"p",action)
    expect(shot("saved-view-exact-rule-return"),0,"VIEW ORDER AND SCOPE")
    for key in ("tab","l","w","s","i","d"):
        acknowledged_key(session,key,action)
    update_values=shot("saved-view-update-exact-rules")
    expect(update_values,0,"UPDATE ORDER AND SCOPE")
    expect(update_values,2,"NOW ALL DISK")
    expect(update_values,3,"SAVED FILES NAME A-Z")
    for key in ("tab","tab","tab","tab"):
        acknowledged_key(session,key,action)
    expect(shot("saved-view-update-review-canceled"),1,"DISK ORDER  1/3")
    for key in ("w","ret"):
        acknowledged_key(session,key,action)
    expect(shot("saved-view-noop-reapply"),1,"NAME A TO Z 1/1")
    # Rename is session metadata only, and even a no-op confirmation keeps recovery.
    for key in ("w","n","w","o","r","k","ret"):
        acknowledged_key(session,key,action)
    named=shot("saved-view-name-recoverable")
    expect(named,2,"> 2 WORK")
    expect(named,5,"VIEW NAME UPDATED")
    for key in ("n","ret"):
        acknowledged_key(session,key,action)
    expect(shot("saved-view-name-noop"),5,"VIEW NAME UNCHANGED")
    for key in ("o","r"):
        acknowledged_key(session,key,action)
    expect(shot("saved-view-name-recovery"),2,"U RESTORE SLOT 2")
    acknowledged_key(session,"u",action)
    expect(shot("saved-view-name-restored"),5,"PRESET RESTORED")
    for key in ("tab","tab"):
        acknowledged_key(session,key,action)
    expect(shot("saved-view-name-return"),2,"> 2 SAVED")
    # Clearing slot 2 does not disturb slot 1. Empty apply stays in the panel.
    acknowledged_key(session, "u", action)
    pending_clear = shot("saved-view-confirm-clear")
    expect(pending_clear, 0, "CONFIRM VIEW CLEAR")
    expect(pending_clear, 1, "SLOT 2")
    expect(pending_clear, 2, "NO FILES DELETED")
    acknowledged_key(session, "ret", action)
    clear_result = shot("saved-view-clear-result")
    expect(clear_result, 0, "VIEW CLEARED")
    for key in ("tab", "ret"):
        acknowledged_key(session, key, action)
    cleared = shot("saved-view-cleared")
    expect(cleared, 0, "FILES SAVED VIEWS")
    expect(cleared, 1, "  1 SAVED")
    expect(cleared, 2, "> 2 EMPTY")
    expect(cleared, 5, "EMPTY VIEW SLOT")
    acknowledged_key(session, "up", action)
    acknowledged_key(session, "ret", action)
    restored = shot("saved-view-restored")
    expect(restored, 1, "DISK ORDER  1/3")
    expect(restored, 2, "> FILE README")
    expect(restored, 3, "  FILE A")
    expect(restored, 4, "  DIR DOCS")

    # Multi-entry shortlist remains a read-only navigation tool.
    acknowledged_key(session, "m", action)
    acknowledged_key(session, "down", action)
    acknowledged_key(session, "m", action)
    acknowledged_key(session, "l", action)
    shortlist = settled_frame(session, folder / "desktop-0-files-shortlist-active.ppm")
    expect(shortlist, 0, "FILES SHORTLIST")
    expect(shortlist, 1, "2 OF 3 SAVED VISIBLE")
    expect(shortlist, 2, "  FILE README")
    expect(shortlist, 3, "> FILE A")
    # A opens an exact metadata-only append proposal. Tab is inert,
    # refresh invalidates the held proposal, and only Enter adds the folder.
    acknowledged_key(session,"a",action)
    proposal=shot("shortlist-batch-preview")
    expect(proposal,0,"ADD VISIBLE ITEMS?")
    expect(proposal,1,"ADD 1 FREE 1")
    expect(proposal,2,"DIR DOCS")
    expect(proposal,5,"NO FILES WILL CHANGE")
    acknowledged_key(session,"tab",action)
    expect(shot("shortlist-batch-cancel"),1,"2 OF 3 SAVED VISIBLE")
    for key in ("a","r"):
        acknowledged_key(session,key,action)
    refreshed=shot("shortlist-batch-refresh")
    expect(refreshed,0,"FILES SHORTLIST")
    expect(refreshed,1,"2 OF 3 SAVED VISIBLE")
    expect(refreshed,5,"REVIEW AGAIN")
    for key in ("a","ret"):
        acknowledged_key(session,key,action)
    appended=shot("shortlist-batch-applied")
    expect(appended,1,"3 OF 3 SAVED VISIBLE")
    expect(appended,3,"> FILE A")
    expect(appended,4,"  DIR DOCS")
    expect(appended,5,"ADDED ALL Z UNDO")
    acknowledged_key(session,"z",action)
    batch_undo=shot("shortlist-batch-undone")
    expect(batch_undo,1,"2 OF 3 SAVED VISIBLE")
    expect(batch_undo,3,"> FILE A")
    expect(batch_undo,4," ")
    acknowledged_key(session, "p", action)
    first = shot("shortlist-priority")
    expect(first, 2, "> FILE A")
    expect(first, 3, "  FILE README")
    expect(first, 5, "MOVED FIRST Z UNDO")
    acknowledged_key(session,"z",action)
    priority_undo=shot("shortlist-priority-undo")
    expect(priority_undo,2,"  FILE README")
    expect(priority_undo,3,"> FILE A")
    expect(priority_undo,5,"ORDER RESTORED")
    acknowledged_key(session,"p",action)
    acknowledged_key(session, "u", action)
    removed = shot("shortlist-removed-undo")
    expect(removed, 2, "> FILE README")
    expect(removed, 5, "REMOVED Z UNDO")
    acknowledged_key(session, "z", action)
    recovered = shot("shortlist-undo-restored")
    expect(recovered, 2, "> FILE A")
    expect(recovered, 3, "  FILE README")
    expect(recovered, 5, "SHORTLIST RESTORED")
    acknowledged_key(session, "z", action)
    expect(shot("shortlist-undo-consumed"), 5, "NO SHORTLIST UNDO")
    acknowledged_key(session, "e", action)
    acknowledged_key(session, "p", action)
    acknowledged_key(session, "g", action)
    acknowledged_key(session, "ret", action)
    selected = settled_frame(session, folder / "desktop-0-files-shortlist-selected.ppm")
    expect(selected, 0, "SHARED FILES    F FIND")
    expect(selected, 2, "> FILE README")
    expect(selected, 5, "SHORTLIST SELECTED")
    scope_changed = len(session.output)
    session.hmp("sendkey 3 80")
    session.until(action, 20, since=scope_changed)
    acknowledged_key(session, "l", action)
    acknowledged_key(session, "ret", action)
    filtered = settled_frame(session, folder / "desktop-0-files-shortlist-filtered.ppm")
    expect(filtered, 0, "FILES SHORTLIST")
    expect(filtered, 1, "2 OF 3 SAVED HIDDEN")
    expect(filtered, 5, "SHORTLIST FILTERED")
    acknowledged_key(session, "f", action)
    revealed = shot("shortlist-revealed")
    expect(revealed, 2, "> FILE README")
    expect(revealed, 5, "REVEALED W O R J BACK")
    for key in ("w", "o", "r", "j"):
        acknowledged_key(session, key, action)
    returned = shot("shortlist-original-view")
    expect(returned, 2, "> DIR DOCS")
    expect(returned, 5, "PREVIOUS VIEW RETURNED")
    # Reuse the same view-rule predicates for a focused saved item.
    acknowledged_key(session, "l", action)
    acknowledged_key(session, "i", action)
    rules = shot("shortlist-view-rules")
    expect(rules, 0, "SHORTLIST VIEW RULES")
    expect(rules, 1, "README")
    expect(rules, 2, "SCOPE BLOCKS")
    expect(rules, 3, "EXTENSION PASSES")
    expect(rules, 4, "NAME RULE PASSES")
    acknowledged_key(session, "ret", action)
    expect(shot("shortlist-rules-inert"), 0, "SHORTLIST VIEW RULES")
    acknowledged_key(session, "tab", action)
    expect(shot("shortlist-rules-canceled"), 0, "FILES SHORTLIST")
    acknowledged_key(session, "i", action)
    acknowledged_key(session, "p", action)
    minimal = shot("shortlist-minimal-reveal")
    expect(minimal, 2, "> FILE README")
    expect(minimal, 5, "MINIMAL W O R J BACK")
    for key in ("w", "o", "r", "j"):
        acknowledged_key(session, key, action)
    expect(shot("shortlist-minimal-restored"), 2, "> DIR DOCS")
    acknowledged_key(session, "x", action)
    acknowledged_key(session, "g", action)
    acknowledged_key(session, "l", action)
    acknowledged_key(session, "u", action)
    acknowledged_key(session, "u", action)
    empty = settled_frame(session, folder / "desktop-0-files-shortlist-empty.ppm")
    expect(empty, 0, "FILES SHORTLIST")
    expect(empty, 2, "SHORTLIST EMPTY")
    acknowledged_key(session, "tab", action)
    acknowledged_key(session, "g", action)

    acknowledged_key(session, "s", action)
    ascending = shot("ascending")
    expect(ascending, 1, "NAME A TO Z 1/3")
    expect(ascending, 2, "  FILE A")
    expect(ascending, 3, "  DIR DOCS")
    expect(ascending, 4, "> FILE README")

    acknowledged_key(session, "f", action)
    acknowledged_key(session, "q", action)
    no_match = shot("no-match")
    expect(no_match, 1, "FIND Q")
    expect(no_match, 2, "NO MATCH")
    expect(no_match, 5, "MATCHES 0 UP CANCEL")
    expect(no_match, 3, " ")
    expect(no_match, 4, " ")
    acknowledged_key(session, "backspace", action)
    expect(shot("backspace"), 1, "FIND ")
    # An overlong filename draft cannot silently accept a shorter query.
    for key in "abcdefghijklmnop":
        acknowledged_key(session,key,action)
    rejected=shot("filter-overflow")
    expect(rejected,0,"FIND REJECTED")
    expect(rejected,1,"FIND ABCDEFGHIJKLMNO")
    expect(rejected,2,"MAX 15 CHARACTERS")
    expect(rejected,3,"NO RESULTS ACCEPTED")
    expect(rejected,4," ")
    expect(rejected,5,"DN CLEAR DRAFT")
    expect(rejected,6,"BS RECOVER UP CANCEL")
    for key in ("ret","tab"):
        acknowledged_key(session,key,action)
        expect(shot("filter-overflow-"+key),0,"FIND REJECTED")
    click_rejected_files_filter(session,rejected)
    expect(shot("filter-overflow-pointer"),0,"FIND REJECTED")
    acknowledged_key(session,"backspace",action)
    recovered=shot("filter-overflow-recovered")
    expect(recovered,1,"FIND ABCDEFGHIJKLMNO")
    expect(recovered,2,"NO MATCH")
    acknowledged_key(session,"down",action)
    cleared=shot("filter-draft-cleared")
    expect(cleared,1,"FIND ")
    expect(cleared,5,"MATCHES 3 UP CANCEL")
    expect(cleared,6,"TAB OK BS DEL DN CLEAR")
    acknowledged_key(session,"up",action)
    expect(shot("filter-overflow-canceled"),4,"> FILE README")
    acknowledged_key(session,"f",action)
    for key in ("r", "e", "a", "d"):
        acknowledged_key(session, key, action)
    filtered = shot("filtered")
    expect(filtered, 1, "FIND READ")
    expect(filtered, 2, "> FILE README")
    expect(filtered, 5, "MATCHES 1 UP CANCEL")
    expect(filtered, 3, " ")
    expect(filtered, 4, " ")

    acknowledged_key(session, "tab", action)
    acknowledged_key(session, "ret", action)
    preview = shot("preview")
    expect(preview, 5, PAYLOAD)
    verify_text_pixels(preview, "files-note", PAYLOAD)
    acknowledged_key(session, "c", action)
    expect(shot("clear"), 1, "NAME A TO Z 1/3")
    acknowledged_key(session, "up", action)
    expect(shot("move"), 3, "> DIR DOCS")
    acknowledged_key(session, "r", action)
    refreshed = shot("refreshed")
    expect(refreshed, 2, "  FILE A")
    expect(refreshed, 3, "> DIR DOCS")
    expect(refreshed, 4, "  FILE README")
    acknowledged_key(session, "2", action)
    files_only = shot("scope-files")
    expect(files_only, 3, "  FILE README")
    expect(files_only, 4, " ")
    expect(files_only, 5, "FILES ONLY")
    acknowledged_key(session, "e", action)
    expect(shot("last-match"), 3, "> FILE README")
    acknowledged_key(session, "b", action)
    expect(shot("marked"), 5, "BOOKMARK SET")
    # The shared Terminal key helper intentionally excludes digit 3.
    start_scope = len(session.output)
    session.hmp("sendkey 3 80")
    session.until(action, 20, since=start_scope)
    expect(shot("scope-folders"), 2, "> DIR DOCS")
    acknowledged_key(session, "j", action)
    expect(shot("hidden-bookmark"), 5, "BOOKMARK FILTERED")
    acknowledged_key(session, "q", action)
    hidden = shot("bookmark-review-hidden")
    expect(hidden, 0, "FILES BOOKMARK")
    expect(hidden, 1, "README")
    expect(hidden, 3, "BOOKMARK HIDDEN")
    acknowledged_key(session, "ret", action)
    expect(shot("bookmark-enter-refused"), 5, "BOOKMARK FILTERED")
    acknowledged_key(session, "f", action)
    revealed = shot("bookmark-revealed")
    expect(revealed, 4, "> FILE README")
    expect(revealed, 5, "REVEALED W O R J BACK")
    for key in ("w", "o", "r", "j"):
        acknowledged_key(session, key, action)
    restored = shot("bookmark-original-view")
    expect(restored, 2, "> DIR DOCS")
    expect(restored, 5, "PREVIOUS VIEW RETURNED")
    acknowledged_key(session, "q", action)
    acknowledged_key(session, "i", action)
    rules = shot("bookmark-view-rules")
    expect(rules, 0, "BOOKMARK VIEW RULES")
    expect(rules, 1, "README")
    expect(rules, 2, "SCOPE BLOCKS")
    acknowledged_key(session, "p", action)
    minimal = shot("bookmark-minimal-reveal")
    expect(minimal, 4, "> FILE README")
    expect(minimal, 5, "MINIMAL W O R J BACK")
    for key in ("w", "o", "r", "j"):
        acknowledged_key(session, key, action)
    expect(shot("bookmark-minimal-restored"), 2, "> DIR DOCS")
    acknowledged_key(session, "1", action)
    acknowledged_key(session, "j", action)
    expect(shot("jump-bookmark"), 4, "> FILE README")
    acknowledged_key(session, "i", action)
    details = shot("details")
    expect(details, 0, "ENTRY DETAILS")
    expect(details, 1, "README")
    expect(details, 3, "EXT NONE")
    expect(details, 4, "ROW 3/3  TOTAL 3")
    acknowledged_key(session, "tab", action)
    acknowledged_key(session, "f", action)
    acknowledged_key(session, "q", action)
    acknowledged_key(session, "up", action)
    expect(shot("rolled-back-filter"), 4, "> FILE README")
    acknowledged_key(session, "k", action)
    expect(shot("prefix-mode"), 5, "MATCH PREFIX")
    acknowledged_key(session, "x", action)
    expect(shot("reset-mode"), 1, "NAME A TO Z 1/3")
    acknowledged_key(session, "h", action)
    expect(shot("help-find"), 0, "FILES HELP 1/2")
    acknowledged_key(session, "h", action)
    expect(shot("help-navigation"), 0, "FILES HELP 2/2")
    acknowledged_key(session, "tab", action)

    acknowledged_key(session, "z", action)
    extensions = shot("extension-groups")
    expect(extensions, 0, "FILE EXTENSION GROUPS")
    expect(extensions, 1, "GROUP 1/1")
    expect(extensions, 2, "EXT NONE")
    expect(extensions, 3, "FILES IN GROUP 2")
    expect(extensions, 4, "FIRST A")
    acknowledged_key(session, "ret", action)
    selected_group = shot("extension-selected")
    expect(selected_group, 2, "> FILE A")
    expect(selected_group, 5, "GROUP RESULT SELECTED")
    for key in ("z", "f"):
        acknowledged_key(session, key, action)
    ext_filter = shot("extension-filter")
    expect(ext_filter, 0, "EXT NONE        F FIND")
    expect(ext_filter, 1, "NAME A TO Z 1/2")
    expect(ext_filter, 2, "> FILE A")
    expect(ext_filter, 3, "  FILE README")
    expect(ext_filter, 5, "EXT FILTER APPLIED")
    acknowledged_key(session, "z", action)
    active = shot("extension-active-group")
    expect(active, 0, "FILE EXTENSION GROUPS")
    expect(active, 2, "EXT NONE")
    expect(active, 3, "ACTIVE FILTER FILES 2")
    acknowledged_key(session, "c", action)
    cleared = shot("extension-filter-cleared")
    expect(cleared, 0, "SHARED FILES    F FIND")
    expect(cleared, 3, "  DIR DOCS")
    expect(cleared, 5, "EXT FILTER CLEARED")
    for key in ("z", "s"):
        acknowledged_key(session, key, action)
    ext_sort = shot("extension-sort")
    expect(ext_sort, 1, "EXT A TO Z 1/3")
    expect(ext_sort, 2, "> FILE A")
    expect(ext_sort, 3, "  FILE README")
    expect(ext_sort, 4, "  DIR DOCS")
    expect(ext_sort, 5, "EXT SORT APPLIED")
    for key in ("s", "s", "e"):  # Restore name order and the original Reader target.
        acknowledged_key(session, key, action)

    acknowledged_key(session, "y", action)
    expect(shot("listing-baseline-none"), 1, "NO SAVED BASELINE")
    acknowledged_key(session, "s", action)
    expect(shot("listing-baseline-saved"), 1, "NO LISTING CHANGES")
    acknowledged_key(session, "r", action)
    listing_changes = shot("listing-changes")
    expect(listing_changes, 0, "FILES LISTING CHANGES")
    expect(listing_changes, 1, "NO LISTING CHANGES")
    # No diff target exists: neither select nor explicit reveal can return
    # to another row, open a file, or change the active listing.
    for key in ("ret","p"):
        acknowledged_key(session,key,action)
        expect(shot("listing-changes-inert-"+key),0,"FILES LISTING CHANGES")
        expect(shot("listing-changes-no-target-"+key),1,"NO LISTING CHANGES")
    acknowledged_key(session,"i",action)
    summary=shot("listing-change-summary")
    expect(summary,0,"LISTING CHANGE SUMMARY")
    expect(summary,1,"BASE 3 LIVE 3")
    expect(summary,2,"ADDED 0")
    expect(summary,3,"REMOVED 0")
    expect(summary,4,"TYPE CHANGED 0")
    for key in ("a","r","t"):
        acknowledged_key(session,key,action)
        expect(shot("listing-change-summary-inert-"+key),0,"LISTING CHANGE SUMMARY")
    acknowledged_key(session,"tab",action)
    expect(shot("listing-change-summary-back"),1,"NO LISTING CHANGES")
    acknowledged_key(session, "c", action)
    expect(shot("listing-baseline-cleared"), 1, "NO SAVED BASELINE")
    acknowledged_key(session, "tab", action)
    expect(shot("listing-changes-back"), 4, "> FILE README")

    acknowledged_key(session, "a", action)
    overview = shot("listing-overview")
    expect(overview, 0, "FILES OVERVIEW  F RULE")
    expect(overview, 1, "ALL FILES 2")
    expect(overview, 2, "ALL FOLDERS 1")
    expect(overview, 3, "MATCHED FILES 2")
    expect(overview, 4, "MATCHED FOLDERS 1")
    for key in ("tab","t","e"):
        acknowledged_key(session,key,action)
    last=shot("jump-last-preview")
    expect(last,2,"ROW 3")
    expect(last,4,"FILE README")
    expect(last,5,"H FIRST E LAST")
    acknowledged_key(session,"h",action)
    first=shot("jump-first-preview")
    expect(first,2,"ROW 1")
    expect(first,4,"FILE A")
    acknowledged_key(session,"backspace",action)
    files_digit_key(session,"0")
    files_digit_key(session,"2")
    jump=shot("jump-to-result")
    expect(jump,0,"JUMP TO FILES RESULT")
    expect(jump,1,"RESULTS 3")
    expect(jump,2,"ROW 02")
    expect(jump,4,"DIR DOCS")
    files_digit_key(session,"9")
    rejected=shot("jump-result-overflow")
    expect(rejected,2,"ROW 02")
    expect(rejected,3,"MAX 2 USE BACKSPACE")
    expect(rejected,4,"NO TARGET")
    expect(rejected,6,"BS RECOVER TAB BACK")
    acknowledged_key(session,"ret",action)
    expect(shot("jump-result-overflow-inert"),5,"MAX TWO DIGITS")
    acknowledged_key(session,"backspace",action)
    recovered=shot("jump-result-overflow-recovered")
    expect(recovered,2,"ROW 02")
    expect(recovered,3,"ACTIVE SORT AND FILTER")
    expect(recovered,4,"DIR DOCS")
    acknowledged_key(session, "ret", action)
    selected = shot("jump-result-selected")
    expect(selected, 3, "> DIR DOCS")
    expect(selected, 5, "ROW SELECTED")
    acknowledged_key(session, "e", action)

    # Read the same actual GPT-backed /shared/readme as the inline preview.
    acknowledged_key(session, "o", action)
    reader = shot("reader-text")
    expect_spacing(reader, baseline)
    expect(reader, 0, "READER TEXT     F FIND")
    expect(reader, 1, "README")
    expect(reader, 2, "> " + PAYLOAD)
    acknowledged_key(session, "x", action)
    hexadecimal = shot("reader-hex")
    expect(hexadecimal, 0, "READER HEX      F FIND")
    expect(hexadecimal, 2, "> 0: 71 75 69 65")
    expect(hexadecimal, 4, "  8: 74 65")
    acknowledged_key(session, "down", action)
    expect(shot("reader-hex-row"), 3, "> 4: 74 20 6E 6F")
    acknowledged_key(session, "b", action)
    expect(shot("reader-mark"), 5, "READER MARK SET")
    acknowledged_key(session, "e", action)
    expect(shot("reader-last-row"), 4, "> 8: 74 65")
    acknowledged_key(session, "m", action)
    expect(shot("reader-mark-return"), 3, "> 4: 74 20 6E 6F")
    acknowledged_key(session, "x", action)
    acknowledged_key(session, "f", action)
    for key in ("q", "u", "i", "e", "t"):
        acknowledged_key(session, key, action)
    expect(shot("reader-search-query"), 5, "FIND QUIET")
    acknowledged_key(session, "ret", action)
    acknowledged_key(session, "j", action)
    expect(shot("reader-search-hit"), 5, "MATCHES 1 AT BYTE 0")
    acknowledged_key(session,"f",action)
    for key in "qqqqqqqq":acknowledged_key(session,key,action)
    long_query=shot("reader-search-too-long")
    expect(long_query,0,"READER TEXT     BS FIX")
    expect(long_query,5,"FIND QUIETQQQQQQQ")
    expect(long_query,6,"MAX 12 BS FIX UP BACK")
    acknowledged_key(session,"ret",action)
    expect(shot("reader-search-rejected-inert"),6,"MAX 12 BS FIX UP BACK")
    acknowledged_key(session,"up",action)
    expect(shot("reader-search-cancel-exact"),5,"MATCHES 1 AT BYTE 0")

    # Match list is a read-only preview of the captured snapshot. It moves
    # the reader only after Enter, and includes the exact byte offset.
    acknowledged_key(session, "c", action)
    acknowledged_key(session, "f", action)
    acknowledged_key(session, "e", action)
    acknowledged_key(session, "ret", action)
    acknowledged_key(session, "j", action)
    expect(shot("reader-first-e"), 5, "MATCHES 2 AT BYTE 3")
    acknowledged_key(session, "a", action)
    matches = shot("reader-match-list")
    expect(matches, 0, "READER MATCH LIST")
    expect(matches, 1, "MATCH 1/2 SNAPSHOT")
    expect(matches, 2, "> 1:3 E")
    acknowledged_key(session, "down", action)
    expect(shot("reader-match-list-preview"), 3, "> 2:9 E")
    acknowledged_key(session,"c",action)
    expect(shot("reader-match-list-nearest"),2,"> 1:3 E")
    acknowledged_key(session,"down",action)
    acknowledged_key(session, "tab", action)
    expect(shot("reader-match-list-cancel"), 5, "MATCHES 2 AT BYTE 3")
    acknowledged_key(session, "a", action)
    acknowledged_key(session, "e", action)
    acknowledged_key(session, "ret", action)
    expect(shot("reader-match-list-selected"), 5, "MATCHES 2 AT BYTE 9")
    acknowledged_key(session, "y", action)
    expect(shot("reader-match-list-back"), 5, "LOCATION RESTORED")
    acknowledged_key(session, "a", action)
    acknowledged_key(session, "e", action)
    acknowledged_key(session, "r", action)
    preview_match = shot("reader-match-range-review")
    expect(preview_match, 0, "MARK MATCH RANGE")
    expect(preview_match, 1, "MATCH 2/2")
    expect(preview_match, 2, "OLD START NONE")
    expect(preview_match, 3, "OLD END NONE")
    expect(preview_match, 4, "NEW 9 TO 9")
    expect(preview_match, 5, "SESSION ONLY NO WRITE")
    expect(preview_match, 6, "MARK    I VIEW  CANCEL")
    acknowledged_key(session,"i",action)
    match_hex=shot("reader-match-content-hex")
    expect(match_hex,0,"MATCH HEX PREVIEW");expect(match_hex,1,"M2 PAGE 1/1")
    expect(match_hex,2,"9: 65")
    acknowledged_key(session,"x",action)
    expect(shot("reader-match-content-decimal"),2,"9: 101")
    acknowledged_key(session,"i",action)
    crc=shot("reader-match-content-crc")
    for row,text in ((0,"MATCH CRC32"),(1,"MATCH 1 BYTES"),(2,"CRC32 EFDA7A5A"),(3,"SPAN 9 TO 9"),(5,"NOT CRYPTOGRAPHIC")):
        expect(crc,row,text)
    acknowledged_key(session,"tab",action)
    expect(shot("reader-match-content-crc-back"),2,"9: 101")
    acknowledged_key(session,"ret",action)
    expect(shot("reader-match-content-inert"),0,"MATCH DECIMAL VIEW")
    acknowledged_key(session,"tab",action)
    returned=shot("reader-match-content-back")
    expect(returned,0,"MARK MATCH RANGE")
    expect(returned,2,"OLD START NONE");expect(returned,3,"OLD END NONE")
    expect(returned,4,"NEW 9 TO 9")
    acknowledged_key(session, "tab", action)
    expect(shot("reader-match-range-cancel"), 3, "> 2:9 E")
    acknowledged_key(session, "r", action)
    acknowledged_key(session, "ret", action)
    marked_match = shot("reader-match-list-range")
    expect(marked_match, 0, "READER BYTE RANGE")
    expect(marked_match, 1, "START 9 END 9")
    expect(marked_match, 2, "BYTES 1 PRINTABLE 1")
    acknowledged_key(session, "c", action)
    acknowledged_key(session, "tab", action)
    acknowledged_key(session, "c", action)
    acknowledged_key(session, "f", action)
    for key in ("q", "u", "i", "e", "t"):
        acknowledged_key(session, key, action)
    acknowledged_key(session, "ret", action)
    acknowledged_key(session, "j", action)
    expect(shot("reader-match-list-original-query"), 5, "MATCHES 1 AT BYTE 0")
    acknowledged_key(session, "i", action)
    info = shot("reader-info")
    expect(info, 0, "READER INFO")
    expect(info, 2, "SIZE 10 BYTES")
    expect(info, 5, "BOOKMARK BYTE 4")
    acknowledged_key(session,"l",action)
    lines=shot("reader-logical-lines")
    for row,label in ((0,"READER TEXT LINES"),(1,"LINES 1 ROWS 1"),(2,"LF 0 CRLF 0"),
                      (3,"EMPTY 0 TABS 0"),(4,"LONGEST 10B F FILTER"),(5,"CAPTURE COMPLETE")):
        expect(lines,row,label)
    # Read-only line filters retain absolute source offsets and cannot
    # invent an empty EOF or move the Reader on a zero-result group.
    acknowledged_key(session,"f",action)
    filters=shot("reader-logical-filter")
    for row,label in ((0,"LINE FILTER 1/2"),(2,"A ALL 1"),(3,"C CONTENT 1"),(4,"E EMPTY 0")):
        expect(filters,row,label)
    acknowledged_key(session,"e",action)
    absent=shot("reader-logical-filter-empty")
    expect(absent,0,"EMPTY LINES");expect(absent,1,"MATCH 0/0 BYTE/LEN")
    expect(absent,2,"NO LINE SELECTED");expect(absent,6,"F FILTER        BACK")
    acknowledged_key(session,"ret",action)
    expect(shot("reader-logical-filter-inert"),0,"EMPTY LINES")
    acknowledged_key(session,"f",action);acknowledged_key(session,"n",action)
    endings=shot("reader-logical-filter-endings")
    for row,label in ((0,"LINE FILTER 2/2"),(2,"L LF 0"),(3,"R CRLF 0"),(4,"T NO BREAK 1")):
        expect(endings,row,label)
    acknowledged_key(session,"t",action)
    final=shot("reader-logical-filter-final")
    expect(final,0,"NO BREAK LINES");expect(final,1,"MATCH 1/1 BYTE/LEN")
    expect(final,2,"> 1:0/10 EOF")
    acknowledged_key(session,"f",action)
    origin=shot("reader-logical-filter-origin");expect(origin,1,"FROM LINE 1");expect(origin,5,"ACTIVE NO BREAK")
    acknowledged_key(session,"n",action)
    expect(shot("reader-logical-filter-origin-next"),1,"FROM LINE 1")
    acknowledged_key(session,"tab",action)
    original=shot("reader-logical-filter-origin-restored")
    expect(original,0,"NO BREAK LINES");expect(original,2,"> 1:0/10 EOF")
    acknowledged_key(session,"r",action)
    expect(shot("reader-logical-filter-mark"),4,"NEW 0 TO 9")
    acknowledged_key(session,"i",action)
    line_hex=shot("reader-logical-filter-content-hex")
    for row,text in ((0,"LINE HEX PREVIEW"),(1,"L1 PAGE 1/1"),(2,"0: 71 75 69 65 74 20"),(3,"6: 6E 6F 74 65")):
        expect(line_hex,row,text)
    acknowledged_key(session,"x",action)
    line_decimal=shot("reader-logical-filter-content-decimal")
    for row,text in ((0,"LINE DECIMAL VIEW"),(2,"0: 113 117 105 101"),(4,"8: 116 101")):
        expect(line_decimal,row,text)
    acknowledged_key(session,"i",action)
    line_crc=shot("reader-logical-filter-content-crc")
    for row,text in ((0,"LINE CRC32"),(1,"LINE 10 BYTES"),(2,"CRC32 E9949D43"),(3,"SPAN 0 TO 9")):
        expect(line_crc,row,text)
    acknowledged_key(session,"tab",action)
    expect(shot("reader-logical-filter-content-crc-back"),0,"LINE DECIMAL VIEW")
    acknowledged_key(session,"ret",action)
    expect(shot("reader-logical-filter-content-inert"),0,"LINE DECIMAL VIEW")
    acknowledged_key(session,"tab",action)
    returned=shot("reader-logical-filter-content-back")
    expect(returned,0,"MARK LINE CONTENT")
    expect(returned,2,"OLD START NONE");expect(returned,3,"OLD END NONE")
    acknowledged_key(session,"tab",action)
    expect(shot("reader-logical-filter-mark-cancel"),0,"NO BREAK LINES")
    acknowledged_key(session,"tab",action)
    acknowledged_key(session,"g",action)
    logical=shot("reader-logical-line-list")
    expect(logical,0,"LOGICAL LINES")
    expect(logical,1,"LINE 1/1 BYTE/LEN")
    expect(logical,2,"> 1:0/10 EOF")
    for key in ("down","n","e","up","c"):
        acknowledged_key(session,key,action)
    expect(shot("reader-logical-line-bounded"),2,"> 1:0/10 EOF")
    acknowledged_key(session,"r",action)
    line_range=shot("reader-logical-mark-review")
    expect(line_range,0,"MARK LINE CONTENT")
    expect(line_range,4,"NEW 0 TO 9")
    expect(line_range,5,"LINE CONTENT ONLY")
    acknowledged_key(session,"tab",action)
    expect(shot("reader-logical-mark-cancel"),2,"> 1:0/10 EOF")
    for _ in range(2):acknowledged_key(session,"tab",action)
    expect(shot("reader-logical-line-info-return"),5,"BOOKMARK BYTE 4")
    acknowledged_key(session, "tab", action)
    acknowledged_key(session, "h", action)
    expect(shot("reader-help"), 0, "READER HELP 1/2")
    acknowledged_key(session, "h", action)
    expect(shot("reader-help-continued"), 0, "READER HELP 2/2")
    acknowledged_key(session, "tab", action)
    acknowledged_key(session, "r", action)
    expect(shot("reader-reload"), 5, "READER RELOADED")

    acknowledged_key(session, "l", action)
    expect(shot("reader-go-to"), 0, "READER GO TO")
    # The foreground Files pane admits ASCII digits, including 0, while
    # acknowledged_key intentionally retains its narrower Terminal-key
    # contract. Require the same real PID2 acknowledgement for each digit.
    for digit in ("0","0","1","0"):
        files_digit_key(session,digit)
    rejected=shot("reader-go-to-digit-rejected")
    expect(rejected,1,"BYTE > 001")
    expect(rejected,5,"3 DIGITS MAX BS FIX")
    acknowledged_key(session,"ret",action)
    expect(shot("reader-go-to-rejected-inert"),5,"3 DIGITS MAX BS FIX")
    acknowledged_key(session,"backspace",action)
    expect(shot("reader-go-to-rejected-recovered"),5,"TARGET BYTE 1")
    acknowledged_key(session,"b",action)
    acknowledged_key(session, "1", action)
    target=shot("reader-go-to-byte")
    expect(target, 1, "BYTE > 1")
    expect(target, 5, "TARGET BYTE 1")
    acknowledged_key(session, "ret", action)
    expect(shot("reader-go-to-result"), 5, "LOCATION SELECTED")
    acknowledged_key(session, "d", action)
    acknowledged_key(session, "s", action)
    expect(shot("reader-range-start"), 1, "START 1 END NONE")
    acknowledged_key(session, "tab", action)

    acknowledged_key(session, "l", action)
    start_digit = len(session.output)
    session.hmp("sendkey 4 80")
    session.until(action, 20, since=start_digit)
    acknowledged_key(session, "ret", action)
    acknowledged_key(session, "d", action)
    acknowledged_key(session, "e", action)
    range_info = shot("reader-range-inspection")
    expect(range_info, 1, "START 1 END 4")
    expect(range_info, 2, "BYTES 4 PRINTABLE 4")
    expect(range_info, 3, "LINE BREAKS 0  75 74")
    acknowledged_key(session, "x", action)
    expect(shot("reader-range-swap"), 1, "START 4 END 1")
    acknowledged_key(session, "tab", action)
    acknowledged_key(session, "y", action)
    expect(shot("reader-go-back"), 5, "LOCATION RESTORED")
    acknowledged_key(session, "z", action)
    expect(shot("reader-go-forward"), 5, "LOCATION RESTORED")
    acknowledged_key(session, "l", action)
    acknowledged_key(session, "h", action)
    expect(shot("reader-trail"), 0, "READER HISTORY")
    acknowledged_key(session, "g", action)
    expect(shot("reader-trail-preview"), 1, "VISIT 1/3")
    acknowledged_key(session, "tab", action)
    expect(shot("reader-trail-cancel"), 3, "CURRENT BYTE 4")
    acknowledged_key(session, "h", action)
    acknowledged_key(session, "g", action)
    acknowledged_key(session, "ret", action)
    expect(shot("reader-trail-selected"), 5, "LOCATION RESTORED")
    acknowledged_key(session, "z", action)
    acknowledged_key(session, "z", action)
    expect(shot("reader-trail-forward"), 5, "LOCATION RESTORED")

    acknowledged_key(session, "w", action)
    search_options = shot("reader-find-options")
    expect(search_options, 0, "READER SEARCH OPTIONS")
    expect(search_options, 1, "X CASE FOLDED")
    acknowledged_key(session, "x", action)
    expect(shot("reader-find-exact-case"), 1, "X CASE EXACT")
    acknowledged_key(session, "w", action)
    expect(shot("reader-find-whole"), 2, "MODE WHOLE WORD")
    acknowledged_key(session, "y", action)
    scoped_search = shot("reader-find-page")
    expect(scoped_search, 3, "SCOPE THIS PAGE")
    expect(scoped_search, 4, "MATCHES 1 ALL 1")
    acknowledged_key(session, "tab", action)

    acknowledged_key(session, "t", action)
    no_baseline = shot("reader-compare-empty")
    expect(no_baseline, 0, "SNAPSHOT COMPARE")
    expect(no_baseline, 2, "NO BASELINE B SAVE")
    acknowledged_key(session, "m", action)
    expect(shot("reader-compare-no-run"), 2, "NO SELECTED BYTE")
    acknowledged_key(session, "ret", action)
    acknowledged_key(session, "r", action)
    expect(shot("reader-compare-no-run-mark"), 0, "COMPARE BYTE RUN")
    acknowledged_key(session, "tab", action)
    acknowledged_key(session, "b", action)
    baseline_compare = shot("reader-compare-baseline")
    expect(baseline_compare, 2, "NO DIFFERENCES")
    expect(baseline_compare, 5, "BASELINE SAVED")
    # Replacing an identical snapshot is a no-op for recovery purposes.
    acknowledged_key(session,"x",action)
    replace=shot("reader-compare-replace-review")
    expect(replace,0,"REPLACE BASELINE?")
    expect(replace,1,"OLD 10 NEW 10")
    expect(replace,2,"CHANGE 0 EQUAL 10")
    acknowledged_key(session,"tab",action)
    expect(shot("reader-compare-replace-canceled"),2,"NO DIFFERENCES")
    acknowledged_key(session,"x",action)
    acknowledged_key(session,"ret",action)
    expect(shot("reader-compare-identical-replace"),5,"BASELINE REPLACED")
    acknowledged_key(session,"y",action)
    expect(shot("reader-compare-no-undo"),5,"NO BASELINE TO UNDO")
    acknowledged_key(session, "e", action)
    expect(shot("reader-compare-equal"), 2, "> 0 E 71/71")
    acknowledged_key(session, "down", action)
    compare_selected = shot("reader-compare-selected")
    expect_spacing(compare_selected, baseline)
    expect(compare_selected, 3, "> 1 E 75/75")
    acknowledged_key(session, "f", action)
    expect(shot("reader-compare-before"), 3, "> 1 E 75")
    acknowledged_key(session, "n", action)
    expect(shot("reader-compare-next"), 3, "> 4 E 74")
    acknowledged_key(session, "tab", action)
    acknowledged_key(session, "r", action)
    expect(shot("reader-compare-reloaded"), 5, "READER RELOADED")
    acknowledged_key(session, "t", action)
    expect(shot("reader-compare-retained"), 3, "> 4 E 74")
    acknowledged_key(session, "i", action)
    compare_info = shot("reader-compare-summary")
    expect(compare_info, 0, "COMPARISON SUMMARY")
    expect(compare_info, 1, "OLD 10 NEW 10")
    expect(compare_info, 2, "CHANGE 0 EQUAL 10")
    expect(compare_info, 3, "ADD 0 REMOVE 0")
    acknowledged_key(session, "tab", action)
    acknowledged_key(session, "m", action)
    run = shot("reader-compare-run")
    expect(run, 0, "COMPARE BYTE RUN")
    expect(run, 1, "EQUAL 10 BYTES")
    expect(run, 2, "START 0 END 9")
    expect(run, 3, "OLD 71 TO 65")
    expect(run, 4, "NEW 71 TO 65")
    acknowledged_key(session, "ret", action)
    expect(shot("reader-compare-run-inert"), 2, "START 0 END 9")
    acknowledged_key(session, "tab", action)
    expect(shot("reader-compare-run-cancel"), 3, "> 4 E 74")
    acknowledged_key(session, "m", action)
    acknowledged_key(session, "e", action)
    expect(shot("reader-compare-run-last"), 5, "COMPARISON RUN JUMP")
    acknowledged_key(session, "t", action)
    acknowledged_key(session, "m", action)
    acknowledged_key(session, "r", action)
    marked_run = shot("reader-compare-run-range")
    expect(marked_run, 0, "READER BYTE RANGE")
    expect(marked_run, 1, "START 0 END 9")
    expect(marked_run, 2, "BYTES 10 PRINTABLE 10")
    expect(marked_run, 4, "RUN RANGE SELECTED")
    acknowledged_key(session, "c", action)
    acknowledged_key(session, "tab", action)
    acknowledged_key(session, "t", action)
    acknowledged_key(session, "h", action)
    expect(shot("reader-compare-help"), 0, "COMPARE KEYS 1/2")
    acknowledged_key(session, "h", action)
    expect(shot("reader-compare-help-next"), 0, "COMPARE KEYS 2/2")
    acknowledged_key(session, "tab", action)
    acknowledged_key(session, "o", action)
    expect(shot("reader-compare-jump"), 5, "COMPARISON LOCATION")
    acknowledged_key(session,"t",action)
    acknowledged_key(session,"u",action)
    clear=shot("reader-compare-clear-review")
    expect(clear,0,"CLEAR BASELINE?")
    expect(clear,1,"BASELINE 10 BYTES")
    expect(clear,2,"NO PRIOR BASELINE")
    expect(clear,4,"NO DISK WRITE NO UNDO")
    acknowledged_key(session,"tab",action)
    expect(shot("reader-compare-clear-cancel"),0,"SNAPSHOT COMPARE")
    acknowledged_key(session,"u",action)
    acknowledged_key(session,"ret",action)
    expect(shot("reader-compare-clear-confirm"),5,"BASELINE CLEARED")
    acknowledged_key(session,"y",action)
    expect(shot("reader-compare-clear-no-recovery"),5,"NO BASELINE TO UNDO")
    acknowledged_key(session,"tab",action)

    acknowledged_key(session, "s", action)
    inspector = shot("reader-byte-inspector")
    expect(inspector, 0, "BYTE INSPECTOR")
    expect(inspector, 1, "SNAP FREQ ALL")
    expect(inspector, 2, "> 65 X2")
    expect(inspector, 5, "UNIQUE 8 TOP 65 X2")
    acknowledged_key(session, "i", action)
    acknowledged_key(session, "o", action)
    first = shot("reader-byte-occurrence-first")
    expect(first, 0, "BYTE OCCURRENCES")
    expect(first, 1, "BYTE 65")
    expect(first, 2, "OCC 1 OF 2")
    expect(first, 3, "OFFSET 3")
    acknowledged_key(session, "down", action)
    last = shot("reader-byte-occurrence-last")
    expect(last, 2, "OCC 2 OF 2")
    expect(last, 3, "OFFSET 9")
    acknowledged_key(session, "down", action)
    expect(shot("reader-byte-occurrence-clamped"), 3, "OFFSET 9")
    acknowledged_key(session, "tab", action)
    expect(shot("reader-byte-occurrence-cancel"), 4, "FIRST 3 LAST 9")
    acknowledged_key(session, "o", action)
    expect(shot("reader-byte-occurrence-reset"), 3, "OFFSET 3")
    acknowledged_key(session, "e", action)
    acknowledged_key(session, "ret", action)
    jumped = shot("reader-byte-occurrence-confirm")
    expect(jumped, 5, "OCCURRENCE SELECTED")
    acknowledged_key(session, "l", action)
    expect(shot("reader-byte-occurrence-exact-location"), 3, "CURRENT BYTE 9")
    acknowledged_key(session, "tab", action)
    acknowledged_key(session, "s", action)
    expect(shot("reader-byte-occurrence-return"), 2, "> 65 X2")
    acknowledged_key(session,"i",action)
    acknowledged_key(session,"n",action)
    nearest=shot("reader-byte-occurrence-nearest")
    expect(nearest,2,"OCC 2 OF 2")
    expect(nearest,3,"OFFSET 9")
    acknowledged_key(session,"tab",action)
    acknowledged_key(session,"tab",action)
    acknowledged_key(session, "y", action)
    expect(shot("reader-byte-page"), 1, "PAGE FREQ ALL")
    acknowledged_key(session, "o", action)
    expect(shot("reader-byte-ascending"), 1, "PAGE ASC ALL")
    acknowledged_key(session, "f", action)
    acknowledged_key(session, "w", action)
    byte_filter = shot("reader-byte-filter")
    expect(byte_filter, 0, "BYTE CLASS FILTER 1/2")
    expect(byte_filter, 1, "ACTIVE SPACE")
    expect(byte_filter, 5, "SPAN 0 TO 9")
    acknowledged_key(session, "tab", action)
    expect(shot("reader-byte-space"), 2, "> 20 X1")
    acknowledged_key(session, "c", action)
    totals = shot("reader-byte-class-totals")
    for row, label in enumerate(("PAGE TOTAL 10 BYTES", "LETTERS 9", "DIGITS 0", "SPACE 1",
                                 "PUNCT 0", "BINARY 0", "P PCT           BACK")):
        expect(totals, row, label)
    acknowledged_key(session, "i", action) # Totals is read-only.
    expect(shot("reader-byte-class-totals-inert"), 0, "PAGE TOTAL 10 BYTES")
    acknowledged_key(session, "p", action)
    ratios = shot("reader-byte-class-percent")
    for row, label in enumerate(("PAGE PCT 10 BYTES", "LETTERS 90 PCT", "DIGITS 0 PCT", "SPACE 10 PCT",
                                 "PUNCT 0 PCT", "BINARY 0 PCT", "FLOOR PCT       BACK")):
        expect(ratios, row, label)
    acknowledged_key(session, "i", action)
    expect(shot("reader-byte-class-percent-inert"), 0, "PAGE PCT 10 BYTES")
    acknowledged_key(session, "tab", action)
    expect(shot("reader-byte-class-percent-return"), 0, "PAGE TOTAL 10 BYTES")
    acknowledged_key(session, "tab", action)
    expect(shot("reader-byte-class-totals-return"), 2, "> 20 X1")
    acknowledged_key(session, "i", action)
    byte_detail = shot("reader-byte-detail")
    expect_spacing(byte_detail, baseline)
    expect(byte_detail, 0, "BYTE DETAIL")
    expect(byte_detail, 1, "BYTE 20 CHAR SPACE")
    expect(byte_detail, 2, "COUNT 1 PCT 10")
    expect(byte_detail, 3, "CLASS SPACE")
    expect(byte_detail, 4, "FIRST 5 LAST 5")
    acknowledged_key(session, "l", action)
    expect(shot("reader-byte-jump"), 5, "OCCURRENCE SELECTED")
    acknowledged_key(session, "s", action)
    acknowledged_key(session, "i", action)
    acknowledged_key(session, "o", action)
    acknowledged_key(session, "m", action)
    mark = shot("reader-byte-mark-preview")
    expect(mark, 0, "MARK BYTE RANGE")
    expect(mark, 1, "BYTE 20 AT 5")
    expect(mark, 4, "NEW 5 TO 5")
    expect(mark, 5, "SESSION ONLY NO WRITE")
    acknowledged_key(session, "tab", action)
    expect(shot("reader-byte-mark-cancel"), 3, "OFFSET 5")
    acknowledged_key(session, "m", action)
    expect(shot("reader-byte-mark-review-again"), 4, "NEW 5 TO 5")
    acknowledged_key(session, "ret", action)
    marked=shot("reader-byte-mark-confirm")
    expect(marked, 1, "START 5 END 5")
    expect(marked, 2, "BYTES 1 PRINTABLE 1")
    expect(marked, 4, "BYTE RANGE SELECTED")
    acknowledged_key(session, "tab", action)
    acknowledged_key(session, "tab", action)
    back = shot("reader-returned")
    expect(back, 0, "SHARED FILES    F FIND")
    expect(back, 4, "> FILE README")
    verify_text_pixels(back, "files-note", PAYLOAD)
    acknowledged_key(session, "v", closed)
    restored = shot("closed")
    if frame_region(restored, (54, 119, 374, 229)) != frame_region(baseline, (54, 119, 374, 229)):
        raise AssertionError("Closing Files browsing did not restore the original client view")
    verify_text_pixels(restored, "files-directory", "f:readme f:a d:docs ")
    verify_text_pixels(restored, "files-note", PAYLOAD)
    tail = session.output[before:]
    if any(marker.encode() in tail for marker in (ACK, SHUTDOWN, NAMED_COMMIT, COMMITTED, PERSISTED)):
        raise AssertionError("Read-only browsing leaked input or committed a mutation")


def command_search_pointer_park(size: tuple[int, int]) -> tuple[int, int]:
    # At the compact viewport the original center route is shorter and
    # already uses an explicit far park for the one obstructed query shot.
    return utility_pointer_park(size) if size[0] >= 1000 else (size[0]//2,size[1]//2)


def native_palette_scope_counts(source: str | None = None) -> tuple[int,int,int]:
    """Independent native catalog inventory for exact empty-query scope receipts.

    This reads the pinned source declarations, not the displayed result or
    the Rust ranking implementation. Any missing/unknown or duplicate
    entry fails before the physical pixel oracle runs.
    """
    if source is None:
        source = (Path(__file__).resolve().parents[1] / "userland/rust/src/ui/shell/shell_action_index.rs").read_text()
    declared = re.search(r'const INDEX_SIZE:usize=if cfg!\(feature="slint-about"\)\{\d+\}else\{(\d+)\};', source)
    body = re.search(r'const INDEX:\[Command;INDEX_SIZE\]=\[(.*?)\n\];', source, re.S)
    if declared is None or body is None:
        raise AssertionError("Missing exact native command catalog declaration")
    rows = re.findall(r'Command\s*\{\s*target:\s*Target::(\w+),\s*label:\s*b"[^"]+",\s*category:\s*b"(APP|VIEW)"', body[1])
    total = int(declared[1])
    if len(rows) != total or len(set(target for target,_ in rows)) != total:
        raise AssertionError("Native command catalog has a missing, unknown or duplicate entry")
    apps = sum(category=="APP" for _,category in rows)
    return apps,total-apps,total


def exercise_app_command_palette_search(session: QemuSession, folder: Path, size: tuple[int, int],
                                        park: tuple[int, int] | None = None) -> None:
    width, height = size
    center = (width // 2, height // 2)
    query_ack = "desktop Apps search query acknowledged"
    selected = "desktop Apps keyboard selection acknowledged"

    def shot(label: str) -> tuple[int, int, bytes]:
        return session.shot(folder / f"desktop-0-command-palette-{label}.ppm")

    def click(source: tuple[int, int], target: tuple[int, int]) -> None:
        move_pointer(session, source, target)
        pointer_button(session, target, 1)
        pointer_button(session, target, 0)
        move_pointer(session, target, source)

    def search() -> None:
        acknowledged_key(session, "a", "R031.1 application launcher OPEN")
        acknowledged_key(session, "s", "desktop Apps search opened")

    # Only this narrow search/refinement journey uses a nearby park.
    # The later wide organizer, right-hand tray and Notes journeys retain
    # the original center point. Every packet still uses await_pointer.
    park = command_search_pointer_park(size) if park is None else park
    move_pointer(session, center, park)
    search()
    for char in "fi":
        acknowledged_key(session, char, query_ack)
    click(park, (260, height - 240))
    opened = shot("pointer-open")
    verify_text_pixels(opened, "settings-title", "COMMAND PALETTE", (0, -35))
    verify_text_pixels(opened, "search-files", "OPEN FILES", (0, -85))
    verify_text_pixels(opened, "palette-count", "32 RESULTS 1/8 ")
    click(park, (250, height - 80))
    second = shot("next-page")
    verify_text_pixels(second, "search-files", "ACCESSIBILITY", (0, -85))
    verify_text_pixels(second, "palette-count", "32 RESULTS 2/8 ")
    click(park, (250, height - 80))
    third = shot("third-page")
    verify_text_pixels(third, "search-files", "WINDOW ORGANIZER", (0, -85))
    verify_text_pixels(third, "palette-count", "32 RESULTS 3/8 ")
    click(park, (250, height - 80))
    fourth = shot("fourth-page")
    verify_text_pixels(fourth, "search-files", "REVIEW SAVED", (0, -85))
    verify_text_pixels(fourth, "palette-count", "32 RESULTS 4/8 ")
    click(park, (250, height - 80))
    fifth = shot("fifth-page")
    verify_text_pixels(fifth, "search-files", "DESKTOP TOUR", (0, -85))
    verify_text_pixels(fifth, "palette-count", "32 RESULTS 5/8 ")
    click(park, (285, height - 57))  # Opt into review without changing page.
    verify_text_pixels(shot("review-mode"), "settings-title", "REVIEW RESULTS", (0, -35))
    click(park, (100, height - 210))
    review = shot("review-tour-preview")
    verify_text_pixels(review, "settings-title", "COMMAND REVIEW", (0, -35))
    verify_text_pixels(review, "search-query", "DESKTOP TOUR", (0, -81))
    verify_text_pixels(review, "palette-match-reason", "NO QUERY")
    verify_text_pixels(review, "search-query", "NO ACTION TAKEN", (0, 44))
    acknowledged_key(session, "ret", selected)  # No focused action; stays in preview.
    verify_text_pixels(shot("review-inert"), "settings-title", "COMMAND REVIEW", (0, -35))
    click(park, (100, height - 80))
    verify_text_pixels(shot("review-canceled"), "palette-count", "32 RESULTS 5/8 ")
    click(park, (285, height - 57))  # Return to ordinary direct selection.
    click(park, (250, height - 80))
    last_page = shot("sixth-page")
    verify_text_pixels(last_page, "search-files", "OPEN NOTES", (0, -85))
    verify_text_pixels(last_page, "search-files", "CALCULATOR", (0, -53))
    verify_text_pixels(last_page, "search-files", "CONVERTER", (0, -21))
    verify_text_pixels(last_page, "search-files", "DATA SIZE", (0, 11))
    verify_text_pixels(last_page, "palette-count", "32 RESULTS 6/8 ")
    click(park, (250, height - 80))
    dock_page = shot("seventh-page")
    verify_text_pixels(dock_page, "search-files", "DOCK QUICK", (0, -85))
    verify_text_pixels(dock_page, "search-files", "DOCK PINS", (0, -53))
    verify_text_pixels(dock_page, "search-files", "HINDI LABELS", (0, -21))
    verify_text_pixels(dock_page, "search-files", "SESSION CHANGES", (0, 11))
    verify_text_pixels(dock_page, "palette-count", "32 RESULTS 7/8 ")
    click(park,(250,height-80))
    focus_page=shot("eighth-page")
    verify_text_pixels(focus_page,"search-files","FOCUS LAYOUT",(0,-85))
    verify_text_pixels(focus_page,"search-files","DECIMAL MODE",(0,-53))
    verify_text_pixels(focus_page,"palette-visibility-result","WINDOW VISIBILITY",(0,64))
    verify_text_pixels(focus_page,"palette-visibility-result","UNIT CONVERSIONS",(0,96))
    verify_text_pixels(focus_page,"palette-count","32 RESULTS 8/8 ")

    click(park, (90, height - 273))
    returned = shot("query-restored")
    verify_text_pixels(returned, "search-title", "APP SEARCH")
    verify_text_pixels(returned, "search-query", "FI")
    verify_text_pixels(returned, "search-files", "FILE MANAGER")

    click(park, (260, height - 202))  # Clear the ordinary query (top right of Search).
    previous = None
    for char in "commands":
        if char == previous:
            session.drain_serial(0.1)
        acknowledged_key(session, char, query_ack)
        previous = char
    acknowledged_key(session, "ret", selected)
    keyboard = shot("keyboard-open")
    verify_text_pixels(keyboard, "settings-title", "COMMAND PALETTE", (0, -35))
    query_digit_key(session, "9")
    verify_text_pixels(shot("no-match"), "search-files", "NO COMMAND MATCH", (0, -80))
    acknowledged_key(session, "backspace", query_ack)
    # An overflowing command cannot select the previously unique route.
    for key in (*"visibility", *("spc",) * 6, "x"):
        if key == "spc":
            session.drain_serial(0.1)
        acknowledged_key(session, key, query_ack)
    rejected = shot("query-overflow")
    verify_text_pixels(rejected, "search-files", "QUERY TOO LONG", (0, -80))
    verify_text_pixels(rejected, "search-files", "BACKSPACE TO FIX", (0, -61))
    verify_text_pixels(rejected, "palette-overflow-hint", "BS FIX")
    acknowledged_key(session, "ret", selected)
    verify_text_pixels(shot("query-overflow-enter"), "settings-title", "COMMAND PALETTE", (0, -35))
    click(park, (100, height - 210))
    verify_text_pixels(shot("query-overflow-pointer"), "settings-title", "COMMAND PALETTE", (0, -35))
    acknowledged_key(session, "backspace", query_ack)
    verify_text_pixels(shot("query-overflow-recovered"), "palette-visibility-result", "WINDOW VISIBILITY")
    click(park, (260, height - 273))
    for char in "resolution":
        acknowledged_key(session, char, query_ack)
    alias = shot("alias")
    verify_text_pixels(alias, "search-query", "RESOLUTION", (0, -81))
    verify_text_pixels(alias, "search-files", "DISPLAY WINDOWS", (0, -85))
    acknowledged_key(session, "up", "desktop Apps keyboard focus advanced")
    acknowledged_key(session, "ret", selected)  # Last focusable action is Review.
    acknowledged_key(session, "ret", selected)  # Unique match opens preview.
    view_preview = shot("review-display-preview")
    verify_text_pixels(view_preview, "settings-title", "COMMAND REVIEW", (0, -35))
    verify_text_pixels(view_preview, "search-query", "DISPLAY WINDOWS", (0, -81))
    verify_text_pixels(view_preview, "search-query", "OPENS VIEW ONLY", (0, -50))
    acknowledged_key(session, "up", "desktop Apps keyboard focus advanced")
    acknowledged_key(session, "ret", selected)
    verify_text_pixels(shot("review-display-opened"), "settings-title", "DISPLAY AND WINDOWS")
    acknowledged_key(session, "a", "desktop Settings closed")

    # Preserve the original direct unique-alias route as a separate journey.
    session.drain_serial(0.1)
    search()
    click(park, (260, height - 240))
    for char in "resolution":
        acknowledged_key(session, char, query_ack)
    acknowledged_key(session, "ret", selected)
    verify_text_pixels(shot("display-view"), "settings-title", "DISPLAY AND WINDOWS")
    acknowledged_key(session, "a", "desktop Settings closed")

    session.drain_serial(0.1)
    search()
    click(park,(260,height-240))
    for char in "hindi":
        acknowledged_key(session,char,query_ack)
    verify_text_pixels(shot("hindi-search-match"),"search-files","HINDI LABELS",(0,-85))
    acknowledged_key(session,"ret",selected)
    verify_text_pixels(shot("hindi-search-opened"),"settings-title","HINDI LABEL PILOT")
    acknowledged_key(session,"a","desktop Settings closed")

    session.drain_serial(0.1)  # Do not treat repeated physical A as a held key.
    search()
    click(park, (260, height - 240))
    for char in "help":
        acknowledged_key(session, char, query_ack)
    verify_text_pixels(shot("help-match"), "search-files", "SHORTCUTS", (0, -85))
    acknowledged_key(session, "ret", selected)
    verify_text_pixels(shot("help-topics"), "settings-title", "SHORTCUTS")

    click(park, (115, height - 216))  # Getting Started.
    click(park, (250, height - 216))  # Read-only Key Guide.
    key_guide = shot("help-desktop-key-reference")
    verify_text_pixels(key_guide, "settings-title", "DESKTOP KEY GUIDE")
    for i, label in enumerate(("IDLE DESKTOP ONLY", "A  OPEN APPS", "1  SHOW FILES",
                               "2  SHOW TERMINAL", "M  MINIMIZE TERMINAL",
                               "R  RESTORE TERMINAL", "TAB  WINDOW SWITCHER")):
        verify_text_pixels(key_guide, f"help-key-reference-{i}", label)
    acknowledged_key(session, "up", "desktop Apps keyboard focus advanced")
    acknowledged_key(session, "ret", selected)
    apps_keys = shot("help-apps-key-reference")
    verify_text_pixels(apps_keys, "settings-title", "APPS KEY GUIDE")
    for i, label in enumerate(("WHILE APPS IS OPEN", "G  SETTINGS   S  SEARCH",
                               "J  SESSION CONTROLS", "TAB / ARROWS  FOCUS",
                               "ENTER  SELECT FOCUS", "A  CLOSE APPS / SETTINGS",
                               "IN SEARCH: TYPE TO FILTER")):
        verify_text_pixels(apps_keys, f"help-key-reference-{i}", label)
    click(park, (100, height - 92))  # Return to Getting Started.
    verify_text_pixels(shot("help-key-reference-return"), "settings-title", "GETTING STARTED")
    click(park,(100,height-52))
    hindi=shot("help-hindi-label-pilot")
    verify_text_pixels(hindi,"settings-title","HINDI LABEL PILOT")
    verify_hindi_files(hindi)
    click(park,(180,height-181))  # Independent Window Titles option.
    click(park,(245,height-74))  # Session-only bilingual Apps label.
    click(park,(100,height-74))
    click(park,(90,height-216))  # Genuine Apps menu.
    preview=shot("help-hindi-apps-preview")
    verify_text_pixels(preview,"launcher-title","APPS")
    verify_hindi_apps_files(preview)
    acknowledged_key(session,"s","desktop Apps search opened")
    bilingual=shot("help-hindi-search-all")
    verify_text_pixels(bilingual,"search-title","APP SEARCH")
    verify_text_pixels(bilingual,"search-files","FILES")
    verify_text_pixels(bilingual,"search-terminal","TERMINAL")
    verify_text_pixels(bilingual,"search-notes","NOTES")
    verify_hindi_search_rows(bilingual,("FILES","TERMINAL","NOTES"))
    for char in "journal":acknowledged_key(session,char,query_ack)
    packed=shot("help-hindi-search-packed")
    verify_text_pixels(packed,"app-search-count","1 APP ")
    verify_text_pixels(packed,"search-files","NOTES")
    verify_hindi_search_rows(packed,("NOTES",))
    click(park,(260,height-240))
    verify_text_pixels(shot("help-hindi-command-open"),"settings-title","COMMAND PALETTE",(0,-35))
    for char in "journal":acknowledged_key(session,char,query_ack)
    command=shot("help-hindi-command-result")
    verify_text_pixels(command,"hindi-command-english","OPEN NOTES")
    verify_text_pixels(command,"hindi-command-category","APP")
    verify_hindi_command_rows(command,("NOTES",))
    click(park,(285,height-57)) # Review mode; no app activation.
    click(park,(100,height-210))
    review=shot("help-hindi-command-review")
    verify_text_pixels(review,"settings-title","COMMAND REVIEW",(0,-35))
    verify_text_pixels(review,"search-query","OPEN NOTES",(0,-81))
    verify_hindi_review(review,"NOTES")
    acknowledged_key(session,"ret",selected)
    verify_text_pixels(shot("help-hindi-review-inert"),"settings-title","COMMAND REVIEW",(0,-35))
    click(park,(100,height-80))
    returned=shot("help-hindi-review-return")
    verify_text_pixels(returned,"settings-title","REVIEW RESULTS",(0,-35))
    verify_hindi_command_rows(returned,("NOTES",))
    click(park,(285,height-57)) # Restore direct mode without selecting.
    click(park,(90,height-273))
    restored=shot("help-hindi-command-return")
    verify_text_pixels(restored,"search-title","APP SEARCH")
    verify_text_pixels(restored,"search-files","NOTES")
    verify_hindi_search_rows(restored,("NOTES",))
    click(park,(100,height-202))
    verify_text_pixels(shot("help-hindi-search-back"),"launcher-title","APPS")
    acknowledged_key(session,"a","R031.1 application launcher CLOSED")
    acknowledged_key(session,"1","R031.1 user switched to Files app")
    verify_hindi_title(shot("help-hindi-files-title"),"FILES",enabled=True)
    acknowledged_key(session,"tab","desktop Window Switcher opened")
    verify_hindi_switcher(shot("help-hindi-window-switcher"),enabled=True)
    acknowledged_key(session,"a","desktop Window Switcher canceled")
    acknowledged_key(session,"2","R031.1 user switched to Terminal app")
    verify_hindi_title(shot("help-hindi-terminal-title"),"TERMINAL",enabled=True)
    acknowledged_key(session,"1","R031.1 user switched to Files app")
    acknowledged_key(session,"a","R031.1 application launcher OPEN")
    click(park,(151,height-201))  # New part of widened real Settings header.
    click(park,(100,height-162))  # Shortcuts.
    click(park,(115,height-216))  # Getting Started.
    click(park,(100,height-52)) # Hindi pilot.
    click(park,(180,height-181))  # Restore English-only window titles.
    click(park,(245,height-74))  # Restore English-only Apps.
    click(park,(100,height-74))
    verify_text_pixels(shot("help-hindi-return"),"settings-title","GETTING STARTED")
    click(park, (100, height - 82))  # Back to Shortcuts.
    click(park, (115, height - 180))  # Open the actual Guided Help practice topic.
    # Compact center obscures the rightmost feedback glyph. Retain the
    # full independent text oracle before resuming the original search park.
    practice_park = (width - 8, height // 2) if width < 1000 else park
    move_pointer(session, park, practice_park)
    practice = shot("help-practice")
    move_pointer(session, practice_park, park)
    verify_text_pixels(practice, "settings-title", "INPUT PRACTICE")
    verify_text_pixels(practice, "help-feedback", "TRY KEYS AND TARGET BELOW")
    focus_ack = "desktop Apps keyboard focus advanced"
    acknowledged_key(session, "up", focus_ack)  # From no focus, wrap to Back.
    acknowledged_key(session, "ret", selected)
    verify_text_pixels(shot("help-back"), "settings-title", "SHORTCUTS")
    for _ in range(3):  # Back restores focus on the practice topic.
        acknowledged_key(session, "down", focus_ack)
    acknowledged_key(session, "ret", selected)
    verify_text_pixels(shot("help-settings-back"), "settings-title", "SETTINGS")
    acknowledged_key(session, "a", "desktop Settings closed")
    verify_hindi_title(shot("help-hindi-title-restored"),"FILES",enabled=False)

    session.drain_serial(0.1)
    search()
    click(park, (260, height - 240))
    click(park, (90, height - 423))
    apps = shot("scope-apps")
    verify_text_pixels(apps, "palette-refine-left", "SCOPE APPS")
    _,native_views,native_total=native_palette_scope_counts()
    verify_text_pixels(apps,"palette-count",f"NEXT VIEWS {native_views}")
    verify_text_pixels(apps, "search-files", "OPEN FILES", (0, -85))
    click(park, (90, height - 423))
    views = shot("scope-views")
    verify_text_pixels(views, "palette-refine-left", "SCOPE VIEWS")
    verify_text_pixels(views,"palette-count",f"NEXT ALL {native_total}")
    verify_text_pixels(views, "search-files", "OPEN SETTINGS", (0, -85))
    for char in "hlep":
        acknowledged_key(session, char, query_ack)
    typo = shot("palette-caret-typo")
    verify_text_pixels(typo, "search-query", "HLEP", (0, -81))
    verify_query_caret(typo, command=True, position=4)
    click(park, (66, height - 244))  # After HL, leaving EP as the suffix.
    acknowledged_key(session, "backspace", query_ack)
    query_cursor_key(session, "bracket_right", query_ack)
    acknowledged_key(session, "l", query_ack)
    # The compact center pointer can cover the rightmost query hint glyph.
    # Park outside the command panel for the full independent pixel oracle.
    parked_query = (width - 8, height // 2)
    move_pointer(session, park, parked_query)
    corrected = shot("palette-caret-corrected")
    move_pointer(session, parked_query, park)
    verify_text_pixels(corrected, "search-query", "HELP", (0, -81))
    verify_text_pixels(corrected, "search-files", "SHORTCUTS", (0, -85))
    verify_query_caret(corrected, command=True, position=3)
    verify_text_pixels(corrected, "palette-query-cursor-hint", "[] MOVE")
    click(park,(90,height-343))
    edit_undo=shot("palette-query-edit-undone")
    verify_text_pixels(edit_undo,"palette-refine-left","REDO EDIT",(0,78))
    verify_text_pixels(edit_undo,"search-query","HEP",(0,-81))
    click(park,(90,height-343))
    edit_redo=shot("palette-query-edit-redone")
    verify_text_pixels(edit_redo,"palette-refine-left","UNDO EDIT",(0,78))
    verify_text_pixels(edit_redo,"search-query","HELP",(0,-81))
    verify_query_caret(edit_redo,command=True,position=3)
    click(park, (250, height - 403))  # Disable aliases without erasing query.
    no_alias = shot("aliases-off")
    verify_text_pixels(no_alias, "search-query", "HELP", (0, -81))
    verify_text_pixels(no_alias, "search-files", "NO COMMAND MATCH", (0, -80))
    verify_text_pixels(no_alias, "palette-refine-right", "UNDO FILTER", (0, 78))
    click(park, (250, height - 343))  # Undo alias rule, preserving HELP and scope.
    undone = shot("rules-undo")
    verify_text_pixels(undone, "search-files", "SHORTCUTS", (0, -85))
    verify_text_pixels(undone, "palette-refine-right", "REDO FILTER", (0, 78))
    acknowledged_key(session, "ret", selected)  # Focused Redo Filter, not the result.
    redo = shot("rules-redo")
    verify_text_pixels(redo, "search-files", "NO COMMAND MATCH", (0, -80))
    verify_text_pixels(redo, "palette-recovery-count", "RECOVER 01 RESULTS")
    verify_text_pixels(redo, "palette-recovery-label", "ENABLE ALIASES")
    click(park, (100, height - 133))  # Relax only the required alias restriction.
    recovered = shot("rules-minimal-relax")
    verify_text_pixels(recovered, "search-query", "HELP", (0, -81))
    verify_text_pixels(recovered, "search-files", "SHORTCUTS", (0, -85))
    verify_text_pixels(recovered, "palette-refine-left", "SCOPE VIEWS")
    verify_text_pixels(recovered, "palette-refine-right", "ALIASES ON", (0, 20))
    verify_text_pixels(recovered, "desktop-active-app", "FILES ACTIVE")
    click(park, (250, height - 343))  # Undo this relaxation only.
    undo_relax = shot("rules-minimal-relax-undo")
    verify_text_pixels(undo_relax, "search-files", "NO COMMAND MATCH", (0, -80))
    verify_text_pixels(undo_relax, "palette-recovery-label", "ENABLE ALIASES")
    click(park, (250, height - 383))  # Reset refinements without erasing query.
    verify_text_pixels(shot("refinements-reset"), "search-files", "SHORTCUTS", (0, -85))
    click(park, (250, height - 273))  # Clear query, then undo.
    click(park, (90, height - 343))
    restored_query = shot("query-clear-undo")
    verify_text_pixels(restored_query, "search-query", "HELP", (0, -81))
    verify_query_caret(restored_query, command=True, position=3)
    click(park,(250,height-273))
    for char in "grid":
        acknowledged_key(session,char,query_ack)
    query_cursor_key(session,"bracket_left",query_ack)
    query_cursor_key(session,"bracket_left",query_ack)
    swap=shot("palette-query-swap-available")
    verify_text_pixels(swap,"palette-refine-left","SWAP QUERIES",(0,78))
    verify_text_pixels(swap,"search-query","GRID",(0,-81))
    verify_query_caret(swap,command=True,position=2)
    click(park,(90,height-343))
    restored=shot("palette-query-swapped-prior")
    verify_text_pixels(restored,"search-query","HELP",(0,-81))
    verify_query_caret(restored,command=True,position=3)
    click(park,(90,height-343))
    recovered=shot("palette-query-swapped-current")
    verify_text_pixels(recovered,"search-query","GRID",(0,-81))
    verify_query_caret(recovered,command=True,position=2)
    click(park,(90,height-343))
    verify_text_pixels(shot("palette-query-swap-final"),"search-query","HELP",(0,-81))
    click(park, (90, height - 273))  # Park the command filter, then edit the independent app query.
    verify_text_pixels(shot("palette-parked"), "search-title", "APP SEARCH")
    acknowledged_key(session, "f", query_ack)
    acknowledged_key(session, "i", query_ack)
    acknowledged_key(session, "up", "desktop Apps keyboard focus advanced")
    resume_focus = shot("palette-resume-keyboard-focus")
    if not launcher_has_focus(resume_focus, 234, height - 252):
        raise AssertionError("Keyboard did not focus the Resume header")
    acknowledged_key(session, "ret", selected)
    resumed = shot("palette-resumed")
    verify_text_pixels(resumed, "search-query", "HELP", (0, -81))
    verify_text_pixels(resumed, "search-files", "SHORTCUTS", (0, -85))
    verify_query_caret(resumed, command=True, position=3)
    click(park, (90, height - 273))
    verify_text_pixels(shot("app-query-after-resume"), "search-query", "FI")
    click(park, (60, height - 24))  # Close via the Apps dock without forwarding a key.

    session.drain_serial(0.1)
    search()
    click(park, (260, height - 240))
    for key in ("s", "y", "s", "t", "e", "m", "spc", "i", "n", "f", "o"):
        acknowledged_key(session, key, query_ack)
    verify_text_pixels(shot("about-alias"), "search-files", "ABOUT INDIANOS", (0, -85))
    acknowledged_key(session, "ret", selected)
    verify_text_pixels(shot("about-opened"), "settings-title", "ABOUT INDIANOS")
    acknowledged_key(session, "a", "desktop Settings closed")
    search()
    click(park,(260,height-240))
    for key in (*"unit","spc",*"conversions"):
        acknowledged_key(session,key,query_ack)
    verify_text_pixels(shot("unit-conversions-search"),"search-files","UNIT CONVERSIONS",(0,-85))
    acknowledged_key(session,"ret",selected)
    verify_text_pixels(shot("unit-conversions-opened"),"settings-title","UNIT CONVERTER")
    click(park,(100,height-58))
    edited=shot("unit-conversions-edit")
    verify_text_pixels(edited,"decimal-calc-title","DECIMAL CALC")
    verify_text_pixels(edited,"decimal-calc-unit-entry","UNITS")
    utility_keys(session,"1","0","0")
    click(park,(230,height-278))
    verify_text_pixels(shot("unit-conversions-direct"),"settings-title","UNIT CONVERTER")
    click(park,(100,height-236))
    verify_text_pixels(shot("unit-conversions-value"),"unit-review-result","212")
    click(park,(100,height-90));click(park,(100,height-58))
    returned=shot("unit-conversions-return")
    verify_text_pixels(returned,"decimal-calc-title","DECIMAL CALC")
    verify_text_pixels(returned,"decimal-calc-unit-entry","UNITS")
    verify_text_pixels(returned,"decimal-calc-value","100")
    acknowledged_key(session,"a","desktop Settings closed")

    move_pointer(session, park, center)


def exercise_app_command_palette(session: QemuSession, folder: Path, size: tuple[int, int]) -> None:
    width, height = size
    center = (width // 2, height // 2)
    query_ack = "desktop Apps search query acknowledged"
    selected = "desktop Apps keyboard selection acknowledged"

    def shot(label: str) -> tuple[int, int, bytes]:
        return session.shot(folder / f"desktop-0-command-palette-{label}.ppm")

    def click(source: tuple[int, int], target: tuple[int, int]) -> None:
        move_pointer(session, source, target)
        pointer_button(session, target, 1)
        pointer_button(session, target, 0)
        move_pointer(session, target, source)

    def search() -> None:
        acknowledged_key(session, "a", "R031.1 application launcher OPEN")
        acknowledged_key(session, "s", "desktop Apps search opened")

    exercise_app_command_palette_search(session, folder, size)

    # New tools are typed native views, not executable command strings.
    for query, field, title, pointer_route in [
        ("arrange", "organizer-title", "WINDOW ORGANIZER", True),
        ("status tray", "status-tray-title", "DESKTOP STATUS", False),
        ("desktop fit", "settings-title", "DESKTOP LAYOUT GUIDE", False),
        ("tones", "settings-title", "SCREEN CHECK", True),
        ("saved positions", "organizer-title", "LAYOUT REVIEW", True),
        ("checkpoint", "status-tray-title", "DESKTOP CHECKPOINT", False),
        ("style workshop", "appearance-title", "THEME STUDIO", True),
        ("recipe shelf", "appearance-title", "THEME RECIPES", False),
        ("walkthrough", "settings-title", "DESKTOP TOUR", True),
        ("advanced aids", "settings-title", "ACCESS TOOLS", False),
        ("grid spotlight", "settings-title", "DISPLAY TOOLS", True),
        ("live map", "settings-title", "WINDOW OVERLAP", False),
    ]:
        session.drain_serial(0.1)
        search()
        click(center, (260, height - 240))
        for key in query:
            acknowledged_key(session, "spc" if key == " " else key, query_ack)
        if pointer_route:
            click(center, (100, height - 210))
        else:
            acknowledged_key(session, "ret", selected)
        view = shot("route-" + query.replace(" ", "-"))
        if query == "saved positions":
            verify_layout_review_header(view)
        else:
            verify_text_pixels(view, field, title)
        verify_text_pixels(view, "desktop-active-app", "FILES ACTIVE")
        if query == "saved positions":
            verify_text_pixels(view, "organizer-memory", "NO SAVED POSITIONS")
        elif query == "checkpoint":
            verify_text_pixels(view, "status-tray-detail", "NO CHECKPOINT")
        elif query == "tones":
            # Physical pointer opens the native RGB/CMY sample, then Grid.
            # Verify actual framebuffer channels and one-pixel pattern rather than labels alone.
            # Native screen-check bottom row starts at height-100, height 28.
            # The former height-114 click actually selected Labels above it.
            # Existing Tones capture now proves every encoded grayscale level.
            def rgb_at(frame, x, y):
                w, _, raw = frame
                return tuple(raw[(y*w+x)*3:(y*w+x)*3+3])
            for value in range(256):
                if rgb_at(view, 42+value, height-157) != (value, value, value):
                    raise AssertionError("Screen Check grayscale ramp mismatch")
            click(center, (190, height - 86))
            colors = shot("screen-check-colors")
            verify_text_pixels(colors, "settings-title", "SIX COLOR CHANNELS", (6, 29))
            for channel in range(3):
                for value in range(256):
                    expected = tuple(value if i == channel else 0 for i in range(3))
                    if rgb_at(colors, 42+value, height-157+5*channel) != expected:
                        raise AssertionError("Screen Check primary ramp mismatch")
            for i, expected in enumerate(((255,0,0),(0,255,0),(0,0,255),
                                           (0,255,255),(255,0,255),(255,255,0))):
                if rgb_at(colors, 56+50*i, height-220) != expected:
                    raise AssertionError("Screen Check color channel mismatch")
            click(center, (240, height - 86))
            geometry = shot("screen-check-grid")
            verify_text_pixels(geometry, "settings-title", "ONE PIXEL GRID", (6, 29))
            for y in (height-225, height-224):
                if [rgb_at(geometry,x,y) for x in range(44,48)] != [(255,255,255),(0,0,0)]*2:
                    raise AssertionError("Screen Check vertical pixel grid mismatch")
                if rgb_at(geometry,160,y) != ((255,255,255) if y==height-225 else (0,0,0)):
                    raise AssertionError("Screen Check horizontal pixel grid mismatch")
            # The scanline implementation must match every pixel of the
            # original diagnostic geometry, including black gaps and border.
            for yy in range(-227,-189):
                for x in range(42,336):
                    vertical=44<=x<136 and -225<=yy<-191 and (x-44)%2==0
                    horizontal=144<=x<236 and -225<=yy<-191 and (yy+225)%2==0
                    checker=244<=x<276 and -224<=yy<-192 and ((x-244)//4+(yy+224)//4)%2==0
                    expected=(255,255,255) if vertical or horizontal or checker else (0,0,0)
                    if rgb_at(geometry,x,height+yy)!=expected:
                        raise AssertionError(f"Screen Check complete grid mismatch at {x},{yy}")
            click(center,(318,height-274))
            channels=shot("screen-check-color-pixels")
            verify_text_pixels(channels,"settings-title","COLOR PIXEL ALIGNMENT",(6,29))
            prim=((255,0,0),(0,255,0),(0,0,255))
            sec=((0,255,255),(255,0,255),(255,255,0))
            for dy in range(38):
                for x in range(144):
                    if rgb_at(channels,42+x,height-227+dy)!=prim[x%3] or rgb_at(channels,192+x,height-227+dy)!=sec[(x//2+dy//2)%3]:
                        raise AssertionError("Color channel pixel alignment mismatch")
            click(center, (295, height - 86))
            ends = shot("screen-check-endpoints")
            for offset, levels in ((225,(0,1,2,4,8,16)),(173,(239,247,251,253,254,255))):
                for i, value in enumerate(levels):
                    if any(rgb_at(ends,x,height-offset)!=(value,)*3 for x in range(43+50*i,86+50*i)):
                        raise AssertionError("Screen Check near-endpoint step mismatch")
            click(center, (295, height - 124)) # Focus diagnostic, not an access setting.
            verify_text_pixels(shot("screen-check-focus-target"),"settings-title","KEY FOCUS FOCUS",(6,121))
            acknowledged_key(session,"tab","desktop Apps keyboard focus advanced")
            verify_text_pixels(shot("screen-check-focus-back-target"),"settings-title","KEY FOCUS BACK",(6,121))
            acknowledged_key(session,"tab","desktop Apps keyboard focus advanced")
            verify_text_pixels(shot("screen-check-focus-rgb-target"),"settings-title","KEY FOCUS RGB",(6,121))
            click(center, (100, height - 86))
            verify_text_pixels(shot("screen-check-back"), "settings-title", "DISPLAY AND WINDOWS")
            # The live overlap map uses the same window state, not a second compositor.
            # Exercise both visible neighboring buttons; their hit regions must not overlap.
            click(center, (190, height - 88))
            verify_text_pixels(shot("display-layout-guide"), "settings-title", "DESKTOP LAYOUT GUIDE")
            # The Details view shows the active live window data, not a duplicate layout.
            click(center, (270, height - 84))
            details = shot("layout-details-files")
            verify_text_pixels(details, "settings-title", "WINDOW DETAILS")
            verify_text_pixels(details, "layout-details-files-state", "ACTIVE")
            ww = max(width * 49 // 100, 338)
            wh = max(height * 50 // 100, 294)
            live_origins = {"files": (45,75), "terminal": (width-ww-36,height-wh-65)}
            for app, (x,y) in live_origins.items():
                verify_text_pixels(details, f"layout-details-{app}-size", f"{ww} X {wh}")
                verify_text_pixels(details, f"layout-details-{app}-pos", f"X {x} Y {y}")
            click(center, (270, height - 126))
            term = shot("layout-details-terminal")
            verify_text_pixels(term, "layout-details-terminal-state", "ACTIVE")
            verify_text_pixels(term, "layout-details-files-state", "VISIBLE")
            verify_text_pixels(term, "desktop-active-app", "TERMINAL ACTIVE")
            click(center, (100, height - 126))
            files = shot("layout-details-return-files")
            verify_text_pixels(files, "layout-details-files-state", "ACTIVE")
            verify_text_pixels(files, "layout-details-terminal-state", "VISIBLE")
            verify_text_pixels(files, "desktop-active-app", "FILES ACTIVE")
            for app in ("files", "terminal"):
                verify_text_pixels(files, f"layout-details-{app}-size", f"{ww} X {wh}")
            # Arrange opens the existing organizer for the currently active
            # client; Return reopens Details without changing focus or geometry.
            click(center, (270, height - 84))
            arranging = shot("layout-details-arrange")
            verify_text_pixels(arranging, "organizer-title", "WINDOW ORGANIZER")
            verify_text_pixels(arranging, "desktop-active-app", "FILES ACTIVE")
            click(center, (500, height - 180))
            detail_return = shot("layout-details-arrange-back")
            verify_text_pixels(detail_return, "settings-title", "WINDOW DETAILS")
            verify_text_pixels(detail_return, "layout-details-files-state", "ACTIVE")
            for app in ("files", "terminal"):
                verify_text_pixels(detail_return, f"layout-details-{app}-size", f"{ww} X {wh}")
            click(center, (100, height - 84))
            verify_text_pixels(shot("layout-details-back"), "settings-title", "DESKTOP LAYOUT GUIDE")
            click(center, (270, height - 117))
            gaps = shot("layout-edge-gaps")
            verify_text_pixels(gaps, "settings-title", "WINDOW EDGE GAPS")
            verify_text_pixels(gaps, "desktop-active-app", "FILES ACTIVE")
            for slot, (x,y) in live_origins.items():
                for edge, gap in zip("lrtb", (x,width-ww-x,y-48,height-42-wh-y)):
                    verify_text_pixels(gaps, f"layout-gap-{slot}-{edge}", f"{edge.upper()} {gap} PX")
            click(center,(270,height-84))
            verify_text_pixels(shot("layout-edge-gaps-arrange"),"organizer-title","WINDOW ORGANIZER")
            click(center,(500,height-180))
            returned=shot("layout-edge-gaps-arrange-return")
            verify_text_pixels(returned,"settings-title","WINDOW EDGE GAPS")
            verify_text_pixels(returned,"desktop-active-app","FILES ACTIVE")
            for slot,(x,y) in live_origins.items():
                for edge,gap in zip("lrtb",(x,width-ww-x,y-48,height-42-wh-y)):
                    verify_text_pixels(returned,f"layout-gap-{slot}-{edge}",f"{edge.upper()} {gap} PX")
            click(center, (100, height - 84))
            verify_text_pixels(shot("layout-edge-gaps-back"), "settings-title", "DESKTOP LAYOUT GUIDE")
            click(center, (100, height - 84))
            verify_text_pixels(shot("display-guide-back"), "settings-title", "DISPLAY AND WINDOWS")
            click(center, (295, height - 88))
            verify_text_pixels(shot("display-tools"), "settings-title", "DISPLAY TOOLS")
            click(center, (100, height - 183))
            off=shot("display-grid-fine-off")
            click(center,(270,height-94))
            fine=shot("display-grid-fine")
            verify_text_pixels(fine,"settings-title","GRID EVERY 16 PIXELS",(6,37))
            x=width-16
            if color_at(fine,x,49)==color_at(off,x,49) or color_at(fine,x+1,49)!=color_at(off,x+1,49):
                raise AssertionError("16-pixel grid did not preserve exact line spacing")
            click(center,(100,height-94))
            verify_text_pixels(shot("display-grid-fine-home"),"display-tools-grid","GRID 16")
            click(center,(190,height-82))
            verify_text_pixels(shot("display-grid-fine-reset"),"display-tools-grid","GRID OFF")
            click(center,(290,height-82))
            verify_text_pixels(shot("display-grid-fine-undo"),"display-tools-grid","GRID 16")
            click(center,(100,height-183))
            click(center, (190, height - 133))
            click(center, (100, height - 94))
            verify_text_pixels(shot("display-tools-grid-on"), "display-tools-grid", "GRID 32")
            click(center, (190, height - 82))
            reset = shot("display-tools-reset")
            verify_text_pixels(reset, "display-tools-grid", "GRID OFF")
            verify_text_pixels(reset, "display-tools-undo", "UNDO READY")
            click(center, (290, height - 82))
            restored = shot("display-tools-undo")
            verify_text_pixels(restored, "display-tools-grid", "GRID 32")
            verify_text_pixels(restored, "display-tools-undo", "REDO READY")
            click(center, (160, height - 55))
            verify_text_pixels(shot("display-presets"), "settings-title", "DISPLAY PRESETS")
            click(center,(270,height-145))
            verify_display_preset(shot("display-fine-preset-review"),"FINE WORK",("32 PX","OFF","OFF"),("16 PX","OFF","ON"))
            click(center,(100,height-82))
            verify_text_pixels(shot("display-fine-preset-cancel"),"settings-title","DISPLAY PRESETS")
            click(center,(270,height-145));click(center,(270,height-82))
            click(center,(100,height-82))
            fine=shot("display-fine-preset-applied")
            verify_text_pixels(fine,"display-tools-grid","GRID 16")
            verify_text_pixels(fine,"display-tools-area","AREA ON")
            click(center,(290,height-82))
            verify_text_pixels(shot("display-fine-preset-undo"),"display-tools-grid","GRID 32")
            click(center,(160,height-55))

            click(center, (160, height - 183))
            verify_display_preset(shot("display-preset-review"), "FOCUS WORK",
                                  ("32 PX","OFF","OFF"), ("OFF","ON","ON"))
            click(center, (100, height - 82))
            verify_text_pixels(shot("display-preset-cancel"), "settings-title", "DISPLAY PRESETS")
            click(center, (160, height - 183))
            click(center, (270, height - 82))
            click(center, (100, height - 82))
            applied=shot("display-preset-applied")
            verify_text_pixels(applied,"display-tools-grid","GRID OFF")
            verify_text_pixels(applied,"display-tools-spot","SPOT ON")
            verify_text_pixels(applied,"display-tools-area","AREA ON")
            verify_text_pixels(applied,"display-tools-undo","UNDO READY")
            click(center, (290, height - 82))
            undone=shot("display-preset-undo")
            verify_text_pixels(undone,"display-tools-grid","GRID 32")
            verify_text_pixels(undone,"display-tools-spot","SPOT OFF")
            verify_text_pixels(undone,"display-tools-area","AREA OFF")
            verify_text_pixels(undone,"display-tools-undo","REDO READY")
            click(center, (160, height - 55))
            click(center, (270, height - 82))
            verify_display_preset(shot("display-preset-redo-review"),"REDO DISPLAY",
                                  ("32 PX","OFF","OFF"),("OFF","ON","ON"))
            click(center, (100, height - 82))
            verify_text_pixels(shot("display-preset-redo-cancel"),"settings-title","DISPLAY PRESETS")
            click(center, (270, height - 82))
            click(center, (270, height - 82))
            click(center, (100, height - 82))
            redone=shot("display-preset-redone")
            verify_text_pixels(redone,"display-tools-grid","GRID OFF")
            verify_text_pixels(redone,"display-tools-spot","SPOT ON")
            verify_text_pixels(redone,"display-tools-area","AREA ON")
            verify_text_pixels(redone,"display-tools-undo","UNDO READY")
            verify_text_pixels(redone,"display-tools-hint","TAB ENTER  A CLOSE")
            verify_text_pixels(redone,"display-tools-presets-label","DISPLAY PRESETS")
            click(center, (160, height - 55))
            click(center, (270, height - 111))
            verify_display_preset(shot("display-preset-undo-review"),"UNDO DISPLAY",
                                  ("OFF","ON","ON"),("32 PX","OFF","OFF"))
            click(center, (100, height - 82))
            verify_text_pixels(shot("display-preset-undo-cancel"),"settings-title","DISPLAY PRESETS")
            click(center, (270, height - 111))
            verify_display_preset(shot("display-preset-undo-reviewed-again"),"UNDO DISPLAY",
                                  ("OFF","ON","ON"),("32 PX","OFF","OFF"))
            click(center, (270, height - 82))
            click(center, (100, height - 82))
            restored=shot("display-preset-undo-after-redo")
            verify_text_pixels(restored,"display-tools-grid","GRID 32")
            verify_text_pixels(restored,"display-tools-spot","SPOT OFF")
            verify_text_pixels(restored,"display-tools-area","AREA OFF")
            verify_text_pixels(restored,"display-tools-undo","REDO READY")
            # Restore the neutral setting for following journeys.
            click(center, (100, height - 183))
            click(center, (70, height - 133))
            click(center, (100, height - 94))
            click(center, (270, height - 111))
            arrangement = shot("window-arrangement-map")
            verify_text_pixels(arrangement, "settings-title", "WINDOW OVERLAP")
            verify_text_pixels(arrangement, "settings-title", "FRONT SOLID REAR DASH", (6, 89))
            for y in (height - 175, height - 110):
                if any(rgb_at(arrangement, x, y) != (38,53,80) for x in range(42, 336)):
                    raise AssertionError("Window arrangement map outline is not intact")
            click(center, (270, height - 94))
            area = shot("window-overlap-details")
            verify_text_pixels(area, "settings-title", "OVERLAP DETAILS")
            verify_text_pixels(area, "overlap-detail-front", "FILES")
            verify_text_pixels(area, "overlap-detail-rear", "TERMINAL")
            (fx,fy), (tx,ty) = live_origins["files"], live_origins["terminal"]
            covered = max(0,min(fx+ww,tx+ww)-max(fx,tx))*max(0,min(fy+wh,ty+wh)-max(fy,ty))
            for name, value in (("covered",covered),("uncovered",ww*wh-covered),("total",ww*wh)):
                verify_text_pixels(area, f"overlap-detail-{name}", str(value))
            verify_text_pixels(area, "overlap-detail-units", "PIXELS OF WINDOW BOUNDS")
            click(center,(270,height-94))
            verify_text_pixels(shot("window-overlap-arrange"),"organizer-title","WINDOW ORGANIZER")
            click(center,(500,height-180))
            returned=shot("window-overlap-arrange-return")
            verify_text_pixels(returned,"settings-title","OVERLAP DETAILS")
            verify_text_pixels(returned,"desktop-active-app","FILES ACTIVE")
            for name,value in (("covered",covered),("uncovered",ww*wh-covered),("total",ww*wh)):
                verify_text_pixels(returned,f"overlap-detail-{name}",str(value))
            click(center, (100, height - 94))
            verify_text_pixels(shot("window-overlap-details-back"), "settings-title", "WINDOW OVERLAP")
            click(center,(205,height-94))
            work=shot("window-workspace-usage")
            verify_text_pixels(work,"settings-title","WORK AREA USAGE")
            # Independent rectangular geometry: both live windows are
            # admitted within the work area, the intersection is counted once.
            work_area=width*(height-90)
            used=2*ww*wh-covered
            for label,value in (("area",work_area),("used",used),("free",work_area-used),("percent",used*100//work_area)):
                verify_text_pixels(work,"workspace-usage-"+label,str(value))
            verify_text_pixels(work,"workspace-usage-units","WINDOW BOUNDS ONLY")
            verify_text_pixels(work,"desktop-active-app","FILES ACTIVE")
            click(center,(270,height-94))
            verify_text_pixels(shot("window-workspace-usage-arrange"),"organizer-title","WINDOW ORGANIZER")
            click(center,(500,height-180))
            returned_usage=shot("window-workspace-usage-arrange-back")
            verify_text_pixels(returned_usage,"settings-title","WORK AREA USAGE")
            verify_text_pixels(returned_usage,"desktop-active-app","FILES ACTIVE")
            for label,value in (("area",work_area),("used",used),("free",work_area-used),("percent",used*100//work_area)):
                verify_text_pixels(returned_usage,"workspace-usage-"+label,str(value))
            click(center,(100,height-94))
            verify_text_pixels(shot("window-workspace-usage-back"),"settings-title","WINDOW OVERLAP")
            click(center, (150, height - 94))
            verify_text_pixels(shot("window-arrangement-back"), "settings-title", "DISPLAY TOOLS")
        acknowledged_key(session, "a", "R031.1 application launcher CLOSED" if field == "appearance-title" else "desktop Settings closed")

    # Recent view routes are recorded only after explicit opens; preview
    # and cancel do not reorder the list. Search state survives the round trip.
    session.drain_serial(0.1)
    search()
    click(center, (260, height - 240))
    for char in "help":
        acknowledged_key(session, char, query_ack)
    click(center, (190, height - 80))
    recent = shot("recent-routes")
    verify_text_pixels(recent, "settings-title", "RECENT COMMANDS", (0, -35))
    verify_text_pixels(recent, "search-files", "WINDOW OVERLAP", (0, -85))
    verify_text_pixels(recent, "search-files", "DISPLAY TOOLS", (0, -53))
    # Recall a real prior search without dispatch, then restore the parked
    # query. Clearing query history must not alter recent command routes.
    click(center, (100, height - 273))
    queries = shot("query-history")
    verify_text_pixels(queries, "settings-title", "RECENT QUERIES", (0, -35))
    verify_text_pixels(queries, "search-files", "LIVE MAP", (0, -85))
    verify_text_pixels(queries, "search-files", "GRID SPOTLIGHT", (0, -53))
    acknowledged_key(session, "tab", "desktop Apps keyboard focus advanced")
    verify_text_pixels(shot("query-history-summary"), "palette-recent-detail", "ALL SMART BEST ALIAS")
    acknowledged_key(session, "ret", selected)
    recalled = shot("query-recalled")
    verify_text_pixels(recalled, "search-query", "LIVE MAP", (0, -81))
    verify_text_pixels(recalled, "search-files", "WINDOW OVERLAP", (0, -85))
    verify_text_pixels(recalled, "desktop-active-app", "FILES ACTIVE")
    click(center, (190, height - 80))
    click(center, (100, height - 273))
    click(center, (100, height - 273))
    restored = shot("query-undo")
    verify_text_pixels(restored, "search-query", "HELP", (0, -81))
    verify_text_pixels(restored, "search-files", "SHORTCUTS", (0, -85))
    click(center, (190, height - 80))
    click(center, (100, height - 273))
    click(center, (270, height - 273))
    clear = shot("query-clear-confirm")
    verify_text_pixels(clear, "settings-title", "CLEAR QUERIES?", (0, -35))
    verify_text_pixels(clear, "palette-review-effect", "NO APP OR FILE CHANGES")
    click(center, (100, height - 80))
    verify_text_pixels(shot("query-clear-cancel"), "search-files", "LIVE MAP", (0, -85))
    click(center, (270, height - 273))
    click(center, (270, height - 80))
    verify_text_pixels(shot("query-cleared"), "palette-recent-detail", "NO RECENT QUERIES")
    click(center, (100, height - 80))
    verify_text_pixels(shot("query-cleared-recent-preserved"), "search-files", "WINDOW OVERLAP", (0, -85))
    click(center, (100, height - 178))
    preview = shot("recent-preview")
    verify_text_pixels(preview, "settings-title", "COMMAND REVIEW", (0, -35))
    verify_text_pixels(preview, "search-query", "DISPLAY TOOLS", (0, -81))
    verify_text_pixels(preview, "favorite-toggle", "FAVORITE")
    click(center, (270, height - 273))
    favorited = shot("favorite-route")
    verify_text_pixels(favorited, "favorite-toggle", "UNFAVORITE")
    verify_text_pixels(favorited, "settings-title", "COMMAND REVIEW", (0, -35))
    acknowledged_key(session, "ret", selected)
    verify_text_pixels(shot("recent-preview-inert"), "settings-title", "COMMAND REVIEW", (0, -35))
    click(center, (100, height - 80))
    verify_text_pixels(shot("recent-preview-cancel"), "search-files", "WINDOW OVERLAP", (0, -85))
    click(center, (100, height - 209))  # Add a second explicit favorite, not a launch.
    click(center, (270, height - 273))
    verify_text_pixels(shot("favorite-second-route"), "favorite-toggle", "UNFAVORITE")
    click(center, (100, height - 80))
    click(center, (100, height - 80))
    returned = shot("recent-query-return")
    verify_text_pixels(returned, "search-query", "HELP", (0, -81))
    verify_text_pixels(returned, "search-files", "SHORTCUTS", (0, -85))
    click(center, (190, height - 80))
    click(center, (100, height - 178))
    click(center, (260, height - 80))
    verify_text_pixels(shot("recent-opened"), "settings-title", "DISPLAY TOOLS")
    acknowledged_key(session, "a", "desktop Settings closed")
    session.drain_serial(0.1)
    search()
    click(center, (260, height - 240))
    click(center, (190, height - 80))
    verify_text_pixels(shot("recent-promoted"), "search-files", "DISPLAY TOOLS", (0, -85))
    click(center, (100, height - 209))
    click(center, (250, height - 57))
    confirm_remove = shot("recent-remove-confirm")
    verify_text_pixels(confirm_remove, "settings-title", "REMOVE RECENT?", (0, -35))
    verify_text_pixels(confirm_remove, "search-query", "DISPLAY TOOLS", (0, -81))
    acknowledged_key(session, "ret", selected)
    verify_text_pixels(shot("recent-remove-inert"), "settings-title", "REMOVE RECENT?", (0, -35))
    click(center, (100, height - 80))
    verify_text_pixels(shot("recent-remove-canceled"), "settings-title", "COMMAND REVIEW", (0, -35))
    click(center, (250, height - 57))
    click(center, (260, height - 80))
    removed = shot("recent-removed")
    verify_text_pixels(removed, "search-files", "WINDOW OVERLAP", (0, -85))
    verify_text_pixels(removed, "desktop-active-app", "FILES ACTIVE")
    click(center, (100, height - 57))
    restore_preview=shot("recent-restore-preview")
    verify_text_pixels(restore_preview,"settings-title","REMOVED ROUTE",(0,-35))
    verify_text_pixels(restore_preview,"search-query","DISPLAY TOOLS",(0,-81))
    verify_text_pixels(restore_preview,"palette-review-effect","RESTORE TO SLOT 1")
    click(center,(100,height-80))
    verify_text_pixels(shot("recent-restore-canceled"),"search-files","WINDOW OVERLAP",(0,-85))
    click(center,(100,height-57))
    click(center,(260,height-80))
    restored = shot("recent-remove-restored")
    verify_text_pixels(restored, "search-files", "DISPLAY TOOLS", (0, -85))
    verify_text_pixels(restored, "search-files", "WINDOW OVERLAP", (0, -53))
    click(center, (260, height - 80))
    verify_text_pixels(shot("recent-clear-confirm"), "settings-title", "CLEAR RECENT?", (0, -35))
    click(center, (100, height - 80))
    verify_text_pixels(shot("recent-clear-cancel"), "search-files", "DISPLAY TOOLS", (0, -85))
    click(center, (260, height - 80))
    click(center, (260, height - 80))
    empty = shot("recent-cleared")
    verify_text_pixels(empty, "palette-recent-detail", "NO RECENT COMMANDS")
    verify_text_pixels(empty, "desktop-active-app", "FILES ACTIVE")
    click(center, (270, height - 273))  # Favorites independent of cleared Recent.
    favorites = shot("favorite-list")
    verify_text_pixels(favorites, "settings-title", "FAVORITE COMMANDS", (0, -35))
    verify_text_pixels(favorites, "search-files", "DISPLAY TOOLS", (0, -85))
    verify_text_pixels(favorites, "search-files", "WINDOW OVERLAP", (0, -53))
    click(center, (100, height - 178))
    click(center, (100, height - 273))  # Move the reviewed favorite first.
    click(center, (100, height - 56))  # Exact ordering view.
    order=shot("favorite-order-first")
    verify_text_pixels(order,"settings-title","FAVORITE ORDER",(0,-35))
    verify_text_pixels(order,"favorite-order-position","1/2")
    click(center,(270,height-105))  # Move down one position.
    verify_text_pixels(shot("favorite-order-down"),"favorite-order-position","2/2")
    click(center,(270,height-105))  # Boundary is inert.
    verify_text_pixels(shot("favorite-order-boundary"),"favorite-order-position","2/2")
    for _ in range(3):
        acknowledged_key(session,"tab","desktop Apps keyboard focus advanced")
    verify_text_pixels(shot("favorite-order-undo-preview"),"favorite-order-undo","UNDO TO 1/2")
    acknowledged_key(session,"ret",selected)
    verify_text_pixels(shot("favorite-order-restored"),"favorite-order-position","1/2")
    click(center,(270,height-73))  # Consumed undo is inert.
    verify_text_pixels(shot("favorite-order-undo-consumed"),"favorite-order-position","1/2")
    click(center,(100,height-73))   # Back to the same reviewed command.
    verify_text_pixels(shot("favorite-order-back"),"settings-title","COMMAND REVIEW",(0,-35))
    click(center, (100, height - 80))
    promoted = shot("favorite-priority")
    verify_text_pixels(promoted, "search-files", "WINDOW OVERLAP", (0, -85))
    verify_text_pixels(promoted, "search-files", "DISPLAY TOOLS", (0, -53))
    click(center, (100, height - 209))
    click(center, (270, height - 273))  # Remove only Window Overlap.
    click(center, (100, height - 80))
    verify_text_pixels(shot("favorite-priority-removed"), "search-files", "DISPLAY TOOLS", (0, -85))
    click(center, (100, height - 209))
    verify_text_pixels(shot("favorite-review"), "favorite-toggle", "UNFAVORITE")
    click(center, (270, height - 273))
    verify_text_pixels(shot("favorite-removed"), "favorite-toggle", "FAVORITE")
    click(center, (100, height - 80))
    verify_text_pixels(shot("favorite-empty"), "palette-recent-detail", "NO FAVORITE COMMANDS")
    # Undo is explicit and session-only; the empty list exposes just Back
    # and Undo to keyboard navigation. Clear has its own confirmation.
    acknowledged_key(session, "tab", "desktop Apps keyboard focus advanced")
    acknowledged_key(session, "tab", "desktop Apps keyboard focus advanced")
    verify_text_pixels(shot("favorite-undo-preview"), "palette-recent-detail", "RESTORE PREVIOUS LIST")
    acknowledged_key(session, "ret", selected)
    undone = shot("favorite-undo-restored")
    verify_text_pixels(undone, "search-files", "DISPLAY TOOLS", (0, -85))
    verify_text_pixels(undone, "favorite-undo", "NO UNDO")
    click(center, (270, height - 273))
    verify_text_pixels(shot("favorite-clear-confirm"), "settings-title", "CLEAR FAVORITES?", (0, -35))
    click(center, (100, height - 80))
    verify_text_pixels(shot("favorite-clear-cancel"), "search-files", "DISPLAY TOOLS", (0, -85))
    click(center, (270, height - 273))
    click(center, (270, height - 80))
    verify_text_pixels(shot("favorite-cleared"), "palette-recent-detail", "NO FAVORITE COMMANDS")
    click(center, (270, height - 56))
    verify_text_pixels(shot("favorite-clear-undone"), "search-files", "DISPLAY TOOLS", (0, -85))
    click(center, (100, height - 209))
    click(center, (270, height - 273))
    click(center, (100, height - 80))
    click(center, (100, height - 80))
    verify_text_pixels(shot("favorite-back"), "palette-recent-detail", "NO RECENT COMMANDS")
    click(center, (60, height - 24))

    # Notes is an indexed route through the same physical launcher ACK, not
    # an editor command or a new privileged protocol. Review remains inert.
    session.drain_serial(0.1)
    search()
    click(center, (260, height - 240))
    for key in "journal":
        acknowledged_key(session, key, query_ack)
    verify_text_pixels(shot("notes-alias"), "search-files", "OPEN NOTES", (0, -85))
    click(center, (285, height - 57))
    before_notes = len(session.output)
    acknowledged_key(session, "ret", selected)
    note_review = shot("notes-review")
    verify_text_pixels(note_review, "settings-title", "COMMAND REVIEW", (0, -35))
    verify_text_pixels(note_review, "search-query", "OPEN NOTES", (0, -81))
    verify_text_pixels(note_review, "palette-review-effect", "OPENS NOTES IF IDLE")
    verify_text_pixels(note_review, "palette-match-reason", "ALIAS MATCH")
    verify_text_pixels(note_review, "search-query", "BUSY EDITOR KEPT", (0, 16))
    verify_text_pixels(note_review, "search-query", "NO ACTION TAKEN", (0, 44))
    acknowledged_key(session, "ret", selected)
    verify_text_pixels(shot("notes-review-inert"), "desktop-active-app", "FILES ACTIVE")
    click(center, (100, height - 80))
    verify_text_pixels(shot("notes-review-canceled"), "search-files", "OPEN NOTES", (0, -85))
    if b"desktop Notes opened from launcher" in session.output[before_notes:]:
        raise AssertionError("Preview or cancellation launched Notes")
    click(center, (100, height - 210))
    # Reopening a command review has Back, Favorite and Open App, not
    # the Apps menu. One Up still wraps from no focus to Open App.
    acknowledged_key(session, "up", "desktop Apps keyboard focus advanced")
    focused = shot("notes-review-open-focused")
    verify_text_pixels(focused, "settings-title", "COMMAND REVIEW", (0, -35))
    if not launcher_has_focus(focused, 203, height - 92) or launcher_has_focus(focused, 40, height - 92):
        raise AssertionError("Command Review did not focus Open App")
    launched = acknowledged_key(session, "ret", selected)
    session.until("desktop Notes opened from launcher", 20, since=launched)
    verify_text_pixels(shot("notes-keyboard-open"), "terminal", "HOME CANVAS NOTES", (0, -58))
    for marker in (NAMED_COMMIT.encode(), b"desktop Notes received complete shared names",
                   b"desktop broker read named selected-volume file"):
        if marker in session.output[before_notes:]:
            raise AssertionError("Command palette Notes performed storage I/O without a user request")
    acknowledged_key(session, "tab")
    acknowledged_key(session, "1", "R031.1 user switched to Files app")

    # Recent routes use exactly the same preview and explicit open.
    session.drain_serial(0.1)
    search()
    click(center, (260, height - 240))
    click(center, (190, height - 80))
    verify_text_pixels(shot("notes-recent"), "search-files", "OPEN NOTES", (0, -85))
    click(center, (100, height - 210))
    verify_text_pixels(shot("notes-recent-preview"), "search-query", "OPEN NOTES", (0, -81))
    since = len(session.output)
    click(center, (260, height - 80))
    session.until("desktop Notes opened from launcher", 20, since=since)
    verify_text_pixels(shot("notes-recent-opened"), "terminal", "HOME CANVAS NOTES", (0, -58))
    acknowledged_key(session, "tab")

    # An active Terminal line must survive an explicit Open Notes selection.
    acknowledged_key(session, "ret")
    acknowledged_key(session, "c")
    pending = shot("notes-busy-before")
    click(center, (60, height - 25))
    click(center, (280, height - 200))
    click(center, (260, height - 240))
    for key in "notes":
        acknowledged_key(session, key, query_ack)
    since = len(session.output)
    click(center, (100, height - 210))
    session.until("desktop Notes launcher kept active Terminal work", 20, since=since)
    kept = shot("notes-busy-kept")
    x,y,span = text_field_bounds(kept, "terminal")
    if frame_region(kept,(x,y,x+span,y+14)) != frame_region(pending,(x,y,x+span,y+14)):
        raise AssertionError("Command palette Notes replaced the pending Terminal command")
    if (b"desktop Notes opened from launcher" in session.output[since:]
            or NAMED_COMMIT.encode() in session.output[since:]):
        raise AssertionError("Busy Notes route opened a new editor or wrote storage")
    acknowledged_key(session, "tab")
    acknowledged_key(session, "1", "R031.1 user switched to Files app")

    exercise_native_utility_views(session, folder, size)
    exercise_utility_busy_terminal(session, folder, size)


def utility_keys(session: QemuSession, *keys: str) -> None:
    # Direct physical key presses through the authenticated PID1 modal;
    # no UART typing or injection into the calculator model.
    allowed = {"shift-equal", "shift-a", "shift-8", "shift-5", "minus", "slash",
               "equal", "backspace", "dot", "s", "x", "e", "c", "d", "n", "h", "t", "f", "k", "m", "g", "i", *"0123456789"}
    for key in keys:
        if key not in allowed:
            raise AssertionError("unapproved physical utility key")
        boundary = len(session.output)
        session.hmp(f"sendkey {key} 80")
        session.until("desktop Utility key acknowledged", 20, since=boundary)
        verify_frame_publication(bytes(session.output), boundary)

def exercise_native_utility_views(session: QemuSession, folder: Path, size: tuple[int, int],
                                  *, park_between_clicks: bool = False) -> None:
    width, height = size
    center = (width // 2, height // 2)
    query_ack = "desktop Apps search query acknowledged"
    selected = "desktop Apps keyboard selection acknowledged"

    utility_park = utility_pointer_park(size)
    position = center

    def move(target: tuple[int, int]) -> None:
        nonlocal position
        move_pointer(session, position, target)
        position = target

    def park() -> None:
        move(utility_park)

    def shot(label: str):
        park()
        return session.shot(folder / f"desktop-0-command-palette-{label}.ppm")

    def click(source: tuple[int, int], target: tuple[int, int]) -> None:
        assert source == utility_park
        move(target)
        pointer_button(session, target, 1)
        pointer_button(session, target, 0)
        if park_between_clicks:
            park()

    def press(name: str, marker: str) -> None:
        park()
        acknowledged_key(session, name, marker)

    def enter_utility(*keys: str) -> None:
        park()
        utility_keys(session, *keys)

    def search() -> None:
        press("a", "R031.1 application launcher OPEN")
        press("s", "desktop Apps search opened")

    # Preserve every click, physical press/release, typed key and exact pixel
    # oracle. Only consecutive clicks may move directly between hitpoints:
    # the pointer always parks before the next screenshot or keyboard action.
    # Each intermediate movement packet still needs its fresh frame proof.
    session.drain_serial(0.1)
    park()
    search()
    click(utility_park, (260, height - 240))
    for key in "calc":
        press(key, query_ack)
    route = shot("calculator-route")
    verify_text_pixels(route, "search-files", "CALCULATOR", (0, -85))
    verify_utility_icon(route, "calculator")
    before_calc = len(session.output)
    press("ret", selected)
    opened_calc = shot("calculator-open")
    verify_text_pixels(opened_calc, "calculator-title", "CALCULATOR")
    verify_text_pixels(opened_calc, "calculator-mode", "DECIMAL")
    verify_text_pixels(opened_calc, "calculator-history-entry", "HIST")
    verify_text_pixels(opened_calc, "calculator-first", "NONE")
    verify_text_pixels(opened_calc, "calculator-value", "0")
    for x, bottom in ((70, 124), (150, 124), (150, 186), (310, 186)):
        click(utility_park, (x, height - bottom))
    staged = shot("calculator-staged")
    verify_text_pixels(staged, "calculator-first", "128")
    verify_text_pixels(staged, "calculator-operator", "DIV")
    verify_text_pixels(staged, "calculator-status", "ENTER SECOND NUMBER")
    click(utility_park, (70, height - 93))   # zero
    click(utility_park, (230, height - 62))  # explicit Equal
    failed = shot("calculator-divide-zero")
    verify_text_pixels(failed, "calculator-first", "128")
    verify_text_pixels(failed, "calculator-value", "0")
    verify_text_pixels(failed, "calculator-status", "DIVIDE BY ZERO")
    # EQ → Back → Hist → CE. Enter clears only the right operand.
    for _ in range(3):
        press("tab", "desktop Apps keyboard focus advanced")
    press("ret", selected)
    # Decimal mode is appended after CE; wrap from there to 7 and 8.
    for _ in range(3):
        press("tab", "desktop Apps keyboard focus advanced")
    press("ret", selected)
    click(utility_park, (230, height - 62))
    result = shot("calculator-result")
    verify_text_pixels(result, "calculator-value", "16")
    verify_text_pixels(result, "calculator-status", "RESULT")
    verify_text_pixels(result, "desktop-active-app", "FILES ACTIVE")
    click(utility_park, (70, height - 62))  # clear, no old result or operand
    cleared = shot("calculator-cleared")
    verify_text_pixels(cleared, "calculator-first", "NONE")
    verify_text_pixels(cleared, "calculator-value", "0")
    verify_text_pixels(cleared, "calculator-status", "ENTER A NUMBER")
    click(utility_park, (310, height - 274))  # History survives CLR within this session.
    history = shot("calculator-history-list")
    verify_text_pixels(history, "settings-title", "CALC HISTORY")
    verify_text_pixels(history, "calculator-history-row-0", "1 RESULT 16")
    click(utility_park,(318,height-274))
    summary=shot("calculator-history-summary")
    verify_text_pixels(summary,"settings-title","CALC SUMMARY")
    for field,value in (("count","1"),("min","16"),("max","16"),("total","16")):
        verify_text_pixels(summary,"calculator-summary-"+field,value)
    click(utility_park,(270,height-90))
    stats=shot("calculator-history-statistics")
    verify_text_pixels(stats,"settings-title","CALC STATISTICS")
    for i,value in enumerate(("16","0","1","16","0","1")):
        verify_text_pixels(stats,f"calculator-stats-{i}",value)
    enter_utility("9","x")
    click(utility_park,(100,height-90))
    verify_text_pixels(shot("calculator-statistics-back"),"settings-title","CALC SUMMARY")
    click(utility_park,(100,height-90))
    verify_text_pixels(shot("calculator-summary-back"),"calculator-history-row-0","1 RESULT 16")
    press("tab","desktop Apps keyboard focus advanced")
    press("ret", selected)
    detail = shot("calculator-history-detail")
    verify_text_pixels(detail, "calculator-history-detail-title", "CALC HISTORY ITEM")
    verify_text_pixels(detail, "calculator-history-first", "128")
    verify_text_pixels(detail, "calculator-history-operator", "DIV")
    verify_text_pixels(detail, "calculator-history-second", "8")
    verify_text_pixels(detail, "calculator-history-result", "16")
    verify_text_pixels(detail, "calculator-history-status", "USE RESULT TO START")
    click(utility_park,(100,height-116))
    exact=shot("calculator-exact-division")
    verify_text_pixels(exact,"settings-title","EXACT DIVISION")
    for field,value in (("quotient","16"),("remainder","0"),("numerator","16"),("denominator","1"),
                        ("decimal-mode","DECIMAL EXACT"),("decimal-value","16")):
        verify_text_pixels(exact,"calculator-division-"+field,value)
    enter_utility("9","x","equal")
    verify_text_pixels(shot("calculator-exact-review-inert"),"calculator-division-quotient","16")
    press("ret",selected)
    verify_text_pixels(shot("calculator-exact-return"),"calculator-history-result","16")
    click(utility_park,(290,height-274)) # Explicitly stage the historical expression.
    staged_replay=shot("calculator-history-replay-staged")
    verify_text_pixels(staged_replay,"calculator-first","128")
    verify_text_pixels(staged_replay,"calculator-operator","DIV")
    verify_text_pixels(staged_replay,"calculator-value","8")
    verify_text_pixels(staged_replay,"calculator-status","PRESS EQUAL")
    click(utility_park,(70,height-62)) # Cancel staged expression with Clear.
    click(utility_park,(310,height-274));click(utility_park,(100,height-237))
    verify_text_pixels(shot("calculator-history-replay-canceled"),"calculator-history-result","16")
    press("ret", selected)  # Back is the safe initial focus.
    verify_text_pixels(shot("calculator-history-review-canceled"), "calculator-history-row-0", "1 RESULT 16")
    press("ret", selected)
    press("tab", "desktop Apps keyboard focus advanced")
    press("ret", selected)
    loaded = shot("calculator-history-result-loaded")
    verify_text_pixels(loaded, "calculator-value", "16")
    verify_text_pixels(loaded, "calculator-status", "RESULT LOADED")
    click(utility_park, (70, height - 186))  # A new number, not a completed result.
    click(utility_park, (310, height - 274))
    click(utility_park, (100, height - 237))
    busy = shot("calculator-history-busy")
    verify_text_pixels(busy, "calculator-history-status", "CLEAR CURRENT FIRST")
    enter_utility("9", "x", "equal")  # A history review is not a typing target.
    verify_text_pixels(shot("calculator-history-keyboard-inert"), "calculator-history-result", "16")
    click(utility_park, (260, height - 90))  # Disabled Use Result cannot replace 7.
    verify_text_pixels(shot("calculator-history-busy-kept"), "calculator-history-status", "CLEAR CURRENT FIRST")
    verify_text_pixels(shot("calculator-history-busy-kept"), "calculator-history-copy-policy", "EXACT DIV")
    verify_text_pixels(shot("calculator-history-busy-kept"), "calculator-history-convert", "CONVERT")
    click(utility_park, (260, height - 116))  # Copy the completed record, not the unfinished 7.
    copied = shot("calculator-history-converted")
    verify_text_pixels(copied, "converter-title", "CONVERTER")
    verify_text_pixels(copied, "converter-input", "16")
    verify_text_pixels(copied, "converter-output", "10")
    verify_text_pixels(copied, "converter-status", "HISTORY COPY")
    click(utility_park, (70, height - 186))  # The temporary copy can change independently.
    changed = shot("calculator-history-copy-edited")
    verify_text_pixels(changed, "converter-input", "167")
    verify_text_pixels(changed, "converter-output", "A7")
    enter_utility("9")
    typed_copy = shot("calculator-history-copy-keyboard")
    verify_text_pixels(typed_copy, "converter-input", "1679")
    verify_text_pixels(typed_copy, "converter-output", "68F")
    click(utility_park, (310, height - 62))  # Return to exact record, converter copy discarded.
    returned_copy = shot("calculator-history-copy-returned")
    verify_text_pixels(returned_copy, "calculator-history-detail-title", "CALC HISTORY ITEM")
    verify_text_pixels(returned_copy, "calculator-history-result", "16")
    verify_text_pixels(returned_copy, "calculator-history-status", "CLEAR CURRENT FIRST")
    press("ret", selected)  # Convert remains selected and creates a fresh copy.
    verify_text_pixels(shot("calculator-history-copy-reopened"), "converter-input", "16")
    click(utility_park, (310, height - 62))
    click(utility_park, (260, height - 58))
    capacity_copy = shot("calculator-history-capacity-copy")
    verify_text_pixels(capacity_copy, "capacity-title", "DATA SIZE")
    verify_text_pixels(capacity_copy, "capacity-copy", "COPY")
    verify_text_pixels(capacity_copy, "capacity-bytes", "16")
    enter_utility("7")
    verify_text_pixels(shot("calculator-history-capacity-edited"), "capacity-bytes", "167")
    click(utility_park, (310, height - 62))
    capacity_return = shot("calculator-history-capacity-return")
    verify_text_pixels(capacity_return, "calculator-history-result", "16")
    verify_text_pixels(capacity_return, "calculator-history-status", "CLEAR CURRENT FIRST")
    click(utility_park, (100, height - 58))
    remove = shot("calculator-history-remove-confirm")
    verify_text_pixels(remove, "settings-title", "REMOVE CALC ITEM")
    verify_text_pixels(remove, "calculator-history-remove-record", "1 RESULT 16")
    press("ret", selected)  # Cancel is focused.
    verify_text_pixels(shot("calculator-history-remove-canceled"), "calculator-history-result", "16")
    press("ret", selected)  # Reopen Remove.
    click(utility_park, (260, height - 90))
    removed = shot("calculator-history-remove-applied")
    verify_text_pixels(removed, "calculator-history-empty", "NO CALCULATIONS")
    verify_text_pixels(removed, "calculator-history-remove-undo", "UNDO REMOVE")
    press("ret", selected)  # Explicit focused Undo.
    verify_text_pixels(shot("calculator-history-remove-undone"), "calculator-history-row-0", "1 RESULT 16")
    press("ret", selected)  # Review only.
    click(utility_park, (100, height - 90))
    click(utility_park, (260, height - 90))
    confirm = shot("calculator-history-clear-confirm")
    verify_text_pixels(confirm, "calculator-history-confirm", "FORGET CALCULATIONS")
    verify_text_pixels(confirm, "calculator-history-retained", "CURRENT VALUE KEPT")
    press("ret", selected)  # Cancel is focused.
    verify_text_pixels(shot("calculator-history-clear-canceled"), "calculator-history-row-0", "1 RESULT 16")
    press("ret", selected)  # Reopen Clear List.
    click(utility_park, (260, height - 90))
    verify_text_pixels(shot("calculator-history-cleared"), "calculator-history-empty", "NO CALCULATIONS")
    click(utility_park, (100, height - 90))
    verify_text_pixels(shot("calculator-history-current-kept"), "calculator-value", "7")
    click(utility_park, (70, height - 62))  # Clear the now-restored current value.
    enter_utility("1", "2", "shift-equal", "3", "equal")
    typed = shot("calculator-typed-result")
    verify_text_pixels(typed, "calculator-value", "15")
    verify_text_pixels(typed, "calculator-status", "RESULT")
    enter_utility("x", "s", "9", "slash", "2", "equal")
    verify_text_pixels(shot("calculator-signed-keyboard"), "calculator-value", "-4")
    click(utility_park, (310, height - 274))  # Completed signed history.
    click(utility_park, (100, height - 237))
    negative = shot("calculator-signed-history")
    verify_text_pixels(negative, "calculator-history-result", "-4")
    verify_text_pixels(negative, "calculator-history-convert", "VIEW BITS")
    click(utility_park,(100,height-116))
    signed_exact=shot("calculator-exact-division-signed")
    for field,value in (("quotient","-4"),("remainder","-1"),("numerator","-9"),("denominator","2"),
                        ("decimal-mode","DECIMAL EXACT"),("decimal-value","-4.5")):
        verify_text_pixels(signed_exact,"calculator-division-"+field,value)
    press("ret",selected)
    verify_text_pixels(shot("calculator-exact-signed-return"),"calculator-history-result","-4")
    click(utility_park, (260, height - 116))  # Explicit bit-pattern review, not magnitude conversion.
    bits = shot("calculator-signed-bit-review")
    verify_converter_bit_review(bits, 4294967292)
    verify_text_pixels(bits, "converter-transfer-status", "VALUE TOO LARGE")
    enter_utility("1", "x", "n")
    verify_converter_bit_review(shot("calculator-signed-bit-review-inert"), 4294967292)
    click(utility_park, (310, height - 62))  # Back directly to the original signed record.
    signed_return = shot("calculator-signed-history-return")
    verify_text_pixels(signed_return, "calculator-history-result", "-4")
    verify_text_pixels(signed_return, "calculator-history-convert", "VIEW BITS")
    click(utility_park, (100, height - 90))
    click(utility_park, (100, height - 90))
    verify_text_pixels(shot("calculator-signed-kept"), "calculator-value", "-4")
    enter_utility("x", "7", "shift-8", "6", "equal")
    verify_text_pixels(shot("calculator-multiply-keyboard"), "calculator-value", "42")
    enter_utility("shift-5", "5", "equal")
    verify_text_pixels(shot("calculator-remainder-keyboard"), "calculator-value", "2")
    click(utility_park,(310,height-274));click(utility_park,(100,height-237))
    verify_text_pixels(shot("calculator-remainder-item"),"calculator-history-copy-policy","EXACT REM")
    click(utility_park,(100,height-116))
    remainder=shot("calculator-exact-remainder")
    verify_text_pixels(remainder,"settings-title","EXACT REMAINDER")
    for field,value in (("quotient","8"),("remainder","2"),("numerator","42"),("denominator","5"),
                        ("decimal-mode","DECIMAL EXACT"),("decimal-value","8.4")):
        verify_text_pixels(remainder,"calculator-division-"+field,value)
    press("ret",selected)
    click(utility_park,(100,height-90));click(utility_park,(100,height-90))
    verify_text_pixels(shot("calculator-exact-remainder-kept"),"calculator-value","2")
    # Memory is a bounded calculator-session register, not another app or a file.
    def memory_page():
        click(utility_park, (310, height - 274))
        click(utility_park, (250, height - 58))
    def memory_back():
        click(utility_park, (100, height - 69))
        click(utility_park, (100, height - 90))
    memory_page()
    empty = shot("calculator-memory-empty")
    verify_text_pixels(empty, "calculator-memory-title", "CALC MEMORY")
    verify_text_pixels(empty, "calculator-memory-register", "EMPTY")
    verify_text_pixels(empty, "calculator-memory-sub-label", "SUB FROM MEM")
    click(utility_park,(235,height-274))
    verify_text_pixels(shot("calculator-memory-history"),"settings-title","MEMORY HISTORY")
    click(utility_park,(110,height-202))
    preview=shot("calculator-memory-history-preview")
    verify_text_pixels(preview,"settings-title","STORE RESULT?")
    verify_text_pixels(preview,"calculator-memory-register","EMPTY")
    verify_text_pixels(preview,"calculator-memory-current","42")
    click(utility_park,(100,height-90))
    verify_text_pixels(shot("calculator-memory-history-cancel"),"settings-title","MEMORY HISTORY")
    click(utility_park,(110,height-202));click(utility_park,(270,height-90))
    copied=shot("calculator-memory-history-stored")
    verify_text_pixels(copied,"calculator-memory-register","42")
    verify_text_pixels(copied,"calculator-memory-current","2")
    click(utility_park,(310,height-274))
    verify_text_pixels(shot("calculator-memory-history-undone"),"calculator-memory-register","EMPTY")
    click(utility_park, (100, height - 140))
    stored = shot("calculator-memory-stored")
    verify_text_pixels(stored, "calculator-memory-register", "2")
    verify_text_pixels(stored, "calculator-memory-status", "MEMORY STORED")
    click(utility_park,(235,height-274));click(utility_park,(110,height-202))
    press("tab","desktop Apps keyboard focus advanced");press("tab","desktop Apps keyboard focus advanced")
    add_history=shot("calculator-memory-history-add-preview")
    verify_text_pixels(add_history,"calculator-memory-register","2")
    verify_text_pixels(add_history,"calculator-memory-undo-label","ADD TO")
    verify_text_pixels(add_history,"calculator-memory-undo-value","44")
    click(utility_park,(100,height-58))
    verify_text_pixels(shot("calculator-memory-history-added"),"calculator-memory-register","44")
    click(utility_park,(235,height-274));click(utility_park,(110,height-202))
    click(utility_park,(270,height-58))
    verify_text_pixels(shot("calculator-memory-history-subtracted"),"calculator-memory-register","2")
    memory_back()
    enter_utility("7")
    memory_page()
    click(utility_park, (250, height - 140))  # Recall is disabled over unfinished input.
    blocked = shot("calculator-memory-busy")
    verify_text_pixels(blocked, "calculator-memory-current", "7")
    verify_text_pixels(blocked, "calculator-memory-policy", "CURRENT ENTRY KEPT")
    press("tab","desktop Apps keyboard focus advanced")
    press("tab","desktop Apps keyboard focus advanced")  # Recall disabled; Add is next.
    preview_add=shot("calculator-memory-add-preview")
    verify_text_pixels(preview_add,"calculator-memory-register","2")
    verify_text_pixels(preview_add,"calculator-memory-current","7")
    verify_text_pixels(preview_add,"calculator-memory-undo-label","ADD TO")
    verify_text_pixels(preview_add,"calculator-memory-undo-value","9")
    press("ret",selected)
    updated = shot("calculator-memory-added")
    verify_text_pixels(updated, "calculator-memory-register", "9")
    verify_text_pixels(updated, "calculator-memory-current", "7")
    memory_back()
    enter_utility("x")
    memory_page()
    press("up", "desktop Apps keyboard focus advanced")
    press("ret", selected)
    recalled = shot("calculator-memory-recalled")
    verify_text_pixels(recalled, "calculator-value", "9")
    verify_text_pixels(recalled, "calculator-status", "MEMORY LOADED")
    memory_page()
    click(utility_park, (250, height - 69))
    forgotten = shot("calculator-memory-cleared")
    verify_text_pixels(forgotten, "calculator-memory-register", "EMPTY")
    verify_text_pixels(forgotten, "calculator-memory-current", "9")
    press("tab", "desktop Apps keyboard focus advanced")
    preview = shot("calculator-memory-undo-preview")
    verify_text_pixels(preview, "calculator-memory-register", "EMPTY")
    verify_text_pixels(preview, "calculator-memory-current", "9")
    verify_text_pixels(preview, "calculator-memory-undo-label", "UNDO TO")
    verify_text_pixels(preview, "calculator-memory-undo-value", "9")
    press("ret", selected)  # Explicit one-shot Undo from the title band.
    restored = shot("calculator-memory-undo")
    verify_text_pixels(restored, "calculator-memory-register", "9")
    verify_text_pixels(restored, "calculator-memory-current", "9")
    verify_text_pixels(restored, "calculator-memory-status", "MEMORY RESTORED")
    press("tab", "desktop Apps keyboard focus advanced")
    press("tab", "desktop Apps keyboard focus advanced")
    redo=shot("calculator-memory-redo-preview")
    verify_text_pixels(redo,"calculator-memory-register","9")
    verify_text_pixels(redo,"calculator-memory-undo-label","REDO TO")
    verify_text_pixels(redo,"calculator-memory-undo-value","EMPTY")
    click(utility_park, (310, height - 274))
    redone=shot("calculator-memory-redone")
    verify_text_pixels(redone,"calculator-memory-register","EMPTY")
    verify_text_pixels(redone,"calculator-memory-current","9")
    verify_text_pixels(redone,"calculator-memory-status","MEMORY REDONE")
    click(utility_park, (310, height - 274))
    verify_text_pixels(shot("calculator-memory-undo-again"),"calculator-memory-register","9")
    click(utility_park, (250, height - 69))
    verify_text_pixels(shot("calculator-memory-clear-again"), "calculator-memory-register", "EMPTY")
    memory_back()
    verify_text_pixels(shot("calculator-memory-clear-kept-value"), "calculator-value", "9")
    enter_utility("x","1","2","shift-equal","3","equal")
    ready=shot("calculator-repeat-ready")
    verify_text_pixels(ready,"calculator-first-label","REPEAT")
    verify_text_pixels(ready,"calculator-first","3")
    verify_text_pixels(ready,"calculator-operator","ADD")
    verify_text_pixels(ready,"calculator-value","15")
    enter_utility("equal")
    repeated=shot("calculator-repeat-result")
    verify_text_pixels(repeated,"calculator-first-label","REPEAT")
    verify_text_pixels(repeated,"calculator-first","3")
    verify_text_pixels(repeated,"calculator-operator","ADD")
    verify_text_pixels(repeated,"calculator-value","18")
    verify_text_pixels(repeated,"calculator-status","REPEAT RESULT")
    enter_utility("7","equal")
    cleared=shot("calculator-repeat-cleared")
    verify_text_pixels(cleared,"calculator-first-label","FIRST")
    verify_text_pixels(cleared,"calculator-first","NONE")
    verify_text_pixels(cleared,"calculator-value","7")
    verify_text_pixels(cleared,"calculator-status","CHOOSE AN OPERATOR")
    verify_text_pixels(cleared,"calculator-clear-entry","CE")
    enter_utility("x","1","2","shift-equal","9","e")
    ce=shot("calculator-clear-entry-key")
    verify_text_pixels(ce,"calculator-first","12")
    verify_text_pixels(ce,"calculator-operator","ADD")
    verify_text_pixels(ce,"calculator-value","0")
    verify_text_pixels(ce,"calculator-status","ENTER SECOND NUMBER")
    enter_utility("8")
    click(utility_park,(310,height-213))  # CE pointer route.
    ce=shot("calculator-clear-entry-pointer")
    verify_text_pixels(ce,"calculator-first","12")
    verify_text_pixels(ce,"calculator-value","0")
    verify_text_pixels(ce,"calculator-status","ENTER SECOND NUMBER")
    enter_utility("3","equal")
    verify_text_pixels(shot("calculator-clear-entry-result"),"calculator-value","15")
    enter_utility("x","1","2","shift-equal")
    pending=shot("calculator-cancel-op-ready")
    verify_text_pixels(pending,"calculator-clear-entry","UNDO")
    click(utility_park,(310,height-213))
    restored=shot("calculator-cancel-op-pointer")
    verify_text_pixels(restored,"calculator-first","NONE")
    verify_text_pixels(restored,"calculator-value","12")
    verify_text_pixels(restored,"calculator-status","OPERATOR CANCELED")
    enter_utility("shift-8","9","c")
    busy=shot("calculator-cancel-op-busy")
    verify_text_pixels(busy,"calculator-first","12")
    verify_text_pixels(busy,"calculator-value","9")
    enter_utility("e","c")
    restored=shot("calculator-cancel-op-key")
    verify_text_pixels(restored,"calculator-first","NONE")
    verify_text_pixels(restored,"calculator-value","12")
    enter_utility("x","7","slash","3","equal")
    click(utility_park,(310,height-274));click(utility_park,(100,height-237));click(utility_park,(100,height-116))
    repeating=shot("calculator-exact-division-repeating")
    verify_text_pixels(repeating,"settings-title","EXACT DIVISION")
    for field,value in (("quotient","2"),("remainder","1"),("numerator","7"),("denominator","3"),
                        ("decimal-mode","DECIMAL TRUNCATED"),("decimal-value","2.33333333")):
        verify_text_pixels(repeating,"calculator-division-"+field,value)
    press("ret",selected)
    click(utility_park,(100,height-90));click(utility_park,(100,height-90))
    verify_text_pixels(shot("calculator-truncated-review-kept"),"calculator-value","2")
    enter_utility("x","9","shift-equal") # Integer expression remains pending across mode review.
    click(utility_park,(205,height-274))
    dec=shot("decimal-mode-open")
    for field,value in (("title","DECIMAL CALC"),("first","NONE"),("value","0"),("point",".")):
        verify_text_pixels(dec,"decimal-calc-"+field,value)
    enter_utility("0","dot","1","shift-equal","0","dot","2","equal")
    exact_decimal=shot("decimal-mode-exact-add")
    verify_text_pixels(exact_decimal,"decimal-calc-value","0.3")
    verify_text_pixels(exact_decimal,"decimal-calc-status","RESULT")
    click(utility_park,(150,height-62)) # Pointer decimal point starts a fresh entry.
    verify_text_pixels(shot("decimal-mode-pointer-point"),"decimal-calc-value","0.")
    enter_utility("5","1","2","3")
    invalid_decimal=shot("decimal-mode-rejected-fourth-place")
    verify_text_pixels(invalid_decimal,"decimal-calc-value","0.512")
    verify_text_pixels(invalid_decimal,"decimal-calc-status","THREE PLACES MAX")
    enter_utility("equal")
    inert_decimal=shot("decimal-mode-invalid-equal-inert")
    verify_text_pixels(inert_decimal,"decimal-calc-value","0.512")
    verify_text_pixels(inert_decimal,"decimal-calc-status","THREE PLACES MAX")
    enter_utility("backspace")
    recovered_decimal=shot("decimal-mode-rejection-recovered")
    verify_text_pixels(recovered_decimal,"decimal-calc-value","0.512")
    verify_text_pixels(recovered_decimal,"decimal-calc-status","CHOOSE AN OPERATOR")
    enter_utility("x","7","slash","3","equal")
    truncated_decimal=shot("decimal-mode-truncated-result")
    verify_text_pixels(truncated_decimal,"decimal-calc-value","2.333")
    verify_text_pixels(truncated_decimal,"decimal-calc-status","RESULT TRUNCATED")
    click(utility_park,(310,height-274))
    decimal_list=shot("decimal-history-list")
    verify_text_pixels(decimal_list,"decimal-history-title","DECIMAL HISTORY")
    verify_text_pixels(decimal_list,"decimal-history-recover-label","RECOVER")
    verify_text_pixels(decimal_list,"calculator-history-row-0","1 TRUNC 2.333")
    click(utility_park,(100,height-236))
    decimal_record=shot("decimal-history-item")
    verify_text_pixels(decimal_record,"decimal-history-title","DECIMAL ITEM")
    verify_text_pixels(decimal_record,"decimal-history-remove-label","REMOVE")
    for field,value in (("first","7"),("operator","DIV"),("second","3"),("result","2.333"),
                        ("accuracy","TRUNCATED 3 PLACES")):
        verify_text_pixels(decimal_record,"decimal-history-"+field,value)
    enter_utility("9","x","equal")
    verify_text_pixels(shot("decimal-history-inert"),"decimal-history-result","2.333")
    click(utility_park,(100,height-120))
    exact_ratio=shot("decimal-exact-ratio")
    verify_text_pixels(exact_ratio,"settings-title","DEC EXACT RATIO")
    for field,value in (("result","2.333"),("numerator","7"),("denominator","3"),("remainder","1"),
                        ("remainder-den","3"),("accuracy","TRUNCATED 3 PLACES"),("units","REM IN .001 UNITS")):
        verify_text_pixels(exact_ratio,"decimal-ratio-"+field,value)
    enter_utility("9","x","equal")
    click(utility_park,(100,height-66))
    verify_text_pixels(shot("decimal-exact-ratio-back"),"decimal-history-title","DECIMAL ITEM")
    click(utility_park,(100,height-58))
    staged_decimal=shot("decimal-history-replay-staged")
    for field,value in (("first","7"),("operator","DIV"),("value","3"),("status","PRESS EQUAL")):
        verify_text_pixels(staged_decimal,"decimal-calc-"+field,value)
    press("ret",selected)
    verify_text_pixels(shot("decimal-history-replay-kept"),"decimal-calc-value","2.333")
    click(utility_park,(310,height-274));click(utility_park,(100,height-58))
    memory_open=shot("decimal-memory-open")
    verify_text_pixels(memory_open,"settings-title","DECIMAL MEMORY")
    verify_text_pixels(memory_open,"decimal-memory-register","EMPTY")
    verify_text_pixels(memory_open,"decimal-memory-input","2.333")
    verify_text_pixels(memory_open,"decimal-memory-next","2.333")
    press("ret",selected)
    verify_text_pixels(shot("decimal-memory-stored"),"decimal-memory-register","2.333")
    click(utility_park,(100,height-131))
    memory_added=shot("decimal-memory-added")
    verify_text_pixels(memory_added,"decimal-memory-register","4.666")
    verify_text_pixels(memory_added,"decimal-memory-next","6.999")
    click(utility_park,(100,height-96))
    verify_text_pixels(shot("decimal-memory-undone"),"decimal-memory-register","2.333")
    click(utility_park,(250,height-96))
    verify_text_pixels(shot("decimal-memory-redone"),"decimal-memory-register","4.666")
    click(utility_park,(100,height-61));click(utility_park,(100,height-90))
    enter_utility("x","9","shift-equal")
    click(utility_park,(310,height-274));click(utility_park,(100,height-58));click(utility_park,(250,height-166))
    memory_busy=shot("decimal-memory-recall-blocked")
    verify_text_pixels(memory_busy,"settings-title","DECIMAL MEMORY")
    verify_text_pixels(memory_busy,"decimal-memory-register","4.666")
    click(utility_park,(100,height-61));click(utility_park,(100,height-90))
    verify_text_pixels(shot("decimal-memory-pending-kept"),"decimal-calc-first","9")
    enter_utility("x")
    click(utility_park,(310,height-274));click(utility_park,(100,height-58));click(utility_park,(250,height-166))
    verify_text_pixels(shot("decimal-memory-recalled"),"decimal-calc-value","4.666")
    enter_utility("x","1","0","0")
    click(utility_park,(310,height-274));click(utility_park,(250,height-58))
    verify_text_pixels(shot("unit-review-menu"),"settings-title","UNIT CONVERTER")
    press("ret",selected)
    temp=shot("unit-review-celsius")
    for field,value in (("source","CELSIUS"),("input","100"),("destination","FAHRENHEIT"),
                        ("result","212"),("accuracy","EXACT CONVERSION")):
        verify_text_pixels(temp,"unit-review-"+field,value)
    click(utility_park,(250,height-58))
    c_formula=shot("unit-celsius-formula")
    verify_text_pixels(c_formula,"settings-title","UNIT FORMULA")
    for field,value in (("before","0"),("numerator","9"),("denominator","5"),("after","32"),("policy","TRUNCATE AT END")):
        verify_text_pixels(c_formula,"unit-formula-"+field,value)
    click(utility_park,(100,height-90))
    click(utility_park,(250,height-90))
    temp_reverse=shot("unit-review-fahrenheit")
    for field,value in (("source","FAHRENHEIT"),("destination","CELSIUS"),("result","37.777"),
                        ("accuracy","TRUNCATED 3 PLACES")):
        verify_text_pixels(temp_reverse,"unit-review-"+field,value)
    click(utility_park,(250,height-58))
    f_formula=shot("unit-fahrenheit-formula")
    for field,value in (("before","-32"),("numerator","5"),("denominator","9"),("after","0")):
        verify_text_pixels(f_formula,"unit-formula-"+field,value)
    click(utility_park,(100,height-90))
    click(utility_park,(100,height-90));click(utility_park,(100,height-203))
    verify_text_pixels(shot("unit-review-metres"),"unit-review-result","328.083")
    click(utility_park,(100,height-90));click(utility_park,(100,height-169))
    verify_text_pixels(shot("unit-review-kilometres"),"unit-review-result","62.137")
    click(utility_park,(100,height-90));click(utility_park,(100,height-135))
    verify_text_pixels(shot("unit-review-kilograms"),"unit-review-result","220.462")
    click(utility_park,(100,height-90));click(utility_park,(100,height-90));click(utility_park,(100,height-90))
    verify_text_pixels(shot("unit-review-input-kept"),"decimal-calc-value","100")
    click(utility_park,(310,height-274));click(utility_park,(250,height-58));click(utility_park,(250,height-90))
    verify_text_pixels(shot("unit-review-more-menu"),"settings-title","MORE UNITS")
    for name,offset,expected in (("centimetres",236,"39.37"),("litres",203,"26.417"),
                                 ("speed",169,"62.137"),("area",135,"1076.391")):
        click(utility_park,(100,height-offset))
        verify_text_pixels(shot("unit-review-"+name),"unit-review-result",expected)
        if name=="litres":
            click(utility_park,(250,height-58))
            gallon_formula=shot("unit-gallon-formula")
            verify_text_pixels(gallon_formula,"unit-formula-numerator","125000000")
            verify_text_pixels(gallon_formula,"unit-formula-denominator","473176473")
            click(utility_park,(100,height-90))
            click(utility_park,(250,height-90))
            verify_text_pixels(shot("unit-review-us-gallons"),"unit-review-result","378.541")
        click(utility_park,(100,height-90))
    click(utility_park,(250,height-90))
    verify_text_pixels(shot("unit-review-extra-menu"),"settings-title","ADDITIONAL UNITS")
    for name,offset,forward,reverse in (("grams",236,"3.527","2834.952"),
                                       ("millilitres",203,"3.381","2957.352"),
                                       ("pressure",169,"1","10000"),("energy",135,"360","27.777")):
        click(utility_park,(100,height-offset))
        verify_text_pixels(shot("unit-extra-"+name),"unit-review-result",forward)
        if name=="energy":
            click(utility_park,(250,height-58))
            formula=shot("unit-extra-energy-formula")
            verify_text_pixels(formula,"unit-formula-numerator","18")
            verify_text_pixels(formula,"unit-formula-denominator","5")
            click(utility_park,(100,height-90))
        click(utility_park,(250,height-90))
        verify_text_pixels(shot("unit-extra-"+name+"-reverse"),"unit-review-result",reverse)
        click(utility_park,(100,height-90))
    # Returning across all three pages preserves the exact decimal input.
    click(utility_park,(100,height-90))
    click(utility_park,(100,height-90));click(utility_park,(100,height-90));click(utility_park,(100,height-90))
    verify_text_pixels(shot("unit-review-more-input-kept"),"decimal-calc-value","100")
    click(utility_park,(310,height-274));click(utility_park,(250,height-58));press("ret",selected)
    click(utility_park,(100,height-58))
    loaded_unit=shot("unit-review-use-result")
    verify_text_pixels(loaded_unit,"decimal-calc-value","212")
    verify_text_pixels(loaded_unit,"decimal-calc-status","CONVERTED EXACT")
    enter_utility("x","9","shift-equal","1")
    click(utility_park,(310,height-274));click(utility_park,(250,height-58));click(utility_park,(100,height-203))
    click(utility_park,(100,height-58))
    verify_text_pixels(shot("unit-review-busy-use-blocked"),"settings-title","UNIT REVIEW")
    click(utility_park,(100,height-90));click(utility_park,(100,height-90));click(utility_park,(100,height-90))
    busy_unit=shot("unit-review-busy-input-kept")
    verify_text_pixels(busy_unit,"decimal-calc-first","9")
    verify_text_pixels(busy_unit,"decimal-calc-value","1")
    # Native percentage tools re-use the existing memory register, not a
    # separate calculator. Keep the pending decimal expression until clear.
    click(utility_park,(310,height-274));click(utility_park,(190,height-58))
    verify_text_pixels(shot("percent-menu"),"settings-title","PERCENT TOOLS")
    press("ret",selected)
    busy_percent=shot("percent-busy-review")
    verify_text_pixels(busy_percent,"settings-title","PERCENT OF")
    verify_text_pixels(busy_percent,"percent-review-formula","PENDING EXPRESSION KEPT")
    click(utility_park,(250,height-90))
    verify_text_pixels(shot("percent-busy-use-blocked"),"settings-title","PERCENT OF")
    click(utility_park,(100,height-90));click(utility_park,(100,height-66));click(utility_park,(100,height-90))
    verify_text_pixels(shot("percent-busy-input-kept"),"decimal-calc-first","9")
    enter_utility("x","2","0","0")
    click(utility_park,(310,height-274));click(utility_park,(100,height-58));press("ret",selected)
    click(utility_park,(100,height-61));click(utility_park,(100,height-90))
    enter_utility("x","1","5")
    click(utility_park,(310,height-274));click(utility_park,(190,height-58))
    click(utility_park,(250,height-66))
    all_percent=shot("percent-compare-all")
    verify_text_pixels(all_percent,"settings-title","PERCENT SUMMARY")
    verify_text_pixels(all_percent,"percent-summary-base","200")
    verify_text_pixels(all_percent,"percent-summary-input","15")
    for slot,value in enumerate(("30","7.5","-92.5","230","170")):
        verify_text_pixels(all_percent,f"percent-summary-value-{slot}",value)
        verify_text_pixels(all_percent,f"percent-summary-accuracy-{slot}","EXACT")
    enter_utility("9","x","equal") # No typing or result transfer from Compare All.
    verify_text_pixels(shot("percent-summary-input-kept"),"percent-summary-input","15")
    press("ret",selected)
    click(utility_park,(100,height-236))
    percent_of=shot("percent-of-base")
    for field,value in (("base","200"),("input","15"),("result","30"),("accuracy","EXACT RESULT"),
                        ("formula","BASE X RATE / 100")):
        verify_text_pixels(percent_of,"percent-review-"+field,value)
    press("ret",selected) # Back is focused, not Use Result.
    click(utility_park,(100,height-100))
    discount=shot("percent-discount")
    verify_text_pixels(discount,"settings-title","PERCENT SUBTRACT")
    verify_text_pixels(discount,"percent-review-result","170")
    click(utility_park,(250,height-90))
    applied_percent=shot("percent-explicit-use")
    verify_text_pixels(applied_percent,"decimal-calc-value","170")
    verify_text_pixels(applied_percent,"decimal-calc-status","PERCENT EXACT")
    click(utility_park,(310,height-274));click(utility_park,(300,height-274))
    recover_percent=shot("percent-value-recovery")
    verify_text_pixels(recover_percent,"settings-title","VALUE RECOVERY")
    for field,value in (("current","170"),("next-label","UNDO TO"),("next","15"),("note","MEMORY AND HISTORY KEPT")):
        verify_text_pixels(recover_percent,"transform-recovery-"+field,value)
    enter_utility("9","x","equal")
    click(utility_park,(250,height-90))
    undone_percent=shot("percent-value-undo")
    for field,value in (("current","15"),("next-label","REDO TO"),("next","170")):
        verify_text_pixels(undone_percent,"transform-recovery-"+field,value)
    click(utility_park,(250,height-90))
    redone_percent=shot("percent-value-redo")
    verify_text_pixels(redone_percent,"transform-recovery-current","170")
    verify_text_pixels(redone_percent,"transform-recovery-next-label","UNDO TO")
    click(utility_park,(100,height-90));click(utility_park,(100,height-90))
    verify_text_pixels(shot("percent-value-redone-kept"),"decimal-calc-value","170")
    # Restore the independent decimal expression expected by the later mode test.
    enter_utility("x","9","shift-equal","1")
    click(utility_park,(310,height-274));click(utility_park,(100,height-203));click(utility_park,(300,height-274))
    remove_decimal=shot("decimal-history-remove-preview")
    verify_text_pixels(remove_decimal,"settings-title","REMOVE DEC ITEM")
    verify_text_pixels(remove_decimal,"decimal-history-result","2.333")
    verify_text_pixels(remove_decimal,"decimal-history-accuracy","TRUNCATED 3 PLACES")
    press("ret",selected)
    verify_text_pixels(shot("decimal-history-remove-cancel"),"decimal-history-title","DECIMAL ITEM")
    click(utility_park,(300,height-274));click(utility_park,(250,height-90))
    verify_text_pixels(shot("decimal-history-removed"),"calculator-history-row-1","2 RESULT 0.3")
    click(utility_park,(300,height-274));click(utility_park,(100,height-56))
    restore_decimal=shot("decimal-history-restore-preview")
    verify_text_pixels(restore_decimal,"settings-title","REMOVED DEC ITEM")
    verify_text_pixels(restore_decimal,"decimal-history-result","2.333")
    verify_text_pixels(restore_decimal,"decimal-history-accuracy","TRUNCATED 3 PLACES")
    click(utility_park,(250,height-90))
    verify_text_pixels(shot("decimal-history-restored"),"calculator-history-row-1","2 TRUNC 2.333")
    click(utility_park,(100,height-90))
    retained_decimal=shot("decimal-history-remove-pending-kept")
    verify_text_pixels(retained_decimal,"decimal-calc-first","9")
    verify_text_pixels(retained_decimal,"decimal-calc-value","1")
    click(utility_park,(310,height-274));click(utility_park,(190,height-90))
    decimal_summary=shot("decimal-summary-recorded")
    verify_text_pixels(decimal_summary,"settings-title","DECIMAL SUMMARY")
    for field,value in (("count","3"),("min","0.3"),("max","2.333"),("total","4.966"),("truncated","2"),("policy","RECORDED VALUES ONLY")):
        verify_text_pixels(decimal_summary,"decimal-summary-"+field,value)
    click(utility_park,(250,height-90))
    decimal_stats=shot("decimal-summary-exact-stats")
    verify_text_pixels(decimal_stats,"settings-title","DEC EXACT STATS")
    for slot,value in enumerate(("1.655","1","3","2.333","0","1")):
        verify_text_pixels(decimal_stats,f"decimal-stats-{slot}",value)
    verify_text_pixels(decimal_stats,"decimal-stats-policy","REM IN .001 UNITS")
    enter_utility("9","x","equal")
    click(utility_park,(100,height-66));click(utility_park,(100,height-90));click(utility_park,(100,height-90))
    preserved_summary=shot("decimal-summary-entry-kept")
    verify_text_pixels(preserved_summary,"decimal-calc-first","9")
    verify_text_pixels(preserved_summary,"decimal-calc-value","1")
    click(utility_park,(310,height-274));click(utility_park,(100,height-236));click(utility_park,(250,height-58))
    record_memory=shot("decimal-record-memory-review")
    verify_text_pixels(record_memory,"settings-title","DEC RECORD MEMORY")
    for field,value in (("register","200"),("record","2.333"),("accuracy","TRUNCATED RECORD"),("note","CURRENT ENTRY KEPT")):
        verify_text_pixels(record_memory,"decimal-record-memory-"+field,value)
    press("tab","desktop Apps keyboard focus advanced")
    verify_text_pixels(shot("decimal-record-memory-preview"),"decimal-record-memory-next","2.333")
    press("ret",selected)
    verify_text_pixels(shot("decimal-record-memory-store"),"decimal-record-memory-register","2.333")
    click(utility_park,(100,height-56))
    verify_text_pixels(shot("decimal-record-memory-add"),"decimal-record-memory-register","4.666")
    click(utility_park,(250,height-56))
    verify_text_pixels(shot("decimal-record-memory-subtract"),"decimal-record-memory-register","2.333")
    press("tab","desktop Apps keyboard focus advanced")
    memory_undo_preview=shot("decimal-record-memory-undo-preview")
    verify_text_pixels(memory_undo_preview,"decimal-record-memory-next-label","UNDO TO")
    verify_text_pixels(memory_undo_preview,"decimal-record-memory-next","4.666")
    press("ret",selected)
    verify_text_pixels(shot("decimal-record-memory-direct-undo"),"decimal-record-memory-register","4.666")
    click(utility_park,(250,height-120))
    verify_text_pixels(shot("decimal-record-memory-direct-redo"),"decimal-record-memory-register","2.333")
    click(utility_park,(100,height-90));click(utility_park,(100,height-90));click(utility_park,(100,height-58))
    click(utility_park,(100,height-96))
    verify_text_pixels(shot("decimal-record-memory-undo"),"decimal-memory-register","4.666")
    click(utility_park,(100,height-61));click(utility_park,(100,height-90))
    kept_record_memory=shot("decimal-record-memory-entry-kept")
    verify_text_pixels(kept_record_memory,"decimal-calc-first","9")
    verify_text_pixels(kept_record_memory,"decimal-calc-value","1")
    click(utility_park,(310,height-62)) # Return to the original integer entry.
    integer_again=shot("decimal-mode-integer-return")
    for field,value in (("title","CALCULATOR"),("first","9"),("operator","ADD"),
                        ("value","0"),("status","ENTER SECOND NUMBER")):
        verify_text_pixels(integer_again,"calculator-"+field,value)
    enter_utility("d")
    keyboard_decimal=shot("decimal-keyboard-mode")
    verify_text_pixels(keyboard_decimal,"decimal-calc-title","DECIMAL CALC")
    verify_text_pixels(keyboard_decimal,"decimal-calc-first","9")
    enter_utility("h","m")
    verify_text_pixels(shot("decimal-keyboard-memory"),"settings-title","DECIMAL MEMORY")
    click(utility_park,(100,height-61));click(utility_park,(100,height-90))
    enter_utility("i")
    verify_text_pixels(shot("decimal-keyboard-integer"),"calculator-first","9")
    click(utility_park, (310, height - 62))  # Back to Settings.
    verify_text_pixels(shot("calculator-back"), "settings-title", "SETTINGS")
    click(utility_park, (60, height - 24))
    if any(marker.encode() in session.output[before_calc:] for marker in (ACK, NAMED_COMMIT, COMMITTED, READBACK, SHUTDOWN)):
        raise AssertionError("Native calculator leaked input or issued an app/storage action")

    search()
    click(utility_park, (260, height - 240))
    for key in "radix":
        press(key, query_ack)
    route = shot("converter-route")
    verify_text_pixels(route, "search-files", "CONVERTER", (0, -85))
    verify_utility_icon(route, "converter")
    before_convert = len(session.output)
    press("ret", selected)
    opened_converter = shot("converter-open")
    verify_text_pixels(opened_converter, "converter-title", "CONVERTER")
    verify_text_pixels(opened_converter, "converter-input-name", "DEC INPUT")
    verify_text_pixels(opened_converter, "converter-output-name", "HEX")
    for x, bottom in ((150, 124), (150, 155), (150, 155)):
        click(utility_park, (x, height - bottom))
    converted = shot("converter-decimal")
    verify_text_pixels(converted, "converter-input", "255")
    verify_text_pixels(converted, "converter-output", "FF")
    click(utility_park,(150,height-93))  # OCT in the decimal keypad's unused hex digit.
    octal=shot("converter-octal")
    verify_text_pixels(octal,"converter-input-name","OCT INPUT")
    verify_text_pixels(octal,"converter-input","377")
    verify_text_pixels(octal,"converter-output-name","DEC")
    verify_text_pixels(octal,"converter-output","255")
    enter_utility("8","9","f")
    verify_text_pixels(shot("converter-octal-invalid-digits"),"converter-input","377")
    enter_utility("7")
    verify_text_pixels(shot("converter-octal-append"),"converter-output","2047")
    enter_utility("backspace")
    verify_text_pixels(shot("converter-octal-delete"),"converter-input","377")
    click(utility_park, (150, height - 62))  # Retain the same numeric value in Hex mode.
    converted_hex = shot("converter-hex")
    verify_text_pixels(converted_hex, "converter-input-name", "HEX INPUT")
    verify_text_pixels(converted_hex, "converter-input", "FF")
    verify_text_pixels(converted_hex, "converter-output", "255")
    verify_text_pixels(converted_hex, "converter-hex-bases", "BASES")
    click(utility_park,(310,height-213))
    verify_converter_radix_review(shot("converter-hex-all-radices"),255)
    enter_utility("1","x","n")
    verify_converter_radix_review(shot("converter-hex-all-radices-inert"),255)
    press("ret",selected)
    returned_hex=shot("converter-hex-review-return")
    verify_text_pixels(returned_hex,"converter-input-name","HEX INPUT")
    verify_text_pixels(returned_hex,"converter-input","FF")
    verify_text_pixels(returned_hex,"converter-output","255")
    click(utility_park, (310, height - 93))
    verify_text_pixels(shot("converter-hex-append"), "converter-output", "4095")
    click(utility_park, (230, height - 62))
    duration = shot("converter-duration")
    verify_text_pixels(duration, "converter-input-name", "SECONDS")
    verify_text_pixels(duration, "converter-input", "4095")
    verify_text_pixels(duration, "converter-output", "1H 8M 15S")
    click(utility_park,(310,height-124))  # Build a duration without replacing seconds.
    click(utility_park,(310,height-124))  # Select minutes.
    enter_utility("x","2","0")
    verify_text_pixels(shot("converter-duration-build-preview"),"converter-compose-total","4815")
    click(utility_park,(100,height-62))   # Cancel keeps original seconds.
    verify_text_pixels(shot("converter-duration-build-canceled"),"converter-input","4095")
    click(utility_park,(310,height-124))
    click(utility_park,(310,height-124))
    enter_utility("x","2","0")
    click(utility_park,(270,height-62))   # Explicit Apply.
    built=shot("converter-duration-build-applied")
    verify_text_pixels(built,"converter-input","4815")
    verify_text_pixels(built,"converter-output","1H 20M 15S")
    verify_text_pixels(built,"converter-status","UNDO TO 4095")
    for _ in range(3):
        press("tab", "desktop Apps keyboard focus advanced")
    press("ret", selected)
    restored=shot("converter-duration-build-undo-keyboard")
    verify_text_pixels(restored,"converter-input","4095")
    verify_text_pixels(restored,"converter-output","1H 8M 15S")
    verify_text_pixels(restored,"converter-status","REDO TO 4815")
    click(utility_park,(230,height-93)) # Explicit Redo on the same control.
    redone=shot("converter-duration-build-redone")
    verify_text_pixels(redone,"converter-input","4815")
    verify_text_pixels(redone,"converter-output","1H 20M 15S")
    verify_text_pixels(redone,"converter-status","UNDO TO 4095")
    click(utility_park,(230,height-93))
    verify_text_pixels(shot("converter-duration-build-undo-again"),"converter-input","4095")
    click(utility_park, (310, height - 274))  # CLR keeps the selected mode.
    for x, bottom in ((230, 124), (230, 155), (230, 155)):
        click(utility_park, (x, height - bottom))
    # Focus advances over disabled hex B to the enabled digit 1.
    press("tab", "desktop Apps keyboard focus advanced")
    press("ret", selected)
    seconds = shot("converter-seconds")
    verify_text_pixels(seconds, "converter-input", "3661")
    verify_text_pixels(seconds, "converter-output", "1H 1M 1S")
    click(utility_park,(310,height-186));click(utility_park,(227,height-62));click(utility_park,(88,height-62))
    click(utility_park,(310,height-124));enter_utility("1")
    click(utility_park,(310,height-93));enter_utility("5")
    click(utility_park,(270,height-62))
    add_success=shot("converter-duration-math-add-success")
    verify_text_pixels(add_success,"converter-math-heading","REVIEW ADD")
    for i,value in enumerate(("3661","65","3726")):
        verify_text_pixels(add_success,"converter-math-value",value,(0,23*i))
    verify_text_pixels(add_success,"converter-math-status","READY TO APPLY")
    verify_text_pixels(add_success,"converter-math-policy","NO CLOCK READ")
    click(utility_park,(100,height-62))
    add_applied=shot("converter-duration-math-add-applied")
    verify_text_pixels(add_applied,"converter-input","3726")
    verify_text_pixels(add_applied,"converter-output","1H 2M 6S")
    verify_text_pixels(add_applied,"converter-status","UNDO TO 3661")
    click(utility_park,(230,height-93))
    verify_text_pixels(shot("converter-duration-math-add-restored"),"converter-input","3661")
    click(utility_park, (310, height - 274))
    click(utility_park, (150, height - 62))
    for _ in range(8):
        click(utility_park, (310, height - 93))
    max_value = shot("converter-max")
    verify_text_pixels(max_value, "converter-input", "FFFFFFFF")
    verify_text_pixels(max_value, "converter-output", "4294967295")
    click(utility_park, (310, height - 93))
    overflow = shot("converter-overflow")
    verify_text_pixels(overflow, "converter-output", "NONE")
    verify_text_pixels(overflow, "converter-status", "OUT OF RANGE DEL OR CLR")
    click(utility_park, (230, height - 274))  # DEL explicitly discards the rejected digit.
    recovered = shot("converter-recovered")
    verify_text_pixels(recovered, "converter-output", "4294967295")
    enter_utility("t")
    click(utility_park, (310, height - 186))
    verify_converter_duration_review(shot("converter-duration-review"), 4294967295)
    enter_utility("1", "x", "n")
    verify_converter_duration_review(shot("converter-duration-inert"), 4294967295)
    click(utility_park,(227,height-62));click(utility_park,(88,height-62))
    click(utility_park,(310,height-93));enter_utility("1")
    click(utility_park,(270,height-62))
    add=shot("converter-duration-math-overflow")
    verify_text_pixels(add,"converter-math-heading","REVIEW ADD")
    for i,value in enumerate(("4294967295","1","NONE")):
        verify_text_pixels(add,"converter-math-value",value,(0,23*i))
    verify_text_pixels(add,"converter-math-status","TOTAL OUT OF RANGE")
    verify_text_pixels(add,"converter-math-policy","NO CLOCK READ")
    press("ret",selected)
    verify_text_pixels(shot("converter-duration-math-edit-back"),"converter-math-operand-total","1")
    click(utility_park,(230,height-93));click(utility_park,(270,height-62))
    sub=shot("converter-duration-math-subtract")
    verify_text_pixels(sub,"converter-math-heading","REVIEW SUB")
    for i,value in enumerate(("4294967295","1","4294967294")):
        verify_text_pixels(sub,"converter-math-value",value,(0,23*i))
    verify_text_pixels(sub,"converter-math-status","READY TO APPLY")
    verify_text_pixels(sub,"converter-math-policy","NO CLOCK READ")
    click(utility_park,(100,height-62))
    applied=shot("converter-duration-math-applied")
    verify_text_pixels(applied,"converter-input","4294967294")
    verify_text_pixels(applied,"converter-status","UNDO TO 4294967295")
    click(utility_park,(230,height-93))
    verify_text_pixels(shot("converter-duration-math-undone"),"converter-input","4294967295")
    click(utility_park,(230,height-93))
    verify_text_pixels(shot("converter-duration-math-redone"),"converter-input","4294967294")
    click(utility_park,(230,height-93))
    verify_text_pixels(shot("converter-duration-math-restored"),"converter-input","4294967295")
    click(utility_park,(310,height-186))
    click(utility_park, (310, height - 62))
    duration_return = shot("converter-duration-return")
    verify_text_pixels(duration_return, "converter-input", "4294967295")
    verify_text_pixels(duration_return, "converter-output", "1193046H 28M 15S")
    enter_utility("x","0")
    click(utility_park,(310,height-186));click(utility_park,(227,height-62));click(utility_park,(207,height-62))
    click(utility_park,(310,height-93));enter_utility("1")
    click(utility_park,(270,height-62))
    below=shot("converter-duration-math-below-zero")
    verify_text_pixels(below,"converter-math-heading","REVIEW SUB")
    for i,value in enumerate(("0","1","NONE")):
        verify_text_pixels(below,"converter-math-value",value,(0,23*i))
    verify_text_pixels(below,"converter-math-status","NEGATIVE RESULT")
    verify_text_pixels(below,"converter-math-policy","NO CLOCK READ")
    press("ret",selected)
    click(utility_park,(100,height-62))
    verify_text_pixels(shot("converter-duration-math-negative-cancel"),"converter-duration-total","0")
    click(utility_park,(310,height-62))
    verify_text_pixels(shot("converter-duration-math-zero-restored"),"converter-input","0")
    enter_utility("x", "h", "shift-a", "f")
    typed_hex = shot("converter-typed-hex")
    verify_text_pixels(typed_hex, "converter-input", "AF")
    verify_text_pixels(typed_hex, "converter-output", "175")
    enter_utility("n")
    verify_text_pixels(shot("converter-typed-decimal"), "converter-input", "175")
    enter_utility("t")
    verify_text_pixels(shot("converter-typed-time"), "converter-output", "0H 2M 55S")
    enter_utility("backspace")
    verify_text_pixels(shot("converter-typed-delete"), "converter-input", "17")
    enter_utility("x")
    verify_text_pixels(shot("converter-typed-clear"), "converter-input", "0")
    click(utility_park, (172, height - 274))
    enter_utility("1", "0", "1", "1")
    binary = shot("converter-binary")
    verify_text_pixels(binary, "converter-binary-hi", "0000000000000000")
    verify_text_pixels(binary, "converter-binary-lo", "0000000000001011")
    verify_text_pixels(binary, "converter-binary-dec", "11")
    enter_utility("2", "f")
    verify_text_pixels(shot("converter-binary-reject"), "converter-binary-dec", "11")
    enter_utility("n")
    verify_text_pixels(shot("converter-binary-decimal"), "converter-input", "11")
    enter_utility("i")
    verify_text_pixels(shot("converter-binary-restored"), "converter-binary-lo", "0000000000001011")
    # Inspect the original unsigned value as a signed 32-bit word, without
    # dispatching any app command or changing the converter's input/mode.
    enter_utility("n", "x", *"2147483649", "i")
    click(utility_park, (310, height - 186))
    verify_converter_bit_review(shot("converter-bit-review"), 2147483649)
    enter_utility("1", "x", "n")
    verify_converter_bit_review(shot("converter-bit-review-inert"), 2147483649)
    click(utility_park, (227, height - 62))
    byte_order=shot("converter-byte-order")
    for offset,label in ((254,"BYTE ORDER VIEW"),(230,"BIG ENDIAN"),(202,"80 00 00 01"),
                         (174,"LITTLE ENDIAN"),(146,"01 00 00 80"),(118,"NO MEMORY READ")):
        verify_text_pixels(byte_order, "converter-byte-order", label, (0,254-offset))
    enter_utility("1","x","n")
    verify_text_pixels(shot("converter-byte-order-inert"),"converter-byte-order","80 00 00 01",(0,52))
    click(utility_park,(227,height-62))
    words=shot("converter-word-halves")
    for offset,label in ((254,"16 BIT WORD HALVES"),(230,"HIGH WORD"),(158,"LOW WORD")):
        verify_text_pixels(words,"converter-byte-order",label,(0,254-offset))
    for offset,label in ((206,"32768"),(182,"8000"),(134,"1"),(110,"1")):
        verify_text_pixels(words,"converter-word-half-value",label,(0,206-offset))
    click(utility_park,(145,height-62))
    signed_words=shot("converter-word-signed")
    verify_text_pixels(signed_words,"converter-byte-order","SIGNED WORD HALVES")
    for offset,label in ((206,"-32768"),(182,"8000"),(134,"1"),(110,"1")):
        verify_text_pixels(signed_words,"converter-word-half-value",label,(0,206-offset))
    enter_utility("9","x")
    click(utility_park,(310,height-62))
    verify_text_pixels(shot("converter-word-back"),"converter-byte-order","80 00 00 01",(0,52))
    click(utility_park,(318,height-274))
    swapped=shot("converter-swap-preview")
    verify_text_pixels(swapped,"converter-byte-order","SWAP PREVIEW ONLY")
    for offset,label in ((206,"16777344"),(182,"1000080"),(134,"98304"),(110,"18000")):
        verify_text_pixels(swapped,"converter-word-half-value",label,(0,206-offset))
    enter_utility("9","x")
    click(utility_park,(310,height-62))
    verify_text_pixels(shot("converter-swap-back"),"converter-byte-order","80 00 00 01",(0,52))
    # Bit position inspector stays in the typed word; no memory is accessed.
    click(utility_park,(145,height-62))
    bit_zero=shot("converter-bit-position-zero")
    for offset,label in ((254,"BIT POSITION"),(231,"0"),(202,"BIT VALUE"),(179,"1"),(150,"MASK HEX"),(127,"1")):
        verify_text_pixels(bit_zero,"converter-bit-position",label,(0,254-offset))
    press("tab","desktop Apps keyboard focus advanced")
    press("ret",selected)
    bit_one=shot("converter-bit-position-one")
    for offset,label in ((231,"1"),(179,"0"),(127,"2")):
        verify_text_pixels(bit_one,"converter-bit-position",label,(0,254-offset))
    enter_utility("x","9")
    verify_text_pixels(shot("converter-bit-position-inert"),"converter-bit-position","1",(0,23))
    click(utility_park,(270,height-94))
    high=shot("converter-bit-position-high")
    for offset,label in ((231,"31"),(179,"1"),(127,"80000000")):
        verify_text_pixels(high,"converter-bit-position",label,(0,254-offset))
    click(utility_park,(310,height-274))
    operations=shot("converter-bit-operations-high")
    for offset,label in ((254,"SET BIT HEX"),(231,"80000001"),(202,"CLEAR BIT HEX"),(179,"1"),(150,"FLIP BIT HEX"),(127,"1")):
        verify_text_pixels(operations,"converter-bit-position",label,(0,254-offset))
    enter_utility("x","9")
    verify_text_pixels(shot("converter-bit-operations-inert"),"converter-bit-position","80000001",(0,23))
    # Ordinary unsigned conversion owns only its local value. Set/Clear/
    # Flip are separate explicit edit reviews with a single recovery point.
    click(utility_park,(100,height-62))
    edit=shot("converter-bit-edit")
    verify_text_pixels(edit,"converter-bit-edit","EDIT LOCAL BIT")
    verify_text_pixels(edit,"converter-bit-edit","BIT POSITION 31",(0,23))
    verify_text_pixels(edit,"converter-bit-edit","80000001",(0,69))
    click(utility_park,(190,height-144))
    pending=shot("converter-bit-edit-preview")
    for offset,label in ((254,"REVIEW BIT EDIT"),(231,"CLEAR BIT"),(208,"BIT 31 CURRENT HEX"),
                         (185,"80000001"),(162,"PROPOSED HEX"),(139,"1")):
        verify_text_pixels(pending,"converter-bit-edit",label,(0,254-offset))
    enter_utility("9","x")
    verify_text_pixels(shot("converter-bit-edit-inert"),"converter-bit-edit","80000001",(0,69))
    press("ret",selected) # Cancel is initially focused.
    verify_text_pixels(shot("converter-bit-edit-cancel"),"converter-bit-edit","80000001",(0,69))
    click(utility_park,(190,height-144));click(utility_park,(100,height-62))
    verify_text_pixels(shot("converter-bit-edit-applied"),"converter-bit-edit","1",(0,69))
    click(utility_park,(100,height-104))
    undo=shot("converter-bit-edit-undo")
    verify_text_pixels(undo,"converter-bit-edit","UNDO BIT EDIT",(0,23))
    verify_text_pixels(undo,"converter-bit-edit","80000001",(0,115))
    click(utility_park,(100,height-62))
    verify_text_pixels(shot("converter-bit-edit-undone"),"converter-bit-edit","80000001",(0,69))
    click(utility_park,(100,height-104))
    redo=shot("converter-bit-edit-redo")
    verify_text_pixels(redo,"converter-bit-edit","REDO BIT EDIT",(0,23))
    verify_text_pixels(redo,"converter-bit-edit","1",(0,115))
    click(utility_park,(100,height-62))
    verify_text_pixels(shot("converter-bit-edit-redone"),"converter-bit-edit","1",(0,69))
    click(utility_park,(100,height-104));click(utility_park,(100,height-62))
    verify_text_pixels(shot("converter-bit-edit-restored"),"converter-bit-edit","80000001",(0,69))
    click(utility_park,(310,height-62)) # Back to read-only Ops
    click(utility_park,(227,height-62)) # Inclusive field extraction.
    one_bit=shot("converter-bit-range-one")
    verify_text_pixels(one_bit,"converter-bit-range-title","BIT RANGE REVIEW")
    verify_text_pixels(one_bit,"converter-bit-range-title","LOW 31 HIGH 31 WIDTH 01",(0,23))
    for delta,value in ((0,"80000000"),(23,"1"),(46,"-1")):
        verify_text_pixels(one_bit,"converter-bit-range-value",value,(0,delta))
    click(utility_park,(100,height-124));click(utility_park,(100,height-96))
    full_word=shot("converter-bit-range-full")
    verify_text_pixels(full_word,"converter-bit-range-title","LOW 00 HIGH 31 WIDTH 32",(0,23))
    for delta,value in ((0,"FFFFFFFF"),(23,"2147483649"),(46,"-2147483647")):
        verify_text_pixels(full_word,"converter-bit-range-value",value,(0,delta))
    click(utility_park,(270,height-124));click(utility_park,(100,height-62))
    partial=shot("converter-bit-range-partial")
    verify_text_pixels(partial,"converter-bit-range-title","LOW 00 HIGH 30 WIDTH 31",(0,23))
    for delta,value in ((0,"7FFFFFFF"),(23,"1"),(46,"1")):
        verify_text_pixels(partial,"converter-bit-range-value",value,(0,delta))
    enter_utility("x","9")
    verify_text_pixels(shot("converter-bit-range-inert"),"converter-bit-range-value","7FFFFFFF")
    click(utility_park,(298,height-96))
    extract=shot("converter-field-extract-review")
    verify_text_pixels(extract,"converter-bit-edit","REVIEW EXTRACT")
    verify_text_pixels(extract,"converter-bit-edit","80000001",(0,46))
    verify_text_pixels(extract,"converter-bit-edit","1",(0,92))
    press("ret", selected) # Cancel is focused before Apply.
    cancelled=shot("converter-field-extract-key-cancel")
    verify_text_pixels(cancelled,"converter-bit-range-title","LOW 00 HIGH 30 WIDTH 31",(0,23))
    verify_text_pixels(cancelled,"converter-bit-range-value","7FFFFFFF")
    click(utility_park,(298,height-96))
    click(utility_park,(100,height-62))
    verify_text_pixels(shot("converter-field-extract-applied"),"converter-bit-edit","1",(0,69))
    click(utility_park,(100,height-104))
    undo=shot("converter-field-extract-undo")
    verify_text_pixels(undo,"converter-bit-edit","UNDO EXTRACT",(0,23))
    verify_text_pixels(undo,"converter-bit-edit","80000001",(0,115))
    click(utility_park,(100,height-62))
    verify_text_pixels(shot("converter-field-extract-undone"),"converter-bit-edit","80000001",(0,69))
    click(utility_park,(100,height-104))
    redo=shot("converter-field-extract-redo")
    verify_text_pixels(redo,"converter-bit-edit","REDO EXTRACT",(0,23))
    verify_text_pixels(redo,"converter-bit-edit","1",(0,115))
    click(utility_park,(100,height-62))
    verify_text_pixels(shot("converter-field-extract-redone"),"converter-bit-edit","1",(0,69))
    click(utility_park,(100,height-104));click(utility_park,(100,height-62))
    click(utility_park,(310,height-62))
    verify_text_pixels(shot("converter-bit-range-return"),"converter-bit-edit","80000001",(0,23))
    click(utility_park,(310,height-62))
    verify_text_pixels(shot("converter-bit-operations-back"),"converter-bit-position","31",(0,23))
    click(utility_park,(100,height-94))
    low=shot("converter-bit-position-low")
    for offset,label in ((231,"0"),(179,"1"),(127,"1")):
        verify_text_pixels(low,"converter-bit-position",label,(0,254-offset))
    click(utility_park,(310,height-62))
    verify_text_pixels(shot("converter-bit-position-back"),"converter-byte-order","80 00 00 01",(0,52))
    click(utility_park,(310,height-62))
    verify_converter_bit_review(shot("converter-byte-order-back"),2147483649)
    click(utility_park, (310, height - 62))
    review_return = shot("converter-bit-review-return")
    verify_text_pixels(review_return, "converter-binary-hi", "1000000000000000")
    verify_text_pixels(review_return, "converter-binary-lo", "0000000000000001")
    verify_text_pixels(review_return, "converter-binary-dec", "2147483649")
    enter_utility("n","x","2","5","5")
    click(utility_park,(310,height-186))
    verify_converter_radix_review(shot("converter-radix-255"),255)
    enter_utility("1","x","h","t")
    verify_converter_radix_review(shot("converter-radix-inert"),255)
    press("ret",selected)  # Dedicated Back with return to the Bases focus.
    verify_text_pixels(shot("converter-radix-return"),"converter-input","255")
    enter_utility("x",*"4294967295")
    click(utility_park,(310,height-186))
    max_review=shot("converter-radix-max")
    verify_converter_radix_review(max_review,4294967295)
    verify_text_pixels(max_review,"converter-transfer-status","VALUE TOO LARGE")
    click(utility_park,(310,height-62))
    enter_utility("1")
    click(utility_park,(310,height-186))  # Overflow must not open read-only view.
    blocked=shot("converter-radix-blocked")
    verify_text_pixels(blocked,"converter-output","NONE")
    verify_text_pixels(blocked,"converter-status","OUT OF RANGE DEL OR CLR")
    enter_utility("backspace")
    verify_text_pixels(shot("converter-radix-recovered"),"converter-output","FFFFFFFF")
    enter_utility("x","4","2")
    click(utility_park,(310,height-186))
    verify_text_pixels(shot("converter-to-calculator-ready"),"converter-transfer-status","TRANSFER READY")
    press("tab","desktop Apps keyboard focus advanced")
    press("ret",selected)
    transferred=shot("converter-to-calculator-result")
    verify_text_pixels(transferred,"calculator-title","CALCULATOR")
    verify_text_pixels(transferred,"calculator-value","42")
    verify_text_pixels(transferred,"calculator-status","CONVERSION LOADED")
    click(utility_park, (310, height - 62))
    verify_text_pixels(shot("converter-back"), "settings-title", "SETTINGS")
    click(utility_park, (60, height - 24))
    if any(marker.encode() in session.output[before_convert:] for marker in (ACK, NAMED_COMMIT, COMMITTED, READBACK, SHUTDOWN)):
        raise AssertionError("Native converter leaked input or issued an app/storage action")

    # The same Data Size implementation is searchable; review remains inert.
    before_capacity_route = len(session.output)
    search()
    click(utility_park, (260, height - 240))
    for key in "capacity":
        press(key, query_ack)
    route = shot("capacity-search")
    verify_text_pixels(route, "search-files", "DATA SIZE", (0, -85))
    verify_utility_icon(route, "data-size")
    click(utility_park, (285, height - 57))
    press("ret", selected)
    capacity_review = shot("capacity-review")
    verify_text_pixels(capacity_review, "settings-title", "COMMAND REVIEW", (0, -35))
    verify_text_pixels(capacity_review, "palette-review-effect", "BYTE CONVERSION ONLY")
    verify_text_pixels(capacity_review, "desktop-active-app", "FILES ACTIVE")
    click(utility_park, (100, height - 80))
    verify_text_pixels(shot("capacity-review-canceled"), "search-query", "CAPACITY", (0, -81))
    click(utility_park, (100, height - 210))
    press("up", "desktop Apps keyboard focus advanced")
    press("ret", selected)
    verify_text_pixels(shot("capacity-search-open"), "capacity-title", "DATA SIZE")
    click(utility_park, (310, height - 62))
    verify_text_pixels(shot("capacity-search-back"), "settings-title", "SETTINGS")
    click(utility_park, (60, height - 24))
    if any(marker.encode() in session.output[before_capacity_route:] for marker in (ACK, NAMED_COMMIT, COMMITTED, READBACK, SHUTDOWN)):
        raise AssertionError("Data Size search/review issued an app or storage action")

    # App discovery without searching or changing the focused app. The three
    # existing tool implementations are reused, and return restores origin.
    before_hub = len(session.output)
    press("a", "R031.1 application launcher OPEN")
    verify_text_pixels(shot("utility-apps-entry"), "launcher-tools", "TOOLS")
    click(utility_park, (305, height - 57))
    # The adjacent parked cursor is already outside every hub glyph.
    hub = shot("utility-hub")
    for field, label in (("settings-title", "DESKTOP TOOLS"),
                         ("utility-scope", "LOCAL SESSION UTILITIES"),
                         ("utility-calculator", "CALCULATOR"),
                         ("utility-calculator-description", "MATH HISTORY MEMORY"),
                         ("utility-converter", "CONVERTER"),
                         ("utility-converter-description", "DEC HEX BIN SECONDS"),
                         ("utility-data-size", "DATA SIZE"),
                         ("utility-data-size-description", "BYTES KIB MIB GIB TIB"),
                         ("utility-clear-policy", "BACK CLEARS EACH TOOL")):
        verify_text_pixels(hub, field, label)
    for name in ("calculator", "converter", "data-size"):
        verify_utility_icon(hub, name, hub=True)
    press("tab", "desktop Apps keyboard focus advanced")
    press("ret", selected)
    verify_text_pixels(shot("utility-calculator-open"), "calculator-title", "CALCULATOR")
    click(utility_park, (150, height - 124))  # 2.
    click(utility_park, (310, height - 62))  # Back to hub, Calculator focused.
    calc_back = shot("utility-calculator-return")
    verify_text_pixels(calc_back, "settings-title", "DESKTOP TOOLS")
    press("ret", selected)
    verify_text_pixels(shot("utility-calculator-reset"), "calculator-value", "0")
    click(utility_park, (310, height - 62))
    press("tab", "desktop Apps keyboard focus advanced")
    press("ret", selected)
    verify_text_pixels(shot("utility-converter-open"), "converter-title", "CONVERTER")
    click(utility_park, (150, height - 124))
    click(utility_park, (310, height - 62))
    press("ret", selected)
    verify_text_pixels(shot("utility-converter-reset"), "converter-input", "0")
    click(utility_park, (310, height - 62))
    # Data Size uses a separate u64 register and no storage requests.
    click(utility_park, (250, height - 102))
    verify_text_pixels(shot("utility-data-size-open"), "capacity-title", "DATA SIZE")
    enter_utility(*"1099511627899")
    gib = shot("utility-data-size-gib")
    verify_text_pixels(gib, "capacity-bytes", "1099511627899")
    verify_text_pixels(gib, "capacity-unit", "GIB")
    verify_text_pixels(gib, "capacity-shortcuts", "K M G T")
    verify_text_pixels(gib, "capacity-whole", "1024")
    verify_text_pixels(gib, "capacity-remainder", "123")
    enter_utility("k")
    kib = shot("utility-data-size-kib-key")
    verify_text_pixels(kib, "capacity-unit", "KIB")
    verify_text_pixels(kib, "capacity-whole", "1073741824")
    enter_utility("m")
    mib = shot("utility-data-size-mib-key")
    verify_text_pixels(mib, "capacity-unit", "MIB")
    verify_text_pixels(mib, "capacity-whole", "1048576")
    enter_utility("g")
    verify_text_pixels(shot("utility-data-size-gib-key"), "capacity-unit", "GIB")
    click(utility_park, (310, height - 93))
    tib = shot("utility-data-size-tib")
    verify_text_pixels(tib, "capacity-unit", "TIB")
    verify_text_pixels(tib, "capacity-whole", "1")
    verify_text_pixels(tib, "capacity-remainder", "123")
    click(utility_park, (155, height - 62))
    all_units = shot("capacity-all-units")
    verify_text_pixels(all_units, "capacity-all-title", "ALL UNITS")
    verify_text_pixels(all_units, "capacity-bytes", "1099511627899")
    for index, n in enumerate((1073741824, 1048576, 1024, 1)):
        verify_text_pixels(all_units, f"capacity-all-whole-{index}", str(n))
        verify_text_pixels(all_units, f"capacity-all-rem-{index}", "123")
    verify_text_pixels(all_units, "capacity-transfer", "DECIMAL KB TO TB")
    click(utility_park,(200,height-229))
    planned_bytes=1099511627899
    def check_plan(frame,unit,scale):
        # Independent ceiling math: use Python arbitrary precision so an
        # accidental wrapping target cannot satisfy its own oracle.
        count=(planned_bytes+scale-1)//scale
        verify_text_pixels(frame,"capacity-plan-title","ROUND UP")
        verify_text_pixels(frame,"capacity-plan-fit-button","FIT")
        verify_text_pixels(frame,"capacity-plan-input",str(planned_bytes))
        verify_text_pixels(frame,"capacity-plan-unit",unit)
        verify_text_pixels(frame,"capacity-plan-count",str(count))
        verify_text_pixels(frame,"capacity-plan-padding",str(count*scale-planned_bytes))
        verify_text_pixels(frame,"capacity-plan-total",f"TOT {count*scale}")
    check_plan(shot("capacity-plan-tib"),"TIB",1<<40)
    click(utility_park,(100,height-98)) # Previous unit only in the read-only plan.
    check_plan(shot("capacity-plan-gib"),"GIB",1<<30)
    click(utility_park,(100,height-62))
    check_plan(shot("capacity-plan-gb"),"GB",10**9)
    click(utility_park,(305,height-278))
    blocks=(512,4096,8192,65536)
    def check_block(frame, size):
        count=(planned_bytes+size-1)//size
        verify_text_pixels(frame,"capacity-block-plan-title","BLOCK PLAN")
        verify_text_pixels(frame,"capacity-block-input",str(planned_bytes))
        verify_text_pixels(frame,"capacity-block-scale-label","BLOCK B")
        verify_text_pixels(frame,"capacity-block-scale",str(size))
        verify_text_pixels(frame,"capacity-block-count",str(count))
        verify_text_pixels(frame,"capacity-block-padding",str(count*size-planned_bytes))
        verify_text_pixels(frame,"capacity-block-total",f"TOT {count*size}")
    check_block(shot("capacity-block-512"),512)
    for x,size in zip((150,230,310),blocks[1:]):
        click(utility_park,(x,height-98))
        check_block(shot("capacity-block-"+str(size)),size)
    enter_utility("9","x","s")
    parked=shot("capacity-block-inert")
    verify_text_pixels(parked,"capacity-block-input",str(planned_bytes))
    verify_text_pixels(parked,"capacity-block-scale","65536")
    click(utility_park,(100,height-62))
    def check_blocks(frame, mode):
        verify_text_pixels(frame,"capacity-block-title","BLOCK COMPARE")
        verify_text_pixels(frame,"capacity-block-compare-heading","PRESET BLOCK BYTES")
        verify_text_pixels(frame,"capacity-block-compare-mode",mode)
        for index,size in enumerate(blocks):
            count=(planned_bytes+size-1)//size
            value=count if mode=="NEEDED BLOCKS" else count*size-planned_bytes if mode=="PADDING BYTES" else count*size
            verify_text_pixels(frame,"capacity-block-compare-size",str(size),(0,23*index))
            verify_text_pixels(frame,"capacity-block-compare-value",str(value),(0,23*index))
    check_blocks(shot("capacity-block-compare-count"),"NEEDED BLOCKS")
    click(utility_park,(150,height-62))
    check_blocks(shot("capacity-block-compare-padding"),"PADDING BYTES")
    click(utility_park,(230,height-62))
    check_blocks(shot("capacity-block-compare-total"),"TOTAL BYTES")
    click(utility_park,(310,height-62))
    returned_block=shot("capacity-block-compare-back")
    verify_text_pixels(returned_block,"capacity-block-scale","65536")
    verify_text_pixels(returned_block,"capacity-block-total",f"TOT {((planned_bytes+65535)//65536)*65536}")
    padded_block=((planned_bytes+65535)//65536)*65536
    click(utility_park,(317,height-278))
    missing_block=shot("capacity-block-fit-missing")
    verify_text_pixels(missing_block,"capacity-block-title","BLOCK FIT")
    for i,label in enumerate(("REVERSE LIMIT","NOT AVAILABLE","FORWARD PADDED",str(padded_block),"CHECK COUNT INPUT","NO DEVICE READ")):
        verify_text_pixels(missing_block,"capacity-block-fit-fields",label,(0,23*i))
    press("ret",selected)
    verify_text_pixels(shot("capacity-block-fit-missing-back"),"capacity-block-scale","65536")
    click(utility_park,(317,height-278));click(utility_park,(270,height-62))
    missing_counts=shot("capacity-block-limit-missing")
    verify_text_pixels(missing_counts,"capacity-block-title","BLOCK LIMIT")
    for i,label in enumerate(("REQUIRED BLOCKS",str((planned_bytes+65535)//65536),"LIMIT WHOLE BLOCKS","NOT AVAILABLE","LIMIT REM BYTES","NOT AVAILABLE")):
        verify_text_pixels(missing_counts,"capacity-block-limit-fields",label,(0,23*i))
    press("tab","desktop Apps keyboard focus advanced");press("ret",selected)
    missing_gap=shot("capacity-block-gap-missing")
    verify_text_pixels(missing_gap,"capacity-block-gap-title","COMPARE FIT")
    verify_text_pixels(missing_gap,"capacity-block-gap-heading","PRESET BLOCK BYTES")
    verify_text_pixels(missing_gap,"capacity-block-gap-mode","SPARE / - SHORT BYTES")
    for i,size in enumerate((512,4096,8192,65536)):
        verify_text_pixels(missing_gap,"capacity-block-gap-size",str(size),(0,23*i))
        verify_text_pixels(missing_gap,"capacity-block-gap-value","CHECK COUNT INPUT",(0,23*i))
    press("ret",selected)
    verify_text_pixels(shot("capacity-block-gap-missing-return"),"capacity-block-limit-fields","NOT AVAILABLE",(0,69))
    click(utility_park,(100,height-62))
    verify_text_pixels(shot("capacity-block-limit-missing-back"),"capacity-block-fit-fields","CHECK COUNT INPUT",(0,92))
    click(utility_park,(100,height-62))
    click(utility_park,(200,height-62))
    draft=shot("capacity-custom-block-seeded")
    verify_text_pixels(draft,"capacity-custom-title","CUSTOM BLOCK")
    verify_text_pixels(draft,"capacity-custom-value","65536")
    verify_text_pixels(draft,"capacity-custom-range","1-1048576")
    verify_text_pixels(draft,"capacity-custom-status","UNCHANGED")
    press("ret",selected)
    verify_text_pixels(shot("capacity-custom-block-initial-cancel"),"capacity-block-scale","65536")
    click(utility_park,(200,height-62));enter_utility("x",*"1048577")
    rejected=shot("capacity-custom-block-rejected")
    verify_text_pixels(rejected,"capacity-custom-value","104857")
    verify_text_pixels(rejected,"capacity-custom-status","DEL OR CLR")
    enter_utility("6")
    verify_text_pixels(shot("capacity-custom-block-prefix-inert"),"capacity-custom-value","104857")
    enter_utility("backspace","6")
    recovered=shot("capacity-custom-block-recovered")
    verify_text_pixels(recovered,"capacity-custom-value","1048576")
    verify_text_pixels(recovered,"capacity-custom-status","READY")
    click(utility_park,(270,height-62))
    custom=shot("capacity-custom-block-applied")
    custom_count=(planned_bytes+1048575)//1048576
    verify_text_pixels(custom,"capacity-block-scale","1048576")
    verify_text_pixels(custom,"capacity-block-count",str(custom_count))
    verify_text_pixels(custom,"capacity-block-padding",str(custom_count*1048576-planned_bytes))
    verify_text_pixels(custom,"capacity-block-total",f"TOT {custom_count*1048576}")
    click(utility_park,(100,height-62))
    preset=shot("capacity-custom-block-preset-comparison")
    verify_text_pixels(preset,"capacity-block-title","BLOCK COMPARE")
    verify_text_pixels(preset,"capacity-block-compare-heading","PRESET BLOCK BYTES")
    verify_text_pixels(preset,"capacity-block-compare-value",str((planned_bytes+511)//512))
    click(utility_park,(310,height-62))
    verify_text_pixels(shot("capacity-custom-block-compare-back"),"capacity-block-scale","1048576")
    click(utility_park,(200,height-62));enter_utility("x","0")
    zero=shot("capacity-custom-block-zero")
    verify_text_pixels(zero,"capacity-custom-value","0")
    verify_text_pixels(zero,"capacity-custom-status","ZERO INVALID")
    click(utility_park,(100,height-62))
    verify_text_pixels(shot("capacity-custom-block-zero-cancel"),"capacity-block-scale","1048576")
    click(utility_park,(310,height-98))
    verify_text_pixels(shot("capacity-custom-block-preset-restored"),"capacity-block-scale","65536")
    click(utility_park,(270,height-62))
    returned_plan=shot("capacity-block-plan-back")
    verify_text_pixels(returned_plan,"capacity-plan-unit","GB")
    verify_text_pixels(returned_plan,"capacity-plan-total","TOT 1100000000000")
    click(utility_park,(166,height-62))
    missing=shot("capacity-fit-missing")
    verify_text_pixels(missing,"capacity-fit-title","FIT CHECK")
    verify_text_pixels(missing,"capacity-fit-required",str(planned_bytes))
    verify_text_pixels(missing,"capacity-fit-limit","NOT AVAILABLE")
    verify_text_pixels(missing,"capacity-fit-status","CHECK COUNT INPUT")
    verify_text_pixels(missing,"capacity-fit-amount","NO DISK ACCESS")
    press("tab","desktop Apps keyboard focus advanced")
    press("ret",selected)
    comparison=shot("capacity-unit-counts")
    for offset,label in ((254,"REQUIRED COUNT"),(231,"SAME BYTE INPUT"),(208,"GB"),(185,str((planned_bytes+10**9-1)//10**9)),
                         (162,"GIB"),(139,str((planned_bytes+(1<<30)-1)//(1<<30)))):
        verify_text_pixels(comparison,"capacity-unit-counts",label,(0,254-offset))
    press("ret",selected)
    verify_text_pixels(shot("capacity-unit-counts-return"),"capacity-fit-status","CHECK COUNT INPUT")
    click(utility_park,(270,height-62))
    verify_text_pixels(shot("capacity-fit-plan-back"),"capacity-plan-total","TOT 1100000000000")
    click(utility_park,(260,height-62))
    plan_returned=shot("capacity-plan-return")
    verify_text_pixels(plan_returned,"capacity-all-title","ALL UNITS")
    verify_text_pixels(plan_returned,"capacity-bytes",str(planned_bytes))
    verify_text_pixels(plan_returned,"capacity-all-whole-3","1")
    verify_text_pixels(plan_returned,"capacity-all-rem-3","123")
    click(utility_park,(299,height-229))
    oversized=shot("capacity-calculator-oversized")
    verify_text_pixels(oversized,"capacity-calculator-value","1099511627899")
    verify_text_pixels(oversized,"capacity-calculator-status","VALUE TOO LARGE")
    click(utility_park,(100,height-62))
    # Cancel restored CALC; PLAN is now a separate reachable choice.
    for _ in range(3):
        press("tab", "desktop Apps keyboard focus advanced")
    press("ret", selected)
    verify_capacity_decimal(shot("capacity-si-units"), 1099511627899)
    click(utility_park, (100, height - 62))
    returned = shot("capacity-si-binary-return")
    verify_text_pixels(returned, "capacity-all-title", "ALL UNITS")
    verify_text_pixels(returned, "capacity-bytes", "1099511627899")
    for index, n in enumerate((1073741824, 1048576, 1024, 1)):
        verify_text_pixels(returned, f"capacity-all-whole-{index}", str(n))
        verify_text_pixels(returned, f"capacity-all-rem-{index}", "123")
    click(utility_park, (310, height - 62))
    verify_text_pixels(shot("capacity-all-return"), "capacity-unit", "TIB")
    # Family changes the display, not the exact underlying byte input.
    enter_utility("f")
    forward_si = shot("capacity-forward-si")
    verify_text_pixels(forward_si, "capacity-bytes", "1099511627899")
    verify_text_pixels(forward_si, "capacity-unit", "TB")
    verify_text_pixels(forward_si, "capacity-whole", "1")
    verify_text_pixels(forward_si, "capacity-remainder", "99511627899")
    verify_text_pixels(forward_si, "capacity-forward-family", "TO IEC")
    click(utility_park, (155, height - 62))
    verify_capacity_decimal(shot("capacity-forward-si-review"), 1099511627899)
    click(utility_park, (310, height - 62))
    click(utility_park, (300, height - 213))
    forward_iec = shot("capacity-forward-iec-restored")
    verify_text_pixels(forward_iec, "capacity-unit", "TIB")
    verify_text_pixels(forward_iec, "capacity-remainder", "123")
    verify_text_pixels(forward_iec, "capacity-forward-family", "TO SI")
    # The second direction keeps a separate count and unit; switching back
    # preserves the original exact byte input and remainder.
    click(utility_park, (230, height - 62))
    enter_utility("2")
    reverse = shot("utility-data-size-reverse")
    verify_text_pixels(reverse, "capacity-mode", "GIB COUNT")
    verify_text_pixels(reverse, "capacity-bytes", "2")
    verify_text_pixels(reverse, "capacity-unit", "BYTES")
    verify_text_pixels(reverse, "capacity-whole", "2147483648")
    verify_text_pixels(reverse, "capacity-status", "EXACT")
    verify_text_pixels(reverse, "capacity-shortcuts", "K M G T")
    verify_text_pixels(reverse, "capacity-family", "SET SI")
    click(utility_park, (280, height - 213))
    decimal_reverse = shot("capacity-reverse-si")
    verify_text_pixels(decimal_reverse, "capacity-mode", "GB COUNT")
    verify_text_pixels(decimal_reverse, "capacity-bytes", "2")
    verify_text_pixels(decimal_reverse, "capacity-whole", "2000000000")
    verify_text_pixels(decimal_reverse, "capacity-family", "SET IEC")
    click(utility_park, (155, height - 62))
    verify_capacity_decimal(shot("capacity-reverse-si-review"), 2000000000, "BYTE INPUT BUSY")
    click(utility_park,(200,height-229))
    press("tab","desktop Apps keyboard focus advanced") # Back -> Fit
    press("ret",selected)
    fit=shot("capacity-fit-shortfall")
    verify_text_pixels(fit,"capacity-fit-title","FIT CHECK")
    verify_text_pixels(fit,"capacity-fit-required","1099511627899")
    verify_text_pixels(fit,"capacity-fit-limit","2000000000")
    verify_text_pixels(fit,"capacity-fit-status","SHORTFALL B")
    verify_text_pixels(fit,"capacity-fit-amount",str(1099511627899-2000000000))
    enter_utility("9","s")
    inert=shot("capacity-fit-inert")
    verify_text_pixels(inert,"capacity-fit-limit","2000000000")
    verify_text_pixels(inert,"capacity-fit-amount",str(1099511627899-2000000000))
    click(utility_park,(100,height-94))
    usage=shot("capacity-fit-usage")
    for offset,label in ((254,"USED FLOOR PERCENT"),(231,"OVER CAPACITY"),(208,"SHORTFALL B"),(185,str(1099511627899-2000000000)),(162,"COVERAGE FLOOR PERCENT"),(139,"0")):
        verify_text_pixels(usage,"capacity-unit-counts",label,(0,254-offset))
    click(utility_park,(100,height-62))
    verify_text_pixels(shot("capacity-fit-usage-return"),"capacity-fit-status","SHORTFALL B")
    click(utility_park,(270,height-94))
    limit_units=shot("capacity-fit-limit-units")
    for offset,label in ((254,"LIMIT UNIT COUNT"),(231,"WHOLE UNITS ONLY"),(208,"GB"),(185,"2"),(162,"GIB"),(139,"1")):
        verify_text_pixels(limit_units,"capacity-unit-counts",label,(0,254-offset))
    click(utility_park,(270,height-62))
    pad_fit=shot("capacity-rounded-limit-fit")
    for offset,label in ((254,"ROUNDED LIMIT FIT"),(231,"GB"),(208,"PADDED BYTES"),(185,"1100000000000"),(162,"PADDED SHORTFALL"),(139,"1098000000000")):
        verify_text_pixels(pad_fit,"capacity-unit-counts",label,(0,254-offset))
    enter_utility("9","s")
    click(utility_park,(100,height-62))
    verify_text_pixels(shot("capacity-rounded-limit-return"),"capacity-unit-counts","LIMIT UNIT COUNT")
    click(utility_park,(100,height-62))
    verify_text_pixels(shot("capacity-fit-limit-units-return"),"capacity-fit-status","SHORTFALL B")
    click(utility_park,(250,height-62))
    click(utility_park,(305,height-278));click(utility_park,(310,height-98))
    verify_text_pixels(shot("capacity-block-fit-reverse-input"),"capacity-block-input","2000000000")
    click(utility_park,(317,height-278))
    fitted=shot("capacity-block-fit-shortfall")
    verify_text_pixels(fitted,"capacity-block-title","BLOCK FIT")
    for i,label in enumerate(("REVERSE LIMIT","2000000000","FORWARD PADDED",str(padded_block),
                              "PADDED SHORTFALL",str(padded_block-2000000000))):
        verify_text_pixels(fitted,"capacity-block-fit-fields",label,(0,23*i))
    enter_utility("9","s")
    verify_text_pixels(shot("capacity-block-fit-inert"),"capacity-block-fit-fields",str(padded_block-2000000000),(0,115))
    click(utility_park,(270,height-62))
    counts=shot("capacity-block-limit-entered")
    verify_text_pixels(counts,"capacity-block-title","BLOCK LIMIT")
    whole,rem=divmod(2000000000,65536)
    for i,label in enumerate(("REQUIRED BLOCKS",str((planned_bytes+65535)//65536),"LIMIT WHOLE BLOCKS",str(whole),"LIMIT REM BYTES",str(rem))):
        verify_text_pixels(counts,"capacity-block-limit-fields",label,(0,23*i))
    click(utility_park,(270,height-62))
    gap=shot("capacity-block-gap-entered")
    verify_text_pixels(gap,"capacity-block-gap-title","COMPARE FIT")
    verify_text_pixels(gap,"capacity-block-gap-heading","PRESET BLOCK BYTES")
    verify_text_pixels(gap,"capacity-block-gap-mode","SPARE / - SHORT BYTES")
    for i,size in enumerate((512,4096,8192,65536)):
        verify_text_pixels(gap,"capacity-block-gap-size",str(size),(0,23*i))
        verify_text_pixels(gap,"capacity-block-gap-value",f"{2000000000-((planned_bytes+size-1)//size)*size:d}",(0,23*i))
    enter_utility("9","s")
    verify_text_pixels(shot("capacity-block-gap-inert"),"capacity-block-gap-value",f"{2000000000-padded_block:d}",(0,69))
    press("ret",selected)
    verify_text_pixels(shot("capacity-block-gap-entered-return"),"capacity-block-limit-fields",str(rem),(0,115))
    click(utility_park,(100,height-62))
    verify_text_pixels(shot("capacity-block-limit-entered-back"),"capacity-block-fit-fields","PADDED SHORTFALL",(0,92))
    click(utility_park,(100,height-62))
    verify_text_pixels(shot("capacity-block-fit-shortfall-back"),"capacity-block-scale","65536")
    click(utility_park,(270,height-62))
    click(utility_park,(260,height-62))
    click(utility_park, (310, height - 62))
    click(utility_park, (280, height - 213))
    verify_text_pixels(shot("capacity-reverse-iec-restored"), "capacity-whole", "2147483648")
    click(utility_park, (155, height - 62))
    all_reverse = shot("capacity-all-reverse")
    verify_text_pixels(all_reverse, "capacity-bytes", "2147483648")
    for index, (whole, rem) in enumerate(((2097152, 0), (2048, 0), (2, 0), (0, 2147483648))):
        verify_text_pixels(all_reverse, f"capacity-all-whole-{index}", str(whole))
        verify_text_pixels(all_reverse, f"capacity-all-rem-{index}", str(rem))
    verify_text_pixels(all_reverse, "capacity-transfer", "BYTE INPUT BUSY")
    click(utility_park, (100, height - 62))
    blocked = shot("capacity-transfer-blocked")
    verify_text_pixels(blocked, "capacity-transfer", "BYTE INPUT BUSY")
    verify_text_pixels(blocked, "capacity-bytes", "2147483648")
    click(utility_park, (310, height - 62))
    verify_text_pixels(shot("capacity-all-reverse-return"), "capacity-bytes", "2")
    enter_utility("s")
    restored = shot("utility-data-size-forward-restored")
    verify_text_pixels(restored, "capacity-bytes", "1099511627899")
    verify_text_pixels(restored, "capacity-unit", "TIB")
    verify_text_pixels(restored, "capacity-whole", "1")
    verify_text_pixels(restored, "capacity-remainder", "123")
    # Clearing the forward register explicitly enables exact transfer.
    enter_utility("x", "s")
    click(utility_park, (155, height - 62))
    transfer = shot("capacity-transfer-ready")
    verify_text_pixels(transfer, "capacity-transfer", "USE BYTES")
    verify_text_pixels(transfer, "capacity-bytes", "2147483648")
    click(utility_park, (100, height - 62))
    transferred = shot("capacity-transferred")
    verify_text_pixels(transferred, "capacity-bytes", "2147483648")
    verify_text_pixels(transferred, "capacity-unit", "TIB")
    verify_text_pixels(transferred, "capacity-whole", "0")
    verify_text_pixels(transferred, "capacity-remainder", "2147483648")
    enter_utility("s")
    reverse_kept = shot("capacity-transferred-reverse-kept")
    verify_text_pixels(reverse_kept, "capacity-bytes", "2")
    verify_text_pixels(reverse_kept, "capacity-whole", "2147483648")
    # A full-width exact conversion must not be concealed by the family
    # switch, including its last three raster rows.
    enter_utility("x", "k", *"18014398509481983")
    boundary = shot("capacity-reverse-iec-boundary")
    verify_text_pixels(boundary, "capacity-whole", "18446744073709550592")
    verify_text_pixels(boundary, "capacity-family", "SET SI")
    click(utility_park, (280, height - 213))
    boundary_si = shot("capacity-reverse-si-boundary")
    verify_text_pixels(boundary_si, "capacity-whole", "18014398509481983000")
    verify_text_pixels(boundary_si, "capacity-family", "SET IEC")
    click(utility_park, (310, height - 62))
    press("ret", selected)
    verify_text_pixels(shot("utility-data-size-reset"), "capacity-bytes", "0")
    enter_utility("4","2")
    click(utility_park,(155,height-62))
    click(utility_park,(299,height-229))
    ready=shot("capacity-calculator-ready")
    verify_text_pixels(ready,"capacity-calculator-value","42")
    verify_text_pixels(ready,"capacity-calculator-status","TRANSFER READY")
    press("tab","desktop Apps keyboard focus advanced")
    press("ret",selected)
    loaded=shot("capacity-calculator-loaded")
    verify_text_pixels(loaded,"calculator-value","42")
    verify_text_pixels(loaded,"calculator-status","CONVERSION LOADED")
    click(utility_park, (310, height - 62))
    click(utility_park, (90, height - 57))
    verify_text_pixels(shot("utility-apps-return"), "launcher-title", "APPLICATIONS")
    # Focus remains on Tools and Enter reopens the hub rather than launching Notes.
    press("ret", selected)
    verify_text_pixels(shot("utility-reopened"), "settings-title", "DESKTOP TOOLS")
    press("a", "desktop Settings closed")
    if any(marker.encode() in session.output[before_hub:] for marker in (ACK, NAMED_COMMIT, COMMITTED, READBACK, SHUTDOWN)):
        raise AssertionError("Desktop auxiliary tools leaked input or issued an app/storage action")

    # Restore the original center before observing the live Terminal draft;
    # both of its exact frame regions retain the previous cursor geometry.
    move(center)


def exercise_utility_busy_terminal(session: QemuSession, folder: Path, size: tuple[int, int]) -> None:
    width, height = size
    center = (width // 2, height // 2)

    def shot(label: str):
        return session.shot(folder / f"desktop-0-command-palette-{label}.ppm")

    def click(source: tuple[int, int], target: tuple[int, int]) -> None:
        move_pointer(session, source, target)
        pointer_button(session, target, 1)
        pointer_button(session, target, 0)
        move_pointer(session, target, source)

    # Real guest only: open a utility over a busy Terminal using the dock.
    # Its direct physical shortcuts must not reach the suspended editor.
    acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
    acknowledged_key(session, "ret")
    type_named_command(session, "cat a")
    draft_before = shot("utility-busy-terminal-before")
    verify_text_pixels(draft_before, "terminal", "CAT A", (24, 0))
    since = len(session.output)
    click(center, (60, height - 25))
    click(center, (305, height - 57))
    click(center, (90, height - 200))
    utility_keys(session, "1", "2", "shift-equal", "3", "equal")
    verify_text_pixels(shot("utility-busy-terminal-calculator"), "calculator-value", "15")
    acknowledged_key(session, "a", "desktop Settings closed")
    draft_after = shot("utility-busy-terminal-restored")
    verify_text_pixels(draft_after, "terminal", "CAT A", (24, 0))
    x,y,span = text_field_bounds(draft_after, "terminal")
    if frame_region(draft_before,(x,y,x+span,y+14)) != frame_region(draft_after,(x,y,x+span,y+14)):
        raise AssertionError("Direct utility typing changed the unrelated live Terminal draft")
    if any(marker.encode() in session.output[since:] for marker in (ACK, NAMED_COMMIT, COMMITTED, READBACK, SHUTDOWN)):
        raise AssertionError("Direct utility typing escaped to Terminal, storage or power")
    acknowledged_key(session, "tab")  # Discard the original draft, never submit it.
    acknowledged_key(session, "1", "R031.1 user switched to Files app")




def exercise_precision_layout(session: QemuSession, folder: Path, size: tuple[int, int]) -> None:
    width, height = size
    center = (width // 2, height // 2)
    pointer = center

    def click(x: int, bottom: int) -> None:
        nonlocal pointer
        target = (x, height - bottom)
        move_pointer(session, pointer, target)
        pointer_button(session, target, 1)
        pointer_button(session, target, 0)
        pointer = target

    def shot(label: str):
        return session.shot(folder / f"desktop-0-precision-layout-{label}.ppm")

    before = shot("baseline")
    white = bytes((255, 255, 255))
    if color_at(before, 45, 76) != white:
        raise AssertionError("Files origin missing before precision layout test")
    click(602, 24)
    click(475, 218)  # Save current layout via existing memory path.
    click(85, 255)
    click(470, 218)
    click(100, 161)  # Precision Move.
    verify_text_pixels(shot("move"), "organizer-title", "PRECISION MOVE")
    click(475, 255)  # One pixel.
    click(260, 255)  # Move the live window precisely one pixel right.
    moved = shot("one-pixel-right")
    if color_at(moved, 45, 76) == white or color_at(moved, 46, 76) != white:
        raise AssertionError("Precision Move did not alter the real Files border by exactly 1px")
    click(475, 218)  # Eight-pixel precision step.
    click(260, 161)  # Snap X explicitly to nearest legal step.
    snap_x = shot("snap-x")
    if color_at(snap_x, 46, 76) == white or color_at(snap_x, 48, 76) != white:
        raise AssertionError("Precision Snap X did not move to the nearest 8px grid line")
    click(475, 161)  # Snap Y from work-area origin 48.
    snap_y = shot("snap-y")
    if color_at(snap_y, 48, 73) != white:
        raise AssertionError("Precision Snap Y did not align the real window to 48px + 3*8px")
    verify_text_pixels(snap_y, "desktop-active-app", "FILES ACTIVE")
    click(85, 161)   # Back.
    click(275, 161)  # Peer Alignment.
    verify_text_pixels(shot("alignment"), "organizer-title", "PEER ALIGNMENT")
    click(475, 255)  # Align top to the other window.
    term_h = min(max(height * 50 // 100, 294), 822, height - 110)
    aligned = shot("peer-top")
    if color_at(aligned, 48, height - term_h - 64) != white:
        raise AssertionError("Peer Top did not align the visible File window to the Terminal title")
    verify_text_pixels(aligned, "desktop-active-app", "FILES ACTIVE")
    click(85, 181)   # Back from Alignment.
    click(475, 218)  # Memory.
    click(275, 255)  # Apply saved coordinates.
    click(475, 255)  # Leave memory empty just as on entry.
    click(602, 24)
    move_pointer(session, pointer, center)
    if shot("restored") != before:
        raise AssertionError("Precision layout test did not restore the starting desktop")


def exercise_window_organizer(session: QemuSession, folder: Path, size: tuple[int, int]) -> None:
    width, height = size
    center = width // 2, height // 2
    pointer = center

    def click(x: int, bottom: int) -> None:
        nonlocal pointer
        target = x, height - bottom
        move_pointer(session, pointer, target)
        pointer_button(session, target, 1)
        pointer_button(session, target, 0)
        pointer = target

    def shot(label: str) -> tuple[int, int, bytes]:
        return session.shot(folder / f"desktop-0-window-organizer-{label}.ppm")

    baseline = shot("baseline")
    if color_at(baseline, 49, 76) != bytes((255, 255, 255)):
        raise AssertionError("organizer fixture is missing the initial Files title border")

    click(602, 24)
    verify_text_pixels(shot("home"), "organizer-title", "WINDOW ORGANIZER")
    click(467, 218)
    verify_text_pixels(shot("memory"), "organizer-title", "LAYOUT MEMORY")
    verify_text_pixels(shot("memory-empty"), "organizer-memory", "NO SAVED POSITIONS")
    click(85, 255)  # save the actual foreground and background window positions
    verify_text_pixels(shot("saved"), "organizer-memory", "SAVED POSITIONS AVAILABLE")
    click(470, 218)  # back to organizer, with the originating control restored
    click(471, 255)
    verify_text_pixels(shot("placement"), "organizer-title", "PLACE WINDOW")
    win_w = min(max(width * 49 // 100, 338), 786, width - 80)
    win_h = min(max(height * 50 // 100, 294), 822, height - 110)
    positioned_x = width - win_w + 4
    positioned_y = height - 42 - win_h + 1
    term_origin = (width-win_w-36, height-win_h-65)
    def bounds(front=(45,75), rear=term_origin):
        return ((*front,win_w,win_h,False),(*rear,win_w,win_h,False))
    moved_bounds=bounds((width-win_w,height-42-win_h))
    # Preview uses nine presets without moving either app. Keep the
    # cursor off the inspected coordinate/status lanes while retaining every glyph check.
    def park_preview():
        nonlocal pointer
        target = width - 8, height // 2
        move_pointer(session, pointer, target)
        pointer = target

    click(475, 72)
    click(475, 72)  # Apply is disabled without a candidate.
    park_preview()
    empty = shot("placement-preview-empty")
    verify_text_pixels(empty, "organizer-title", "PLACEMENT PREVIEW")
    verify_text_pixels(empty, "organizer-placement-live", "45 X 75")
    verify_text_pixels(empty, "organizer-placement-next", "NONE")
    verify_text_pixels(empty, "organizer-placement-status", "SELECT A PRESET")

    click(475, 295)
    park_preview()
    empty_map = shot("placement-map-empty")
    verify_text_pixels(empty_map, "organizer-title", "PLACEMENT MAP")
    verify_text_pixels(empty_map, "placement-map-live", "LIVE WINDOWS")
    verify_text_pixels(empty_map, "placement-map-proposed", "PROPOSED WINDOWS")
    verify_text_pixels(empty_map, "placement-map-empty", "NO VALID PROPOSAL")
    verify_text_pixels(empty_map, "placement-map-legend", "FRONT SOLID REAR DASH")
    click(480,295);park_preview()
    verify_map_free(shot("placement-map-free-empty"),bounds(),None)
    click(480,295);park_preview()
    if color_at(empty_map, 32, height - 244) != bytes((38, 53, 80)):
        raise AssertionError("Live map border is missing")
    if color_at(empty_map, 328, height - 244) == bytes((38, 53, 80)):
        raise AssertionError("Empty proposal rendered a misleading map")
    click(470, 72)  # Back, no candidate created.
    click(350,295)
    park_preview()
    centered=shot("placement-preview-center")
    verify_text_pixels(centered,"organizer-placement-live","45 X 75")
    verify_text_pixels(centered,"organizer-placement-next",f"{(width-win_w)//2} X {48+(height-90-win_h)//2}")
    verify_text_pixels(centered,"organizer-placement-status","REVIEW BEFORE APPLY")
    click(475, 181)
    park_preview()
    planned = shot("placement-preview-selected")
    verify_text_pixels(planned, "organizer-placement-live", "45 X 75")
    verify_text_pixels(planned, "organizer-placement-next", f"{width-win_w} X {height-42-win_h}")
    verify_text_pixels(planned, "organizer-placement-status", "REVIEW BEFORE APPLY")
    if color_at(planned, 49, 76) != bytes((255, 255, 255)):
        raise AssertionError("Choosing a preview preset moved Files before explicit Apply")

    click(475, 295)
    park_preview()
    mapped = shot("placement-map-comparison")
    verify_text_pixels(mapped, "organizer-title", "PLACEMENT MAP")
    verify_text_pixels(mapped, "placement-map-live", "LIVE WINDOWS")
    verify_text_pixels(mapped, "placement-map-proposed", "PROPOSED WINDOWS")
    verify_text_pixels(mapped, "placement-map-legend", "FRONT SOLID REAR DASH")
    click(480,295);park_preview()
    verify_map_free(shot("placement-map-free-comparison"),bounds(),moved_bounds)
    click(480,295);park_preview()
    for left, x, y in ((32, 45, 75), (328, width-win_w, height-42-win_h)):
        map_top = height - 244
        map_x = left + 2 + x * 280 // width
        map_y = map_top + 2 + y * 62 // height
        if color_at(mapped, left, map_top) != bytes((38, 53, 80)):
            raise AssertionError("Live or proposed map boundary is missing")
        if any(color_at(mapped, map_x + i, map_y) != bytes((38, 53, 80)) for i in range(4)):
            raise AssertionError("Actual or proposed Files geometry is not on the map")
    click(470, 72)  # Return to exact uncommitted preview.
    park_preview()
    returned_map = shot("placement-map-returned")
    verify_text_pixels(returned_map, "organizer-placement-next", f"{width-win_w} X {height-42-win_h}")
    verify_text_pixels(returned_map, "organizer-placement-status", "REVIEW BEFORE APPLY")
    if color_at(returned_map, 49, 76) != bytes((255, 255, 255)):
        raise AssertionError("Map review moved Files before explicit Apply")

    click(272, 218)  # Back cancels and restores Preview Place focus.
    park_preview()
    canceled = shot("placement-preview-canceled")
    verify_text_pixels(canceled, "organizer-title", "PLACE WINDOW")
    if color_at(canceled, 49, 76) != bytes((255, 255, 255)):
        raise AssertionError("Cancel did not preserve original Files origin")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    click(475, 181)
    acknowledged_key(session, "tab", "desktop Apps keyboard focus advanced")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    park_preview()
    applied = shot("placement-preview-applied")
    verify_text_pixels(applied, "organizer-placement-live", f"{width-win_w} X {height-42-win_h}")
    verify_text_pixels(applied, "organizer-placement-next", "NONE")
    verify_text_pixels(applied, "organizer-placement-status", "WINDOW POSITIONS UPDATED")
    if color_at(applied, positioned_x, positioned_y) != bytes((255, 255, 255)):
        raise AssertionError("Explicit preview Apply did not move Files to the projected origin")
    verify_text_pixels(applied, "desktop-active-app", "FILES ACTIVE")
    click(272, 218)  # Back to direct placement.
    click(272, 218)  # Back to organizer.
    click(466, 218)  # Memory.
    click(85, 218)   # Undo only the preview move.
    park_preview()
    if color_at(shot("placement-preview-undone"), 49, 76) != bytes((255, 255, 255)):
        raise AssertionError("Undo did not recover the origin after preview Apply")
    click(470, 218)  # Back.
    click(471, 255)  # Existing direct-placement route, still required.
    click(475, 181)  # bottom-right preset without preview
    moved = shot("placed")
    if color_at(moved, positioned_x, positioned_y) != bytes((255, 255, 255)):
        raise AssertionError("Files did not move to the actual bottom-right work-area edge")
    if color_at(moved, 49, 76) == bytes((255, 255, 255)):
        raise AssertionError("the original Files title border was not vacated")
    verify_text_pixels(moved, "desktop-active-app", "FILES ACTIVE")

    click(272, 218)
    click(466, 218)
    click(85, 218)
    if color_at(shot("undo"), 49, 76) != bytes((255, 255, 255)):
        raise AssertionError("Undo did not restore the Files origin")
    click(272, 218)
    if color_at(shot("redo"), positioned_x, positioned_y) != bytes((255, 255, 255)):
        raise AssertionError("Redo did not reapply the arranged Files origin")
    click(85, 181)  # Read-only review after redo.
    reviewed = shot("layout-review")
    verify_layout_review_header(reviewed)
    verify_text_pixels(reviewed, "organizer-review-live", f"{width-win_w} X {height-42-win_h}")
    verify_text_pixels(reviewed, "organizer-review-saved", "45 X 75")
    verify_text_pixels(reviewed, "organizer-review-apply", "45 X 75")
    verify_text_pixels(reviewed, "organizer-memory", "POSITIONS DIFFER")
    click(475, 295)  # Visual review of stored reference, not an Apply.
    park_preview()
    saved_map = shot("saved-layout-map")
    verify_text_pixels(saved_map, "organizer-title", "SAVED LAYOUT MAP")
    verify_text_pixels(saved_map, "placement-map-live", "LIVE WINDOWS")
    verify_text_pixels(saved_map, "placement-map-proposed", "SAVED PROJECTION")
    verify_text_pixels(saved_map, "placement-map-legend", "FRONT SOLID REAR DASH")
    click(480,295);park_preview()
    verify_map_free(shot("saved-layout-map-free"),moved_bounds,bounds())
    click(480,295);park_preview()
    for left, x, y in ((32, width-win_w, height-42-win_h), (328,45,75)):
        mx = left+2+x*280//width
        my = height-244+2+y*62//height
        right = left+2+((x+win_w)*280+width-1)//width
        if any(color_at(saved_map, px, my) != bytes((38,53,80)) for px in range(mx,right)):
            raise AssertionError("Saved layout map did not render the expected active window bounds")
    click(470, 72)
    verify_layout_review_header(shot("saved-layout-map-back"))
    click(85, 181)  # Back, no positions changed.
    if color_at(shot("review-canceled"), positioned_x, positioned_y) != bytes((255, 255, 255)):
        raise AssertionError("Review moved Files without explicit apply")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    verify_layout_review_header(shot("review-reopened"))
    click(85, 70)  # Apply Files only; Terminal must keep its live origin.
    partial = shot("review-apply-files")
    verify_text_pixels(partial, "organizer-review-live", "45 X 75")
    click(85, 181)  # Back to memory and undo just the selective move.
    click(85, 218)
    if color_at(shot("review-apply-files-undone"), positioned_x, positioned_y) != bytes((255, 255, 255)):
        raise AssertionError("Undo did not recover the Files-only placement")
    click(85, 181)  # Reopen Review Saved.
    click(276, 181)  # Apply both inside review.
    applied_review = shot("review-applied")
    verify_text_pixels(applied_review, "organizer-review-live", "45 X 75")
    verify_text_pixels(applied_review, "organizer-memory", "ALREADY MATCHED")
    click(85, 181)  # Back to memory; undo then exercise original Apply.
    click(85, 218)
    click(276, 254)
    if color_at(shot("apply"), 49, 76) != bytes((255, 255, 255)):
        raise AssertionError("Apply Saved did not recover the original position")
    click(465, 254)
    verify_text_pixels(shot("forgotten"), "organizer-memory", "NO SAVED POSITIONS")
    click(276, 181)  # Undo the reference edit without applying positions.
    recovered = shot("reference-recovered")
    verify_text_pixels(recovered, "organizer-memory", "SAVED POSITIONS AVAILABLE")
    if color_at(recovered, 49, 76) != bytes((255, 255, 255)):
        raise AssertionError("Reference recovery moved the restored Files origin")
    click(465,181) # Redo reference clear; live windows remain unchanged.
    redone=shot("reference-redone")
    verify_text_pixels(redone,"organizer-memory","NO SAVED POSITIONS")
    if color_at(redone,49,76)!=bytes((255,255,255)):
        raise AssertionError("Reference redo moved live Files origin")
    click(276,181) # Undo again, then explicitly clear.
    click(465, 254)  # Forget again; preserve original clean end state.
    verify_text_pixels(shot("forgotten-again"), "organizer-memory", "NO SAVED POSITIONS")
    click(470, 218)  # Home.
    click(470, 160)  # Pair Fit, preserving floating geometry.
    park_preview()
    empty_pair = shot("pair-fit-empty")
    verify_text_pixels(empty_pair, "organizer-title", "PAIR FIT")
    verify_text_pixels(empty_pair, "organizer-pair-files-next", "NONE")
    verify_text_pixels(empty_pair, "organizer-pair-status", "CHOOSE AN ARRANGEMENT")
    cx=(width-win_w)//4;cy=48+(height-90-win_h)//4
    click(275,72)  # Cascade review has its own row below the title.
    park_preview()
    cascade=shot("pair-fit-cascade-preview")
    verify_text_pixels(cascade,"organizer-pair-files-next",f"{cx} X {cy}")
    verify_text_pixels(cascade,"organizer-pair-term-next",f"{min(cx+32,width-win_w)} X {min(cy+32,height-42-win_h)}")
    verify_text_pixels(cascade,"organizer-pair-status","REVIEW BEFORE APPLY")
    click(94,72);click(470,160) # Cancel.
    tx, ty = width - win_w - 36, height - win_h - 65
    click(470,255) # Exact swap preview; no action until Apply.
    park_preview()
    swap_pair=shot("pair-fit-swap-preview")
    for slot,live,proposed in (("files","45 X 75",f"{tx} X {ty}"),("term",f"{tx} X {ty}","45 X 75")):
        verify_text_pixels(swap_pair,f"organizer-pair-{slot}-live",live)
        verify_text_pixels(swap_pair,f"organizer-pair-{slot}-next",proposed)
    verify_text_pixels(swap_pair,"organizer-pair-status","REVIEW BEFORE APPLY")
    click(470,295) # Existing normalized map, using exact pair proposal.
    park_preview()
    pair_map=shot("pair-fit-swap-map")
    verify_text_pixels(pair_map,"organizer-title","PAIR MAP")
    verify_text_pixels(pair_map,"placement-map-status","REVIEW BEFORE APPLY")
    verify_text_pixels(pair_map,"placement-map-proposed","PROPOSED WINDOWS")
    click(480,295);park_preview()
    verify_map_free(shot("pair-fit-swap-map-free"),bounds(),bounds(term_origin,(45,75)))
    click(480,295);park_preview()
    for left,x,y in ((32,45,75),(328,tx,ty)):
        map_top=height-244
        map_x=left+2+x*280//width
        map_y=map_top+2+y*62//height
        if color_at(pair_map,left,map_top)!=bytes((38,53,80)) or any(
                color_at(pair_map,map_x+i,map_y)!=bytes((38,53,80)) for i in range(4)):
            raise AssertionError("The exact swapped Files geometry is missing from the map")
    click(470,72)
    park_preview()
    verify_text_pixels(shot("pair-fit-map-returned"),"organizer-pair-files-next",f"{tx} X {ty}")
    click(94,72);click(470,160) # Cancel and reopen with unchanged geometry.
    click(380, 255)  # Stacked cannot fit these actual equal-size clients.
    park_preview()
    stacked = shot("pair-fit-stacked")
    if 2 * win_h > height - 90:
        verify_text_pixels(stacked, "organizer-pair-status", "PAIR DOES NOT FIT")
        verify_text_pixels(stacked, "organizer-pair-term-next", "NONE")
    click(94, 255)  # Preview side by side.
    park_preview()
    pair = shot("pair-fit-preview")
    verify_text_pixels(pair, "organizer-pair-files-live", "45 X 75")
    verify_text_pixels(pair, "organizer-pair-term-live", f"{tx} X {ty}")
    if 2 * win_w <= width:
        gap = (width - 2 * win_w) // 3
        y = 48 + (height - 90 - win_h) // 2
        proposed = (f"{gap} X {y}", f"{2 * gap + win_w} X {y}")
        for slot, label in zip(("files", "term"), proposed):
            verify_text_pixels(pair, f"organizer-pair-{slot}-next", label)
        verify_text_pixels(pair, "organizer-pair-status", "REVIEW BEFORE APPLY")
        click(94, 72)  # Cancel; no change to baseline.
        click(470, 160)
        click(94, 255)
        acknowledged_key(session, "up", "desktop Apps keyboard focus advanced")
        acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
        park_preview()
        applied_pair = shot("pair-fit-applied")
        for slot, label in zip(("files", "term"), proposed):
            verify_text_pixels(applied_pair, f"organizer-pair-{slot}-live", label)
            verify_text_pixels(applied_pair, f"organizer-pair-{slot}-next", "NONE")
        verify_text_pixels(applied_pair, "organizer-pair-status", "WINDOW POSITIONS UPDATED")
        verify_text_pixels(applied_pair, "desktop-active-app", "FILES ACTIVE")
        click(94, 72);click(470, 218);click(85, 218)  # One Undo restores both.
    else:
        verify_text_pixels(pair, "organizer-pair-status", "PAIR DOES NOT FIT")
        verify_text_pixels(pair, "organizer-pair-files-next", "NONE")
        click(475, 72)  # Impossible Apply is inert.
        park_preview()
        rejected = shot("pair-fit-rejected")
        verify_text_pixels(rejected, "organizer-pair-files-live", "45 X 75")
        verify_text_pixels(rejected, "organizer-pair-term-live", f"{tx} X {ty}")
    click(602, 24)
    move_pointer(session, pointer, center)
    closed = shot("closed")
    if baseline != closed:
        raise AssertionError("Organizer left changes after returning to the original desktop")

    # One completed physical title drag records an exact prior position,
    # even if many motion packets were needed. Undo/redo must preserve
    # the visible client, extents and focus and restore the baseline.
    start_drag=(60,85)
    end_drag=(100,105)
    move_pointer(session,center,start_drag)
    pointer_button(session,start_drag,1)
    move_pointer(session,start_drag,end_drag,buttons=1)
    pointer_button(session,end_drag,0)
    pointer=end_drag
    move_pointer(session,pointer,center);pointer=center
    dragged=shot("physical-drag-completed")
    if color_at(dragged,89,96)!=bytes((255,255,255)):
        raise AssertionError("Physical Files title drag did not reach the expected origin")
    verify_text_pixels(dragged,"desktop-active-app","FILES ACTIVE")
    click(602,24);click(467,218);click(85,218)
    click(602,24);move_pointer(session,pointer,center);pointer=center
    if shot("physical-drag-undone")!=baseline:
        raise AssertionError("One Organizer Undo did not restore the exact pre-drag desktop")
    click(602,24);click(467,218);click(275,218)
    click(602,24);move_pointer(session,pointer,center);pointer=center
    if shot("physical-drag-redone")!=dragged:
        raise AssertionError("Redo did not restore the exact completed drag")
    click(602,24);click(467,218);click(85,218)
    click(602,24);move_pointer(session,pointer,center);pointer=center
    if shot("physical-drag-final-restored")!=baseline:
        raise AssertionError("Physical drag recovery changed the original desktop")
    # Magnetic drag remains opt-in. A stationary press is inert; a
    # movement close to the left work-area edge attracts exactly to x=0.
    click(602,24);park_preview()
    snap_default=shot("drag-snap-off")
    verify_text_pixels(snap_default,"organizer-drag-snap-off","DRAG SNAP OFF")
    verify_text_pixels(snap_default,"organizer-drag-strength","SNAP 8 PX")
    click(470,72);park_preview()
    verify_text_pixels(shot("drag-snap-wide"),"organizer-drag-strength","SNAP 16 PX")
    click(470,72);park_preview()
    verify_text_pixels(shot("drag-snap-fine"),"organizer-drag-strength","SNAP 4 PX")
    click(470,72);park_preview()
    verify_text_pixels(shot("drag-snap-standard"),"organizer-drag-strength","SNAP 8 PX")
    click(275,161);park_preview()
    verify_text_pixels(shot("drag-scope-both"),"organizer-drag-scope","SNAP BOTH")
    click(275,179);park_preview()
    verify_text_pixels(shot("drag-scope-area"),"organizer-drag-scope","SNAP AREA")
    click(275,179);park_preview()
    verify_text_pixels(shot("drag-scope-peer"),"organizer-drag-scope","SNAP PEER")
    click(275,179);park_preview()
    verify_text_pixels(shot("drag-scope-restored"),"organizer-drag-scope","SNAP BOTH")
    click(94,179)
    click(275,72);park_preview()
    verify_text_pixels(shot("drag-snap-on"),"organizer-drag-snap-on","DRAG SNAP ON")
    click(602,24);move_pointer(session,pointer,center);pointer=center
    if shot("drag-snap-enabled-inert")!=baseline:
        raise AssertionError("Enabling magnetic drag moved a live window")
    move_pointer(session,center,start_drag);pointer_button(session,start_drag,1)
    pointer_button(session,start_drag,0)
    move_pointer(session,start_drag,center);pointer=center
    if shot("drag-snap-click-inert")!=baseline:
        raise AssertionError("Stationary title press snapped without motion")
    near_edge=(17,74)
    move_pointer(session,center,start_drag);pointer_button(session,start_drag,1)
    move_pointer(session,start_drag,near_edge,buttons=1)
    held_snap=shot("drag-snap-held-cue")
    if color_at(held_snap,1,74)!=bytes((105,216,255)):
        raise AssertionError("Active snap did not render its transient axis cue")
    pointer_button(session,near_edge,0)
    move_pointer(session,near_edge,center);pointer=center
    snapped=shot("drag-snap-exact-edge")
    if color_at(snapped,4,65)!=bytes((255,255,255)):
        raise AssertionError("Magnetic drag did not attract to the exact legal left edge")
    if color_at(snapped,1,74)==bytes((105,216,255)):
        raise AssertionError("Snap cue survived release")
    click(602,24);click(467,218);click(85,218);click(470,218)
    click(275,72);park_preview()
    verify_text_pixels(shot("drag-snap-disabled"),"organizer-drag-snap-off","DRAG SNAP OFF")
    click(602,24);move_pointer(session,pointer,center);pointer=center
    if shot("drag-snap-final-restored")!=baseline:
        raise AssertionError("Magnetic drag recovery failed to restore initial desktop")

    # Optional one-axis motion preserves the other actual capture
    # coordinate even when magnetic attraction is enabled.
    click(602,24);click(275,161);park_preview()
    verify_text_pixels(shot("drag-axis-free"),"organizer-drag-axis","AXIS FREE")
    click(475,179);park_preview()
    verify_text_pixels(shot("drag-axis-x"),"organizer-drag-axis","AXIS X")
    click(94,179);click(275,72);click(602,24)
    move_pointer(session,pointer,center);pointer=center
    axis_near=(17,59)
    move_pointer(session,center,start_drag);pointer_button(session,start_drag,1)
    move_pointer(session,start_drag,axis_near,buttons=1);pointer_button(session,axis_near,0)
    move_pointer(session,axis_near,center);pointer=center
    if color_at(shot("drag-axis-x-edge"),4,76)!=bytes((255,255,255)):
        raise AssertionError("X-only drag did not preserve the initial Y")
    click(602,24);click(467,218);click(85,218);click(470,218)
    click(275,161);click(475,179);park_preview()
    verify_text_pixels(shot("drag-axis-y"),"organizer-drag-axis","AXIS Y")
    click(94,179);click(602,24);move_pointer(session,pointer,center);pointer=center
    move_pointer(session,center,start_drag);pointer_button(session,start_drag,1)
    move_pointer(session,start_drag,axis_near,buttons=1);pointer_button(session,axis_near,0)
    move_pointer(session,axis_near,center);pointer=center
    if color_at(shot("drag-axis-y-edge"),49,49)!=bytes((255,255,255)):
        raise AssertionError("Y-only drag did not preserve the initial X")
    click(602,24);click(467,218);click(85,218);click(470,218)
    click(275,161);click(475,179);park_preview()
    verify_text_pixels(shot("drag-axis-free-restored"),"organizer-drag-axis","AXIS FREE")
    click(94,179);click(275,72);click(602,24)
    move_pointer(session,pointer,center);pointer=center
    if shot("drag-axis-final")!=baseline:
        raise AssertionError("Axis-only drag recovery failed exact baseline")

    # Lock leaves both app clients in place, only blocks captured title
    # motion; the visible title pin is not an input or security boundary.
    click(602,24);click(94,161);click(94,72);park_preview()
    verify_text_pixels(shot("drag-lock-files-on"),"organizer-drag-lock-files-on","FILES LOCKED")
    click(602,24);move_pointer(session,pointer,center);pointer=center
    locked=shot("drag-lock-pin")
    verify_drag_lock_pin(baseline,locked,win_w)
    move_pointer(session,center,start_drag);pointer_button(session,start_drag,1)
    move_pointer(session,start_drag,end_drag,buttons=1);pointer_button(session,end_drag,0)
    move_pointer(session,end_drag,center);pointer=center
    if shot("drag-lock-motion-inert")!=locked:
        raise AssertionError("Locked title moved or focused a different client")
    click(602,24);click(94,161);click(94,72);park_preview()
    verify_text_pixels(shot("drag-lock-files-off"),"organizer-drag-lock-files-off","FILES DRAG ON")
    click(602,24);move_pointer(session,pointer,center);pointer=center
    if shot("drag-lock-restored")!=baseline:
        raise AssertionError("Unlock did not restore exact original desktop")

    # Reset retains one recoverable drag-preference snapshot; resetting
    # or undoing does not replay any actual window placement.
    click(602,24);click(94,161);click(94,72);park_preview()
    verify_text_pixels(shot("drag-reset-ready"),"organizer-drag-reset","RESET DRAG")
    click(475,72);park_preview()
    reset=shot("drag-reset-applied")
    verify_text_pixels(reset,"organizer-drag-reset","UNDO RESET")
    verify_text_pixels(reset,"organizer-drag-lock-files-off","FILES DRAG ON")
    acknowledged_key(session,"ret","desktop Apps keyboard selection acknowledged")
    park_preview()
    undone_reset=shot("drag-reset-undone")
    verify_text_pixels(undone_reset,"organizer-drag-reset","RESET DRAG")
    verify_text_pixels(undone_reset,"organizer-drag-lock-files-on","FILES LOCKED")
    click(475,72);click(602,24);move_pointer(session,pointer,center);pointer=center
    if shot("drag-reset-final")!=baseline:
        raise AssertionError("Reset drag preferences changed a retained client")

    # Consolidated controls expose the same drag preferences without
    # forcing navigation among the three older quick-control pages.
    click(602,24);click(94,161);click(500,296);park_preview()
    settings=shot("drag-settings-default")
    verify_text_pixels(settings,"organizer-title","DRAG SETTINGS")
    for field,label in (("snap-off","DRAG SNAP OFF"),("range","SNAP 8 PX"),("scope","SNAP BOTH"),("axis","AXIS FREE"),("files-free","FILES DRAG ON"),("term-free","TERM DRAG ON")):
        verify_text_pixels(settings,"drag-settings-"+field,label)
    click(275,217);park_preview()
    verify_text_pixels(shot("drag-settings-files-locked"),"drag-settings-files-locked","FILES LOCKED")
    click(475,72);park_preview()
    verify_text_pixels(shot("drag-settings-reset"),"drag-settings-files-free","FILES DRAG ON")
    click(94,72);park_preview()
    verify_text_pixels(shot("drag-settings-return"),"organizer-title","PRECISION MOVE")
    click(602,24);move_pointer(session,pointer,center);pointer=center
    if shot("drag-settings-final")!=baseline:
        raise AssertionError("Consolidated preference controls changed desktop geometry")

    # Dedicated ordinary visibility controls are not a Focus Layout
    # preview. They retain client contents, preserve legal positions,
    # and make both native minimizers keyboard-accessible.
    click(602,24);click(500,296);park_preview()
    visibility=shot("visibility-open")
    verify_text_pixels(visibility,"organizer-title","WINDOW VISIBILITY")
    verify_text_pixels(visibility,"organizer-visibility-files-state","ACTIVE")
    verify_text_pixels(visibility,"organizer-visibility-term-state","VISIBLE")
    click(94,254);park_preview()
    hidden=shot("visibility-files-hidden")
    verify_text_pixels(hidden,"organizer-visibility-files-state","MINIMIZED")
    verify_text_pixels(hidden,"organizer-visibility-term-state","ACTIVE")
    for field,value in (("undo-files","ACTIVE"),("undo-term","VISIBLE"),("redo-files","NONE"),("redo-term","NONE")):
        verify_text_pixels(hidden,"organizer-visibility-"+field,value)
    click(275,72);park_preview()
    undone=shot("visibility-undo")
    verify_text_pixels(undone,"organizer-visibility-files-state","ACTIVE")
    verify_text_pixels(undone,"organizer-visibility-history-status","VISIBILITY UNDONE")
    for field,value in (("undo-files","NONE"),("undo-term","NONE"),("redo-files","MINIMIZED"),("redo-term","ACTIVE")):
        verify_text_pixels(undone,"organizer-visibility-"+field,value)
    acknowledged_key(session,"ret","desktop Apps keyboard selection acknowledged")
    park_preview()
    redone=shot("visibility-redo")
    verify_text_pixels(redone,"organizer-visibility-files-state","MINIMIZED")
    verify_text_pixels(redone,"organizer-visibility-history-status","VISIBILITY REDONE")
    click(275,254);park_preview()
    restored_files=shot("visibility-files-restored")
    verify_text_pixels(restored_files,"organizer-visibility-files-state","ACTIVE")
    click(94,217);park_preview()
    hidden_term=shot("visibility-term-hidden")
    verify_text_pixels(hidden_term,"organizer-visibility-term-state","MINIMIZED")
    click(495,217);park_preview()
    both=shot("visibility-both-restored")
    verify_text_pixels(both,"organizer-visibility-files-state","ACTIVE")
    verify_text_pixels(both,"organizer-visibility-term-state","VISIBLE")
    click(94,72);click(602,24)
    move_pointer(session,pointer,center);pointer=center
    if shot("visibility-final")!=baseline:
        raise AssertionError("Visibility controls failed to restore the exact retained desktop")

    # Independent native Focus Layout route: pinned extents and client
    # contents stay intact, and neither review nor cancel changes focus.
    pointer=center
    isolated=len(session.output)
    focus_center=f"{(width-win_w)//2} X {48+(height-90-win_h)//2}"
    original_term=f"{tx} X {ty}"
    click(602,24);click(94,72);park_preview()
    verify_text_pixels(shot("focus-layout-home"),"organizer-title","FOCUS LAYOUT")
    click(278,255);park_preview()
    review=shot("focus-layout-terminal-review")
    for field,value in (("files-live","45 X 75"),("term-live",original_term),("files-next","45 X 75"),
                        ("term-next",focus_center),("files-state","HIDDEN"),("term-state","ACTIVE"),
                        ("status","REVIEW BEFORE APPLY")):
        verify_text_pixels(review,"organizer-focus-"+field,value)
    verify_text_pixels(review,"desktop-active-app","FILES ACTIVE")
    click(94,72);click(602,24)
    move_pointer(session,pointer,center);pointer=center
    if shot("focus-layout-cancelled")!=baseline:
        raise AssertionError("Focus Layout preview or cancel changed live window geometry")
    click(602,24);click(94,72);click(278,255);click(278,72);park_preview()
    applied=shot("focus-layout-terminal-applied")
    verify_text_pixels(applied,"desktop-active-app","TERMINAL ACTIVE")
    verify_text_pixels(applied,"organizer-focus-term-live",focus_center)
    verify_text_pixels(applied,"organizer-focus-term-next",original_term)
    verify_text_pixels(applied,"organizer-focus-status","SWITCH OR RESTORE")
    # Switch focus within the existing session without replacing the
    # original geometry reference. Preview/cancel leaves Terminal focused.
    click(94,255);park_preview()
    switch=shot("focus-layout-switch-review")
    verify_text_pixels(switch,"desktop-active-app","TERMINAL ACTIVE")
    for field,value in (("files-live","45 X 75"),("term-live",focus_center),("files-next",focus_center),
                        ("term-next",original_term),("files-state","ACTIVE"),("term-state","HIDDEN"),
                        ("status","REVIEW SWITCH")):
        verify_text_pixels(switch,"organizer-focus-"+field,value)
    click(470,72);park_preview()
    verify_text_pixels(shot("focus-layout-restore-blocked-by-review"),"organizer-focus-status","REVIEW SWITCH")
    click(470,255);park_preview()
    verify_text_pixels(shot("focus-layout-inline-review-cancel"),"organizer-focus-status","SWITCH OR RESTORE")
    click(94,255)
    click(94,72);click(94,72);park_preview()
    canceled=shot("focus-layout-switch-cancelled")
    verify_text_pixels(canceled,"desktop-active-app","TERMINAL ACTIVE")
    verify_text_pixels(canceled,"organizer-focus-term-live",focus_center)
    click(94,255);click(278,72);park_preview()
    switched=shot("focus-layout-switch-files")
    verify_text_pixels(switched,"desktop-active-app","FILES ACTIVE")
    verify_text_pixels(switched,"organizer-focus-files-live",focus_center)
    verify_text_pixels(switched,"organizer-focus-term-live",original_term)
    click(278,255);click(278,72);park_preview()
    again=shot("focus-layout-switch-terminal")
    verify_text_pixels(again,"desktop-active-app","TERMINAL ACTIVE")
    verify_text_pixels(again,"organizer-focus-term-live",focus_center)
    acknowledged_key(session,"ret","desktop Apps keyboard selection acknowledged")
    park_preview()
    restored=shot("focus-layout-exact-restored")
    verify_text_pixels(restored,"desktop-active-app","FILES ACTIVE")
    verify_text_pixels(restored,"organizer-focus-files-live","45 X 75")
    verify_text_pixels(restored,"organizer-focus-term-live",original_term)
    click(94,255);park_preview()
    verify_text_pixels(shot("focus-layout-files-review"),"organizer-focus-term-state","HIDDEN")
    click(278,72);park_preview()
    verify_text_pixels(shot("focus-layout-files-applied"),"organizer-focus-files-live",focus_center)
    # The live status tray exposes the retained reference and can open the
    # same review directly from Window Details, without restoring or moving.
    click(602,24);click(width-90,height-22);park_preview()
    status_focus=shot("focus-layout-status-ready")
    verify_text_pixels(status_focus,"status-tray-title","DESKTOP STATUS")
    verify_text_pixels(status_focus,"status-tray-detail","FOCUS RESTORE READY",(0,69))
    panel=width-434
    click(panel+42,height-228);park_preview()
    verify_text_pixels(shot("focus-layout-status-windows"),"status-tray-title","WINDOW DETAILS")
    click(panel+242,height-228);park_preview()
    verify_text_pixels(shot("focus-layout-status-held"),"status-tray-badge","HELD")
    click(panel+242,height-265);park_preview()
    reopened=shot("focus-layout-status-reopened")
    verify_text_pixels(reopened,"organizer-title","FOCUS LAYOUT")
    verify_text_pixels(reopened,"desktop-active-app","FILES ACTIVE")
    verify_text_pixels(reopened,"organizer-focus-files-live",focus_center)
    verify_text_pixels(reopened,"organizer-focus-status","SWITCH OR RESTORE")
    click(278,255);click(94,72);park_preview()
    returned_status=shot("focus-layout-return-held-status")
    verify_text_pixels(returned_status,"status-tray-title","WINDOW DETAILS")
    verify_text_pixels(returned_status,"status-tray-badge","HELD")
    verify_text_pixels(returned_status,"desktop-active-app","FILES ACTIVE")
    click(panel+242,height-265);click(470,72);click(602,24)
    move_pointer(session,pointer,center);pointer=center
    if shot("focus-layout-baseline-restored")!=baseline:
        raise AssertionError("Focus Layout restore did not recover exact original visible layout")
    if any(marker.encode() in session.output[isolated:] for marker in (ACK,NAMED_COMMIT,COMMITTED,READBACK,SHUTDOWN)):
        raise AssertionError("Focus Layout leaked input or storage/power action")


def exercise_session_controls(session: QemuSession, folder: Path, size: tuple[int, int]) -> None:
    _, height = size
    opened = "desktop Session controls opened"
    routed = "desktop Session controls input acknowledged"

    def key(name: str) -> None:
        if name in ("shift-r", "shift-s"):
            start = len(session.output)
            session.hmp(f"sendkey {name} 80")
            session.until(routed, 20, since=start)
        else:
            acknowledged_key(session, name, routed)
        session.drain_serial(0.1)

    width, _ = size
    center, dock = (width // 2, height // 2), (60, height - 25)
    acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
    acknowledged_key(session, "ret")
    acknowledged_key(session, "c")
    baseline = session.shot(folder / "desktop-0-session-pending-editor.ppm")
    move_pointer(session, center, dock)
    pointer_button(session, dock, 1)
    pointer_button(session, dock, 0)
    move_pointer(session, dock, center)
    isolated = len(session.output)
    acknowledged_key(session, "j", opened)
    session.shot(folder / "desktop-0-session-menu.ppm")
    key("tab")
    key("tab")
    key("ret")  # End Session prompt.
    prompt = session.shot(folder / "desktop-0-session-default-cancel.ppm")
    if not launcher_has_focus(prompt, 40, height - 164):
        raise AssertionError("The native confirmation did not focus Cancel by default")
    no_power = len(session.output)
    for name in ("p", "q", "shift-r", "shift-s"):
        key(name)  # P before Y, and pre-existing legacy power keys, stay inert in the panel.
    if SHUTDOWN.encode() in session.output[no_power:]:
        raise AssertionError("Direct or unarmed power input escaped the session panel")
    if session.shot(folder / "desktop-0-session-unarmed.ppm") != prompt:
        raise AssertionError("An unarmed power key changed the confirmation state")
    key("y")
    key("y")
    armed = session.shot(folder / "desktop-0-session-armed.ppm")
    if armed == prompt:
        raise AssertionError("Arming the separate approval did not update the native prompt")
    key("ret")  # A repeated Enter still cancels; it never submits the approval.
    canceled = session.shot(folder / "desktop-0-session-canceled.ppm")
    if canceled == armed or SHUTDOWN.encode() in session.output[no_power:]:
        raise AssertionError("Cancel did not leave the armed prompt safely")

    pointer = center
    def click(target: tuple[int, int]) -> None:
        nonlocal pointer
        move_pointer(session, pointer, target)
        pointer_button(session, target, 1)
        pointer_button(session, target, 0)
        pointer = target

    def guide_frame(name: str, title: str) -> tuple[int, int, bytes]:
        f = session.shot(folder / f"desktop-0-session-guide-{name}.ppm")
        x, y, span = 36, height - 292, 12 * len(title)
        ink = bytes((38, 53, 80))
        for dy in range(14):
            for dx in range(span):
                i, local = divmod(dx, 12)
                lit = local < 10 and GLYPHS[title[i]][dy // 2] & (1 << (4 - local // 2))
                if (color_at(f, x + dx, y + dy) == ink) != bool(lit):
                    raise AssertionError(f"session guide did not show {title!r}")
        return f

    click((270, height - 190))
    guide_frame("home", "SESSION POWER GUIDE")
    click((180, height - 175))
    guide_frame("end", "END SESSION GUIDE")
    key("backspace")
    guide_frame("back", "SESSION POWER GUIDE")
    click((180, height - 75))
    info = guide_frame("input", "INPUT SAFETY")
    key("y")
    key("p")  # Reading guidance must not arm or approve anything.
    if guide_frame("input-no-submit", "INPUT SAFETY") != info:
        raise AssertionError("Guide input changed the panel or leaked into an app")
    key("backspace")
    key("backspace")
    click((180, height - 155))  # End Session
    key("y")
    click((180, height - 82))  # Disarm is deliberately away from the old Arm hit.
    move_pointer(session, pointer, center)
    pointer = center
    disarmed = session.shot(folder / "desktop-0-session-explicitly-disarmed.ppm")
    if not launcher_has_focus(disarmed, 40, height - 164):
        raise AssertionError("Disarming did not restore Cancel focus")
    key("p")
    if session.shot(folder / "desktop-0-session-disarmed-blocks-submit.ppm") != disarmed:
        raise AssertionError("P did not remain inert after Disarm")
    key("ret")
    key("a")
    acknowledged_key(session, "q", "desktop Session trailing power key ignored")
    if ACK.encode() in session.output[isolated:]:
        raise AssertionError("Session confirmation or dismissal forwarded input into Terminal")
    restored = session.shot(folder / "desktop-0-session-editor-restored.ppm")
    before_x, before_y, span = text_field_bounds(baseline, "terminal")
    region = (before_x, before_y, before_x + span, before_y + 14)
    if (text_field_bounds(restored, "terminal") != (before_x, before_y, span) or
            frame_region(restored, region) != frame_region(baseline, region)):
        raise AssertionError("Cancel did not preserve the pending native Terminal line")
    acknowledged_key(session, "tab")  # Explicitly discard the pending test line.
    acknowledgment = "R031.1 user switched to Files app"
    acknowledged_key(session, "1", acknowledgment)  # Restore the legacy path.
    verify_crystal_light(session.shot(folder / "desktop-0-session-returned.ppm"))


def end_session_with_confirmation(session: QemuSession) -> int:
    routed = "desktop Session controls input acknowledged"
    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    acknowledged_key(session, "j", "desktop Session controls opened")
    for name in ("tab", "tab", "ret", "y"):
        acknowledged_key(session, name, routed)
        session.drain_serial(0.1)
    start = acknowledged_key(session, "p", SHUTDOWN)
    session.until("desktop Session action explicitly approved", 20, since=start)
    return start


def exercise_desktop_settings(session: QemuSession, folder: Path, size: tuple[int, int]) -> None:
    width, height = size
    center = (width // 2, height // 2)
    pointer = center

    def click(target: tuple[int, int]) -> None:
        nonlocal pointer
        move_pointer(session, pointer, target)
        pointer_button(session, target, 1)
        pointer_button(session, target, 0)
        pointer = target

    def shot(label: str) -> tuple[int, int, bytes]:
        return session.shot(folder / f"desktop-0-settings-{label}.ppm")

    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    acknowledged_key(session, "g", "desktop Settings opened")
    home = shot("home")
    verify_text_pixels(home, "settings-title", "SETTINGS")
    # The Accessibility action's horizontal arms occupy pixels 1 through 10.
    setting_icon = [color_at(home, 328 + i, height - 237) for i in range(12)]
    title_bg, title_ink = bytes((215, 224, 255)), bytes((38, 53, 80))
    if setting_icon != [title_bg] + [title_ink] * 10 + [title_bg]:
        raise AssertionError("Settings lost the native Accessibility cue")

    click((90, height - 58))  # Settings → About IndianOS.
    move_pointer(session, pointer, center)
    pointer = center
    about = shot("about-indianos")
    verify_text_pixels(about, "settings-title", "ABOUT INDIANOS")
    verify_text_pixels(about, "settings-title", "INDIANOS HOME CANVAS", (6, 32))
    verify_text_pixels(about, "settings-title", f"{width} X {height}", (102, 105))
    verify_text_pixels(about, "settings-title", "BACK TO SETTINGS", (6, 218))

    acknowledged_key(session, "tab", "desktop Apps keyboard focus advanced")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    scope = shot("about-release-scope")
    verify_text_pixels(scope, "settings-title", "RELEASE SCOPE")
    verify_text_pixels(scope, "settings-title", "LAPTOPS NOT QUALIFIED", (6, 55))
    verify_text_pixels(scope, "settings-title", "FILES IS READ ONLY", (6, 78))
    verify_text_pixels(scope, "settings-title", "BACK TO ABOUT", (6, 218))

    click((90, height - 58))  # Release Scope → About.
    move_pointer(session, pointer, center)
    pointer = center
    verify_text_pixels(shot("about-return-overview"), "settings-title", "ABOUT INDIANOS")
    click((90, height - 93))  # About → Desktop Help.
    move_pointer(session, pointer, center)
    pointer = center
    support = shot("about-desktop-help")
    verify_text_pixels(support, "settings-title", "DESKTOP HELP")
    verify_text_pixels(support, "settings-title", "CHOOSE A TOPIC BELOW", (6, 57))
    verify_text_pixels(support, "settings-title", "BACK TO ABOUT", (6, 218))
    click((90, height - 92))  # Desktop Help → existing Display Settings.
    move_pointer(session, pointer, center)
    pointer = center
    verify_text_pixels(shot("about-help-display"), "settings-title", "DISPLAY AND WINDOWS")
    click((90, height - 92))  # Display's normal Back to Settings.
    move_pointer(session, pointer, center)
    pointer = center
    verify_text_pixels(shot("about-return-settings"), "settings-title", "SETTINGS")
    # Reopen before the legacy Settings keyboard test, which starts unfocused.
    acknowledged_key(session, "a", "desktop Settings closed")
    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    acknowledged_key(session, "g", "desktop Settings opened")
    home = shot("home-after-about")
    verify_text_pixels(home, "settings-title", "SETTINGS")
    since = len(session.output)
    session.hmp("sendkey q 80")
    session.drain_serial(0.15)
    if shot("input-isolated") != home or any(marker.encode() in session.output[since:]
                                            for marker in (ACK, SHUTDOWN)):
        raise AssertionError("Settings allowed a key through to the shell or Terminal")
    acknowledged_key(session, "tab", "desktop Apps keyboard focus advanced")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    verify_text_pixels(shot("accessibility"), "settings-title", "ACCESSIBILITY")

    click((115, height - 237))  # Larger pointer, without moving its hotspot.
    move_pointer(session, pointer, center)
    pointer = center
    expanded = shot("large-pointer")
    if (color_at(expanded, center[0] + 12, center[1]) != bytes((247, 159, 60)) or
            color_at(expanded, *center) != bytes((255, 255, 255))):
        raise AssertionError("The accessibility cursor lost its size or hotspot")
    click((115, height - 200))  # Monochrome pointer.
    move_pointer(session, pointer, center)
    pointer = center
    if color_at(shot("mono-pointer"), center[0] + 12, center[1]) != bytes((255, 255, 255)):
        raise AssertionError("Monochrome pointer did not remove the accent color")
    click((115, height - 163))  # High contrast shell.
    if color_at(shot("high-contrast"), width - 6, 4) != bytes((10, 12, 18)):
        raise AssertionError("High contrast did not alter the shell")
    click((115, height - 127))  # Strong focus bands.
    acknowledged_key(session, "tab", "desktop Apps keyboard focus advanced")
    strong = shot("strong-focus")
    if (color_at(strong, 120, height - 247) != bytes((247, 159, 60)) or
            color_at(strong, 120, height - 246) != bytes((16, 19, 28))):
        raise AssertionError("Strong focus bands did not mark the keyboard choice")
    # Status tray previously painted white text over the light HC border
    # token. Verify its dark interior and the same strong focus treatment.
    acknowledged_key(session, "a", "desktop Settings closed")
    click((width - 100, 18))
    acknowledged_key(session, "tab", "desktop Apps keyboard focus advanced")
    move_pointer(session, pointer, (width // 2, height - 12))
    pointer = (width // 2, height - 12)
    status_hc = shot("status-tray-high-contrast")
    sx = width - 434 + 12
    if (color_at(status_hc, sx + 190, 240) != bytes((22, 28, 36)) or
            color_at(status_hc, sx + 90, 220) != bytes((247, 159, 60)) or
            color_at(status_hc, sx + 90, 221) != bytes((16, 19, 28))):
        raise AssertionError("Status tray did not honor actual High Contrast and Strong Focus")
    click((width - 100, 18))
    click((460, height - 25))
    click((115, height - 237))
    click((115, height - 91))   # Flat wallpaper.
    flat = shot("flat-wallpaper")
    if color_at(flat, width - 5, 55) != color_at(flat, width - 5, height - 55):
        raise AssertionError("Flat wallpaper retained a gradient")
    click((240, height - 57))   # Reset accessibility options independently.
    reset = shot("reset")
    if (color_at(reset, width - 6, 4) != bytes((247, 249, 255)) or
            color_at(reset, width - 5, 55) == color_at(reset, width - 5, height - 55)):
        raise AssertionError("Reset did not restore ordinary chrome and wallpaper")
    # Access Tools preserve the same live compositor and pointer hotspot.
    click((275, height - 274))
    verify_text_pixels(shot("access-tools"), "settings-title", "ACCESS TOOLS")
    click((110, height - 124))  # Reading Aids on Access Tools.
    verify_text_pixels(shot("reading-aids"), "settings-title", "READING AIDS")
    click((110, height - 242))
    verify_text_pixels(shot("desktop-readability"), "settings-title", "DESKTOP READABILITY")
    click((110, height - 211))  # Contrast only for the top bar.
    if color_at(shot("reading-top-contrast"), width - 6, 4) != bytes((10, 12, 18)):
        raise AssertionError("Reading aids did not change the real top-bar color")
    click((110, height - 55))   # Back to Reading Aids.
    click((272, height - 87))   # Undo just the reading aid.
    if color_at(shot("reading-undo"), width - 6, 4) != bytes((247, 249, 255)):
        raise AssertionError("Reading undo did not restore the previous exact top color")
    click((110, height - 213))  # Window Elements.
    verify_text_pixels(shot("window-readability"), "settings-title", "WINDOW READABILITY")
    click((110, height - 116))  # Files breadcrumb contrast.
    if color_at(shot("reading-files-breadcrumb"), 60, 125) != bytes((12, 22, 35)):
        raise AssertionError("Files breadcrumb did not switch to the readable palette")
    click((110, height - 55))
    click((110, height - 55))   # Reset only reading aids.
    if color_at(shot("reading-reset"), 60, 125) != bytes((228, 236, 251)):
        raise AssertionError("Reading reset did not restore the Files breadcrumb")
    # Reading presets now review all ten exact reading-only flags before Apply.
    click((110, height - 179))  # Shell Clarity.
    target_reading = (width-90, height//2)
    move_pointer(session, pointer, target_reading)
    pointer = target_reading
    for group, title, statuses in (
        (0, "DESKTOP AIDS", ("OFF > OFF","OFF > ON","OFF > ON","OFF > ON")),
        (1, "MENU AND TITLE AIDS", ("OFF > ON","OFF > OFF","OFF > OFF","OFF > OFF")),
        (2, "WINDOW AIDS", ("OFF > OFF","OFF > OFF")),
    ):
        reviewed = shot(f"reading-preset-review-{group+1}")
        verify_text_pixels(reviewed, "settings-title", "READING REVIEW")
        verify_text_pixels(reviewed, "access-preset-name", "SHELL CLARITY")
        verify_text_pixels(reviewed, "access-preset-group", title)
        verify_text_pixels(reviewed, "access-preset-page", f"{group+1}/3")
        for slot,status in enumerate(statuses):
            verify_text_pixels(reviewed, f"access-preset-state-{slot}", status)
        if color_at(reviewed,width-6,4)!=bytes((247,249,255)):
            raise AssertionError("Reading review changed actual top bar before Apply")
        if group<2:
            click((270,height-107))
    click((105,height-68))
    canceled=shot("reading-preset-canceled")
    verify_text_pixels(canceled,"settings-title","READING AIDS")
    if color_at(canceled,width-6,4)!=bytes((247,249,255)):
        raise AssertionError("Cancel changed reading aids")
    click((110,height-179))
    click((270,height-68))
    applied=shot("reading-preset-applied")
    verify_text_pixels(applied,"settings-title","READING AIDS")
    if color_at(applied,width-6,4)!=bytes((10,12,18)):
        raise AssertionError("Explicit Shell Clarity did not affect the live top bar")
    click((272,height-87))
    if color_at(shot("reading-preset-undone"),width-6,4)!=bytes((247,249,255)):
        raise AssertionError("Reading preset undo did not restore exact prior top bar")
    click((272,height-87))
    redo=shot("reading-preset-redo-review")
    verify_text_pixels(redo,"settings-title","READING REDO")
    verify_text_pixels(redo,"access-preset-name","REDO AIDS")
    verify_text_pixels(redo,"access-preset-state-1","OFF > ON")
    if color_at(redo,width-6,4)!=bytes((247,249,255)):
        raise AssertionError("Reading redo review changed live top bar")
    click((105,height-68))
    verify_text_pixels(shot("reading-preset-redo-canceled"),"settings-title","READING AIDS")
    click((272,height-87));click((270,height-68))
    if color_at(shot("reading-preset-redone"),width-6,4)!=bytes((10,12,18)):
        raise AssertionError("Reading redo did not restore exact applied flags")
    click((272,height-87))
    if color_at(shot("reading-preset-redo-undone"),width-6,4)!=bytes((247,249,255)):
        raise AssertionError("Reading redo was not independently reversible")

    # A five-flag real preset is one accepted change, with a two-page
    # read-only exact history inspection, not five fabricated input events.
    click((110,height-148))  # Window Clarity.
    click((270,height-68))   # Explicitly apply.
    acknowledged_key(session, "a", "desktop Settings closed")
    panel = width - 434
    status = (width - 90, 22)
    click(status)
    click((panel+78,339))
    click((panel+78,339))
    reading_history = shot("reading-session-change")
    verify_text_pixels(reading_history, "status-tray-detail", "1 VISUAL AIDS CHANGED")
    click((panel+247,262))
    page1=shot("reading-session-aids-first")
    verify_session_entry_title(page1, reading_history, "AIDS 1 OF 2", 1)
    for row,label in enumerate(("TITLE CONTRAST OFF TO ON", "BOLD TITLES OFF TO ON",
                                "TITLE BUTTON EDGE OFF TO ON", "WINDOW EDGE OFF TO ON")):
        verify_text_pixels(page1, "status-tray-detail-wide", label, (0,row*23))
    click((panel+247,262))
    page2=shot("reading-session-aids-second")
    verify_session_entry_title(page2, reading_history, "AIDS 2 OF 2", 1)
    verify_text_pixels(page2, "status-tray-detail-wide", "FILES PATH CONTRAST OFF TO ON")
    click((panel+78,262))
    verify_session_entry_title(shot("reading-session-aids-return"), reading_history, "AIDS 1 OF 2", 1)
    click(status)
    click((460,height-25))
    click((115,height-237))
    click((275,height-274))
    click((110,height-124))
    click((272,height-87))  # restore reading flags via existing explicit undo
    if color_at(shot("reading-session-aids-restored"),60,125)!=bytes((228,236,251)):
        raise AssertionError("History inspection or explicit undo changed the restored Files canvas")
    click((104, height - 87))   # Back to Access Tools.
    click((110, height - 237))
    verify_text_pixels(shot("pointer-aids"), "settings-title", "POINTER AIDS")
    click((110, height - 242))  # Locator on.
    target = (width - 100, height // 2 - 25)
    move_pointer(session, pointer, target)
    pointer = target
    locator = shot("locator")
    if (color_at(locator, target[0] - 21, target[1] - 22) != bytes((247, 159, 60)) or
            color_at(locator, *target) != bytes((255, 255, 255))):
        raise AssertionError("Cursor locator did not follow the real pointer hotspot")
    click((220, height - 55))  # Reset only pointer aids.
    move_pointer(session, pointer, target)
    pointer = target
    if color_at(shot("locator-reset"), target[0] - 21, target[1] - 22) == bytes((247, 159, 60)):
        raise AssertionError("Pointer-only reset left the previous locator visible")
    click((72, height - 55))
    click((110, height - 200))
    verify_text_pixels(shot("focus-and-labels"), "settings-title", "FOCUS AND LABELS")
    click((110, height - 242))  # Focus outline.
    click((110, height - 118))  # Cool accent.
    acknowledged_key(session, "tab", "desktop Apps keyboard focus advanced")
    focus = shot("cool-focus-outline")
    if (color_at(focus, 120, height - 253) != bytes((105, 216, 255)) or
            color_at(focus, 120, height - 230) != bytes((105, 216, 255))):
        raise AssertionError("Keyboard focus outline did not show both edges")
    click((110, height - 149))  # Large labels across native surfaces.
    acknowledged_key(session, "a", "desktop Settings closed")
    # The window chooser must use the same enlarged text and focus aids,
    # including the actual lower area of its newly enlarged hitboxes.
    park=(width//2,height-12)
    move_pointer(session,pointer,park)
    pointer=park
    acknowledged_key(session,"tab","desktop Window Switcher opened")
    large_chooser=shot("window-switcher-large-labels")
    verify_large_window_switcher(large_chooser)
    verify_switcher_cancel_button(large_chooser,large=True)
    verify_text_pixels(large_chooser,"desktop-active-app","FILES ACTIVE")
    click(((width-432)//2+370,(height-204)//2+20))
    verify_text_pixels(shot("window-switcher-large-pointer-canceled"),"desktop-active-app","FILES ACTIVE")
    acknowledged_key(session,"tab","desktop Window Switcher opened")
    click(((width-432)//2+100,(height-204)//2+149))
    verify_text_pixels(shot("window-switcher-large-pointer-activated"),"desktop-active-app","TERMINAL ACTIVE")
    acknowledged_key(session,"1","R031.1 user switched to Files app")
    # Verify enlarged consent text with the same real guest keyboard and
    # pointer routes. Never submit power here; Cancel remains the default.
    acknowledged_key(session,"a","R031.1 application launcher OPEN")
    acknowledged_key(session,"j","desktop Session controls opened")
    routed="desktop Session controls input acknowledged"
    no_power=len(session.output)
    def session_screen(name):
        nonlocal pointer
        move_pointer(session,pointer,park)
        pointer=park
        return shot("session-large-"+name)
    verify_large_session(session_screen("menu"),"menu")
    click((180,height-155))
    verify_large_session(session_screen("confirm"),"confirm")
    acknowledged_key(session,"p",routed)
    verify_large_session(session_screen("unarmed"),"confirm")
    acknowledged_key(session,"y",routed)
    verify_large_session(session_screen("armed"),"armed")
    click((180,height-82))
    acknowledged_key(session,"p",routed)
    verify_large_session(session_screen("disarmed"),"confirm")
    click((180,height-150))
    click((270,height-190));click((180,height-75))
    guide=session_screen("guide")
    verify_large_session(guide,"guide")
    for k in ("y","p"):
        acknowledged_key(session,k,routed)
    if session_screen("guide-inert")!=guide or SHUTDOWN.encode() in session.output[no_power:]:
        raise AssertionError("Accessible guide or disarmed session submitted power")
    acknowledged_key(session,"a",routed)
    # The existing appearance inspector must respect Large Labels too. Open
    # through authenticated keyboard navigation and inspect the enlarged role
    # targets using real pointer input (not an alternate renderer).
    acknowledged_key(session,"a","R031.1 application launcher OPEN")
    for _ in range(3):
        acknowledged_key(session,"up","desktop Apps keyboard focus advanced")
    acknowledged_key(session,"ret","desktop Apps keyboard selection acknowledged")
    acknowledged_key(session,"up","desktop Apps keyboard focus advanced")
    acknowledged_key(session,"ret","desktop Apps keyboard selection acknowledged")
    acknowledged_key(session,"up","desktop Apps keyboard focus advanced")
    acknowledged_key(session,"ret","desktop Apps keyboard selection acknowledged")
    move_pointer(session,pointer,park);pointer=park
    contrast=shot("contrast-review-large")
    contrast_fields=[(42,249,120,"TOKENS"),(42,226,120,"MIN 4.50"),
                     (166,249,90,"BASE"),(264,249,90,"NEXT"),
                     (166,226,90,"LIGHT"),(264,226,90,"DARK")]
    for i,(base,next_value) in enumerate((("11.68P","15.17P"),("10.87P","13.53P"),
                                          ("09.37P","09.63P"),("10.48P","12.15P"),("08.29P","07.55P"))):
        contrast_fields.extend(((166,203-24*i,90,base),(264,203-24*i,90,next_value)))
    verify_large_native_fields(contrast,contrast_fields)
    click((84,height-184))
    move_pointer(session,pointer,park);pointer=park
    shell_detail=shot("contrast-shell-large")
    verify_large_native_fields(shell_detail,((42,254,70,"ROLE"),(125,254,220,"SHELL"),
        (42,229,145,"LIGHT"),(205,229,145,"DARK"),(42,164,145,"INK 263550"),
        (205,164,145,"INK ECF6FF"),(42,141,145,"FILL F7F9FF"),(205,141,145,"FILL 141E34"),
        (42,118,145,"11.68P"),(205,118,145,"15.17P"),
        (42,94,306,"TOKEN 4.50 P PASS F FAIL")))
    if color_at(shell_detail,43,height-201)!=bytes((247,249,255)) or color_at(shell_detail,206,height-201)!=bytes((20,30,52)):
        raise AssertionError("Enlarged contrast detail changed the actual token samples")
    acknowledged_key(session,"tab","desktop Apps keyboard focus advanced")
    acknowledged_key(session,"ret","desktop Apps keyboard selection acknowledged")
    click((84,height-89))
    move_pointer(session,pointer,park);pointer=park
    action_detail=shot("contrast-action-large")
    verify_large_native_fields(action_detail,((125,254,220,"ACTION"),(42,118,145,"08.29P"),(205,118,145,"07.55P")))
    click((84,height-57))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("contrast-large-returned"),contrast_fields)
    click((270,height-57))
    move_pointer(session,pointer,park);pointer=park
    summary=shot("contrast-summary-large")
    verify_large_native_fields(summary,((42,180,145,"5/5"),(205,180,145,"5/5"),
        (42,134,145,"ACTION"),(205,134,145,"ACTION"),(42,111,145,"08.29P"),(205,111,145,"07.55P"),
        (42,90,306,"TOKENS ONLY MIN 4.50")))
    click((296,height-57))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("contrast-summary-next-detail-large"),
        ((125,254,220,"ACTION"),(42,118,145,"08.29P"),(205,118,145,"07.55P")))
    click((185,height-57))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("contrast-summary-step-previous"),((125,254,220,"INACTIVE"),))
    click((296,height-57))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("contrast-summary-step-next"),((125,254,220,"ACTION"),))
    click((84,height-57))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("contrast-summary-next-return-large"),((205,134,145,"ACTION"),))
    click((84,height-57))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("contrast-summary-large-returned"),contrast_fields)
    click((190,height-57))
    move_pointer(session,pointer,park);pointer=park
    delta=shot("contrast-delta-large")
    fields=[(42,249,306,"NEXT MINUS BASE")]
    for i,(role,value) in enumerate(zip(("SHELL","DOCK","ACTIVE","INACTIVE","ACTION"),("UP 03.49","UP 02.66","UP 00.26","UP 01.67","DN 00.74"))):
        fields.extend(((42,203-23*i,120,role),(168,203-23*i,96,value),(266,203-23*i,82,"SAME")))
    verify_large_native_fields(delta,fields)
    click((84,height-57))
    acknowledged_key(session,"a","R031.1 application launcher CLOSED")
    verify_crystal_light(shot("contrast-large-unchanged"))
    # Style Studio keeps every enlarged control independently clickable.
    acknowledged_key(session,"a","R031.1 application launcher OPEN")
    for _ in range(3):
        acknowledged_key(session,"up","desktop Apps keyboard focus advanced")
    acknowledged_key(session,"ret","desktop Apps keyboard selection acknowledged")
    acknowledged_key(session,"up","desktop Apps keyboard focus advanced")
    acknowledged_key(session,"ret","desktop Apps keyboard selection acknowledged")
    move_pointer(session,pointer,park);pointer=park
    verify_large_theme_compare(shot("theme-large-baseline"),False)
    click((100,height-143))
    move_pointer(session,pointer,park);pointer=park
    verify_large_theme_compare(shot("theme-large-preview"),True)
    click((100,height-143))
    move_pointer(session,pointer,park);pointer=park
    verify_large_theme_compare(shot("theme-large-stopped"),False)
    click((245,height-102))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("style-large-baseline"),((42,254,145,"FOCUS ACCENT"),
        (205,254,145,"WALLPAPER"),(65,231,120,"AMBER"),(205,231,100,"GRADIENT"),(310,231,42,"1/5")))
    click((245,height-168))
    for _ in range(3):click((100,height-142))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("style-large-horizon"),((65,231,120,"MINT"),(205,231,100,"HORIZON"),(310,231,42,"4/5")))
    click((245,height-194));click((100,height-90))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("style-large-return"),((65,231,120,"MINT"),(205,231,100,"HORIZON"),(310,231,42,"4/5")))
    click((245,height-64))
    click((245,height-157));click((100,height-157))
    move_pointer(session,pointer,park);pointer=park
    verify_large_theme_gallery(shot("gallery-large-focus"),False)
    click((100,height-130))
    move_pointer(session,pointer,park);pointer=park
    verify_large_theme_gallery(shot("gallery-large-live"),True)
    click((100,height-130));click((100,height-102))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("gallery-large-return"),((65,231,120,"MINT"),(205,231,100,"HORIZON"),(310,231,42,"4/5")))
    # Workshop earlier restored A and explicitly cleared B. Inspect that
    # same shelf without capturing, undoing or applying any recipe.
    click((100,height-64));click((245,height-194))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("recipe-large-recovery"),((42,249,145,"UNDO SLOTS"),(205,249,145,"REDO SLOTS"),
        (66,226,121,"LIGHT"),(66,203,121,"DARK"),(205,226,145,"NONE")))
    click((100,height-103))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("recipe-large-compare"),((42,249,145,"SLOT A"),(205,249,145,"SLOT B"),
        (42,226,145,"LIGHT"),(205,226,145,"NONE"),(42,111,145,"APPLIED")))
    click((245,height-70))
    move_pointer(session,pointer,park);pointer=park
    rgb=shot("recipe-large-tokens")
    for i,a in enumerate(("DBE7FC","F6E9F8","F7F9FF","ECF1FD","534191","F79F3C")):
        verify_large_native_fields(rgb,((162,230-24*i,90,a),(264,230-24*i,90,"NONE")))
    click((100,height-70));click((100,height-70));click((100,height-130));click((100,height-194))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("recipe-large-return"),((65,231,120,"MINT"),(205,231,100,"HORIZON"),(310,231,42,"4/5")))
    click((100,height-90))
    acknowledged_key(session,"a","R031.1 application launcher CLOSED")
    verify_crystal_light(shot("style-large-canceled"))
    # Long indexed keywords must stay readable without executing the route.
    acknowledged_key(session,"a","R031.1 application launcher OPEN")
    acknowledged_key(session,"s","desktop Apps search opened")
    click((260,height-240))
    for char in "converter":
        acknowledged_key(session,char,"desktop Apps search query acknowledged")
    click((285,height-57))
    click((100,height-208))
    move_pointer(session,pointer,park);pointer=park
    review=shot("command-review-large-keywords")
    verify_large_native_fields(review,((42,249,306,"CONVERTER"),(42,225,306,"OPENS VIEW ONLY"),
        (164,201,184,"EXACT MATCH"),(42,177,306,"RADIX HEX BINARY BITS"),(42,154,306,"DURATION SECONDS OCTAL"),(42,131,306,"BASES")))
    click((100,height-80))
    # Large Labels is still enabled; review cancel preserves the exact
    # enlarged query at its 21-row geometry, not the ordinary 14-row text.
    verify_large_native_fields(shot("command-review-large-cancel"),((42,253,192,"CONVERTER"),))
    # A is printable search input here, not a launcher shortcut. Use the
    # visible Close dock action and verify an actual dismissed frame.
    click((65,height-25))
    move_pointer(session,pointer,park);pointer=park
    closed_review=shot("command-review-large-closed")
    verify_text_pixels(closed_review,"dock-apps","A APPS")
    verify_text_pixels(closed_review,"desktop-active-app","FILES ACTIVE")
    # Large Labels is still active. Verify every reference line on the real
    # 21-row renderer and the relocated pointer targets at both viewports.
    click((460, height - 25))
    click((90,height-58))  # About with the actual active Large Labels setting.
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("about-large-overview"),((36,281,308,"ABOUT INDIANOS"),
        (42,249,304,"INDIANOS HOME CANVAS"),(42,226,304,"NATIVE RUST DESKTOP"),
        (42,203,304,"QEMU ALPHA SCOPE"),(42,176,90,"DISPLAY"),(138,176,208,f"{width} X {height}")))
    click((100,height-125))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("about-large-scope"),((36,281,308,"RELEASE SCOPE"),
        (42,249,304,"QEMU DESKTOP ALPHA"),(42,226,304,"LAPTOPS NOT QUALIFIED"),
        (42,203,304,"FILES IS READ ONLY"),(42,180,304,"WORKSTATION AND SERVER"),(42,157,304,"NOT IN THIS ALPHA")))
    click((90,height-58));click((90,height-93))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("about-large-support"),((36,281,308,"DESKTOP HELP"),
        (42,247,304,"FIND DESKTOP HELP"),(42,224,304,"CHOOSE A TOPIC BELOW")))
    click((90,height-58));click((90,height-58))
    click((115,height-237));click((275,height-274));click((110,height-163))
    click((110,height-237))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("pointer-preset-large-review"),((42,256,304,"POINTER VISIBILITY"),
        (42,233,236,"POINTER MARKS"),(286,233,60,"1/3"),
        (42,210,176,"LOCATOR"),(224,210,120,"OFF > ON"),(42,187,176,"AXIS GUIDES"),(224,187,120,"OFF > OFF"),
        (42,164,176,"ARROW"),(224,164,120,"OFF > ON"),(42,141,176,"TARGET"),(224,141,120,"OFF > OFF")))
    click((270,height-107));click((270,height-107))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("pointer-preset-large-labels"),((42,233,236,"FOCUS AND LABELS"),
        (42,187,176,"LARGE LABELS"),(224,187,120,"ON > OFF"),(42,164,176,"COOL ACCENT"),(224,164,120,"ON > OFF")))
    click((105,height-68));click((105,height-87))
    click((110,height-124));click((110,height-179))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("reading-preset-large-review"),((42,256,304,"SHELL CLARITY"),
        (42,233,236,"DESKTOP AIDS"),(286,233,60,"1/3"),(42,210,176,"DIM WALLPAPER"),(224,210,120,"OFF > OFF"),
        (42,187,176,"TOP BAR CONTR"),(224,187,120,"OFF > ON")))
    click((105,height-68));click((104,height-87));click((104,height-87));click((100,height-57))
    click((100, height - 165))  # Shortcuts
    click((100, height - 216))  # Getting Started
    click((249,height-81))  # Tour, with large labels enabled.
    move_pointer(session,pointer,park);pointer=park
    tour_large=shot("tour-large-lesson")
    verify_large_native_fields(tour_large,((42,261,306,"APPLICATION LAUNCHER"),
        (42,237,306,"A OPENS OR CLOSES APPS"),(42,214,306,"LESSON NOT YET READ"),
        (32,64,154,"1/13 0 READ")))
    click((100,height-86))  # Return to Getting Started, preserving lesson.
    click((250, height - 216))  # Key Guide
    for apps, labels in ((False, ("IDLE DESKTOP ONLY", "A  OPEN APPS", "1  SHOW FILES",
                                  "2  SHOW TERMINAL", "M  MINIMIZE TERMINAL",
                                  "R  RESTORE TERMINAL", "TAB  WINDOW SWITCHER")),
                         (True, ("WHILE APPS IS OPEN", "G  SETTINGS   S  SEARCH",
                                 "J  SESSION CONTROLS", "TAB / ARROWS  FOCUS",
                                 "ENTER  SELECT FOCUS", "A  CLOSE APPS / SETTINGS",
                                 "IN SEARCH: TYPE TO FILTER"))):
        if apps:
            click((250, height - 73))
        move_pointer(session, pointer, park)
        pointer = park
        page = shot("help-key-reference-large-" + ("apps" if apps else "desktop"))
        verify_text_pixels(page, "settings-title", "APPS KEY GUIDE" if apps else "DESKTOP KEY GUIDE")
        for i, label in enumerate(labels):
            scale = 3 if len(label) * 18 <= 306 else 2
            for dy in range(21):
                for dx in range(306):
                    cell, local = divmod(dx, 6 * scale)
                    lit = cell < len(label) and local < 5 * scale and GLYPHS[label[cell]][dy // 3] & (1 << (4 - local // scale))
                    if (color_at(page, 42 + dx, height - 249 + i * 23 + dy) == bytes((38, 53, 80))) != bool(lit):
                        raise AssertionError(f"Large Key Guide text clipped: {label}")
    click((100, height - 73))
    verify_text_pixels(shot("help-key-guide-large-return"), "settings-title", "GETTING STARTED")
    click((100, height - 82))  # Shortcuts
    click((115, height - 114))  # Accessibility status
    click((250, height - 73))   # Advanced live status
    move_pointer(session,pointer,park)
    pointer=park
    advanced_status=shot("help-access-detail-large-active")
    verify_text_pixels(advanced_status,"settings-title","ADVANCED ACCESS")
    for i,label in enumerate(("LARGE LABELS ON","FOCUS OUTLINE ON","COOL ACCENT ON","ADVANCED AIDS 3","READING AIDS 0")):
        scale=3 if len(label)*18<=306 else 2
        for dy in range(21):
            for dx in range(306):
                cell,local=divmod(dx,6*scale)
                lit=cell<len(label) and local<5*scale and GLYPHS[label[cell]][dy//3] & (1<<(4-local//scale))
                if (color_at(advanced_status,42+dx,height-245+i*26+dy)==bytes((38,53,80)))!=bool(lit):
                    raise AssertionError(f"Advanced access status does not reflect the live setting: {label}")
    acknowledged_key(session, "a", "desktop Settings closed")
    # Large search input uses the same real query lane and caret hit
    # geometry. Verify the entire rendered query and pointer-selected stop.
    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    acknowledged_key(session, "s", "desktop Apps search opened")
    for char in "documents":
        acknowledged_key(session, char, "desktop Apps search query acknowledged")
    click((96,height-164))
    move_pointer(session,pointer,park);pointer=park
    large_search=shot("app-search-large-query")
    verify_large_native_fields(large_search,((42,173,192,"DOCUMENTS"),))
    if any(color_at(large_search,x,height-151)!=bytes((38,53,80)) for x in range(95,98)):
        raise AssertionError("Large App Search caret does not match its physical insertion stop")
    click((60,height-25))  # Close Apps via its real dock action.
    click((460, height - 25))  # Settings; do not change any reading aid.
    click((115, height - 200))  # Display and Windows.
    click((295,height-88))  # Display Tools
    click((160,height-55));click((100,height-82))  # Presets and return
    move_pointer(session,pointer,park)
    pointer=park
    large_tools=shot("display-tools-large-labels")
    verify_text_pixels(large_tools,"display-tools-hint","TAB ENTER  A CLOSE")
    verify_text_pixels(large_tools,"display-tools-presets-label","DISPLAY PRESETS")
    verify_large_display_fields(large_tools,"home")
    click((160,height-55));click((160,height-183))
    move_pointer(session,pointer,park);pointer=park
    verify_large_display_fields(shot("display-preset-large-review"),"review")
    click((100,height-82));click((100,height-82)) # Cancel; back to tools, not Apply.
    click((270,height-111));click((270,height-94))
    move_pointer(session,pointer,park);pointer=park
    verify_large_display_fields(shot("display-overlap-large-details"),"overlap")
    click((100,height-94));click((100,height-94))
    click((75,height-82))  # Back to Display and Windows
    click((190,height-88))  # Existing Layout Guide in the enlarged-label session.
    move_pointer(session,pointer,park);pointer=park
    verify_large_layout_fields(shot("layout-guide-large"),"guide")
    click((270,height-84))
    move_pointer(session,pointer,park);pointer=park
    verify_large_layout_fields(shot("layout-details-large"),"details")
    click((100,height-84))
    click((270,height-117))
    move_pointer(session,pointer,park);pointer=park
    verify_large_layout_fields(shot("layout-gaps-large"),"gaps")
    click((100,height-84));click((100,height-84))
    click((270, height - 127))  # Screen Check.
    move_pointer(session,pointer,park);pointer=park
    tone_large=shot("screen-check-large-tone")
    verify_large_native_fields(tone_large,((42,252,304,"SIX TONE STEPS"),(42,181,304,"DARK TO LIGHT")))
    for value in range(256):
        if color_at(tone_large,42+value,height-157)!=bytes((value,)*3):
            raise AssertionError("Enlarged caption changed grayscale ramp")
    click((190,height-86))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("screen-check-large-colors"),((42,252,304,"SIX COLOR CHANNELS"),(42,181,304,"R G B C M Y")))
    click((295,height-86))
    move_pointer(session,pointer,park);pointer=park
    endpoint_large=shot("screen-check-large-endpoints")
    verify_large_native_fields(endpoint_large,((42,254,304,"NEAR BLACK 0 TO 16"),(42,202,304,"NEAR WHITE 239 TO 255")))
    for off,levels in ((225,(0,1,2,4,8,16)),(173,(239,247,251,253,254,255))):
        for i,value in enumerate(levels):
            if color_at(endpoint_large,43+50*i,height-off)!=bytes((value,)*3):
                raise AssertionError("Enlarged endpoint captions changed diagnostic sample")
    click((295,height-124))
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("screen-check-focus-large-target"),((42,160,304,"KEY FOCUS FOCUS"),))
    acknowledged_key(session,"tab","desktop Apps keyboard focus advanced")
    verify_large_native_fields(shot("screen-check-focus-large-next"),((42,160,304,"KEY FOCUS BACK"),))
    click((190, height - 124))  # Labels.
    move_pointer(session, pointer, (width // 2, height - 12))
    pointer = (width // 2, height - 12)
    labels_large = shot("screen-check-large-labels")
    verify_text_pixels(labels_large, "settings-title", "SCREEN CHECK")
    verify_large_native_fields(labels_large,((42,252,304,"LARGE LABEL SAMPLE"),))
    # Full-scale samples are deliberately short. Inspect independent glyph
    # masks in the real 3x renderer, not an isolated host-generated image.
    for text, y, ink in (("PANEL ABC 123", height - 223, bytes((38, 53, 80))),
                         ("BUTTON ABC 123", height - 188, bytes((255, 255, 255)))):
        for dy in range(21):
            for dx in range(272):
                i, local = divmod(dx, 18)
                lit = i < len(text) and local < 15 and GLYPHS[text[i]][dy // 3] & (1 << (4 - local // 3))
                if (color_at(labels_large, 53 + dx, y + dy) == ink) != bool(lit):
                    raise AssertionError("Screen Check enlarged sample did not match actual label preference")
    acknowledged_key(session, "a", "desktop Settings closed")
    click((width - 100, 18))
    acknowledged_key(session, "tab", "desktop Apps keyboard focus advanced")
    move_pointer(session, pointer, (width // 2, height - 12))
    pointer = (width // 2, height - 12)
    status_large = shot("status-tray-large-labels-outline")
    panel = width - 434
    sx = panel + 12
    if (color_at(status_large, sx + 90, 216) != bytes((105, 216, 255)) or
            color_at(status_large, sx + 90, 244) != bytes((105, 216, 255)) or
            color_at(status_large, sx + 1, 231) != bytes((105, 216, 255))):
        raise AssertionError("Status tray focus outline omitted an edge or cool accent")
    # The existing enlarged-label font uses 3x vertical rows, with 2x/3x
    # horizontal spacing to retain complete text. Independently check all glyphs.
    for x, y, span, label in ((panel + 16, 70, 300, "DESKTOP STATUS"),
                             (panel + 16, 110, 396, "ACTIVE APP  FILES"),
                             (sx + 6, 220, 182, "WINDOW DETAILS")):
        scale = 3 if len(label) * 18 <= span else 2
        for dy in range(21):
            for dx in range(span):
                i, local = divmod(dx, 6 * scale)
                lit = i < len(label) and local < scale * 5 and GLYPHS[label[i]][dy // 3] & (1 << (4 - local // scale))
                if (color_at(status_large, x + dx, y + dy) == bytes((38, 53, 80))) != bool(lit):
                    raise AssertionError(f"Status tray enlarged label did not fit: {label}")
    click((width - 100, 18))
    # The native quick action and pin panels honor the same live focus tools.
    # No action or pin is applied merely by opening the panel.
    click((547, height - 25))
    panel = width - 326
    quick_large = shot("dock-quick-large-labels-outline")
    qx, qy = panel + 9, height - 247 + 56
    if (color_at(quick_large, qx + 90, qy) != bytes((105, 216, 255)) or
            color_at(quick_large, qx + 90, qy + 22) != bytes((105, 216, 255))):
        raise AssertionError("Dock Quick Actions did not honor cool outline focus")
    def quick_glyphs(frame, x, y, span, label):
        scale = 3 if len(label) * 18 <= span else 2
        pitch = 6 * scale if len(label) * 6 * scale <= span else 5 * scale + 1
        for dy in range(21):
            for dx in range(span):
                i, local = divmod(dx, pitch)
                lit = i < len(label) and local < scale * 5 and GLYPHS[label[i]][dy // 3] & (1 << (4 - local // scale))
                if (color_at(frame, x + dx, y + dy) == bytes((38, 53, 80))) != bool(lit):
                    raise AssertionError(f"Dock enlarged label clipped: {label}")
    quick_glyphs(quick_large, qx + 6, qy + 1, 276, "OPEN APPS")
    click((panel + 265, height - 230))
    move_pointer(session, pointer, (width // 2, height - 12))
    pointer = (width // 2, height - 12)
    pins_large = shot("dock-pins-large-labels")
    quick_glyphs(pins_large, panel + 158, height - 128, 131, "START PRESET")
    verify_text_pixels(pins_large, "desktop-active-app", "FILES ACTIVE")
    click((panel+185,height-234))
    move_pointer(session,pointer,(width//2,height-12));pointer=(width//2,height-12)
    swap_large=shot("dock-pins-swap-large-preview")
    for x,offset,label in ((panel+9,201,"FILES"),(panel+154,201,"TERMINAL"),
                           (panel+9,151,"TERMINAL"),(panel+154,151,"FILES")):
        quick_glyphs(swap_large,x,height-offset,139,label)
    acknowledged_key(session,"ret","desktop Apps keyboard selection acknowledged") # Safe default Cancel.
    click((547, height - 25))
    # Short utility controls keep their full normal-height glyphs and both
    # focus edges when the actual enlarged-label preference is active.
    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    click((305, height - 57))  # Desktop Tools.
    click((250, height - 102))  # Data Size.
    click((300, height - 213))  # Explicitly select SI, focus stays here.
    move_pointer(session, pointer, (width // 2, height - 12))
    pointer = (width // 2, height - 12)
    verify_utility_family_large(shot("utility-family-large-labels"))
    utility_keys(session,*"18446744073709551615","t")
    verify_large_capacity_primary(shot("capacity-large-max-byte-input"),"18446744073709551615","TB","18446744","REM","73709551615")
    click((155,height-62)) # Existing overview, preserving the exact u64 input.
    click((100,height-92)) # PLAN in enlarged overview.
    move_pointer(session,pointer,park);pointer=park
    max_input=2**64-1
    rounded=(max_input+10**12-1)//10**12
    verify_large_native_fields(shot("capacity-plan-large-overflow"),
        [(150,73,45,"FIT"),(42,231,300,str(max_input)),(138,208,204,"TB"),(138,185,204,str(rounded)),
         (138,162,204,str(rounded*10**12-max_input)),(42,139,300,"TOTAL OUT OF RANGE")])
    click((260,height-62));click((310,height-62))
    verify_large_capacity_primary(shot("capacity-plan-large-restored"),"18446744073709551615","TB","18446744","REM","73709551615")
    utility_keys(session,"s","t","2")
    verify_large_capacity_primary(shot("capacity-large-reverse-exact"),"2","BYTES","2199023255552","EXACT")
    utility_keys(session,"f")
    verify_large_capacity_primary(shot("capacity-large-reverse-si"),"2","BYTES","2000000000000","EXACT")
    click((310,height-62))   # Back to the same utility catalog.
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("utility-catalog-large-policy"),
        ((42,265,306,"LOCAL SESSION UTILITIES"),(42,239,306,"BACK CLEARS EACH TOOL"),
         (42,188,306,"MATH HISTORY MEMORY"),(42,138,306,"DEC HEX BIN SECONDS"),
         (42,90,306,"BYTES KIB MIB GIB TIB")))
    click((100,height-202))  # Calculator.
    move_pointer(session,pointer,park)
    pointer=park
    utility_keys(session,"s",*"2147483648","slash","s","1","equal")
    verify_calculator_large(shot("calculator-large-overflow"),"FIRST","-2147483648","-1","DIV","NUMBER OUT OF RANGE")
    utility_keys(session,"x","1","2","shift-equal","3","equal","equal")
    verify_calculator_large(shot("calculator-large-repeat"),"REPEAT","3","18","ADD","REPEAT RESULT")
    click((310,height-274));click((100,height-236))  # History detail.
    move_pointer(session,pointer,park);pointer=park
    verify_calculator_large_history(shot("calculator-large-history-detail"))
    click((100,height-58))  # Explicit removal review, not a deletion.
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("calculator-large-remove-review"),
        ((42,249,306,"REMOVE ONLY THIS ITEM"),(42,226,306,"1 RESULT 18"),
         (42,203,306,"CURRENT VALUE KEPT"),(42,180,306,"MEMORY KEPT"),
         (42,67,306,"CONFIRM OR CANCEL")))
    acknowledged_key(session,"ret","desktop Apps keyboard selection acknowledged")
    verify_calculator_large_history(shot("calculator-large-remove-canceled"))
    click((100,height-90));click((250,height-90))  # Clear list review.
    move_pointer(session,pointer,park);pointer=park
    verify_large_native_fields(shot("calculator-large-clear-review"),
        ((42,249,306,"FORGET CALCULATIONS"),(42,226,306,"CURRENT VALUE KEPT"),
         (42,67,306,"CONFIRM OR CANCEL")))
    acknowledged_key(session,"ret","desktop Apps keyboard selection acknowledged")
    click((250,height-58))  # Memory, leaving the history untouched.
    click((100,height-140));click((250,height-69))  # Store then Clear.
    acknowledged_key(session,"tab","desktop Apps keyboard focus advanced")
    move_pointer(session,pointer,park);pointer=park
    verify_calculator_large_memory(shot("calculator-large-memory-preview"),restored=False)
    acknowledged_key(session,"ret","desktop Apps keyboard selection acknowledged")
    verify_calculator_large_memory(shot("calculator-large-memory-restored"),restored=True)
    click((100,height-69));click((100,height-90))
    click((310,height-62))  # Return without touching another app.
    click((100,height-152))  # Converter.
    utility_keys(session,*"4095","i")
    verify_large_converter_primary(shot("converter-large-binary"),"BIN",4095)
    utility_keys(session,"t")
    verify_large_converter_primary(shot("converter-large-seconds"),"TIME",4095)
    click((310,height-124))  # Build.
    click((310,height-110))  # Enlarged Minutes hit target.
    utility_keys(session,"x","2","0")
    move_pointer(session,pointer,park)
    pointer=park
    draft_large=shot("duration-build-large-labels")
    for x,off,label,span in ((42,254,"D",24),(66,254,"0",108),(174,254,"H",24),(198,254,"1",144),
                           (42,231,"M",24),(66,231,"20",108),(174,231,"S",24),(198,231,"15",144),
                           (42,208,"TOTAL S",96),(138,208,"4815",204)):
        scale=3 if len(label)*18<=span else 2
        for dy in range(21):
            for dx in range(span):
                cell,local=divmod(dx,scale*6)
                lit=cell<len(label) and local<scale*5 and GLYPHS[label[cell]][dy//3] & (1<<(4-local//scale))
                if (color_at(draft_large,x+dx,height-off+dy)==bytes((38,53,80)))!=bool(lit):
                    raise AssertionError(f"Duration builder enlarged text clipped: {label}")
    click((150,height-92))  # Zero only the private candidate.
    move_pointer(session,pointer,park)
    pointer=park
    quick_glyphs(shot("duration-build-large-zero"),138,height-208,204,"0")
    click((230,height-92))  # Restore prior seconds, no implicit Apply.
    move_pointer(session,pointer,park)
    pointer=park
    quick_glyphs(shot("duration-build-large-reset"),138,height-208,204,"4095")
    click((100,height-62))  # Cancel.
    verify_large_converter_primary(shot("duration-build-large-canceled"),"TIME",4095)
    acknowledged_key(session, "a", "desktop Settings closed")
    click((460, height - 25))
    click((115, height - 237))
    click((275, height - 274))
    click((110, height - 200))
    click((110, height - 149))  # Restore the prior focus/label preference.
    click((72, height - 55))
    click((110, height - 163))
    verify_text_pixels(shot("session-presets"), "settings-title", "SESSION PRESETS")
    click((110, height - 237))  # Review Pointer Visibility before changing any aids.
    move_pointer(session, pointer, target)  # Clear the new preset-name glyph band.
    pointer = target
    review = shot("pointer-preset-review")
    verify_text_pixels(review, "settings-title", "PRESET REVIEW")
    verify_text_pixels(review, "access-preset-name", "POINTER VISIBILITY")
    verify_text_pixels(review, "access-preset-group", "POINTER MARKS")
    verify_text_pixels(review, "access-preset-page", "1/3")
    verify_text_pixels(review, "access-preset-state-0", "OFF > ON")
    verify_text_pixels(review, "access-preset-state-1", "OFF > OFF")
    click((270, height - 107)) # Next review group, still no mutation.
    next_review = shot("pointer-preset-review-focus")
    verify_text_pixels(next_review, "access-preset-group", "POINTER AND FOCUS")
    verify_text_pixels(next_review, "access-preset-page", "2/3")
    verify_text_pixels(next_review, "access-preset-state-2", "ON > OFF")
    click((270, height - 107))
    final_review = shot("pointer-preset-review-labels")
    verify_text_pixels(final_review, "access-preset-group", "FOCUS AND LABELS")
    verify_text_pixels(final_review, "access-preset-page", "3/3")
    verify_text_pixels(final_review, "access-preset-state-2", "ON > OFF")
    move_pointer(session, pointer, target)
    pointer = target
    review_unapplied = shot("pointer-preset-review-unapplied")
    if color_at(review_unapplied, target[0] - 27, target[1] - 28) == bytes((247,159,60)):
        raise AssertionError("Review applied the candidate locator without confirmation")
    click((105, height - 68)) # Cancel the candidate.
    verify_text_pixels(shot("pointer-preset-review-canceled"), "settings-title", "SESSION PRESETS")
    click((110, height - 237))
    click((270, height - 68)) # Explicit Apply.
    move_pointer(session, pointer, target)
    pointer = target
    preset = shot("pointer-visibility-preset")
    verify_text_pixels(preset, "settings-title", "SESSION PRESETS")
    if color_at(preset, target[0] - 27, target[1] - 28) != bytes((247, 159, 60)):
        raise AssertionError("Pointer preset did not apply its larger locator")
    click((110,height-125)) # Undo preset.
    move_pointer(session,pointer,target);pointer=target
    if color_at(shot("pointer-preset-undone"),target[0]-27,target[1]-28)==bytes((247,159,60)):
        raise AssertionError("Undo retained the candidate locator")
    click((110,height-125)) # Redo review, not applied yet.
    redo=shot("pointer-preset-redo-review")
    verify_text_pixels(redo,"settings-title","PRESET REDO")
    verify_text_pixels(redo,"access-preset-name","REDO PRESET")
    verify_text_pixels(redo,"access-preset-state-0","OFF > ON")
    click((105,height-68))
    verify_text_pixels(shot("pointer-preset-redo-canceled"),"settings-title","SESSION PRESETS")
    click((110,height-125))
    click((270,height-68))
    move_pointer(session,pointer,target);pointer=target
    if color_at(shot("pointer-preset-redone"),target[0]-27,target[1]-28)!=bytes((247,159,60)):
        raise AssertionError("Explicit redo did not restore the exact locator")

    # A Studio preview is private to the modal: dismissing it must discard
    # only the theme draft, not the real, separately selected Access Tools.
    acknowledged_key(session, "a", "desktop Settings closed")
    session.drain_serial(0.1)
    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    for _ in range(3):  # Apps wraps through Tools and Notes to Appearance.
        acknowledged_key(session, "up", "desktop Apps keyboard focus advanced")
        session.drain_serial(0.1)
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")  # Appearance.
    acknowledged_key(session, "up", "desktop Apps keyboard focus advanced")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")  # Theme Studio.
    for _ in range(3):
        acknowledged_key(session, "tab", "desktop Apps keyboard focus advanced")
        session.drain_serial(0.1)
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    mixed_preview = shot("studio-preview-with-accessibility")
    locator_sample = (target[0] - 27, target[1] - 28)
    if (color_at(mixed_preview, width - 6, 4) != bytes((20, 30, 52)) or
            color_at(mixed_preview, *locator_sample) != bytes((247, 159, 60)) or
            color_at(mixed_preview, *target) != bytes((255, 255, 255))):
        raise AssertionError("Theme Studio preview hid the active locator or changed its hotspot")
    acknowledged_key(session, "a", "R031.1 application launcher CLOSED")
    mixed_closed = shot("studio-dismissed-keeps-accessibility")
    verify_crystal_light(mixed_closed)
    if (color_at(mixed_closed, *locator_sample) != bytes((247, 159, 60)) or
            color_at(mixed_closed, *target) != bytes((255, 255, 255))):
        raise AssertionError("Dismissing Theme Studio reset the previously selected pointer preset")
    click((460, height - 25))  # Reopen Settings without moving app focus.
    click((115, height - 237))
    click((275, height - 274))
    click((110, height - 163))
    verify_text_pixels(shot("accessibility-restored-after-studio"), "settings-title", "SESSION PRESETS")
    click((110, height - 127))  # Undo restores the previous cool focus flags.
    click((110, height - 91))   # Back to Access Tools.
    click((110, height - 91))   # Back to Accessibility.
    click((240, height - 57))   # Leave no session aids for the later scenarios.
    click((70, height - 57))
    verify_text_pixels(shot("access-back"), "settings-title", "SETTINGS")

    click((115, height - 200))  # Display and windows.
    verify_text_pixels(shot("display"), "settings-title", "DISPLAY AND WINDOWS")
    click((115, height - 200))  # Tile without resizing either live surface.
    floating_width = min(max(width * 49 // 100, 338), 786, width - 80)
    left = (width - 2 * floating_width - 12) // 2
    if color_at(shot("display-tile"), left, 61) != bytes((255, 255, 255)):
        raise AssertionError("Settings did not tile the existing windows")
    click((115, height - 200))
    restored = shot("display-restore")
    if color_at(restored, 45, 76) != bytes((255, 255, 255)):
        raise AssertionError("Settings did not restore the original Files window")
    click((115, height - 163))  # Center the current floating window.
    floating_height = min(max(height * 50 // 100, 294), 822, height - 110)
    centered = ((width - floating_width) // 2, (height - 90 - floating_height) // 2 + 49)
    if color_at(shot("display-center"), *centered) != bytes((255, 255, 255)):
        raise AssertionError("Settings did not center the active floating window")
    click((115, height - 127))  # Show Terminal.
    verify_text_pixels(shot("display-terminal"), "desktop-active-app", "TERMINAL ACTIVE")
    click((115, height - 91))
    click((115, height - 163))  # Shortcut help.
    verify_text_pixels(shot("shortcuts"), "settings-title", "SHORTCUTS")
    click((115, height - 216))  # Getting Started is the existing entry.
    click((249, height - 81))   # Open Desktop Tour.
    move_pointer(session, pointer, center)
    pointer = center
    tour = shot("tour-start")
    verify_text_pixels(tour, "settings-title", "DESKTOP TOUR")
    verify_text_pixels(tour, "help-tour-title", "APPLICATION LAUNCHER")
    verify_text_pixels(tour, "help-tour-progress", "1/13 0 READ")
    verify_text_pixels(tour, "help-tour-index-entry", "LESSON LIST")
    click((270,height-115)) # Launcher practice, not an application launch.
    acknowledged_key(session,"up","desktop Apps keyboard focus advanced")
    acknowledged_key(session,"ret","desktop Apps keyboard selection acknowledged")
    intro=shot("tour-launcher-keyboard-return")
    verify_text_pixels(intro,"help-tour-title","APPLICATION LAUNCHER")
    verify_text_pixels(intro,"help-tour-progress","1/13 0 READ")
    click((270,height-115))
    click((80,height-200))
    verify_text_pixels(shot("tour-launcher-pointer-return"),"help-tour-progress","1/13 0 READ")
    click((110, height - 150))  # Mark the lesson read.
    click((269, height - 150))  # Advance to next unread lesson.
    click((105, height - 115))  # Open details.
    move_pointer(session, pointer, center)
    pointer = center
    tour = shot("tour-search-details")
    verify_text_pixels(tour, "help-tour-title", "APP SEARCH")
    verify_text_pixels(tour, "help-tour-detail", "TYPE FILE OR TERMINAL")
    click((112, height - 86))  # Back to Getting Started.
    click((249, height - 81))
    move_pointer(session, pointer, center)
    pointer = center
    verify_text_pixels(shot("tour-resumed"), "help-tour-title", "APP SEARCH")
    # Open the full lesson index, check each title and read state, then
    # traverse to the next page via physical keyboard and return by pointer.
    click((260, height - 58))
    move_pointer(session, pointer, (width - 30, height // 2))
    pointer = (width - 30, height // 2)
    index = shot("tour-index-first")
    verify_text_pixels(index, "settings-title", "TOUR LESSON INDEX")
    verify_text_pixels(index, "help-tour-index-page", "1/3  1 READ")
    for row, label in enumerate(("APPLICATION LAUNCHER", "APP SEARCH", "COMMAND PALETTE",
                                 "APPEARANCE", "DISPLAY AND WINDOWS")):
        verify_text_pixels(index, f"help-tour-index-lesson-{row}", label)
        verify_text_pixels(index, f"help-tour-index-status-{row}", "READ" if row == 0 else "NEW")
    for _ in range(4):
        acknowledged_key(session, "tab", "desktop Apps keyboard focus advanced")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    index = shot("tour-index-second")
    verify_text_pixels(index, "help-tour-index-page", "2/3  1 READ")
    for row, label in enumerate(("ACCESSIBILITY", "FILES AND BOOKMARKS", "NOTES AND SAFE SAVING",
                                 "SESSION AND POWER", "DESKTOP TOOLS")):
        verify_text_pixels(index, f"help-tour-index-lesson-{row}", label)
        verify_text_pixels(index, f"help-tour-index-status-{row}", "NEW")
    click((260, height - 78))
    move_pointer(session, pointer, (width - 30, height // 2))
    pointer = (width - 30, height // 2)
    returned = shot("tour-index-canceled")
    verify_text_pixels(returned, "help-tour-title", "APP SEARCH")
    verify_text_pixels(returned, "help-tour-detail", "TYPE FILE OR TERMINAL")
    verify_text_pixels(returned, "help-tour-progress", "2/13 1 READ")
    # Direct selection of another lesson does not execute Try It or mark it read.
    click((260, height - 58))
    click((105, height - 78))
    click((110, height - 172))
    move_pointer(session, pointer, (width - 30, height // 2))
    pointer = (width - 30, height // 2)
    chosen = shot("tour-index-direct-notes")
    verify_text_pixels(chosen, "settings-title", "DESKTOP TOUR")
    verify_text_pixels(chosen, "help-tour-title", "NOTES AND SAFE SAVING")
    verify_text_pixels(chosen, "help-tour-progress", "8/13 1 READ")
    click((260, height - 58))
    click((105, height - 78))
    click((110, height - 204))
    move_pointer(session, pointer, center)
    pointer = center
    verify_text_pixels(shot("tour-index-resume-original"), "help-tour-title", "APP SEARCH")
    # Tour search practice uses the real launcher. Reviewing a match and
    # backing out must never launch Notes or open the selected command.
    click((269,height-115))
    for char in "notes":
        acknowledged_key(session,char,"desktop Apps search query acknowledged")
    move_pointer(session,pointer,park);pointer=park
    practice=shot("tour-search-practice")
    verify_text_pixels(practice,"search-query","NOTES")
    verify_text_pixels(practice,"tour-search-back","TOUR")
    click((100,height-200))
    verify_text_pixels(shot("tour-search-return"),"help-tour-title","APP SEARCH")
    click((269,height-178));click((269,height-115))
    for char in "help":
        acknowledged_key(session,char,"desktop Apps search query acknowledged")
    click((285,height-57));click((100,height-208))
    verify_text_pixels(shot("tour-command-practice-review"),"settings-title","COMMAND REVIEW",(0,-35))
    click((100,height-80));click((100,height-273))
    click((100,height-200))
    returned=shot("tour-command-practice-return")
    verify_text_pixels(returned,"help-tour-title","COMMAND PALETTE")
    verify_text_pixels(returned,"help-tour-progress","3/13 1 READ")
    click((110,height-178))
    verify_text_pixels(shot("tour-search-practice-resume-original"),"help-tour-title","APP SEARCH")
    # Appearance practice retains explicit changes but offers a safe return.
    for _ in range(2):
        click((269,height-178))
    click((269,height-115))
    verify_text_pixels(shot("tour-appearance-demo"),"appearance-title","APPEARANCE")
    click((270,height-88)) # Explicit Dark.
    if color_at(shot("tour-appearance-dark"),width-6,4)!=bytes((20,30,52)):
        raise AssertionError("Appearance practice failed to apply explicit Dark")
    click((190,height-235)) # Revert the session theme.
    click((82,height-235))
    # Appearance Back occupies part of the restored Tour lesson title.
    # Park the real guest pointer before exact glyph comparisons: both
    # independent boot captures showed the correct lesson beneath its cursor.
    move_pointer(session,pointer,park);pointer=park
    returned_theme=shot("tour-appearance-return")
    verify_text_pixels(returned_theme,"help-tour-title","APPEARANCE")
    verify_text_pixels(returned_theme,"help-tour-progress","4/13 1 READ")
    click((269,height-178))
    click((269,height-115))
    verify_text_pixels(shot("tour-display-demo"),"settings-title","DISPLAY AND WINDOWS")
    click((270,height-127))  # Screen Check child.
    click((65,height-86))   # Its normal Back to Display.
    click((82,height-88))   # The demo's explicit return to Tour.
    move_pointer(session,pointer,park);pointer=park
    displayed=shot("tour-display-return")
    verify_text_pixels(displayed,"help-tour-title","DISPLAY AND WINDOWS")
    verify_text_pixels(displayed,"help-tour-progress","5/13 1 READ")
    click((269,height-178));click((269,height-115))
    verify_text_pixels(shot("tour-access-demo"),"settings-title","ACCESSIBILITY")
    click((100,height-57))
    move_pointer(session,pointer,park);pointer=park
    returned_access=shot("tour-access-return")
    verify_text_pixels(returned_access,"help-tour-title","ACCESSIBILITY")
    verify_text_pixels(returned_access,"help-tour-progress","6/13 1 READ")
    click((260,height-58));click((105,height-78));click((110,height-204))
    move_pointer(session,pointer,center);pointer=center
    verify_text_pixels(shot("tour-demo-resume-original"),"help-tour-title","APP SEARCH")
    # Native tour now covers the ordinary Files, Notes and safe power paths.
    for _ in range(5):
        click((269, height - 178))
    move_pointer(session, pointer, center)
    pointer = center
    files_lesson = shot("tour-files-bookmarks")
    verify_text_pixels(files_lesson, "help-tour-title", "FILES AND BOOKMARKS")
    verify_text_pixels(files_lesson, "help-tour-detail", "Q REVIEWS A BOOKMARK")
    click((110, height - 150))
    click((269, height - 178))
    move_pointer(session, pointer, center)
    pointer = center
    notes_lesson = shot("tour-notes-saving")
    verify_text_pixels(notes_lesson, "help-tour-title", "NOTES AND SAFE SAVING")
    verify_text_pixels(notes_lesson, "help-tour-detail", "CONFIRM BEFORE SAVING")
    click((110, height - 150))
    click((269, height - 178))
    move_pointer(session, pointer, center)
    pointer = center
    power_lesson = shot("tour-session-power")
    verify_text_pixels(power_lesson, "help-tour-title", "SESSION AND POWER")
    verify_text_pixels(power_lesson, "help-tour-detail", "POWER NEEDS CONFIRMATION")
    verify_text_pixels(power_lesson, "help-tour-progress", "9/13 3 READ")
    no_power=len(session.output)
    click((270,height-115))
    guide=shot("tour-power-guide")
    verify_text_pixels(guide,"settings-title","SESSION POWER GUIDE",(0,-11))
    click((180,height-75))
    verify_text_pixels(shot("tour-power-input-guide"),"settings-title","INPUT SAFETY",(0,-11))
    for k in ("y","p","backspace"):
        acknowledged_key(session,k,"desktop Session controls input acknowledged")
    click((100,height-215))
    returned=shot("tour-power-return")
    verify_text_pixels(returned,"help-tour-title","SESSION AND POWER")
    verify_text_pixels(returned,"help-tour-progress","9/13 3 READ")
    if SHUTDOWN.encode() in session.output[no_power:]:
        raise AssertionError("Tour power practice submitted an action")
    click((269, height - 178))
    move_pointer(session, pointer, (width - 30, height // 2))
    pointer = (width - 30, height // 2)
    tools_lesson = shot("tour-tools-lesson")
    verify_text_pixels(tools_lesson, "help-tour-title", "DESKTOP TOOLS")
    verify_text_pixels(tools_lesson, "help-tour-detail", "MATH RADIX AND DATA SIZE")
    verify_text_pixels(tools_lesson, "help-tour-progress", "10/13 3 READ")
    click((270, height - 115))  # Try It: open only the utility catalog.
    verify_text_pixels(shot("tour-tools-catalog"), "settings-title", "DESKTOP TOOLS")
    click((230, height - 102))  # Enter the existing Data Size tool.
    verify_text_pixels(shot("tour-data-size"), "capacity-title", "DATA SIZE")
    click((310, height - 62))   # Back to the same catalog.
    click((90, height - 57))    # Back to the originating lesson.
    move_pointer(session, pointer, (width - 30, height // 2))
    pointer = (width - 30, height // 2)
    tour_return = shot("tour-tools-return")
    verify_text_pixels(tour_return, "help-tour-title", "DESKTOP TOOLS")
    verify_text_pixels(tour_return, "help-tour-progress", "10/13 3 READ")
    click((269,height-178)) # New session status lesson.
    next_lesson=shot("tour-session-status")
    verify_text_pixels(next_lesson,"help-tour-title","SESSION STATUS")
    verify_text_pixels(next_lesson,"help-tour-progress","11/13 3 READ")
    click((270,height-115)) # Read-only live status tray, no action executed.
    panel=width-434
    verify_text_pixels(shot("tour-status-tray"),"status-tray-title","DESKTOP STATUS")
    click((panel+247,302)) # Explicit tray close returns to course.
    verify_text_pixels(shot("tour-status-return"),"help-tour-progress","11/13 3 READ")
    click((260,height-58))
    extra=shot("tour-index-third")
    verify_text_pixels(extra,"help-tour-index-page","3/3  3 READ")
    verify_text_pixels(extra,"help-tour-index-lesson-0","SESSION STATUS")
    verify_text_pixels(extra,"help-tour-index-lesson-1","WINDOW ORGANIZER")
    verify_text_pixels(extra,"help-tour-index-lesson-2","WINDOW VISIBILITY")
    click((110,height-204)) # New lesson.
    organizer_lesson=shot("tour-window-organizer")
    verify_text_pixels(organizer_lesson,"help-tour-title","WINDOW ORGANIZER")
    verify_text_pixels(organizer_lesson,"help-tour-progress","12/13 3 READ")
    click((270,height-115))
    verify_text_pixels(shot("tour-organizer-practice"),"organizer-title","WINDOW ORGANIZER")
    click((470,height-160))
    move_pointer(session, pointer, (width - 30, height // 2))
    pointer = (width - 30, height // 2)
    verify_text_pixels(shot("tour-organizer-pair-empty"),"organizer-title","PAIR FIT")
    click((94,height-255))
    move_pointer(session, pointer, (width - 30, height // 2))
    pointer = (width - 30, height // 2)
    verify_text_pixels(shot("tour-organizer-preview"),"organizer-title","PAIR FIT")
    click((94,height-72)) # Cancel, never Apply.
    click((276,height-181)) # Guided return.
    verify_text_pixels(shot("tour-organizer-return"),"help-tour-progress","12/13 3 READ")
    click((269,height-178))
    vis_lesson=shot("tour-visibility-lesson")
    verify_text_pixels(vis_lesson,"help-tour-title","WINDOW VISIBILITY")
    verify_text_pixels(vis_lesson,"help-tour-progress","13/13 3 READ")
    # This boot journey enters the tutorial with Terminal in front; the
    # guided practice must inspect that live state, not force Files active.
    verify_text_pixels(vis_lesson,"desktop-active-app","TERMINAL ACTIVE")
    click((270,height-115))
    practice=shot("tour-visibility-practice")
    verify_text_pixels(practice,"organizer-title","WINDOW VISIBILITY")
    verify_text_pixels(practice,"desktop-active-app","TERMINAL ACTIVE")
    verify_text_pixels(practice,"organizer-visibility-files-state","VISIBLE")
    verify_text_pixels(practice,"organizer-visibility-term-state","ACTIVE")
    click((94,height-72))
    returned=shot("tour-visibility-return")
    verify_text_pixels(returned,"help-tour-progress","13/13 3 READ")
    verify_text_pixels(returned,"desktop-active-app","TERMINAL ACTIVE")
    click((112,height-178));click((112,height-178));click((112,height-178)) # Return to Tools.

    click((269, height - 86))  # Review reset without changing progress.
    move_pointer(session, pointer, center)
    pointer = center
    reset_preview = shot("tour-reset-preview")
    verify_text_pixels(reset_preview, "settings-title", "RESET TOUR?")
    verify_text_pixels(reset_preview, "help-tour-title", "RESET SESSION PROGRESS")
    verify_text_pixels(reset_preview, "help-tour-detail", "10/13 3 READ")
    click((112, height - 86))  # Cancel; exact prior lesson and read marks remain.
    move_pointer(session, pointer, center)
    pointer = center
    reset_cancel = shot("tour-reset-canceled")
    verify_text_pixels(reset_cancel, "help-tour-title", "DESKTOP TOOLS")
    verify_text_pixels(reset_cancel, "help-tour-progress", "10/13 3 READ")
    click((269, height - 86));click((269, height - 86))  # Explicit confirm.
    move_pointer(session, pointer, center)
    pointer = center
    reset = shot("tour-reset")
    verify_text_pixels(reset, "help-tour-title", "APPLICATION LAUNCHER")
    verify_text_pixels(reset, "help-tour-progress", "1/13 0 READ")
    click((269, height - 86))  # Undo the confirmed reset once.
    move_pointer(session, pointer, center)
    pointer = center
    restored_tour = shot("tour-reset-undone")
    verify_text_pixels(restored_tour, "help-tour-title", "DESKTOP TOOLS")
    verify_text_pixels(restored_tour, "help-tour-detail", "MATH RADIX AND DATA SIZE")
    verify_text_pixels(restored_tour, "help-tour-progress", "10/13 3 READ")
    click((269, height - 86));click((269, height - 86))  # Restore initial state for later help checks.
    click((112, height - 86))
    click((110, height - 81))  # Return to shortcuts.
    click((115, height - 180))  # Open the input practice topic.
    practice = shot("help-practice")
    verify_text_pixels(practice, "settings-title", "INPUT PRACTICE")
    verify_text_pixels(practice, "help-feedback", "TRY KEYS AND TARGET BELOW")
    focus = "desktop Apps keyboard focus advanced"
    acknowledged_key(session, "tab", focus)  # Target.
    acknowledged_key(session, "up", focus)   # Wraps to Back.
    acknowledged_key(session, "down", focus) # Wraps back to the target.
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    click((115, height - 140))
    verify_text_pixels(shot("help-complete"), "help-feedback", "PRACTICE COMPLETE")
    click((115, height - 108))
    verify_text_pixels(shot("help-reset"), "help-feedback", "TRY KEYS AND TARGET BELOW")
    click((115, height - 78))  # Back to help topics.
    click((115, height - 148))  # Live desktop diagnostics.
    # Park the real pointer before testing glyphs: its vertical arm reaches
    # into the layout text from the topic click position.
    move_pointer(session, pointer, center)
    pointer = center
    overview = shot("help-status")
    verify_text_pixels(overview, "settings-title", "DESKTOP STATUS")
    verify_text_pixels(overview, "help-front", "TERMINAL ACTIVE")
    verify_text_pixels(overview, "help-terminal", "TERMINAL VISIBLE")
    verify_text_pixels(overview, "help-window-layout", "WINDOWS FLOATING")
    verify_text_pixels(overview, "help-files", "FILES VISIBLE")
    click((250, height - 73))
    move_pointer(session, pointer, center)
    pointer = center
    verify_text_pixels(shot("help-status-tray"), "status-tray-title", "DESKTOP STATUS")
    # The existing Close button on the tray returns to its originating Help page.
    click((width - 172, 305))
    move_pointer(session, pointer, center)
    pointer = center
    verify_text_pixels(shot("help-status-tray-return"), "settings-title", "DESKTOP STATUS")
    click((115, height - 78))
    click((115, height - 114))  # Live access preferences.
    access_status = shot("help-access")
    verify_text_pixels(access_status, "settings-title", "ACCESSIBILITY STATUS")
    verify_text_pixels(access_status, "help-pointer-access", "LARGE POINTER OFF")
    click((250, height - 73))
    move_pointer(session,pointer,center)
    pointer=center
    detail = shot("help-access-detail")
    verify_text_pixels(detail, "settings-title", "ADVANCED ACCESS")
    verify_text_pixels(detail, "help-access-detail-0", "LARGE LABELS OFF")
    verify_text_pixels(detail, "help-access-detail-1", "FOCUS OUTLINE OFF")
    verify_text_pixels(detail, "help-access-detail-2", "COOL ACCENT OFF")
    verify_text_pixels(detail, "help-access-detail-3", "ADVANCED AIDS 0")
    verify_text_pixels(detail, "help-access-detail-4", "READING AIDS 0")
    acknowledged_key(session, "tab", focus)
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    verify_text_pixels(shot("help-access-detail-return"), "settings-title", "ACCESSIBILITY STATUS")
    click((115, height - 78))
    click((115, height - 91))
    click((115, height - 127))  # Appearance opened from Settings.
    verify_text_pixels(shot("appearance"), "appearance-title", "APPEARANCE")
    click((65, height - 237))
    verify_text_pixels(shot("appearance-return"), "settings-title", "SETTINGS")
    acknowledged_key(session, "a", "desktop Settings closed")
    session.drain_serial(0.1)  # Separate identical physical key presses.
    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    click((200, height - 200))
    verify_text_pixels(shot("apps-link"), "settings-title", "SETTINGS")
    acknowledged_key(session, "a", "desktop Settings closed")
    click((460, height - 25))
    verify_text_pixels(shot("dock-open"), "settings-title", "SETTINGS")
    click((460, height - 25))
    move_pointer(session, pointer, center)
    verify_text_pixels(shot("dock-closed"), "dock-apps", "A APPS")
    # Center moved Files; return its title to the normal test's exact fixture bounds.
    files_x = (width - floating_width) // 2
    files_height = min(max(height * 50 // 100, 294), 822, height - 110)
    files_y = 48 + (height - 90 - files_height) // 2
    title = (files_x + 55, files_y + 16)
    destination = (100, 91)
    move_pointer(session, center, title)
    pointer_button(session, title, 1)
    move_pointer(session, title, destination, 1)
    pointer_button(session, destination, 0)
    move_pointer(session, destination, center)
    acknowledged_key(session, "1", "R031.1 user switched to Files app")


def dock_pin_capture_label(label: str) -> str:
    """Keep user-visible multiword names out of HMP filename tokens."""
    token = "-".join(label.lower().split())
    if not token or any(c not in "abcdefghijklmnopqrstuvwxyz0123456789-" for c in token):
        raise AssertionError("invalid dock pin screenshot label")
    return "pins-" + token


def exercise_dock_quick_actions(session: QemuSession, folder: Path, size: tuple[int, int]) -> None:
    width, height = size
    center = (width // 2, height // 2)
    pointer = center
    more = (547, height - 25)
    offset = (width - 353, 40)
    panel_x = width - 326

    def click(target: tuple[int, int]) -> None:
        nonlocal pointer
        move_pointer(session, pointer, target)
        pointer_button(session, target, 1)
        pointer_button(session, target, 0)
        pointer = target

    def shot(label: str) -> tuple[int, int, bytes]:
        return session.shot(folder / f"desktop-0-dock-quick-{label}.ppm")

    click(more)
    verify_text_pixels(shot("open"), "settings-title", "DOCK QUICK ACTIONS", offset)
    acknowledged_key(session, "tab", "desktop Apps keyboard focus advanced")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    # Tab from the first Apps action selects Find an App.
    verify_text_pixels(shot("search"), "search-title", "APP SEARCH")
    click(center)  # Click-away closes the search without switching apps.

    click(more)
    click((panel_x + 120, height - 71))  # Native fifth Apps action.
    park_at = (width - 85, 100)
    move_pointer(session, pointer, park_at)
    pointer = park_at
    recent = shot("recent-direct")
    verify_text_pixels(recent, "settings-title", "RECENT COMMANDS", (0, -35))
    verify_text_pixels(recent, "desktop-active-app", "FILES ACTIVE")
    click((100, height - 80))  # Back to real Commands, not a launch.
    move_pointer(session, pointer, park_at)
    pointer = park_at
    verify_text_pixels(shot("recent-back"), "settings-title", "COMMAND PALETTE", (0, -35))
    click((60, height - 24))

    click(more)
    click((panel_x + 172, height - 206))  # Terminal tab.
    click((panel_x + 120, height - 153))  # Minimize Terminal.
    verify_text_pixels(shot("terminal-minimized"), "desktop-active-app", "FILES ACTIVE")
    click(more)
    click((panel_x + 172, height - 206))
    click((panel_x + 120, height - 179))  # Focus and restore Terminal.
    verify_text_pixels(shot("terminal-restored"), "desktop-active-app", "TERMINAL ACTIVE")

    click(more)
    click((panel_x + 244, height - 206))  # Settings tab.
    click((panel_x + 120, height - 153))  # Accessibility.
    verify_text_pixels(shot("accessibility"), "settings-title", "ACCESSIBILITY")
    acknowledged_key(session, "a", "desktop Settings closed")

    click(more)
    click((panel_x + 244, height - 206))  # Settings tab.
    focus = "desktop Apps keyboard focus advanced"
    activate = "desktop Apps keyboard selection acknowledged"
    for _ in range(3):
        acknowledged_key(session, "down", focus)
    acknowledged_key(session, "ret", activate)  # Guided Help topic hub.
    verify_text_pixels(shot("help"), "settings-title", "SHORTCUTS")
    click((115, height - 180))  # Enter the actual Guided Help practice page.
    move_pointer(session, pointer, center)
    pointer = center
    practice = shot("help-practice")
    verify_text_pixels(practice, "settings-title", "INPUT PRACTICE")
    verify_text_pixels(practice, "help-feedback", "TRY KEYS AND TARGET BELOW")
    acknowledged_key(session, "up", focus)  # Back is the last practice action.
    acknowledged_key(session, "ret", activate)
    verify_text_pixels(shot("help-back"), "settings-title", "SHORTCUTS")
    for _ in range(3):  # Back restored keyboard focus to the Practice topic.
        acknowledged_key(session, "down", focus)
    acknowledged_key(session, "ret", activate)
    verify_text_pixels(shot("help-settings-back"), "settings-title", "SETTINGS")
    acknowledged_key(session, "a", "desktop Settings closed")
    # The dock journey explicitly restored Terminal before entering Help.
    # Neither Help nor Settings should silently switch focus. Check the actual
    # restored English Terminal title before the existing physical Files key,
    # then independently require the focused English Files title afterward.
    restored_terminal = shot("help-hindi-title-restored")
    verify_text_pixels(restored_terminal, "desktop-active-app", "TERMINAL ACTIVE")
    verify_hindi_title(restored_terminal,"TERMINAL",enabled=False)
    move_pointer(session, pointer, center)
    acknowledged_key(session, "1", "R031.1 user switched to Files app")
    restored_files = shot("help-hindi-files-restored")
    verify_text_pixels(restored_files, "desktop-active-app", "FILES ACTIVE")
    verify_hindi_title(restored_files,"FILES",enabled=False)

    def park() -> None:
        nonlocal pointer
        move_pointer(session, pointer, center)
        pointer = center

    def open_pins() -> None:
        click(more)
        click((panel_x + 265, height - 230))
        park()

    # Connect the indexed Data Size review to the very same session pins.
    # Previewing and assigning never opens the tool or changes client state.
    before_route_pin = len(session.output)
    click((60, height - 24))
    acknowledged_key(session, "s", "desktop Apps search opened")
    click((260, height - 240))
    for ch in "capacity":
        acknowledged_key(session, ch, "desktop Apps search query acknowledged")
    click((285, height - 57));click((100, height - 208))
    click((270, height - 57))
    move_pointer(session, pointer, park_at);pointer = park_at
    route_pin = shot("command-pin-preview")
    verify_text_pixels(route_pin, "settings-title", "PIN ROUTE?", (0,-35))
    for field,label in (("target","DATA SIZE"),("left","FILES"),("right","TERMINAL"),("effect","NO APP WILL OPEN")):
        verify_text_pixels(route_pin, "command-pin-"+field, label)
    acknowledged_key(session,"ret",activate) # Safe default Cancel.
    verify_text_pixels(shot("command-pin-canceled"),"settings-title","COMMAND REVIEW",(0,-35))
    click((270,height-57))
    acknowledged_key(session,"tab",focus)
    acknowledged_key(session,"ret",activate)
    verify_text_pixels(shot("command-pin-assigned"),"settings-title","COMMAND REVIEW",(0,-35))
    click((270,height-57))
    move_pointer(session,pointer,park_at);pointer=park_at
    assigned_route=shot("command-pin-reopened")
    verify_text_pixels(assigned_route,"command-pin-left","DATA SIZE")
    verify_text_pixels(assigned_route,"command-pin-right","TERMINAL")
    verify_text_pixels(assigned_route,"desktop-active-app","FILES ACTIVE")
    acknowledged_key(session,"ret",activate)
    open_pins()
    assigned=shot("command-pin-dock")
    verify_dock_pin_label(assigned,False,"DATA SIZE")
    verify_dock_pin_label(assigned,True,"TERMINAL")
    click((panel_x+65,height-85));park()
    verify_dock_pin_label(shot("command-pin-undone"),False,"FILES")
    if any(marker.encode() in session.output[before_route_pin:] for marker in (ACK,NAMED_COMMIT,COMMITTED,READBACK,SHUTDOWN)):
        raise AssertionError("Pin route leaked client input or storage action")
    # Existing unrelated pin tests continue from their original assignments.
    pins = shot("pins")
    verify_text_pixels(pins, "dock-pins-title", "DOCK PINS")
    verify_text_pixels(pins, "dock-pins-redo", "REDO")
    verify_dock_pin_label(pins, False, "FILES")
    verify_dock_pin_label(pins, True, "TERMINAL")
    verify_text_pixels(pins,"dock-pins-swap","SWAP")
    click((panel_x+185,height-234))
    outside=(panel_x-20,height//2)
    move_pointer(session,pointer,outside);pointer=outside
    swap=shot("pins-swap-preview")
    verify_text_pixels(swap,"dock-pins-title","SWAP PINS?")
    for field,label in (("left-now","FILES"),("right-now","TERMINAL"),
                        ("left-next","TERMINAL"),("right-next","FILES")):
        verify_text_pixels(swap,"dock-pins-swap-"+field,label)
    acknowledged_key(session,"ret",activate) # Explicitly focused Cancel, not Apply.
    verify_dock_pin_label(shot("pins-swap-cancel"),False,"FILES")
    click((panel_x+185,height-234))
    acknowledged_key(session,"tab",focus)
    acknowledged_key(session,"ret",activate)
    applied=shot("pins-swap-applied")
    verify_dock_pin_label(applied,False,"TERMINAL")
    verify_dock_pin_label(applied,True,"FILES")
    verify_text_pixels(applied,"desktop-active-app","FILES ACTIVE")
    click((panel_x+65,height-85));park()
    verify_dock_pin_label(shot("pins-swap-undone"),False,"FILES")
    click((panel_x+260,height-233));park()
    verify_dock_pin_label(shot("pins-swap-redone"),False,"TERMINAL")
    click((panel_x+65,height-85));park()
    verify_dock_pin_label(shot("pins-swap-restored"),False,"FILES")
    click((panel_x + 65, height - 152))  # Edit Left
    for _ in range(2):
        click((panel_x + 100, height - 153))
    park()
    verify_text_pixels(shot("pins-preview"), "settings-title", "PREVIEW APP SEARCH", (width - 353, 66))
    click((panel_x + 100, height - 71))  # Cancel the uncommitted draft.
    park()
    verify_dock_pin_label(shot("pins-preview-canceled"), False, "FILES")
    click((panel_x + 65, height - 152))
    click((panel_x + 100, height - 153))
    click(center)  # Click-away also discards the candidate.
    open_pins()
    verify_dock_pin_label(shot("pins-preview-closed"), False, "FILES")
    click((panel_x + 65, height - 152))  # Edit Left
    for _ in range(2):
        click((panel_x + 100, height - 153))  # Next destination, to App Search
    click((panel_x + 100, height - 100))  # Done
    park()
    edited = shot("pins-edited")
    verify_dock_pin_label(edited, False, "APP SEARCH")
    verify_dock_pin_label(edited, True, "TERMINAL")
    click((panel_x + 65, height - 85))  # Undo the entire applied edit.
    park()
    undo_edit = shot("pins-undo-edit")
    verify_dock_pin_label(undo_edit, False, "FILES")
    verify_text_pixels(undo_edit, "dock-pins-redo", "REDO")
    click((panel_x + 260, height - 233))  # Redo, without relaunching either pin.
    park()
    verify_dock_pin_label(shot("pins-redo-edit"), False, "APP SEARCH")
    click((panel_x + 65, height - 185))
    verify_text_pixels(shot("pins-search"), "search-title", "APP SEARCH")
    click(center)  # Close Search without changing application focus.
    open_pins()
    verify_dock_pin_label(shot("pins-reopened"), False, "APP SEARCH")
    click((panel_x + 210, height - 115))  # Preview Start preset.
    park()
    review=shot("pins-start-preset-review")
    verify_text_pixels(review,"dock-preset-title","START PRESET?")
    for field,label in (("left-now","APP SEARCH"),("right-now","TERMINAL"),
                        ("left-next","GUIDED HELP"),("right-next","SETTINGS")):
        verify_text_pixels(review,"dock-pins-swap-"+field,label)
    acknowledged_key(session,"ret",activate) # Cancel is initial focus.
    verify_dock_pin_label(shot("pins-start-preset-canceled"),False,"APP SEARCH")
    click((panel_x + 210, height - 115))
    acknowledged_key(session,"tab",focus)
    acknowledged_key(session,"ret",activate) # Confirm, no launch.
    park()
    preset = shot("pins-start-preset")
    verify_dock_pin_label(preset, False, "GUIDED HELP")
    verify_dock_pin_label(preset, True, "SETTINGS")
    click((panel_x + 65, height - 185))
    verify_text_pixels(shot("pins-help"), "settings-title", "SHORTCUTS")
    acknowledged_key(session, "a", "desktop Settings closed")
    open_pins()
    click((panel_x + 65, height - 85))  # Undo preset restores both prior pins.
    park()
    restored = shot("pins-undo")
    verify_dock_pin_label(restored, False, "APP SEARCH")
    verify_dock_pin_label(restored, True, "TERMINAL")

    # Native diagnostic and utility pins reuse the same preview/apply
    # transaction. Empty -> Previous wraps to Unit Tools, Visibility, Decimal Mode,
    # Focus Layout, Favorites, Status, Recent, then Data Size.
    before_utility_pin = len(session.output)
    for steps, label in ((1,"UNIT TOOLS"),(2,"VISIBILITY"),(3,"DECIMAL MODE"),(4,"FOCUS LAYOUT"),(5,"FAVORITES"),(6,"STATUS"),(7,"RECENT")):
        capture = dock_pin_capture_label(label)
        click((panel_x + 65, height - 152))  # Edit Left
        click((panel_x + 100, height - 126))  # Unpin Preview
        for _ in range(steps):
            click((panel_x + 100, height - 180))
        park()
        verify_text_pixels(shot(capture + "-preview"), "settings-title", "PREVIEW " + label, (width - 353, 66))
        click((panel_x + 100, height - 100))  # Apply Pin, never launch.
        park()
        verify_dock_pin_label(shot(capture + "-applied"), False, label)
        click((panel_x + 65, height - 185))
        park()
        opened = shot(capture + "-open")
        if label == "UNIT TOOLS":
            verify_text_pixels(opened,"settings-title","UNIT CONVERTER")
        elif label == "STATUS":
            verify_text_pixels(opened, "status-tray-title", "DESKTOP STATUS")
        elif label == "FOCUS LAYOUT":
            verify_text_pixels(opened,"organizer-title","FOCUS LAYOUT")
            verify_text_pixels(opened,"organizer-focus-status","CHOOSE FOCUS APP")
        elif label == "VISIBILITY":
            verify_text_pixels(opened,"organizer-title","WINDOW VISIBILITY")
            verify_text_pixels(opened,"organizer-visibility-files-state","ACTIVE")
        elif label == "DECIMAL MODE":
            verify_text_pixels(opened,"decimal-calc-title","DECIMAL CALC")
            verify_text_pixels(opened,"decimal-calc-value","0")
        else:
            verify_text_pixels(opened, "settings-title", "FAVORITE COMMANDS" if label == "FAVORITES" else "RECENT COMMANDS", (0, -35))
        verify_text_pixels(opened, "desktop-active-app", "FILES ACTIVE")
        click((60, height - 24))
        open_pins()
        click((panel_x + 65, height - 85))  # Undo just this shortcut.
        park()
        verify_dock_pin_label(shot(capture + "-undo"), False, "APP SEARCH")
    click((panel_x + 65, height - 152))  # Edit Left
    click((panel_x + 100, height - 126))  # Unpin Preview
    for _ in range(8):
        click((panel_x + 100, height - 180))  # Previous -> Data Size
    park()
    verify_text_pixels(shot("pins-utility-preview"), "settings-title", "PREVIEW DATA SIZE", (width - 353, 66))
    click((panel_x + 100, height - 100))  # Apply Pin
    park()
    utility_pinned = shot("pins-utility-applied")
    verify_dock_pin_label(utility_pinned, False, "DATA SIZE")
    verify_dock_pin_label(utility_pinned, True, "TERMINAL")
    click((panel_x + 65, height - 185))
    park()
    utility_opened = shot("pins-utility-open")
    verify_text_pixels(utility_opened, "capacity-title", "DATA SIZE")
    verify_text_pixels(utility_opened, "capacity-bytes", "0")
    verify_text_pixels(utility_opened, "desktop-active-app", "FILES ACTIVE")
    acknowledged_key(session, "a", "desktop Settings closed")
    open_pins()
    click((panel_x + 65, height - 85))  # Undo only the new utility shortcut.
    park()
    utility_restored = shot("pins-utility-undo")
    verify_dock_pin_label(utility_restored, False, "APP SEARCH")
    verify_dock_pin_label(utility_restored, True, "TERMINAL")
    if any(marker.encode() in session.output[before_utility_pin:] for marker in (ACK, NAMED_COMMIT, COMMITTED, READBACK, SHUTDOWN)):
        raise AssertionError("Utility shortcut leaked client input or storage action")
    click(more)
    park()


def verify_status_pointer_edges(frame, pointer: tuple[int, int], held: bool) -> None:
    width, height = frame[:2]
    x, y = pointer
    region = "TOP BAR" if y < 48 else "BOTTOM BAR" if y >= height - 42 else "WORK AREA"
    verify_text_pixels(frame, "status-tray-title", "POINTER EDGES")
    verify_text_pixels(frame, "status-tray-badge", "HELD" if held else "LIVE")
    for row, label in enumerate((f"LEFT {x}  RIGHT {width-1-x}", f"TOP {y}  BOTTOM {height-1-y}",
                                 f"REGION  {region}", "PIXELS FROM FRAME EDGES")):
        verify_text_pixels(frame, "status-tray-detail", label, (0, row*23))


def exercise_desktop_status_tray(session: QemuSession, folder: Path, size: tuple[int, int]) -> None:
    width, height = size
    center = (width // 2, height // 2)
    pointer = center
    panel = width - 434
    status = (width - 90, 22)

    def click(target: tuple[int, int]) -> None:
        nonlocal pointer
        move_pointer(session, pointer, target)
        pointer_button(session, target, 1)
        pointer_button(session, target, 0)
        pointer = target

    def move(target: tuple[int, int]) -> None:
        nonlocal pointer
        move_pointer(session, pointer, target)
        pointer = target

    def shot(label: str) -> tuple[int, int, bytes]:
        return session.shot(folder / f"desktop-0-status-tray-{label}.ppm")

    def line(frame: tuple[int, int, bytes], x: int, y: int, label: str, count: int = 336) -> None:
        if y == 73 and x == panel + 16:
            count = 300  # exclude the independent LIVE/HELD marker
        if count < len(label) * 12:
            raise AssertionError("status proof text exceeds its field")
        ink = bytes((38, 53, 80))
        for dy in range(14):
            for dx in range(count):
                i, local = divmod(dx, 12)
                lit = i < len(label) and local < 10 and GLYPHS[label[i]][dy // 2] & (1 << (4 - local // 2))
                if (color_at(frame, x + dx, y + dy) == ink) != bool(lit):
                    raise AssertionError(f"status tray did not display exact {label!r}")

    # Two actual focus transitions establish a precise latest-first history.
    acknowledged_key(session,"2","R031.1 user switched to Terminal app")
    acknowledged_key(session,"1","R031.1 user switched to Files app")
    baseline = shot("baseline")
    move(status)
    status_hover=shot("hover-tooltip")
    verify_action_tooltip(status_hover,width-248,49,"DESKTOP STATUS")
    move(center)
    status_cleared=shot("hover-cleared")
    verify_text_pixels(status_cleared,"desktop-active-app","FILES ACTIVE")
    if status_cleared!=baseline:
        raise AssertionError("Released status hover changed desktop state")
    click(status)
    overview = shot("overview")
    line(overview, panel + 16, 73, "DESKTOP STATUS")
    line(overview, panel + 16, 110, "ACTIVE APP  FILES")
    line(overview, panel + 16, 133, "VISIBLE WINDOWS  2")
    line(overview, panel + 16, 156, "LAYOUT  FLOATING")
    click((panel + 78, 226))  # real window details
    windows = shot("windows")
    line(windows, panel + 16, 73, "WINDOW DETAILS")
    line(windows, panel + 16, 110, "FILES  ACTIVE")
    click((panel + 78, 226))  # back
    click((panel + 247, 226))
    display = shot("display")
    line(display, panel + 16, 73, "DISPLAY STATUS")
    line(display, panel + 16, 110, f"FRAMEBUFFER  {width} X {height}")
    line(display, panel + 16, 133, f"WORK AREA  {width} X {height - 90}")
    click((panel + 78, 226))  # back
    click((panel + 78, 262))
    inputs = shot("input")
    line(inputs, panel + 16, 73, "INPUT STATUS")
    line(inputs, panel + 16, 133, "PRIMARY BUTTON  RELEASED")
    hold = (panel + 244, 226)
    click(hold)
    move(center)
    held = shot("held")
    line(held, panel + 326, 73, "HELD", 58)
    line(held, panel + 16, 110, f"POINTER XY  {hold[0]} {hold[1]}")
    click((panel + 247, 262))  # compare held input with actual live pointer
    move(center)
    compared = shot("held-input-comparison")
    line(compared, panel + 16, 73, "COMPARE INPUT")
    line(compared, panel + 326, 73, "BOTH", 58)
    line(compared, panel + 16, 110, f"HELD XY  {hold[0]} {hold[1]}")
    line(compared, panel + 16, 133, "HELD BUTTON  RELEASED")
    line(compared, panel + 16, 156, f"LIVE XY  {center[0]} {center[1]}")
    line(compared, panel + 16, 179, "LIVE BUTTON  RELEASED")
    acknowledged_key(session, "tab", "desktop Apps keyboard focus advanced")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    returned = shot("held-input-return")
    line(returned, panel + 16, 73, "INPUT STATUS")
    line(returned, panel + 16, 110, f"POINTER XY  {hold[0]} {hold[1]}")
    click((panel + 78, 302))  # Pointer Edges while holding
    move(center)
    verify_status_pointer_edges(shot("held-pointer-edges"), hold, True)
    click((panel + 78, 226))  # back to the original held Input
    click(hold)
    move(center)
    live = shot("resumed")
    line(live, panel + 326, 73, "LIVE", 58)
    line(live, panel + 16, 110, f"POINTER XY  {center[0]} {center[1]}")

    click((panel + 247, 262))  # live Pointer Edges
    move((width-8, height-8))
    verify_status_pointer_edges(shot("live-pointer-edges-bottom"), (width-8,height-8), False)
    move((width-8,47))
    verify_status_pointer_edges(shot("live-pointer-edges-top"), (width-8,47), False)
    click((panel + 78, 226))  # back to Input
    click((panel + 78, 226))  # back
    click((panel + 240, 262))  # pin menu
    acknowledged_key(session, "tab", "desktop Apps keyboard focus advanced")
    # Park outside the exact text field before the screenshot; focus alone
    # must preview the live value without replacing the header.
    move(center)
    preview = shot("pin-preview")
    line(preview, panel + 16, 156, "NOW FILES ACTIVE")
    line(preview, panel + 16, 179, "NEXT FLOATING LAYOUT")
    verify_text_pixels(preview, "desktop-active-app", "FILES ACTIVE")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    pinned = shot("layout-pin")
    verify_text_pixels(pinned, "desktop-active-app", "FLOATING LAYOUT")
    line(pinned, panel + 16, 156, "NOW FLOATING LAYOUT")
    click((panel + 78, 302))  # reset pin
    verify_text_pixels(shot("reset-pin"), "desktop-active-app", "FILES ACTIVE")
    click((panel + 247, 302))  # return to overview, focus at Pins
    for _ in range(4):
        acknowledged_key(session, "tab", "desktop Apps keyboard focus advanced")
    move(center)
    undo_preview = shot("pin-undo-preview")
    line(undo_preview, panel + 16, 179, "UNDO TO FLOATING LAYOUT")
    verify_text_pixels(undo_preview, "desktop-active-app", "FILES ACTIVE")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    undo_applied = shot("pin-undo-applied")
    line(undo_applied, panel + 16, 179, "REDO TO FILES ACTIVE")
    verify_text_pixels(undo_applied, "desktop-active-app", "FLOATING LAYOUT")
    click((panel + 247, 339))  # Redo only the readout.
    redo_applied=shot("pin-redo-applied")
    verify_text_pixels(redo_applied,"desktop-active-app","FILES ACTIVE")
    line(redo_applied,panel+16,179,"UNDO TO FLOATING LAYOUT")
    click((panel + 247, 339))
    verify_text_pixels(shot("pin-undo-again"),"desktop-active-app","FLOATING LAYOUT")
    click((panel + 240, 262))  # Pin a Readout
    click((panel + 78, 302))  # reset again
    verify_text_pixels(shot("pin-undo-reset"), "desktop-active-app", "FILES ACTIVE")
    click((panel + 247, 339))  # pin actual resolution
    verify_text_pixels(shot("resolution-pin"), "desktop-active-app", f"{width} X {height}")
    click((panel + 78, 339))  # pin actual palette
    verify_text_pixels(shot("palette-pin"), "desktop-active-app", "CRYSTAL LIGHT")
    click((panel + 78, 302))  # reset before leaving
    click((panel + 247, 302))  # back from pins
    click((panel + 78, 339))
    line(shot("diagnostics"), panel + 16, 73, "STATUS DIAGNOSTICS")
    click((panel + 78,339))
    session_changes=shot("session-changes")
    line(session_changes,panel+16,73,"SESSION CHANGES")
    line(session_changes,panel+16,110,"1 FOCUS FILES")
    line(session_changes,panel+16,133,"2 FOCUS TERMINAL")
    click((panel+247,262)) # exact before/after focus, without switching windows
    focus_detail=shot("session-focus-detail")
    verify_session_entry_title(focus_detail, session_changes, "CHANGE DETAIL", 1)
    line(focus_detail,panel+16,110,"1 FOCUS FILES")
    line(focus_detail,panel+16,133,"BEFORE  TERMINAL")
    line(focus_detail,panel+16,156,"AFTER   FILES")
    # Traverse existing retained details in-place; this is review only,
    # not a restoration of the earlier window focus.
    since = len(session.output)
    for _ in range(4):
        acknowledged_key(session, "tab", "desktop Apps keyboard focus advanced")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    older = shot("session-older-detail")
    verify_session_entry_title(older, session_changes, "CHANGE DETAIL", 2)
    line(older, panel+16, 110, "2 FOCUS TERMINAL")
    line(older, panel+16, 133, "BEFORE  FILES")
    line(older, panel+16, 156, "AFTER   TERMINAL")
    verify_text_pixels(older, "desktop-active-app", "FILES ACTIVE")
    click((panel+78,262))  # newer entry through the same visible control
    newer = shot("session-newer-detail")
    verify_session_entry_title(newer, session_changes, "CHANGE DETAIL", 1)
    line(newer, panel+16, 110, "1 FOCUS FILES")
    line(newer, panel+16, 133, "BEFORE  TERMINAL")
    line(newer, panel+16, 156, "AFTER   FILES")
    verify_text_pixels(newer, "desktop-active-app", "FILES ACTIVE")
    if any(marker.encode() in session.output[since:] for marker in (ACK, NAMED_COMMIT, COMMITTED, READBACK, SHUTDOWN)):
        raise AssertionError("Session detail navigation leaked client input or storage action")
    click((panel+78,226))
    click((panel+78,226)) # Diagnostics
    click((panel+247,339)) # History Options
    click((panel+247,262)) # Change Summary
    click((panel+78,262)) # Window and Focus category
    group=shot("history-window-group")
    line(group,panel+16,73,"WINDOW AND FOCUS")
    line(group,panel+16,110,"1 FOCUS FILES")
    line(group,panel+16,133,"2 FOCUS TERMINAL")
    click((panel+78,262)) # First matching exact detail
    line(shot("history-window-first"),panel+16,110,"1 FOCUS FILES")
    click((panel+247,262)) # Older entry
    line(shot("history-window-older"),panel+16,110,"2 FOCUS TERMINAL")
    click((panel+78,226)) # Filtered list, retained selection
    line(shot("history-window-return"),panel+16,73,"WINDOW AND FOCUS")
    click((panel+78,226)) # Summary
    click((panel+78,226)) # Options
    click((panel+78,226)) # Diagnostics
    click((panel+78,339)) # Original complete Session Changes list
    click((panel+78,262)) # Clear only after separate confirmation.
    line(shot("session-clear-review"),panel+16,73,"CLEAR CHANGES?")
    click((panel+78,226))
    line(shot("session-clear-canceled"),panel+16,110,"1 FOCUS FILES")
    click((panel+78,262))
    click((panel+247,226))
    line(shot("session-cleared"),panel+16,110,"NO SESSION CHANGES")
    click((panel+78,226)) # Back to Diagnostics, no new entries.
    click((panel+247,339)) # Privacy options; no default activation.
    options=shot("history-options")
    line(options,panel+16,73,"HISTORY OPTIONS")
    line(options,panel+16,110,"TRACKING ON")
    click((panel+247,262)) # Read-only summary, after explicit history clear.
    summary=shot("history-summary-empty")
    line(summary,panel+16,73,"CHANGE SUMMARY")
    line(summary,panel+16,110,"WINDOW AND FOCUS  0")
    line(summary,panel+16,133,"APPEARANCE  0")
    line(summary,panel+16,156,"ACCESS AND LABELS  0")
    line(summary,panel+16,179,"0 RETAINED  SESSION ONLY")
    click((panel+247,262)) # Appearance group, empty after clear.
    group=shot("history-appearance-empty")
    line(group,panel+16,73,"APPEARANCE")
    line(group,panel+16,110,"NO RETAINED MATCHES")
    click((panel+78,226))
    line(shot("history-summary-return"),panel+16,73,"CHANGE SUMMARY")
    click((panel+78,226))
    click((panel+78,262)) # Explicit pause, not clear.
    line(shot("history-paused"),panel+16,110,"TRACKING PAUSED")
    click(status)
    acknowledged_key(session,"2","R031.1 user switched to Terminal app")
    acknowledged_key(session,"1","R031.1 user switched to Files app")
    click(status)
    click((panel+78,339))
    click((panel+78,339))
    line(shot("history-pause-no-backfill"),panel+16,110,"NO SESSION CHANGES")
    click((panel+78,226))
    click((panel+247,339))
    click((panel+78,262)) # Resume records only new accepted actions.
    line(shot("history-resumed"),panel+16,110,"TRACKING ON")
    click((panel+78,226))
    click((panel + 247, 226))
    edges = shot("display-edges")
    line(edges, panel + 16, 73, "DISPLAY EDGES")
    line(edges, panel + 16, 110, f"FRAME LAST PIXEL  {width-1} {height-1}")
    line(edges, panel + 16, 156, f"WORK BOTTOM  {height-43}")
    click((panel + 78, 226))  # the Diagnostics entry retains focus
    click((panel + 78, 262))
    visual = shot("visual-aids")
    line(visual, panel + 16, 73, "VISUAL AIDS")
    line(visual, panel + 16, 110, "ADVANCED AIDS  0")
    click((panel + 78, 226))
    click((panel + 247, 262))
    line(shot("window-edges"), panel + 16, 73, "WINDOW EDGES")
    click(status)
    move(center)
    if shot("closed") != baseline:
        raise AssertionError("status tray changed the normal desktop after closing and resetting the pin")

    # Explicit session reference survives closing the tray, unlike Hold.
    def open_checkpoint() -> None:
        click(status)
        click((panel + 78, 339))  # Diagnostics
        click((panel + 247, 302))  # Checkpoint

    open_checkpoint()
    checkpoint = shot("checkpoint-empty")
    line(checkpoint, panel + 16, 73, "DESKTOP CHECKPOINT")
    line(checkpoint, panel + 16, 110, "NO CHECKPOINT")
    acknowledged_key(session, "tab", "desktop Apps keyboard focus advanced")  # Back
    acknowledged_key(session, "tab", "desktop Apps keyboard focus advanced")  # Set checkpoint
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    line(shot("checkpoint-saved"), panel + 16, 110, "WINDOWS  SAME")
    click(status)
    move(center)
    acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
    open_checkpoint()
    changed = shot("checkpoint-changed")
    line(changed, panel + 16, 110, "WINDOWS  CHANGED")
    line(changed, panel + 16, 133, "DISPLAY  SAME")
    line(changed, panel + 16, 156, "VISUAL AIDS  SAME")
    click((panel + 78, 262))  # Compare Windows
    changed_windows = shot("checkpoint-window-diff")
    line(changed_windows, panel + 16, 73, "COMPARE WINDOWS")
    line(changed_windows, panel + 16, 110, "ACTIVE APP  CHANGED")
    click((panel + 78, 262))  # Files actual saved and live values
    values = shot("checkpoint-files-values")
    line(values, panel + 16, 73, "FILES VALUES")
    line(values, panel + 16, 110, "SAVED ACTIVE")
    line(values, panel + 16, 156, "LIVE  VISIBLE")
    click((panel + 78, 226))  # Back returns focus to Files Values.
    acknowledged_key(session, "down", "desktop Apps keyboard focus advanced")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    values = shot("checkpoint-terminal-values")
    line(values, panel + 16, 73, "TERMINAL VALUES")
    line(values, panel + 16, 110, "SAVED VISIBLE")
    line(values, panel + 16, 156, "LIVE  ACTIVE")
    click((panel + 78, 226))
    click((panel + 78, 302))  # Focus/layout and visible count
    values = shot("checkpoint-focus-values")
    line(values, panel + 16, 110, "SAVED FILES FLOATING")
    line(values, panel + 16, 133, "LIVE  TERMINAL FLOATING")
    line(values, panel + 16, 156, "SAVED 2 VISIBLE")
    line(values, panel + 16, 179, "LIVE  2 VISIBLE")
    click((panel + 78, 226))
    click((panel + 78, 226))  # Back to Checkpoint
    click((panel + 78, 302))  # Visual summary
    click((panel + 78, 262))
    pointer_values = shot("checkpoint-pointer-values")
    line(pointer_values, panel + 16, 73, "POINTER VALUES")
    line(pointer_values, panel + 16, 110, "SAVED STANDARD COLOR")
    line(pointer_values, panel + 16, 133, "LIVE  STANDARD COLOR")
    click((panel + 78, 226))
    click((panel + 247, 262))
    aids_values = shot("checkpoint-aid-values")
    line(aids_values, panel + 16, 73, "VISUAL AID VALUES")
    line(aids_values, panel + 16, 110, "SAVED AIDS 0 READING 0")
    line(aids_values, panel + 16, 133, "LIVE  AIDS 0 READING 0")
    line(aids_values, panel + 16, 156, "SAVED LABEL OFF EDGE OFF DEFAULT", 384)
    line(aids_values, panel + 16, 179, "LIVE  LABEL OFF EDGE OFF DEFAULT", 384)
    click((panel + 78, 262))
    named = shot("checkpoint-pointer-marks")
    line(named, panel + 16, 73, "POINTER MARKS")
    line(named, panel + 16, 110, "LOCATOR OFF TO OFF")
    click((panel + 78, 226))
    acknowledged_key(session, "down", "desktop Apps keyboard focus advanced")
    acknowledged_key(session, "ret", "desktop Apps keyboard selection acknowledged")
    named = shot("checkpoint-pointer-focus")
    line(named, panel + 16, 73, "POINTER AND FOCUS")
    line(named, panel + 16, 110, "EXTRA LARGE OFF TO OFF")
    click((panel + 78, 226))
    click((panel + 247, 302))
    named = shot("checkpoint-desktop-aids")
    line(named, panel + 16, 110, "DIM WALLPAPER OFF TO OFF")
    click((panel + 78, 226))
    click((panel + 78, 226))
    click((panel + 78, 226))  # Back to Checkpoint
    click((panel + 247, 262))  # Compare Display
    compared = shot("checkpoint-display-diff")
    line(compared, panel + 16, 110, f"SAVED {width} X {height}")
    line(compared, panel + 16, 133, f"LIVE  {width} X {height}")
    click((panel + 78, 226))  # Back
    click((panel + 247, 226))  # Replace reference with live state
    line(shot("checkpoint-replaced"), panel + 16, 110, "WINDOWS  SAME")
    click((panel + 78, 339))  # Undo replacement, live Terminal stays active.
    line(shot("checkpoint-undo-replace"), panel + 16, 110, "WINDOWS  CHANGED")
    click((panel+247,339)) # Redo replacement, never change live state.
    line(shot("checkpoint-redo-replace"),panel+16,110,"WINDOWS  SAME")
    click((panel+78,339))
    line(shot("checkpoint-undo-replace-again"),panel+16,110,"WINDOWS  CHANGED")
    click((panel + 247, 302))  # Clear
    line(shot("checkpoint-cleared"), panel + 16, 110, "NO CHECKPOINT")
    click((panel + 78, 339))  # Undo Clear.
    line(shot("checkpoint-undo-clear"), panel + 16, 110, "WINDOWS  CHANGED")
    click((panel+247,339)) # Redo exact empty reference.
    line(shot("checkpoint-redo-clear"),panel+16,110,"NO CHECKPOINT")
    click((panel + 247, 302))  # No-op clear leaves no checkpoint as before.
    click(status)
    move(center)
    acknowledged_key(session, "1", "R031.1 user switched to Files app")

    # Real multi-packet physical drag records one accepted movement only.
    # Verify translated content independently of the session history label.
    title, mid, displaced = (100, 90), (120, 100), (140, 110)
    move(title)
    pointer_button(session, title, 1)
    move_pointer(session, title, mid, 1)
    move_pointer(session, mid, displaced, 1)
    pointer_button(session, displaced, 0)
    pointer = displaced
    move(center)
    verify_text_pixels(shot("session-window-moved"), "files-note", "HELLO INDIANOS", (40, 20))
    click(status)
    click((panel + 78, 339))
    click((panel + 78, 339))
    moved = shot("session-movement-history")
    line(moved, panel + 16, 110, "1 FILES MOVED")
    line(moved, panel + 16, 133, "2 FOCUS FILES")
    click((panel + 247, 262))  # inspect the exact retained movement
    detail = shot("session-movement-detail")
    verify_session_entry_title(detail, moved, "CHANGE DETAIL", 1)
    line(detail, panel + 16, 110, "1 FILES MOVED")
    line(detail, panel + 16, 133, "FROM X Y  45 75")
    line(detail, panel + 16, 156, "TO X Y    85 95")
    click((panel + 78, 226))
    line(shot("session-movement-detail-return"), panel + 16, 110, "1 FILES MOVED")
    click(status)
    # Restore the exact initial location for the later desktop journeys.
    move(displaced)
    pointer_button(session, displaced, 1)
    move_pointer(session, displaced, title, 1)
    pointer_button(session, title, 0)
    pointer = title
    move(center)
    verify_text_pixels(shot("session-window-restored"), "files-note", "HELLO INDIANOS")
    click(status)
    click((panel + 78, 339))
    click((panel + 78, 339))
    restored = shot("session-movement-restored")
    line(restored, panel + 16, 110, "1 FILES MOVED")
    line(restored, panel + 16, 133, "2 FILES MOVED")
    line(restored, panel + 16, 156, "3 FOCUS FILES")
    click(status)
    move(center)


def exercise_launcher_backdrop(session: QemuSession, folder: Path, size: tuple[int, int]) -> None:
    width, height = size
    center = (width // 2, height // 2)
    title, displaced = (100, 90), (140, 110)
    probe = (25, height - 222)
    acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
    move_pointer(session, center, displaced)
    before = session.shot(folder / "desktop-0-apps-backdrop-baseline.ppm")
    move_pointer(session, displaced, title)
    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    opened = session.shot(folder / "desktop-0-apps-backdrop-open.ppm")
    if color_at(opened, *probe) == color_at(before, *probe):
        raise AssertionError("Apps was not visible before the outside press")
    since = len(session.output)
    pointer_button(session, title, 1)
    move_pointer(session, title, displaced, 1)
    pointer_button(session, displaced, 0)
    dismissed = session.shot(folder / "desktop-0-apps-backdrop-dismissed.ppm")
    if dismissed != before:
        raise AssertionError("Outside press did not dismiss Apps without changing the windows")
    if b"desktop physical focus: Files" in session.output[since:]:
        raise AssertionError("Dismissal leaked focus to the Files title bar")
    physical_focus(session, displaced, displaced, "Files")
    move_pointer(session, displaced, center)


def verify_large_session(frame, page: str) -> None:
    height=frame[1]
    ink=bytes((38,53,80))
    heading="INPUT SAFETY" if page=="guide" else "SESSION CONTROLS"
    labels=[(36,height-292,308,heading),(42,height-65,308,"A CLOSE  BS BACK")]
    if page=="menu":
        labels += [(42,height-252,308,"FILES ACTIVE"),(42,height-228,308,"CHOOSE A SESSION ACTION"),
                   (42,height-202+4,144,"BACK TO APPS"),(210,height-202+4,128,"POWER GUIDE")]
    elif page=="guide":
        labels += [(42,height-offset,308,txt) for offset,txt in zip((252,226,200,174),
            ("CANCEL IS THE DEFAULT","Y ARMS THE ACTION","P CONFIRMS ONLY WHEN ARMED","MOUSE NEVER SUBMITS POWER"))]
    else:
        labels += [(42,height-offset,308,txt) for offset,txt in zip((260,237,214,191),
            ("END SESSION","DISK SYNC REQUIRED","Y OR ARM ACTION" if page=="confirm" else "P TO CONFIRM","APPS WILL CLOSE"))]
        labels += [(42,height-164+4,296,"CANCEL"),
                   (42,height-(128 if page=="confirm" else 96)+4,296,"ARM ACTION" if page=="confirm" else "DISARM")]
        for y in (height-164,height-164+28):
            if color_at(frame,120,y)!=bytes((105,216,255)):
                raise AssertionError("Session Cancel lost its cool focus edge")
    for x,y,lane,label in labels:
        scale=3 if len(label)*18<=lane else 2
        pitch=6*scale if len(label)*6*scale<=lane else 5*scale+1
        if (len(label)-1)*pitch+5*scale>lane:
            raise AssertionError("Session label exceeds allocated lane")
        for dy in range(21):
            for dx in range((len(label)-1)*pitch+5*scale):
                i,bit=divmod(dx,pitch)
                lit=bit<5*scale and GLYPHS[label[i]][dy//3] & (1<<(4-bit//scale))
                if (color_at(frame,x+dx,y+dy)==ink)!=bool(lit):
                    raise AssertionError(f"Accessible session glyph mismatch: {label} at {dx},{dy}")


def verify_large_window_switcher(frame, *, exact_geometry: bool=False) -> None:
    width,height=frame[:2]
    left,top=(width-432)//2,(height-204)//2
    ink,white=bytes((38,53,80)),bytes((255,255,255))
    labels=[(left+18,top+10,300,"WINDOW SWITCHER",ink),
            (left+23,top+51,248,"1 FILES",ink),
            (left+280,top+51,132,"ACTIVE",ink),
            (left+23,top+107,248,"2 TERMINAL",white),
            (left+280,top+107,132,"OPEN",white),
            (left+18,top+176,396,"TAB MOVE  ENTER SWITCH  A CANCEL",ink)]
    if exact_geometry:
        ww=min(max(width*49//100,338),786,width-80)
        wh=min(max(height*50//100,294),822,height-110)
        for offset,x,y,fg in ((73,45,75,ink),(129,width-ww-36,height-wh-65,white)):
            labels.append((left+23,top+offset,386,f"X {x} Y {y} W {ww} H {wh}",fg))
    for x,y,lane,label,fg in labels:
        scale=3 if len(label)*18<=lane else 2
        for dy in range(21):
            for dx in range(lane):
                index,bit=divmod(dx,6*scale)
                lit=index<len(label) and bit<5*scale and GLYPHS[label[index]][dy//3] & (1<<(4-bit//scale))
                if (color_at(frame,x+dx,y+dy)==fg)!=bool(lit):
                    raise AssertionError(f"Enlarged window chooser lost glyph pixels: {label}")
    for x,y in ((left+100,top+104),(left+100,top+151),(left+13,top+122),(left+419,top+122)):
        if color_at(frame,x,y)!=bytes((105,216,255)):
            raise AssertionError("Enlarged window chooser omitted a cool focus edge")


def verify_switcher_geometry(frame: tuple[int, int, bytes], selected: int,
                             files_origin: tuple[int, int] = (45, 75)) -> None:
    """Require both live outer frames, not a static app label or selection color."""
    width, height = frame[:2]
    ww = min(max(width * 49 // 100, 338), 786, width - 80)
    wh = min(max(height * 50 // 100, 294), 822, height - 110)
    terminal_origin = (width - ww - 36, height - wh - 65)
    for index, (app, (x, y)) in enumerate(
            (("files", files_origin), ("terminal", terminal_origin))):
        state = "selected" if selected == index else "open"
        verify_text_pixels(frame, f"switcher-{app}-geometry-{state}",
                           f"X {x} Y {y} W {ww} H {wh}")


def verify_switcher_cancel_button(frame, *, large: bool=False) -> None:
    width,height=frame[:2]
    left,top=(width-432)//2,(height-(204 if large else 176))//2
    x,y=left+(332 if large else 336),top+(10 if large else 13)
    # The enlarged label uses a 2-pixel horizontal and 3-pixel vertical font.
    for dy in range(21 if large else 14):
        for dx in range(72):
            i,bit=divmod(dx,12)
            lit=bit<10 and GLYPHS["CANCEL"[i]][dy//(3 if large else 2)]&(1<<(4-bit//2))
            expected=bytes((255,255,255) if lit else (83,65,145))
            if color_at(frame,x+dx,y+dy)!=expected:
                raise AssertionError("Switcher Cancel control lost a glyph or its background")


def verify_switcher_hover(frame, target: str, *, large: bool=False) -> None:
    width,height=frame[:2];left=(width-432)//2;top=(height-(204 if large else 176))//2
    accent=bytes((105,216,255) if large else (247,159,60))
    y=top+(16 if target=="cancel" else 58)
    if color_at(frame,left+417,y)!=accent:
        raise AssertionError("Switcher hover edge is missing")
    pitch=56 if large else 42
    if (color_at(frame,left+17,top+50)!=bytes((236,241,253)) or
            color_at(frame,left+17,top+50+pitch)!=bytes((83,65,145))):
        raise AssertionError("Unpressed hover changed switcher keyboard selection")


def exercise_window_switcher(session: QemuSession, folder: Path, size: tuple[int, int]) -> None:
    opened = "desktop Window Switcher opened"
    selection = "desktop Window Switcher selection changed"
    confirmed = "desktop Window Switcher activated"
    canceled = "desktop Window Switcher canceled"

    def shot(label: str) -> tuple[int, int, bytes]:
        return session.shot(folder / f"desktop-0-switcher-{label}.ppm")

    def selected(frame: tuple[int, int, bytes], slot: int) -> None:
        verify_text_pixels(frame, "switcher-title", "WINDOW SWITCHER")
        width, height, _ = frame
        x, y = (width - 432) // 2 + 17, (height - 176) // 2 + 50
        for row in (0, 1):
            rgb = bytes((83, 65, 145) if row == slot else (236, 241, 253))
            if color_at(frame, x, y + row * 42) != rgb:
                raise AssertionError("window switcher row does not visibly match selection")

    def check_minimized_card(frame: tuple[int, int, bytes]) -> None:
        w, h, pixels = frame
        x, y = (w - 432) // 2 + 280, (h - 176) // 2 + 92
        for row in range(14):
            for col in range(9 * 12):
                ch, dx = divmod(col, 12)
                bit = dx < 10 and GLYPHS["MINIMIZED"[ch]][row // 2] & (1 << (4 - dx // 2))
                offset = ((y + row) * w + x + col) * 3
                expected = b"\xff\xff\xff" if bit else bytes((83,65,145))
                if pixels[offset:offset+3] != expected:
                    raise AssertionError("minimized Terminal status is not visible")

    # The actual pointer starts at the center of the guest, crossing the
    # new geometry text. Move it physically away from the dialog before
    # requiring every glyph and trailing cell. Restore its origin on exit.
    width, height = size
    center = (width // 2, height // 2)
    park = (width - 8, height - 12)  # Clear the compact Terminal dock label.
    move_pointer(session, center, park)
    acknowledged_key(session, "tab", opened)
    active = shot("open")
    selected(active, 1)
    verify_switcher_geometry(active, 1)
    verify_text_pixels(active, "switcher-footer", "TAB MOVE  ENTER SWITCH  A CANCEL")
    verify_text_pixels(active, "desktop-active-app", "FILES ACTIVE")
    # Released motion offers a distinct cue, not a selection or activation.
    hover=((width-432)//2+35,(height-176)//2+68)
    move_pointer(session,park,hover)
    hovered=shot("unpressed-hover")
    verify_switcher_hover(hovered,"files")
    verify_text_pixels(hovered,"desktop-active-app","FILES ACTIVE")
    move_pointer(session,hover,park)
    cleared=shot("unpressed-hover-cleared")
    selected(cleared,1);verify_switcher_geometry(cleared,1)
    acknowledged_key(session, "tab", selection)
    changed_selection = shot("selection")
    selected(changed_selection, 0)
    verify_switcher_geometry(changed_selection, 0)
    verify_text_pixels(changed_selection, "switcher-footer", "TAB MOVE  ENTER RETURN  A CANCEL")
    verify_text_pixels(changed_selection, "desktop-active-app", "FILES ACTIVE")
    acknowledged_key(session, "a", canceled)
    verify_text_pixels(shot("cancel"), "desktop-active-app", "FILES ACTIVE")
    # Exercise the explicit native Cancel control, not a click-away.
    acknowledged_key(session, "tab", opened)
    verify_switcher_cancel_button(shot("explicit-cancel-ready"))
    target=((width-432)//2+370,(height-176)//2+20)
    move_pointer(session,park,target)
    verify_switcher_hover(shot("explicit-cancel-hover"),"cancel")
    pointer_button(session,target,1)
    since=len(session.output)
    pointer_button(session,target,0)
    session.until("desktop Window Switcher pointer closed",20,since=since)
    move_pointer(session,target,park)
    verify_text_pixels(shot("explicit-cancel-closed"),"desktop-active-app","FILES ACTIVE")

    acknowledged_key(session, "m", "R031.1 Terminal minimized")
    acknowledged_key(session, "tab", opened)
    minimized = shot("minimized")
    selected(minimized, 1)
    check_minimized_card(minimized)
    verify_switcher_geometry(minimized, 1)
    verify_text_pixels(minimized, "switcher-footer", "TAB MOVE  ENTER RESTORE  A CANCEL")
    verify_text_pixels(minimized, "desktop-active-app", "FILES ACTIVE")
    acknowledged_key(session, "ret", confirmed)
    restored = shot("restored")
    verify_text_pixels(restored, "desktop-active-app", "TERMINAL ACTIVE")
    verify_text_pixels(restored, "dock-terminal", "2 TERMINAL")
    acknowledged_key(session, "1", "R031.1 user switched to Files app")
    move_pointer(session, park, center)


def boot(qemu: str, iso: Path, ovmf: Path, disk: Path, folder: Path, index: int) -> None:
    # The full desktop journey retains thousands of legitimate scheduling,
    # frame and input acknowledgements. The previous 2 MB budget was exhausted
    # by the Files Reader journey after 38 minutes with no kernel fatal. Keep
    # a bounded full transcript (including every freshness and fatal check),
    # and leave shorter boot/fault scenarios on the original 2 MB limit.
    process, sock, session = spawn(qemu, iso, ovmf, disk, folder, f"desktop-{index}",
                                   serial_limit=8_000_000)
    try:
        session.until("IndianOS normal desktop: selected storage admitted", 45)
        session.until(COMPOSITOR, 20)
        session.until(READY, 20)
        session.ready_observed = time.monotonic()
        verify_boot_stack(bytes(session.output))
        session.until("R031.9 real file and directory contents rendered into Files window", 20)
        frame = session.shot(folder / f"desktop-{index}-initial.ppm")
        check_two_windows(frame)
        verify_crystal_light(frame)
        retain_frame_cost(session, folder / f"desktop-{index}-startup-cost.json", frame[:2])
        verify_text_pixels(frame, "files-directory",
                           "f:readme " if index == 0 else "f:readme f:a d:docs ",
                           require_clear_files_canvas=True)
        verify_text_pixels(frame, "files-note", "HELLO INDIANOS" if index == 0 else PAYLOAD,
                           require_clear_files_canvas=True)
        verify_text_pixels(frame, "files-lock", "UNLOCKED", require_clear_files_canvas=True)
        if PHYSICAL.encode() in session.output:
            raise AssertionError("physical-origin evidence appeared before physical input")
        # Real UART bytes must not be accepted as physical desktop commands.
        serial_at = len(session.output)
        session.serial(b"qaa21")
        session.drain_serial(0.5)
        serial_frame = session.shot(folder / f"desktop-{index}-uart-negative.ppm")
        verify_uart_ignored(frame, serial_frame, bytes(session.output), serial_at)
        input_at = len(session.output)
        pointer_window_acceptance(session, folder, index, frame)
        # The window lifecycle scenario leaves Terminal active. Restore Files
        # so each existing keyboard transition has an observable focus change.
        acknowledged_key(session, "1", "R031.1 user switched to Files app")
        frame = session.shot(folder / f"desktop-{index}-window-lifecycle-complete.ppm")
        actions = [("a", "R031.1 application launcher OPEN"),
                   ("a", "R031.1 application launcher CLOSED"),
                   ("2", "R031.1 user switched to Terminal app"),
                   ("1", "R031.1 user switched to Files app"),
                   ("2", "R031.1 user switched to Terminal app")]
        for step, (key, marker) in enumerate(actions):
            frame = physical_key(session, key, marker, folder, index, step, frame, False)
        verify_irq_ingress(bytes(session.output), input_at)
        acknowledged_key(session, "1", "R031.1 user switched to Files app")
        # Preserve the one-time first physical keyboard ingress proof above.
        if index == 0:
            exercise_window_switcher(session, folder, frame[:2])
            exercise_desktop_status_tray(session, folder, frame[:2])
            exercise_appearance_preview(session, folder)
            exercise_launcher_app_rows(session, folder, frame[:2])
            exercise_launcher_keyboard(session, folder, frame[:2])
            exercise_launcher_backdrop(session, folder, frame[:2])
            exercise_launcher_arrows(session, folder, frame[:2])
            exercise_theme_studio(session, folder, frame[:2])
            exercise_wallpaper_profiles(session, folder, frame[:2])
            exercise_theme_workshop(session, folder, frame[:2])
            exercise_minimal_pearl(session, folder, frame[:2])
            exercise_app_search(session, folder, frame[:2])
            exercise_app_command_palette(session, folder, frame[:2])
            exercise_desktop_settings(session, folder, frame[:2])
            exercise_dock_quick_actions(session, folder, frame[:2])
            exercise_window_organizer(session, folder, frame[:2])
            exercise_precision_layout(session, folder, frame[:2])
            exercise_session_controls(session, folder, frame[:2])
        frame = session.shot(folder / f"desktop-{index}-files-focus.ppm")
        frame = physical_key(session, "2", "R031.1 user switched to Terminal app",
                             folder, index, 8, frame, False)
        editing_at = acknowledged_key(session, "ret")
        if index != 0:  # Initial boot already verified its first edit during Apps Search.
            verify_editor_authority(bytes(session.output), editing_at)
        editing = session.shot(folder / f"desktop-{index}-editor.ppm")
        changed(frame, editing, "normal Terminal activation")
        pointer_focus_acceptance(session, folder, index, editing)
        if index == 0:
            exercise_terminal_local_tools(session, folder)
        type_command(session, "write " + PAYLOAD if index == 0 else "cat")
        typed = session.shot(folder / f"desktop-{index}-typed.ppm")
        changed(editing, typed, "physical normal Terminal command", 1)
        start = acknowledged_key(session, "ret")
        if index == 0:
            session.until(COMMITTED, 20, since=start)
            session.until(PERSISTED, 20, since=start)
        else:
            session.until(DISPLAYED, 20, since=start)
            session.until(READBACK, 20, since=start)
            session.drain_serial(0.1)
            exact_terminal_line(bytes(session.output), start, READBACK)
        result = session.shot(folder / f"desktop-{index}-result.ppm")
        changed(typed, result, "selected-volume Terminal result")
        verify_text_pixels(result, "terminal", "SAVED" if index == 0 else PAYLOAD)
        verify_text_pixels(result, "files-note", PAYLOAD)
        if index == 0:
            files_repainted(typed, result)
        for text, expected in (("ls", "IndianOS user: R055 Terminal directory: "),
                               ("stat", "IndianOS user: R055 Terminal stat: 10 BYTES")):
            type_command(session, text)
            typed = session.shot(folder / f"desktop-{index}-{text}-typed.ppm")
            start = acknowledged_key(session, "ret")
            session.until(expected, 20, since=start)
            session.drain_serial(0.1)
            if text == "ls":
                verify_listing(bytes(session.output), start,
                               {"f:readme"} if index == 0 else {"f:readme", "f:a", "d:docs"})
            else:
                exact_terminal_line(bytes(session.output), start, expected)
            result = session.shot(folder / f"desktop-{index}-{text}-result.ppm")
            changed(typed, result, "selected-volume " + text)
        exercise_graphical_notes(session, folder, index)
        if index == 0:
            for step, (command, listing, structural) in enumerate((
                    ("mv tmp a", "f:readme f:a ", True),
                    ("touch gone", "f:readme f:a f:gone ", True),
                    ("put gone=" + G1_PAYLOAD, "f:readme f:a f:gone ", False),
                    ("rm gone", "f:readme f:a ", True),
                    ("mkdir docs", "f:readme f:a d:docs ", True))):
                type_named_command(session, command)
                before = session.shot(folder / f"desktop-{index}-named-{step}-typed.ppm")
                submitted = acknowledged_key(session, "ret")
                session.until(NAMED_COMMIT, 20, since=submitted)
                result = session.shot(folder / f"desktop-{index}-named-{step}-result.ppm")
                verify_text_pixels(result, "terminal", "SAVED")
                verify_text_pixels(result, "files-directory", listing)
                verify_text_pixels(result, "files-note", PAYLOAD)
                if structural:
                    files_repainted(before, result)
        type_named_command(session, "cat a")
        typed = session.shot(folder / f"desktop-{index}-named-readback-typed.ppm")
        submitted = acknowledged_key(session, "ret")
        session.until(G1_READBACK, 20, since=submitted)
        session.drain_serial(0.1)
        exact_terminal_line(bytes(session.output), submitted, G1_READBACK)
        result = session.shot(folder / f"desktop-{index}-named-readback.ppm")
        changed(typed, result, "named persistent-file graphical readback")
        verify_text_pixels(result, "terminal", G1_PAYLOAD)
        verify_text_pixels(result, "files-directory", "f:readme f:a d:docs ")
        acknowledged_key(session, "tab")
        if index == 0:
            exercise_files_browser(session, folder)
        exercise_files_to_notes(session, folder, index)
        acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
        result = session.shot(folder / f"desktop-{index}-files-notes-shutdown-baseline.ppm")
        shutdown_at = len(session.output)
        physical_key(session, "q", SHUTDOWN, folder, index, 9, result, False)
        session.until(STOPPED, 30, since=shutdown_at)
        session.drain_serial(0.1)
        verify_runtime(bytes(session.output), shutdown_at)
    except Exception as error:
        capture_boot_failure(session, folder, f"desktop-{index}", error)
        raise
    finally:
        close(process, sock, session, folder / f"desktop-{index}.serial.log")
    print(f"Normal desktop boot {index + 1}/2: four ring3 services, physical input, selected GPT readback and cleanup PASS")


def exercise_files_to_notes(session: QemuSession, folder: Path, index: int) -> None:
    """Open an exact Files selection through physical input, with no early I/O."""
    action = "desktop Files browser action acknowledged"
    open_confirm = "desktop Files selected name presented for Notes confirmation"
    named_read = "desktop broker read named selected-volume file"
    def shot(label: str):
        return settled_frame(session, folder / f"desktop-{index}-files-notes-{label}.ppm")
    def expect(row: int, label: str) -> None:
        verify_text_pixels(shot(f"row-{row}"), f"files-browser-{row}", label)

    acknowledged_key(session, "1", "R031.1 user switched to Files app")
    if index == 0:
        baseline=shot("browse-entry")
        verify_text_pixels(baseline,"files-browse-button","V BROWSE/CLOSE")
        pointer=re.findall(rb"desktop physical pointer x=0x([0-9a-f]{8}) y=0x([0-9a-f]{8})",session.output)
        if not pointer:raise AssertionError("No current pointer before Files browse action")
        previous=tuple(int(coordinate,16) for coordinate in pointer[-1])
        x,y,_=text_field_bounds(baseline,"files-browse-button")
        target=(x+50,y+7)
        move_pointer(session,previous,target)
        for step,expected in enumerate(("desktop Files browser opened","desktop Files browser closed","desktop Files browser opened")):
            if step==1:
                # Unlike a typed V inside a filter, an explicit close
                # button must close the private Files pane, not edit text.
                for key in ("f","z"):
                    acknowledged_key(session,key,action)
                verify_text_pixels(shot("filter-before-pointer-close"),"files-browser-1","FIND Z")
            start=len(session.output)
            pointer_button(session,target,1);session.until(expected,20,since=start)
            pointer_button(session,target,0)
        center=(baseline[0]//2,baseline[1]//2)
        move_pointer(session,target,center)
        opened=shot("browse-pointer-open")
        verify_text_pixels(opened,"files-browser-0","SHARED FILES    F FIND")
        verify_text_pixels(opened,"files-browser-1","DISK ORDER  1/3")
        x,y,_=text_field_bounds(opened,"files-browser-4")
        row=(x+80,y+7)
        move_pointer(session,center,row)
        boundary=len(session.output)
        pointer_button(session,row,1)
        session.until("desktop Files pointer selection acknowledged",20,since=boundary)
        pointer_button(session,row,0);move_pointer(session,row,center)
        verify_text_pixels(shot("pointer-folder-selected"),"files-browser-4","> DIR DOCS")
        if any(marker in session.output[boundary:] for marker in (NAMED_COMMIT.encode(),named_read.encode(),open_confirm.encode())):
            raise AssertionError("Single-click Files selection opened or mutated an entry")
        acknowledged_key(session,"d",action)
    else:
        acknowledged_key(session, "v", "desktop Files browser opened")
        for key in ("down", "down", "d"):
            acknowledged_key(session, key, action)
    expect(5, "FOLDERS CANNOT OPEN")
    for key in ("up", "f", "a", "tab"):
        acknowledged_key(session, key, action)
    launch = shot("action")
    verify_text_pixels(launch, "files-browser-3", "> FILE A")
    verify_text_pixels(launch, "files-browser-6", "D OPEN IN NOTES O READ")
    begin = acknowledged_key(session, "d", open_confirm)
    confirm = shot("confirm")
    verify_text_pixels(confirm, "terminal", "OPEN FILE IN NOTES", (0, -58))
    verify_text_pixels(confirm, "terminal", "A", (0, -38))
    acknowledged_key(session, "tab", "desktop Notes returned to Files")
    verify_text_pixels(shot("cancel-restored"), "files-browser-3", "> FILE A")
    if any(mark.encode() in session.output[begin:] for mark in (named_read, NAMED_COMMIT)):
        raise AssertionError("Files handoff or cancel touched note contents")

    if index == 0:
        pointer = re.findall(rb"desktop physical pointer x=0x([0-9a-f]{8}) y=0x([0-9a-f]{8})", session.output)
        if not pointer:
            raise AssertionError("Missing current pointer coordinates for Files handoff")
        previous = tuple(int(coordinate, 16) for coordinate in pointer[-1])
        x, y, _ = text_field_bounds(launch, "files-browser-6")
        target = (x + 110, y + 7)
        files_dock, terminal_dock = (167, launch[1] - 25), (315, launch[1] - 25)
        pointer_at_terminal = physical_focus(session, previous, terminal_dock, "Terminal")
        acknowledged_key(session, "ret")
        type_named_command(session, "cat a")
        pending = shot("busy-draft-before-handoff")
        pointer_at_files = physical_focus(session, pointer_at_terminal, files_dock, "Files")
        busy = acknowledged_key(session, "d", "desktop Files Notes action kept Files open")
        expect(5, "CLOSE TERMINAL DRAFT")
        if any(mark.encode() in session.output[busy:] for mark in (open_confirm, named_read, NAMED_COMMIT)):
            raise AssertionError("Busy Terminal was replaced or dispatched")
        previous = physical_focus(session, pointer_at_files, terminal_dock, "Terminal")
        restored = shot("busy-draft-preserved")
        x, y, width = text_field_bounds(pending, "terminal")
        bounds = (x, y, x + width, y + 14)
        if frame_region(pending, bounds) != frame_region(restored, bounds):
            raise AssertionError("Files handoff replaced the existing Terminal command")
        acknowledged_key(session, "tab")
        acknowledged_key(session, "1", "R031.1 user switched to Files app")
        move_pointer(session, previous, target)
        start = len(session.output)
        pointer_button(session, target, 1)
        session.until(open_confirm, 20, since=start)
        pointer_button(session, target, 0)
        move_pointer(session, target, (launch[0] // 2, launch[1] // 2))
    else:
        start = acknowledged_key(session, "d", open_confirm)
    if named_read.encode() in session.output[start:]:
        raise AssertionError("Files handoff submitted a read before confirmation")
    confirmed = acknowledged_key(session, "ret")
    session.until(named_read, 20, since=confirmed)
    verify_text_pixels(shot("editor" if index == 0 else "reopened"), "terminal", G1_PAYLOAD, (0, -38))
    if index == 0:
        for suffix in ("x", "t"):
            unsaved = len(session.output)
            acknowledged_key(session, "backspace")
            type_named_command(session, suffix)
            session.drain_serial(0.1)
            if NAMED_COMMIT.encode() in session.output[unsaved:]:
                raise AssertionError("Draft committed without physical Save")
            save = acknowledged_key(session, "ret")
            session.until(NAMED_COMMIT, 20, since=save)
            verify_text_pixels(shot("saved-" + suffix), "terminal", "SAVED V VERIFY")
            if suffix == "x":
                # Reopen the same selected row before restoring the cold-boot fixture.
                acknowledged_key(session, "tab", "desktop Notes returned to Files")
                acknowledged_key(session, "d", open_confirm)
                opened = acknowledged_key(session, "ret")
                session.until(named_read, 20, since=opened)
                verify_text_pixels(shot("saved-readback"), "terminal", "violex", (0, -38))
    acknowledged_key(session, "tab", "desktop Notes returned to Files")
    verify_text_pixels(shot("return"), "files-browser-3", "> FILE A")
    acknowledged_key(session, "v", "desktop Files browser closed")


def lease_records(output: bytes, since: int) -> list[bytes]:
    if not 0 <= since < len(output):
        raise AssertionError("invalid fresh native lease evidence boundary")
    lines = output[since:].replace(b"\r", b"").split(b"\n")[:-1]
    # The physical f shortcut is denied synchronously, so its single UART
    # echo precedes PID1's record without an intervening scheduler log.
    # Normalize only that exact known record, never arbitrary log prefixes.
    refused = b"IndianOS user: desktop Files update refused by file service"
    return [line[1:] if line == b"f" + refused else line for line in lines]


def verify_lease_commit(output: bytes, since: int, positioned: bool = False) -> None:
    lines = lease_records(output, since)
    commit = b"IndianOS user: " + NAMED_COMMIT.encode()
    if (lines.count(LEASE_CURSOR) != 1 or lines.count(LEASE_REFRESH) != 1 or
            lines.count(POSITIONED_WRITE) != int(positioned) or
            lines.count(DESCRIPTOR_SYNC) != int(positioned) or lines.count(commit) != 1 or
            lines.index(LEASE_CURSOR) >= lines.index(LEASE_REFRESH) or
            lines.index(LEASE_REFRESH) >= lines.index(commit) or
            (positioned and (lines.index(DESCRIPTOR_SYNC) >= lines.index(POSITIONED_WRITE) or
                             lines.index(POSITIONED_WRITE) >= lines.index(LEASE_CURSOR))) or
            any(marker in lines for marker in (LEASE_ACQUIRED, LEASE_RELEASED, LEASE_DENIED))):
        raise AssertionError("unrelated write lacks fresh original-token verification before commit")


def verify_lease_denial(before: bytes, after: bytes, output: bytes, since: int,
                       marker: bytes = LEASE_DENIED) -> None:
    lines = lease_records(output, since)
    denials = (LEASE_DENIED, b"IndianOS user: desktop Files update refused by file service")
    if marker not in denials:
        raise AssertionError("unknown native read-lease denial evidence")
    if before != after:
        raise AssertionError("protected-file denial changed persistent media")
    if lines.count(marker) != 1 or sum(lines.count(x) for x in denials) != 1:
        raise AssertionError("protected-file denial lacks one exact native error record")
    forbidden = (NAMED_COMMIT.encode(), COMMITTED.encode(), PERSISTED.encode(),
                 LEASE_ACQUIRED, LEASE_CURSOR, LEASE_REFRESH, LEASE_RELEASED, POSITIONED_WRITE, DESCRIPTOR_SYNC,
                 SHUTDOWN.encode(), STOPPED.encode(),
                 b"selected volume sync failed", b"IndianOS recovery:", b"FATAL",
                 b"restarting retired service session")
    if any(marker in output[since:] for marker in forbidden):
        raise AssertionError("read-lease contention committed, replaced authority or retired the session")


def verify_released_lease_write(output: bytes, since: int) -> None:
    lines = lease_records(output, since)
    commit = b"IndianOS user: " + NAMED_COMMIT.encode()
    if (lines.count(LEASE_RELEASED) != 1 or lines.count(commit) != 1 or
            lines.index(LEASE_RELEASED) >= lines.index(commit) or
            any(marker in lines for marker in (LEASE_ACQUIRED, LEASE_CURSOR, LEASE_REFRESH, POSITIONED_WRITE, DESCRIPTOR_SYNC, LEASE_DENIED))):
        raise AssertionError("protected-file write did not follow release of the original lease")


def shared_read_lease_boots(qemu: str, iso: Path, ovmf: Path, disk: Path, folder: Path) -> None:
    """Actual PID2 open/read lock survives unrelated PID1 native mutations.

    User input selects the Files lock action; it never mints a test handle.
    Same-file contention is nondestructive, and release permits a durable edit.
    """
    original = disk.read_bytes()
    process, sock, session = spawn(qemu, iso, ovmf, disk, folder, "shared-read-lease")
    try:
        session.until(READY, 45)
        acknowledged_key(session, "1", "R031.1 user switched to Files app")
        acquired = acknowledged_key(session, "l", LEASE_ACQUIRED.decode())
        session.until(LEASE_CONTROL_ACK, 20, since=acquired)
        session.drain_serial(0.1)
        if lease_records(bytes(session.output), acquired).count(LEASE_ACQUIRED) != 1:
            raise AssertionError("Files did not acquire exactly one native read lease")
        verify_text_pixels(settled_frame(session, folder / "lease-acquired.ppm"),
                           "files-lock", "READ LOCKED")
        # The Files shortcut uses the same protected path API. Ordinary
        # contention must not terminate PID1 or silently release the reader.
        before = disk.read_bytes()
        refused = acknowledged_key(session, "f", "desktop Files update refused by file service")
        session.drain_serial(0.1)
        verify_lease_denial(before, disk.read_bytes(), bytes(session.output), refused,
                           b"IndianOS user: desktop Files update refused by file service")
        verify_text_pixels(session.shot(folder / "lease-files-update-denied.ppm"),
                           "files-lock", "READ LOCKED")
        acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
        acknowledged_key(session, "ret")
        for step, (command, listing) in enumerate((
                ("touch peer", "f:readme f:peer "),
                ("put peer=violet", "f:readme f:peer "),
                ("patch peer 2=xy", "f:readme f:peer "),
                ("mv peer other", "f:readme f:other "))):
            type_named_command(session, command)
            submitted = acknowledged_key(session, "ret")
            session.until(NAMED_COMMIT, 20, since=submitted)
            session.drain_serial(0.1)
            verify_lease_commit(bytes(session.output), submitted, positioned=command.startswith("patch "))
            frame = session.shot(folder / f"lease-unrelated-{step}.ppm")
            verify_text_pixels(frame, "terminal", "SAVED")
            verify_text_pixels(frame, "files-directory", listing)
            verify_text_pixels(frame, "files-note", "HELLO INDIANOS")
            verify_text_pixels(frame, "files-lock", "READ LOCKED")
        for command, label in (("patch readme 1=x", "positioned"), ("put readme=blocked", "replace")):
            type_named_command(session, command)
            before = disk.read_bytes()
            denied = acknowledged_key(session, "ret")
            session.until(LEASE_DENIED.decode(), 20, since=denied)
            session.drain_serial(0.1)
            verify_lease_denial(before, disk.read_bytes(), bytes(session.output), denied)
            frame = session.shot(folder / f"lease-same-file-{label}-denied.ppm")
            verify_text_pixels(frame, "terminal", "IO ERROR")
            verify_text_pixels(frame, "files-lock", "READ LOCKED")
        type_named_command(session, "cat readme")
        read = acknowledged_key(session, "ret")
        marker = "IndianOS user: R051 Terminal readback: HELLO INDIANOS"
        session.until(marker, 20, since=read)
        session.drain_serial(0.1)
        exact_terminal_line(bytes(session.output), read, marker)
        verify_text_pixels(session.shot(folder / "lease-protected-readback.ppm"), "terminal", "HELLO INDIANOS")
        if disk.read_bytes() != before:
            raise AssertionError("readback after lease contention modified persistent media")
        acknowledged_key(session, "tab")
        acknowledged_key(session, "1", "R031.1 user switched to Files app")
        released = acknowledged_key(session, "u", LEASE_RELEASED.decode())
        session.until(LEASE_CONTROL_ACK, 20, since=released)
        verify_text_pixels(settled_frame(session, folder / "lease-released.ppm"), "files-lock", "UNLOCKED")
        acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
        acknowledged_key(session, "ret")
        type_named_command(session, "put readme=permitted")
        submitted = acknowledged_key(session, "ret")
        session.until(NAMED_COMMIT, 20, since=submitted)
        session.drain_serial(0.1)
        verify_released_lease_write(bytes(session.output), released)
        frame = session.shot(folder / "lease-released-write.ppm")
        verify_text_pixels(frame, "files-note", "permitted")
        verify_text_pixels(frame, "terminal", "SAVED")
        acknowledged_key(session, "tab")
        shutdown_at = acknowledged_key(session, "q", SHUTDOWN)
        session.until(STOPPED, 20, since=shutdown_at)
        session.drain_serial(0.1)
        verify_runtime(bytes(session.output), shutdown_at)
    finally:
        close(process, sock, session, folder / "shared-read-lease.serial.log")
    verify_guard(original, disk.read_bytes())
    persisted = disk.read_bytes()
    process, sock, session = spawn(qemu, iso, ovmf, disk, folder, "shared-read-lease-reboot")
    try:
        session.until(READY, 45)
        verify_text_pixels(session.shot(folder / "lease-reboot-initial.ppm"), "files-note", "permitted")
        acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
        acknowledged_key(session, "ret")
        for name, value in (("readme", "permitted"), ("other", "vixyet")):
            type_named_command(session, "cat " + name)
            submitted = acknowledged_key(session, "ret")
            marker = "IndianOS user: R051 Terminal readback: " + value
            session.until(marker, 20, since=submitted)
            session.drain_serial(0.1)
            exact_terminal_line(bytes(session.output), submitted, marker)
            verify_text_pixels(session.shot(folder / f"lease-reboot-{name}.ppm"), "terminal", value)
        acknowledged_key(session, "tab")
        shutdown_at = end_session_with_confirmation(session)
        session.until(STOPPED, 20, since=shutdown_at)
        session.drain_serial(0.1)
        verify_runtime(bytes(session.output), shutdown_at)
    finally:
        close(process, sock, session, folder / "shared-read-lease-reboot.serial.log")
    if disk.read_bytes() != persisted:
        raise AssertionError("shared-file cold readback or synchronized shutdown changed media")
    verify_guard(original, persisted)
    print("Normal desktop native PID2 read lease: unrelated PID1 commits, same-file denial, release and cold reboot PASS")


def rotate_guid(raw: bytes) -> bytes:
    result = bytearray(raw)
    for lba in (1, 255):
        offset = lba * 512
        result[offset + 56:offset + 72] = bytes([0x99]) * 16
        result[offset + 16:offset + 20] = bytes(4)
        checksum = zlib.crc32(result[offset:offset + 92])
        result[offset + 16:offset + 20] = checksum.to_bytes(4, "little")
    return bytes(result)


def abrupt_reboot(qemu: str, iso: Path, ovmf: Path, disk: Path, folder: Path) -> None:
    """Kill QEMU after a committed save, then read through fresh ring3 services.

    This tests unclean guest loss with host storage intact, not a physical
    power cut or a write torn inside an ATA transaction.
    """
    original = disk.read_bytes()
    for attempt in (0, 1):
        process, sock, session = spawn(qemu, iso, ovmf, disk, folder, f"abrupt-{attempt}")
        before = disk.read_bytes()
        try:
            session.until(READY, 45)
            acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
            acknowledged_key(session, "ret")
            commands = ("touch cut", "put cut=saved") if attempt == 0 else ("cat cut",)
            for command in commands:
                type_named_command(session, command)
                submitted = acknowledged_key(session, "ret")
                session.until(NAMED_COMMIT if attempt == 0 else NAMED_READBACK,
                              20, since=submitted)
                if attempt == 1:
                    session.drain_serial(0.1)
                    exact_terminal_line(bytes(session.output), submitted, NAMED_READBACK)
            frame = session.shot(folder / f"abrupt-{attempt}-terminal.ppm")
            verify_text_pixels(frame, "terminal", "SAVED" if attempt == 0 else "saved")
            verify_text_pixels(frame, "files-directory", "f:readme f:cut ")
            if SHUTDOWN.encode() in session.output or STOPPED.encode() in session.output:
                raise AssertionError("unclean reboot accidentally used clean session shutdown")
            # SIGKILL prevents QEMU's orderly shutdown handler from providing
            # the very durability barrier this scenario deliberately omits.
            process.kill()
            process.wait(timeout=5)
        finally:
            close(process, sock, session, folder / f"abrupt-{attempt}.serial.log")
        verify_guard(original, disk.read_bytes())
        if attempt == 1 and disk.read_bytes() != before:
            raise AssertionError("unclean reboot readback changed persistent storage")
    print("Normal desktop abrupt guest loss: committed named file survives SIGKILL/reboot PASS")


class PublicationCut:
    """Fail-closed oracle for one four-sector COW replacement, not a guest mock.

    Observations come from actual native ATA command-entry stops. A cut before
    the second data command leaves one flushed orphan sector; the two metadata
    cuts bracket checkpoint publication, before any application acknowledgement.
    """
    def __init__(self, phase: str, data_sectors: int = 4):
        if phase not in ("data", "metadata-before", "metadata-after"):
            raise AssertionError("unknown guest publication cut")
        if data_sectors not in (0, 4) or (phase == "data" and data_sectors == 0):
            raise AssertionError("unsupported publication data geometry")
        self.phase = phase
        self.data_sectors = data_sectors
        self.data: list[int] = []
        self.head: int | None = None

    def observe(self, command: int, lba: int) -> bool:
        if command not in (0x20, 0x30) or not 0 <= lba < TOTAL:
            raise AssertionError("native ATA arguments do not match qualified command ABI")
        if command == 0x20:
            return self.phase == "metadata-after" and self.head == lba
        if not START <= lba < START + COUNT:
            raise AssertionError("publication attempted a write outside selected volume")
        if lba < START + 2:
            if len(self.data) != self.data_sectors or self.head is not None:
                raise AssertionError("checkpoint preceded one complete new data bank")
            self.head = lba
            return self.phase == "metadata-before"
        if self.head is not None or len(self.data) >= self.data_sectors or (
                self.data and lba != self.data[-1] + 1):
            raise AssertionError("replacement is not one bounded sequential COW bank")
        self.data.append(lba)
        return self.phase == "data" and len(self.data) == 2


def verify_publication_cut(before: bytes, after: bytes, phase: str,
                           output: bytes, submitted: int, *, data_sectors: int = 4) -> None:
    PublicationCut(phase, data_sectors)  # Reject unsupported evidence contracts.
    verify_guard(before, after)
    if not 0 < submitted <= len(output) or any(marker in output[submitted:] for marker in
            (NAMED_COMMIT.encode(), ACK.encode(), DURABLE_SHUTDOWN.encode(), STOPPED.encode())):
        raise AssertionError("publication cut lacks a fresh pre-acknowledgement boundary")
    old_heads = before[START * 512:(START + 2) * 512]
    new_heads = after[START * 512:(START + 2) * 512]
    if data_sectors == 0 and before[(START + 2) * 512:] != after[(START + 2) * 512:]:
        raise AssertionError("metadata-only operation changed a data sector")
    if before == after and not (data_sectors == 0 and phase == "metadata-before"):
        raise AssertionError("guest was killed before any actual storage mutation")
    if phase in ("data", "metadata-before"):
        if old_heads != new_heads:
            raise AssertionError("pre-publication cut changed a committed metadata head")
    elif phase == "metadata-after":
        changed = [i for i in (0, 1) if old_heads[i*512:(i+1)*512] != new_heads[i*512:(i+1)*512]]
        if len(changed) != 1:
            raise AssertionError("post-publication cut did not replace exactly one checkpoint")
        old_generation = max(struct.unpack_from("<Q", old_heads, i*512+16)[0] for i in (0, 1))
        head = bytearray(new_heads[changed[0]*512:(changed[0]+1)*512])
        saved = struct.unpack_from("<I", head, 24)[0]
        head[24:28] = bytes(4)
        if (head[:8] != b"INDR027!" or zlib.crc32(head) != saved or
                struct.unpack_from("<Q", head, 16)[0] != old_generation + 1):
            raise AssertionError("post-publication cut lacks a valid next COW checkpoint")
    else:
        raise AssertionError("unknown publication cut evidence")


def cut_submitted_publication(process, session: QemuSession, disk: Path, folder: Path,
                              name: str, target: int, active: int, expected: bytes,
                              phase: str, data_sectors: int = 4) -> None:
    """Submit the already typed physical command and stop its native I/O.

    File replacement and namespace cases use the same debugger contract.
    No caller may manufacture a cut by modifying the disk or guest state.
    """
    before = disk.read_bytes()
    submitted = len(session.output)
    debugger = None
    evidence = []
    try:
        session.hmp("stop")
        debugger = GuestDebugger(session.debugger_path)
        if not debugger.command("?").startswith(("S", "T")):
            raise AssertionError("publication debugger did not attach to stopped guest")
        debugger.command("qSupported:xmlRegisters=i386")
        debugger.command("qXfer:features:read:target.xml:0,fff")
        if debugger.memory(target, 8) != expected:
            raise AssertionError("ATA command code differs from this exact source ISO")
        if debugger.command(f"Z1,{target:x},1") != "OK":
            raise AssertionError("cannot identify real ATA command execution")
        cut = PublicationCut(phase, data_sectors)
        for attempt in range(1024):
            debugger.send("c")
            if attempt == 0:
                if "running" not in session.hmp("info status"):
                    session.hmp("cont")
                session.hmp("sendkey ret 80")
            if not debugger.response().startswith(("S", "T")):
                raise AssertionError("guest did not reach a native ATA command")
            current = int.from_bytes(debugger.memory(active, 8), "little")
            pid = int.from_bytes(debugger.memory(current, 4), "little") if current else 0
            if debugger.register(16) != target or debugger.register(18) & 3 or pid != 1:
                raise AssertionError("publication breakpoint lacks native kernel/PID1 ownership")
            # Qualified native Rust x86-64 select entry argument registers.
            # The diagnostic export stabilizes its name, not the Rust ABI.
            command, lba = debugger.register(3) & 255, debugger.register(4)
            evidence.append(f"PID={pid} RIP={target:#x} command={command:#x} LBA={lba}")
            if cut.observe(command, lba):
                session.drain_serial(0.1)
                # Remain stopped before this command; no detach/resume race.
                process.kill()
                process.wait(timeout=5)
                verify_publication_cut(before, disk.read_bytes(), phase,
                                       bytes(session.output), submitted,
                                       data_sectors=data_sectors)
                return
            if debugger.command(f"z1,{target:x},1") != "OK":
                raise AssertionError("failed to advance unchanged ATA instruction")
            if not debugger.command("s").startswith(("S", "T")):
                raise AssertionError("failed to single-step unchanged ATA code")
            if debugger.command(f"Z1,{target:x},1") != "OK":
                raise AssertionError("failed to restore ATA execution breakpoint")
        raise AssertionError("publication cut was not reached within command budget")
    finally:
        if debugger is not None:
            debugger.close()
        (folder / f"{name}.debugger.log").write_text("\n".join(evidence) + "\n")


def interrupted_publication(qemu: str, iso: Path, ovmf: Path, disk: Path,
                            folder: Path, xorriso: str, nm: str) -> None:
    """Cut actual guest writes between sectors and before their native reply.

    This uses only external execution breakpoints and SIGKILL. It does not
    synthesize torn sectors, patch kernel code or claim physical power safety.
    """
    sources = folder / "publication-sources"
    sources.mkdir()
    kernel = sources / "kernel.elf"
    checked_run([xorriso, "-osirrox", "on", "-indev", str(iso),
                 "-extract", "/boot/indianos.elf", str(kernel)])
    target = unique_symbol(nm, kernel, ("indianos_ata_select_command",))
    active = unique_symbol(nm, kernel, ("user_runtime::ACTIVE_PROCESS",))
    expected = executable_bytes(kernel.read_bytes(), target, 8)
    golden = disk.read_bytes()
    for phase in ("data", "metadata-before", "metadata-after"):
        disk.write_bytes(golden)
        name = "publication-" + phase
        process, sock, session = spawn(qemu, iso, ovmf, disk, folder, name, debugger=True)
        try:
            session.until(READY, 45)
            acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
            acknowledged_key(session, "ret")
            for command in ("touch cut", "put cut=saved"):
                type_named_command(session, command)
                sent = acknowledged_key(session, "ret")
                session.until(NAMED_COMMIT, 20, since=sent)
            type_named_command(session, "put cut=violet")
            cut_submitted_publication(process, session, disk, folder, name,
                                      target, active, expected, phase)
        finally:
            close(process, sock, session, folder / f"{name}.serial.log")
        recovered = disk.read_bytes()
        process, sock, session = spawn(qemu, iso, ovmf, disk, folder, name + "-reboot")
        try:
            session.until(READY, 45)
            acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
            acknowledged_key(session, "ret")
            type_named_command(session, "cat cut")
            sent = acknowledged_key(session, "ret")
            value = "violet" if phase == "metadata-after" else "saved"
            marker = "IndianOS user: R051 Terminal readback: " + value
            session.until(marker, 20, since=sent)
            session.drain_serial(0.1)
            exact_terminal_line(bytes(session.output), sent, marker)
            verify_text_pixels(session.shot(folder / f"{name}-reboot.ppm"), "terminal", value)
            acknowledged_key(session, "tab")
            shutdown_at = acknowledged_key(session, "q", SHUTDOWN)
            session.until(STOPPED, 20, since=shutdown_at)
            session.drain_serial(0.1)
            verify_runtime(bytes(session.output), shutdown_at)
        finally:
            close(process, sock, session, folder / f"{name}-reboot.serial.log")
        if disk.read_bytes() != recovered:
            raise AssertionError("publication recovery/readback changed persistent media")
        verify_guard(golden, recovered)
        print(f"Normal desktop pre-ack {phase} guest cut: exact {value} survives real reboot PASS")
    interrupted_namespace_publication(qemu, iso, ovmf, disk, folder,
                                      golden, target, active, expected)


def namespace_cut_contract(operation: str, phase: str) -> tuple[str, int, tuple[str, ...], tuple[tuple[str, str], ...]]:
    """Exact old/new namespace and unchanged-file oracle for each operation."""
    if phase not in ("metadata-before", "metadata-after"):
        raise AssertionError("namespace cuts must bracket metadata publication")
    committed = phase == "metadata-after"
    labels = ("f:readme", "f:cut")
    reads = (("readme", "HELLO INDIANOS"), ("cut", "saved"))
    if operation == "rename":
        if committed:
            labels = ("f:readme", "f:moved")
            reads = (("readme", "HELLO INDIANOS"), ("moved", "saved"))
        return "mv cut moved", 0, labels, reads
    if operation == "unlink":
        if committed:
            labels, reads = ("f:readme",), (("readme", "HELLO INDIANOS"),)
        return "rm cut", 0, labels, reads
    if operation == "mkdir":
        if committed:
            labels += ("d:d",)
        return "mkdir d", 4, labels, reads
    raise AssertionError("unknown namespace publication operation")


def verify_namespace_listing(output: bytes, since: int, expected: tuple[str, ...]) -> None:
    prefix = b"IndianOS user: R055 Terminal directory: "
    if not 0 <= since < len(output) or not expected or len(set(expected)) != len(expected):
        raise AssertionError("invalid exact namespace evidence contract")
    lines = output[since:].replace(b"\r", b"").split(b"\n")[:-1]
    listings = [line[len(prefix):] for line in lines if line.startswith(prefix)]
    if len(listings) != 1 or listings[0] != " ".join(expected).encode("ascii"):
        raise AssertionError("fresh namespace is missing, duplicated or differs from exact old/new state")


def interrupted_namespace_publication(qemu: str, iso: Path, ovmf: Path, disk: Path,
                                      folder: Path, golden: bytes, target: int,
                                      active: int, expected_code: bytes) -> None:
    """Six live namespace cuts, each verified on two consecutive cold boots."""
    for operation in ("rename", "unlink", "mkdir"):
        for phase in ("metadata-before", "metadata-after"):
            command, data_sectors, labels, reads = namespace_cut_contract(operation, phase)
            disk.write_bytes(golden)
            name = f"namespace-publication-{operation}-{phase}"
            process, sock, session = spawn(qemu, iso, ovmf, disk, folder, name, debugger=True)
            try:
                session.until(READY, 45)
                acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
                acknowledged_key(session, "ret")
                for seed in ("touch cut", "put cut=saved"):
                    type_named_command(session, seed)
                    sent = acknowledged_key(session, "ret")
                    session.until(NAMED_COMMIT, 20, since=sent)
                type_named_command(session, command)
                cut_submitted_publication(process, session, disk, folder, name,
                                          target, active, expected_code, phase, data_sectors)
            finally:
                close(process, sock, session, folder / f"{name}.serial.log")
            recovered = disk.read_bytes()
            verify_guard(golden, recovered)
            for reboot in (1, 2):
                boot_name = f"{name}-reboot-{reboot}"
                process, sock, session = spawn(qemu, iso, ovmf, disk, folder, boot_name)
                try:
                    session.until(READY, 45)
                    acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
                    acknowledged_key(session, "ret")
                    type_named_command(session, "ls")
                    sent = acknowledged_key(session, "ret")
                    session.until("IndianOS user: R055 Terminal directory: ", 20, since=sent)
                    session.drain_serial(0.1)
                    verify_namespace_listing(bytes(session.output), sent, labels)
                    verify_text_pixels(session.shot(folder / f"{boot_name}-listing.ppm"),
                                       "files-directory", " ".join(labels) + " ")
                    for path, value in reads:
                        type_named_command(session, "cat " + path)
                        sent = acknowledged_key(session, "ret")
                        marker = "IndianOS user: R051 Terminal readback: " + value
                        session.until(marker, 20, since=sent)
                        session.drain_serial(0.1)
                        exact_terminal_line(bytes(session.output), sent, marker)
                        verify_text_pixels(session.shot(folder / f"{boot_name}-{path}.ppm"),
                                           "terminal", value)
                    acknowledged_key(session, "tab")
                    shutdown_at = acknowledged_key(session, "q", SHUTDOWN)
                    session.until(STOPPED, 20, since=shutdown_at)
                    session.drain_serial(0.1)
                    verify_runtime(bytes(session.output), shutdown_at)
                finally:
                    close(process, sock, session, folder / f"{boot_name}.serial.log")
                if disk.read_bytes() != recovered:
                    raise AssertionError("namespace recovery/readback or shutdown modified persistent media")
                verify_guard(golden, disk.read_bytes())
            print(f"Normal desktop pre-ack {operation} {phase}: exact namespace and payloads survive TWO cold reboots PASS")


def denied_boot(qemu: str, iso: Path, ovmf: Path, disk: Path, folder: Path, name: str,
                reason: str = RECOVERY, *, write_fault: Path | None = None) -> None:
    before = hashlib.sha256(disk.read_bytes()).digest()
    process, sock, session = spawn(qemu, iso, ovmf, disk, folder, name, write_fault=write_fault)
    try:
        session.until(reason, 45)
        session.until("IndianOS recovery: read-only serial console ready", 10)
        verify_boot_stack(bytes(session.output))
        if b"starting four ring3 services" in session.output or READY.encode() in session.output:
            raise AssertionError("invalid/unselected storage started desktop processes")
        if any(marker in session.output for marker in FORBIDDEN):
            raise AssertionError("storage failure attempted provisioning or console fallback")
    finally:
        close(process, sock, session, folder / f"{name}.serial.log")
    if hashlib.sha256(disk.read_bytes()).digest() != before:
        raise AssertionError("failed storage admission modified the rejected disk")
    print(f"Normal desktop {name}: read-only recovery, no service startup and unchanged media PASS")


def rejected_namespaces(qemu: str, iso: Path, ovmf: Path, fixture_tool: Path,
                        original: bytes, folder: Path) -> None:
    # Generate semantic corruption through the real COW writer. GPT and both
    # metadata/payload checksums remain valid; flipping a checksum would test
    # a different admission barrier and hide a missing namespace validation.
    for kind in ("orphan", "alias", "marker", "link"):
        disk = folder / f"namespace-{kind}.raw"
        checked_run([str(fixture_tool), "--namespace-fault", kind, "--output", str(disk)])
        verify_guard(original, disk.read_bytes())
        denied_boot(qemu, iso, ovmf, disk, folder, f"namespace-{kind}")


def verify_notes_content_rejection(frame, status: str) -> None:
    """Exact retained Notes rejection footer and read-only Reader hint.

    The Notes field starts at client y=162 and the Terminal footer at 181.
    Preserve the exact 19-row displacement; no tolerance or glyph skipping.
    """
    verify_text_pixels(frame,"terminal",status)
    verify_text_pixels(frame,"terminal","TAB THEN O READER",(0,-19))


def notes_content_limits_boot(qemu: str, iso: Path, ovmf: Path, fixture_tool: Path,
                              original: bytes, folder: Path) -> None:
    # Independent healthy GPT fixture with ordinary accessible bytes which
    # the bounded Notes editor cannot represent. The default golden medium
    # and ordinary persistence journey are unchanged.
    with tempfile.TemporaryDirectory(prefix="notes-content-") as temporary:
        disk = Path(temporary) / "notes-content.raw"
        checked_run([str(fixture_tool), "--notes-content", "--output", str(disk)])
        before = disk.read_bytes()
        verify_guard(original, before)
        process, sock, session = spawn(qemu, iso, ovmf, disk, folder, "notes-content")
        action = "desktop Files browser action acknowledged"
        def shot(name):
            return settled_frame(session, folder / f"notes-content-{name}.ppm")
        try:
            session.until(READY, 45)
            acknowledged_key(session, "1", "R031.1 user switched to Files app")
            acknowledged_key(session, "v", "desktop Files browser opened")
            for filename, status, heading, content in (
                ("longnote", "FILE OVER 20 BYTES", "READER TEXT     F FIND", "> ABCDEFGHIJKLMNOPQRST"),
                ("binary", "NOT PLAIN TEXT", "READER HEX      F FIND", "> 0: 00 01 7F FF"),
            ):
                if filename=="longnote":
                    base=shot("find-pointer-entry")
                    verify_text_pixels(base,"files-browser-0","SHARED FILES    F FIND")
                    center=(base[0]//2,base[1]//2)
                    x,y,_=text_field_bounds(base,"files-browser-0")
                    target=(x+16*12+30,y+7)
                    move_pointer(session,center,target)
                    start=len(session.output)
                    pointer_button(session,target,1)
                    session.until("desktop Files filter action acknowledged",20,since=start)
                    pointer_button(session,target,0);move_pointer(session,target,center)
                    verify_text_pixels(shot("find-pointer-edit"),"files-browser-0","SHARED FILES    TAB OK")
                    for char in filename:acknowledged_key(session,char,action)
                    move_pointer(session,center,target);start=len(session.output)
                    pointer_button(session,target,1)
                    session.until("desktop Files filter action acknowledged",20,since=start)
                    pointer_button(session,target,0);move_pointer(session,target,center)
                    verify_text_pixels(shot("find-pointer-applied"),"files-browser-0","SHARED FILES    F FIND")
                else:
                    for key in ("c", "f", *filename, "tab"):
                        acknowledged_key(session, key, action)
                verify_text_pixels(shot(filename+"-selection"), "files-browser-2", "> FILE "+filename.upper())
                boundary = acknowledged_key(session, "d", "desktop Files selected name presented for Notes confirmation")
                verify_text_pixels(shot(filename+"-confirmation"), "terminal", filename.upper(), (0,-38))
                acknowledged_key(session,"ret")
                failed=shot(filename+"-limit")
                verify_notes_content_rejection(failed,status)
                if any(marker in session.output[boundary:] for marker in (
                        NAMED_COMMIT.encode(), b"desktop broker read named selected-volume file")):
                    raise AssertionError("Unsupported Notes content was committed or accepted as editable")
                acknowledged_key(session,"tab","desktop Notes returned to Files")
                returned=shot(filename+"-returned")
                verify_text_pixels(returned,"files-browser-2","> FILE "+filename.upper())
                if filename=="longnote":
                    # The legacy 20-byte rejection must remain truthful, but
                    # the separate longer mode can now authenticate/read this
                    # exact selected file. Cancel returns to the same filter.
                    verify_text_pixels(returned,"files-browser-6","D OPEN IN NOTES O READ")
                    long_boundary=acknowledged_key(session,"d","desktop Files selected name presented for Notes confirmation")
                    verify_text_pixels(shot("longnote-mode-choice"),"terminal","ENTER SHORT DOWN LONG")
                    acknowledged_key(session,"down")
                    verify_text_pixels(shot("longnote-long-confirm"),"terminal","OPEN LONG NOTE",(0,-58))
                    verify_document_text_pixels(shot("longnote-long-name"),"longnote",(0,-38))
                    if b"desktop broker longer document read attempted" in session.output[long_boundary:]:
                        raise AssertionError("Longer Files handoff read before explicit confirmation")
                    read_at=acknowledged_key(session,"ret")
                    session.until("desktop broker longer document read attempted",20,since=read_at)
                    long_editor=shot("longnote-long-editor")
                    verify_document_text_pixels(long_editor,"EDIT longnote C01",(0,-58))
                    verify_document_text_pixels(long_editor,">abcdefghijklmnopqrst",(0,-38))
                    verify_document_text_pixels(long_editor," uvwxyz",(0,-19))
                    acknowledged_key(session,"tab","desktop Notes returned to Files")
                    returned=shot("longnote-long-returned")
                    verify_text_pixels(returned,"files-browser-2","> FILE LONGNOTE")
                    if NAMED_COMMIT.encode() in session.output[long_boundary:]:
                        raise AssertionError("Longer Files read changed storage")
                    x,y,_=text_field_bounds(returned,"files-browser-6")
                    point=(x+16*12+35,y+7)
                    center=(returned[0]//2,returned[1]//2)
                    move_pointer(session,center,point)
                    start=len(session.output)
                    pointer_button(session,point,1)
                    session.until("desktop Files Reader action acknowledged",20,since=start)
                    pointer_button(session,point,0)
                    move_pointer(session,point,center)
                else:
                    acknowledged_key(session,"o",action)
                reader=shot(filename+"-reader")
                verify_text_pixels(reader,"files-browser-0",heading)
                verify_text_pixels(reader,"files-browser-1",filename.upper())
                verify_text_pixels(reader,"files-browser-2",content)
                if filename=="longnote":
                    # Same visible-row pointer intent, now owned by the Reader.
                    center=(reader[0]//2,reader[1]//2)
                    for field in ("files-browser-3","files-browser-4"):
                        sx,sy,_=text_field_bounds(reader,field);point=(sx+60,sy+7)
                        move_pointer(session,center,point)
                        boundary=len(session.output)
                        pointer_button(session,point,1)
                        session.until("desktop Files pointer selection acknowledged",20,since=boundary)
                        pointer_button(session,point,0);move_pointer(session,point,center)
                        selected=shot(filename+"-"+field)
                        verify_text_pixels(selected,"files-browser-3","> UVWXYZ")
                        verify_text_pixels(selected,"files-browser-1","LONGNOTE")
                    # Native Reader Find is the same physical header lane.
                    hx,hy,_=text_field_bounds(reader,"files-browser-0")
                    target=(hx+16*12+30,hy+7)
                    move_pointer(session,center,target);start=len(session.output)
                    pointer_button(session,target,1)
                    session.until("desktop Files filter action acknowledged",20,since=start)
                    pointer_button(session,target,0);move_pointer(session,target,center)
                    verify_text_pixels(shot("reader-find-edit"),"files-browser-0","READER TEXT     TAB OK")
                    for char in "bc":acknowledged_key(session,char,action)
                    move_pointer(session,center,target);start=len(session.output)
                    pointer_button(session,target,1)
                    session.until("desktop Files filter action acknowledged",20,since=start)
                    pointer_button(session,target,0);move_pointer(session,target,center)
                    found=shot("reader-find-applied")
                    verify_text_pixels(found,"files-browser-5","MATCHES 1")
                    verify_text_pixels(found,"files-browser-6","X HEX  A LIST   BACK")
                    fx,fy,_=text_field_bounds(found,"files-browser-6");point=(fx+115,fy+7)
                    move_pointer(session,center,point);start=len(session.output)
                    pointer_button(session,point,1)
                    session.until("desktop Files Reader tool acknowledged",20,since=start)
                    pointer_button(session,point,0);move_pointer(session,point,center)
                    results=shot("reader-find-results")
                    verify_text_pixels(results,"files-browser-0","READER MATCH LIST")
                    for field in ("files-browser-2","files-browser-3"):
                        mx,my,_=text_field_bounds(results,field);point=(mx+60,my+7)
                        move_pointer(session,center,point);start=len(session.output)
                        pointer_button(session,point,1)
                        session.until("desktop Files pointer selection acknowledged",20,since=start)
                        pointer_button(session,point,0);move_pointer(session,point,center)
                        reviewed=shot("reader-match-"+field)
                        verify_text_pixels(reviewed,"files-browser-2","> 1:1 BC")
                        verify_text_pixels(reviewed,"files-browser-0","READER MATCH LIST")
                    verify_text_pixels(results,"files-browser-6","GO ENT R REVIEW BACK")
                    rx,ry,_=text_field_bounds(results,"files-browser-6");point=(rx+16*12+30,ry+7)
                    move_pointer(session,center,point);start=len(session.output)
                    pointer_button(session,point,1)
                    session.until("desktop Files Reader action acknowledged",20,since=start)
                    pointer_button(session,point,0);move_pointer(session,point,center)
                    verify_text_pixels(shot("reader-match-cancel-retains-row"),"files-browser-3","> UVWXYZ")
                    # A second explicitly selected match can Go, unlike
                    # the review pointer clicks above.
                    point=(rx+115,ry+7);move_pointer(session,center,point);start=len(session.output)
                    pointer_button(session,point,1)
                    session.until("desktop Files Reader tool acknowledged",20,since=start)
                    pointer_button(session,point,0);move_pointer(session,point,center)
                    verify_text_pixels(shot("reader-match-go-review"),"files-browser-2","> 1:1 BC")
                    point=(rx+115,ry+7);move_pointer(session,center,point);start=len(session.output)
                    pointer_button(session,point,1)
                    session.until("desktop Files Reader tool acknowledged",20,since=start)
                    pointer_button(session,point,0);move_pointer(session,point,center)
                    preview_range=shot("reader-range-pointer-preview")
                    verify_text_pixels(preview_range,"files-browser-0","MARK MATCH RANGE")
                    verify_text_pixels(preview_range,"files-browser-4","NEW 1 TO 2")
                    verify_text_pixels(preview_range,"files-browser-6","MARK    I VIEW  CANCEL")
                    for dx,right,name,column,value in (
                        (115,False,"hex",0,"MATCH HEX PREVIEW"),
                        (35,False,"decimal",0,"MATCH DECIMAL VIEW"),
                        (115,False,"crc",0,"MATCH CRC32"),
                        (16*12+30,True,"crc-back",0,"MATCH DECIMAL VIEW"),
                        (16*12+30,True,"back",0,"MARK MATCH RANGE"),
                    ):
                        point=(rx+dx,ry+7);move_pointer(session,center,point);start=len(session.output)
                        pointer_button(session,point,1)
                        session.until("desktop Files Reader action acknowledged" if right else
                                      "desktop Files Reader tool acknowledged",20,since=start)
                        pointer_button(session,point,0);move_pointer(session,point,center)
                        screen=shot("reader-match-content-pointer-"+name)
                        verify_text_pixels(screen,"files-browser-"+str(column),value)
                        if name=="hex":verify_text_pixels(screen,"files-browser-2","1: 62 63")
                        elif name in ("decimal","crc-back"):verify_text_pixels(screen,"files-browser-2","1: 98 99")
                        elif name=="crc":
                            verify_text_pixels(screen,"files-browser-2","CRC32 C2A92B38")
                            verify_text_pixels(screen,"files-browser-3","SPAN 1 TO 2")
                        else:verify_text_pixels(screen,"files-browser-4","NEW 1 TO 2")
                    point=(rx+16*12+30,ry+7);move_pointer(session,center,point);start=len(session.output)
                    pointer_button(session,point,1)
                    session.until("desktop Files Reader action acknowledged",20,since=start)
                    pointer_button(session,point,0);move_pointer(session,point,center)
                    verify_text_pixels(shot("reader-range-pointer-cancel"),"files-browser-0","READER MATCH LIST")
                    point=(rx+35,ry+7);move_pointer(session,center,point);start=len(session.output)
                    pointer_button(session,point,1)
                    session.until("desktop Files Reader tool acknowledged",20,since=start)
                    pointer_button(session,point,0);move_pointer(session,point,center)
                    jumped=shot("reader-match-go")
                    verify_text_pixels(jumped,"files-browser-2","> ABCDEFGHIJKLMNOPQRST")
                    verify_text_pixels(jumped,"files-browser-5","MATCHES 1 AT BYTE 1")
                    for dx,heading in ((115,"READER MATCH LIST"),(115,"MARK MATCH RANGE"),(35,"READER BYTE RANGE")):
                        point=(rx+dx,ry+7);move_pointer(session,center,point);start=len(session.output)
                        pointer_button(session,point,1)
                        session.until("desktop Files Reader tool acknowledged",20,since=start)
                        pointer_button(session,point,0);move_pointer(session,point,center)
                        marked=shot("reader-range-pointer-"+heading.lower().replace(" ","-"))
                        verify_text_pixels(marked,"files-browser-0",heading)
                    verify_text_pixels(marked,"files-browser-1","START 1 END 2")
                    verify_text_pixels(marked,"files-browser-2","BYTES 2 PRINTABLE 2")
                    point=(rx+16*12+30,ry+7);move_pointer(session,center,point);start=len(session.output)
                    pointer_button(session,point,1)
                    session.until("desktop Files Reader action acknowledged",20,since=start)
                    pointer_button(session,point,0);move_pointer(session,point,center)
                    verify_text_pixels(shot("reader-range-pointer-back"),"files-browser-0","READER TEXT     F FIND")
                    sx,sy,_=text_field_bounds(jumped,"files-browser-3");point=(sx+60,sy+7)
                    move_pointer(session,center,point);start=len(session.output)
                    pointer_button(session,point,1)
                    session.until("desktop Files pointer selection acknowledged",20,since=start)
                    pointer_button(session,point,0);move_pointer(session,point,center)
                    acknowledged_key(session,"c",action)
                    verify_text_pixels(reader,"files-browser-6","X HEX  H HELP   BACK")
                    x,y,_=text_field_bounds(reader,"files-browser-6")
                    # Contextual left controls are explicit format/help
                    # actions in Reader, not an opening of Notes.
                    for name,dx,heading in (("hex",35,"READER HEX      F FIND"),("text",35,"READER TEXT     F FIND"),
                                            ("help",115,"READER HELP 1/2")):
                        point=(x+dx,y+7)
                        move_pointer(session,center,point)
                        start=len(session.output)
                        pointer_button(session,point,1)
                        session.until("desktop Files Reader tool acknowledged",20,since=start)
                        pointer_button(session,point,0);move_pointer(session,point,center)
                        viewed=shot(filename+"-pointer-"+name)
                        verify_text_pixels(viewed,"files-browser-0",heading)
                        if name=="hex":
                            verify_text_pixels(viewed,"files-browser-4","> 20: 75 76 77 78")
                        elif name=="text":
                            verify_text_pixels(viewed,"files-browser-3","> UVWXYZ")
                        if b"desktop Files selected name presented for Notes confirmation" in session.output[start:]:
                            raise AssertionError("Reader pointer tool launched Notes")
                    def reader_click(dx,right=False):
                        pt=(x+dx,y+7)
                        move_pointer(session,center,pt);boundary=len(session.output)
                        pointer_button(session,pt,1)
                        session.until("desktop Files Reader action acknowledged" if right else
                            "desktop Files Reader tool acknowledged",20,since=boundary)
                        pointer_button(session,pt,0);move_pointer(session,pt,center)
                    reader_click(30)
                    verify_text_pixels(shot("reader-pointer-help-more"),"files-browser-0","READER HELP 2/2")
                    reader_click(16*12+30,True)
                    verify_text_pixels(shot(filename+"-help-return"),"files-browser-3","> UVWXYZ")

                    for key in ("l","c","b","1"):
                        acknowledged_key(session,key,action)
                    go_preview=shot("reader-pointer-go-preview")
                    verify_text_pixels(go_preview,"files-browser-0","READER GO TO")
                    verify_text_pixels(go_preview,"files-browser-5","TARGET BYTE 1")
                    verify_text_pixels(go_preview,"files-browser-6","GO ENT H HIST   BACK")
                    reader_click(30)
                    for key in ("l","b","2"):
                        acknowledged_key(session,key,action)
                    reader_click(30)
                    acknowledged_key(session,"l",action)
                    reader_click(9*12+8)
                    history=shot("reader-pointer-history")
                    verify_text_pixels(history,"files-browser-0","READER HISTORY")
                    verify_text_pixels(history,"files-browser-1","VISIT 3/3")
                    verify_text_pixels(history,"files-browser-3","  2: BYTE 1")
                    hx,hy,_=text_field_bounds(history,"files-browser-3");point=(hx+60,hy+7)
                    move_pointer(session,center,point);boundary=len(session.output)
                    pointer_button(session,point,1)
                    session.until("desktop Files pointer selection acknowledged",20,since=boundary)
                    pointer_button(session,point,0);move_pointer(session,point,center)
                    selected_history=shot("reader-pointer-history-selected")
                    verify_text_pixels(selected_history,"files-browser-1","VISIT 2/3")
                    verify_text_pixels(selected_history,"files-browser-3","> 2: BYTE 1")
                    reader_click(16*12+30,True)
                    verify_text_pixels(shot("reader-pointer-history-cancel"),"files-browser-3","CURRENT BYTE 2")
                    reader_click(9*12+8)
                    move_pointer(session,center,point);boundary=len(session.output)
                    pointer_button(session,point,1)
                    session.until("desktop Files pointer selection acknowledged",20,since=boundary)
                    pointer_button(session,point,0);move_pointer(session,point,center)
                    reader_click(30)
                    acknowledged_key(session,"l",action)
                    verify_text_pixels(shot("reader-pointer-history-go"),"files-browser-3","CURRENT BYTE 1")
                    reader_click(16*12+30,True)
                    for key in ("f","b","c","tab","w"):
                        acknowledged_key(session,key,action)
                    options=shot("reader-pointer-scope")
                    verify_text_pixels(options,"files-browser-3","SCOPE SNAPSHOT")
                    reader_click(30)
                    verify_text_pixels(shot("reader-pointer-page-scope"),"files-browser-3","SCOPE THIS PAGE")
                    reader_click(9*12+8)
                    verify_text_pixels(shot("reader-pointer-snapshot-scope"),"files-browser-3","SCOPE SNAPSHOT")

                    def rule_row(frame,row):
                        qx,qy,_=text_field_bounds(frame,f"files-browser-{row}")
                        pt=(qx+60,qy+7);move_pointer(session,center,pt);boundary=len(session.output)
                        pointer_button(session,pt,1)
                        session.until("desktop Files pointer selection acknowledged",20,since=boundary)
                        pointer_button(session,pt,0);move_pointer(session,pt,center)
                    rule_row(options,2)
                    rules=shot("reader-pointer-search-rules")
                    verify_text_pixels(rules,"files-browser-0","SEARCH RULES 1/3")
                    rule_row(rules,3)
                    whole=shot("reader-pointer-search-whole")
                    verify_text_pixels(whole,"files-browser-2","MODE WHOLE WORD")
                    verify_text_pixels(whole,"files-browser-4","MATCHES 0")
                    rule_row(whole,2);reader_click(30)
                    mode2=shot("reader-pointer-search-rule-more")
                    verify_text_pixels(mode2,"files-browser-0","SEARCH RULES 2/3")
                    rule_row(mode2,4)
                    exact=shot("reader-pointer-case-exact")
                    verify_text_pixels(exact,"files-browser-1","X CASE EXACT")
                    rule_row(exact,2);reader_click(30);rule_row(mode2,3)
                    folded=shot("reader-pointer-case-folded")
                    verify_text_pixels(folded,"files-browser-1","X CASE FOLDED")
                    rule_row(folded,2);reader_click(16*12+30,True)
                    verify_text_pixels(shot("reader-pointer-search-rule-cancel"),"files-browser-2","MODE WHOLE WORD")
                    rule_row(folded,2);reader_click(30);reader_click(30)
                    line_rules=shot("reader-pointer-logical-search-rules")
                    verify_text_pixels(line_rules,"files-browser-0","SEARCH RULES 3/3")
                    verify_text_pixels(line_rules,"files-browser-2","  WHOLE LINE")
                    verify_text_pixels(line_rules,"files-browser-3","  LINE START")
                    verify_text_pixels(line_rules,"files-browser-4","  LINE END")
                    rule_row(line_rules,2)
                    whole_line=shot("reader-pointer-search-whole-line")
                    verify_text_pixels(whole_line,"files-browser-2","MODE WHOLE LINE")
                    verify_text_pixels(whole_line,"files-browser-4","MATCHES 0")
                    rule_row(whole_line,2);rule_row(rules,2)
                    anywhere=shot("reader-pointer-search-anywhere")
                    verify_text_pixels(anywhere,"files-browser-2","MODE ANYWHERE")
                    verify_text_pixels(anywhere,"files-browser-4","MATCHES 1")
                    reader_click(16*12+30,True)
                    acknowledged_key(session,"c",action)
                    sx,sy,_=text_field_bounds(reader,"files-browser-3");point=(sx+60,sy+7)
                    move_pointer(session,center,point);boundary=len(session.output)
                    pointer_button(session,point,1)
                    session.until("desktop Files pointer selection acknowledged",20,since=boundary)
                    pointer_button(session,point,0);move_pointer(session,point,center)
                    verify_text_pixels(shot("reader-pointer-history-restore-row"),"files-browser-3","> UVWXYZ")
                    acknowledged_key(session,"t",action)
                    compare=shot("reader-pointer-compare-empty")
                    verify_text_pixels(compare,"files-browser-2","NO BASELINE B SAVE")
                    verify_text_pixels(compare,"files-browser-6","B SAVE H KEYS   BACK")
                    reader_click(30)
                    verify_text_pixels(shot("reader-pointer-compare-saved"),"files-browser-5","BASELINE SAVED")
                    acknowledged_key(session,"i",action)
                    reader_click(30)
                    compare_crc=shot("reader-pointer-compare-crc")
                    verify_text_pixels(compare_crc,"files-browser-0","COMPARE CRC32")
                    verify_text_pixels(compare_crc,"files-browser-1","OLD 26 NEW 26")
                    verify_text_pixels(compare_crc,"files-browser-2","OLD CRC 4C2750BD")
                    verify_text_pixels(compare_crc,"files-browser-3","NEW CRC 4C2750BD")
                    verify_text_pixels(compare_crc,"files-browser-5","NOT PROOF OF EQUALITY")
                    for _ in range(2):reader_click(16*12+30,True)
                    acknowledged_key(session,"s",action)
                    all_bytes=shot("reader-pointer-compare-all")
                    cx,cy,_=text_field_bounds(all_bytes,"files-browser-3");point=(cx+60,cy+7)
                    move_pointer(session,center,point);boundary=len(session.output)
                    pointer_button(session,point,1)
                    session.until("desktop Files pointer selection acknowledged",20,since=boundary)
                    pointer_button(session,point,0);move_pointer(session,point,center)
                    selected_delta=shot("reader-pointer-compare-selected")
                    verify_text_pixels(selected_delta,"files-browser-3","> 1 E 62/62")
                    verify_text_pixels(selected_delta,"files-browser-6","H KEYS M RUN    BACK")
                    reader_click(9*12+8)
                    run_page=shot("reader-pointer-compare-run")
                    verify_text_pixels(run_page,"files-browser-0","COMPARE BYTE RUN")
                    verify_text_pixels(run_page,"files-browser-2","START 0 END 25")
                    verify_text_pixels(run_page,"files-browser-6","O FIRST E LAST  BACK")
                    reader_click(9*12+8)
                    verify_text_pixels(shot("reader-pointer-compare-run-last"),"files-browser-3","> UVWXYZ")
                    for key in ("t","x"):
                        acknowledged_key(session,key,action)
                    replace=shot("reader-pointer-compare-replace")
                    verify_text_pixels(replace,"files-browser-0","REPLACE BASELINE?")
                    reader_click(16*12+30,True)
                    acknowledged_key(session,"u",action)
                    clear=shot("reader-pointer-compare-clear")
                    verify_text_pixels(clear,"files-browser-0","CLEAR BASELINE?")
                    verify_text_pixels(clear,"files-browser-6","CLEAR           BACK")
                    reader_click(16*12+30,True)
                    acknowledged_key(session,"u",action)
                    reader_click(30)
                    verify_text_pixels(shot("reader-pointer-compare-cleared"),"files-browser-5","BASELINE CLEARED")
                    reader_click(16*12+30,True)
                    verify_text_pixels(shot("reader-pointer-compare-return"),"files-browser-3","> UVWXYZ")
                    acknowledged_key(session,"s",action)
                    byte_inspect=shot("reader-pointer-inspector")
                    verify_text_pixels(byte_inspect,"files-browser-0","BYTE INSPECTOR")
                    verify_text_pixels(byte_inspect,"files-browser-6","I INFO C TOTAL  BACK")
                    bx,by,_=text_field_bounds(byte_inspect,"files-browser-3");point=(bx+60,by+7)
                    move_pointer(session,center,point);boundary=len(session.output)
                    pointer_button(session,point,1)
                    session.until("desktop Files pointer selection acknowledged",20,since=boundary)
                    pointer_button(session,point,0);move_pointer(session,point,center)
                    verify_text_pixels(shot("reader-pointer-byte-selected"),"files-browser-3","> 62 X1")
                    reader_click(30)
                    detail=shot("reader-pointer-byte-detail")
                    verify_text_pixels(detail,"files-browser-1","BYTE 62 CHAR B")
                    verify_text_pixels(detail,"files-browser-4","FIRST 1 LAST 1")
                    verify_text_pixels(detail,"files-browser-6","O ALL  N NEAR   BACK")
                    reader_click(30)
                    occurrence=shot("reader-pointer-byte-occurrence")
                    verify_text_pixels(occurrence,"files-browser-3","OFFSET 1")
                    reader_click(9*12+8)
                    mark=shot("reader-pointer-byte-mark")
                    verify_text_pixels(mark,"files-browser-4","NEW 1 TO 1")
                    verify_text_pixels(mark,"files-browser-6","MARK   R RUN    BACK")
                    reader_click(9*12+8)
                    run=shot("reader-pointer-byte-run")
                    verify_text_pixels(run,"files-browser-0","MARK BYTE RUN")
                    verify_text_pixels(run,"files-browser-4","NEW 1 TO 1")
                    verify_text_pixels(run,"files-browser-6","MARK   B BYTE   BACK")
                    reader_click(9*12+8)
                    verify_text_pixels(shot("reader-pointer-byte-run-returned"),"files-browser-0","MARK BYTE RANGE")
                    reader_click(16*12+30,True)
                    verify_text_pixels(shot("reader-pointer-byte-mark-cancel"),"files-browser-0","BYTE OCCURRENCES")
                    reader_click(9*12+8)
                    reader_click(30)
                    verify_text_pixels(shot("reader-pointer-byte-mark-applied"),"files-browser-1","START 1 END 1")
                    reader_click(16*12+30,True)
                    for key in ("s","f"):
                        acknowledged_key(session,key,action)
                    class_menu=shot("reader-pointer-class-menu")
                    verify_text_pixels(class_menu,"files-browser-0","BYTE CLASS FILTER 1/2")
                    cx,cy,_=text_field_bounds(class_menu,"files-browser-3");point=(cx+60,cy+7)
                    move_pointer(session,center,point);boundary=len(session.output)
                    pointer_button(session,point,1)
                    session.until("desktop Files pointer selection acknowledged",20,since=boundary)
                    pointer_button(session,point,0);move_pointer(session,point,center)
                    verify_text_pixels(shot("reader-pointer-class-letter"),"files-browser-1","ACTIVE LETTER")
                    reader_click(30)
                    second_class=shot("reader-pointer-class-menu-more")
                    verify_text_pixels(second_class,"files-browser-0","BYTE CLASS FILTER 2/2")
                    cx,cy,_=text_field_bounds(second_class,"files-browser-2");point=(cx+60,cy+7)
                    move_pointer(session,center,point);boundary=len(session.output)
                    pointer_button(session,point,1)
                    session.until("desktop Files pointer selection acknowledged",20,since=boundary)
                    pointer_button(session,point,0);move_pointer(session,point,center)
                    verify_text_pixels(shot("reader-pointer-class-space"),"files-browser-1","ACTIVE SPACE")
                    reader_click(16*12+30,True)
                    verify_text_pixels(shot("reader-pointer-class-no-bytes"),"files-browser-2","NO BYTES IN CLASS")
                    reader_click(9*12+8)
                    totals=shot("reader-pointer-byte-totals")
                    verify_text_pixels(totals,"files-browser-0","SNAP TOTAL 26 BYTES")
                    verify_text_pixels(totals,"files-browser-1","LETTERS 26")
                    reader_click(30)
                    verify_text_pixels(shot("reader-pointer-byte-percent"),"files-browser-1","LETTERS 100 PCT")
                    for _ in range(2):reader_click(16*12+30,True)
                    acknowledged_key(session,"f",action)
                    cx,cy,_=text_field_bounds(class_menu,"files-browser-2");point=(cx+60,cy+7)
                    move_pointer(session,center,point);boundary=len(session.output)
                    pointer_button(session,point,1)
                    session.until("desktop Files pointer selection acknowledged",20,since=boundary)
                    pointer_button(session,point,0);move_pointer(session,point,center)
                    verify_text_pixels(shot("reader-pointer-class-all"),"files-browser-1","ACTIVE ALL")
                    for _ in range(2):reader_click(16*12+30,True)
                    sx,sy,_=text_field_bounds(reader,"files-browser-3");point=(sx+60,sy+7)
                    move_pointer(session,center,point);boundary=len(session.output)
                    pointer_button(session,point,1)
                    session.until("desktop Files pointer selection acknowledged",20,since=boundary)
                    pointer_button(session,point,0);move_pointer(session,point,center)
                    verify_text_pixels(shot("reader-pointer-inspect-return"),"files-browser-3","> UVWXYZ")
                    acknowledged_key(session,"i",action)
                    reader_click(30)
                    crc=shot("reader-pointer-capture-crc")
                    verify_text_pixels(crc,"files-browser-0","CAPTURE CRC32")
                    verify_text_pixels(crc,"files-browser-1","CAPTURE 26 BYTES")
                    verify_text_pixels(crc,"files-browser-2","CRC32 4C2750BD")
                    verify_text_pixels(crc,"files-browser-5","NOT CRYPTOGRAPHIC")
                    reader_click(30)
                    range_crc=shot("reader-pointer-range-crc")
                    verify_text_pixels(range_crc,"files-browser-0","RANGE CRC32")
                    verify_text_pixels(range_crc,"files-browser-2","CRC32 71BEEFF9")
                    verify_text_pixels(range_crc,"files-browser-3","SPAN 1 TO 1")
                    for _ in range(2):reader_click(16*12+30,True)
                    acknowledged_key(session,"d",action)
                    reader_click(30)
                    incomplete=shot("reader-pointer-range-start")
                    verify_text_pixels(incomplete,"files-browser-1","START 20 END NONE")
                    acknowledged_key(session,"i",action)
                    verify_text_pixels(shot("reader-pointer-crc-incomplete"),"files-browser-1","SET BOTH RANGE ENDS")
                    reader_click(16*12+30,True)
                    reader_click(9*12+8)
                    acknowledged_key(session,"i",action)
                    marked_crc=shot("reader-pointer-crc-marked")
                    verify_text_pixels(marked_crc,"files-browser-2","CRC32 F26D6A3E")
                    verify_text_pixels(marked_crc,"files-browser-3","SPAN 20 TO 20")
                    for _ in range(2):reader_click(16*12+30,True)
                    verify_text_pixels(shot("reader-pointer-crc-return"),"files-browser-3","> UVWXYZ")
                    for key in ("l","b","1"):
                        acknowledged_key(session,key,action)
                    reader_click(30)
                    acknowledged_key(session,"d",action)
                    reader_click(30)
                    acknowledged_key(session,"p",action)
                    verify_text_pixels(shot("reader-range-view-incomplete"),"files-browser-1","SET BOTH RANGE ENDS")
                    for _ in range(2):reader_click(16*12+30,True)
                    for key in ("l","b","2","2"):
                        acknowledged_key(session,key,action)
                    reader_click(30)
                    acknowledged_key(session,"d",action)
                    reader_click(9*12+8)
                    acknowledged_key(session,"p",action)
                    hex_page=shot("reader-range-view-hex")
                    verify_text_pixels(hex_page,"files-browser-0","RANGE HEX PREVIEW")
                    verify_text_pixels(hex_page,"files-browser-1","PAGE 1/2")
                    verify_text_pixels(hex_page,"files-browser-2","1: 62 63 64 65 66 67")
                    reader_click(9*12+8)
                    last_page=shot("reader-range-view-hex-last")
                    verify_text_pixels(last_page,"files-browser-1","PAGE 2/2")
                    verify_text_pixels(last_page,"files-browser-2","19: 74 75 76 77")
                    verify_text_pixels(last_page,"files-browser-3"," ")
                    reader_click(30)
                    decimal_page=shot("reader-range-view-decimal")
                    verify_text_pixels(decimal_page,"files-browser-0","RANGE DECIMAL VIEW")
                    verify_text_pixels(decimal_page,"files-browser-1","PAGE 2/2")
                    verify_text_pixels(decimal_page,"files-browser-4","21: 118 119")
                    acknowledged_key(session,"g",action)
                    verify_text_pixels(shot("reader-range-view-decimal-first"),"files-browser-2","1: 98 99 100 101")
                    reader_click(16*12+30,True)
                    verify_text_pixels(shot("reader-range-view-back"),"files-browser-1","START 1 END 22")
                    reader_click(16*12+30,True)
                    verify_text_pixels(shot("reader-range-view-reader-preserved"),"files-browser-3","> UVWXYZ")
                    acknowledged_key(session,"i",action)
                    reader_click(9*12+8)
                    text_lines=shot("reader-pointer-logical-summary")
                    verify_text_pixels(text_lines,"files-browser-0","READER TEXT LINES")
                    verify_text_pixels(text_lines,"files-browser-1","LINES 1 ROWS 2")
                    verify_text_pixels(text_lines,"files-browser-4","LONGEST 26B F FILTER")
                    verify_text_pixels(text_lines,"files-browser-6","L LIST G LONG   BACK")
                    fx,fy,_=text_field_bounds(text_lines,"files-browser-4")
                    filter_point=(fx+15*12,fy+7)
                    move_pointer(session,center,filter_point);boundary=len(session.output)
                    pointer_button(session,filter_point,1)
                    session.until("desktop Files pointer selection acknowledged",20,since=boundary)
                    pointer_button(session,filter_point,0);move_pointer(session,filter_point,center)
                    chooser=shot("reader-pointer-line-filter")
                    verify_text_pixels(chooser,"files-browser-0","LINE FILTER 1/2")
                    verify_text_pixels(chooser,"files-browser-3","C CONTENT 1")
                    fx,fy,_=text_field_bounds(chooser,"files-browser-4");empty_choice=(fx+60,fy+7)
                    move_pointer(session,center,empty_choice);boundary=len(session.output)
                    pointer_button(session,empty_choice,1)
                    session.until("desktop Files pointer selection acknowledged",20,since=boundary)
                    pointer_button(session,empty_choice,0);move_pointer(session,empty_choice,center)
                    empty=shot("reader-pointer-line-filter-empty")
                    verify_text_pixels(empty,"files-browser-0","EMPTY LINES")
                    verify_text_pixels(empty,"files-browser-6","F FILTER        BACK")
                    acknowledged_key(session,"ret",action)
                    verify_text_pixels(shot("reader-pointer-line-filter-empty-inert"),"files-browser-0","EMPTY LINES")
                    reader_click(30)
                    chooser=shot("reader-pointer-line-filter-empty-recovery")
                    verify_text_pixels(chooser,"files-browser-0","LINE FILTER 1/2")
                    verify_text_pixels(chooser,"files-browser-1","FROM NO LINE")
                    fx,fy,_=text_field_bounds(chooser,"files-browser-3");choice=(fx+60,fy+7)
                    move_pointer(session,center,choice);boundary=len(session.output)
                    pointer_button(session,choice,1)
                    session.until("desktop Files pointer selection acknowledged",20,since=boundary)
                    pointer_button(session,choice,0);move_pointer(session,choice,center)
                    filtered=shot("reader-pointer-line-filter-applied")
                    verify_text_pixels(filtered,"files-browser-0","CONTENT LINES")
                    verify_text_pixels(filtered,"files-browser-1","MATCH 1/1 BYTE/LEN")
                    verify_text_pixels(filtered,"files-browser-2","> 1:0/26 EOF")
                    acknowledged_key(session,"f",action)
                    origin=shot("reader-pointer-line-filter-origin");verify_text_pixels(origin,"files-browser-1","FROM LINE 1");verify_text_pixels(origin,"files-browser-5","ACTIVE CONTENT")
                    reader_click(30)
                    verify_text_pixels(shot("reader-pointer-line-filter-origin-page"),"files-browser-1","FROM LINE 1")
                    reader_click(16*12+30,True)
                    verify_text_pixels(shot("reader-pointer-line-filter-origin-return"),"files-browser-0","CONTENT LINES")
                    reader_click(16*12+30,True)
                    verify_text_pixels(shot("reader-pointer-line-filter-return"),"files-browser-0","READER TEXT LINES")
                    reader_click(9*12+8)
                    list_line=shot("reader-pointer-logical-list")
                    verify_text_pixels(list_line,"files-browser-1","LINE 1/1 BYTE/LEN")
                    verify_text_pixels(list_line,"files-browser-2","> 1:0/26 EOF")
                    lx,ly,_=text_field_bounds(list_line,"files-browser-2");line_point=(lx+60,ly+7)
                    move_pointer(session,center,line_point);boundary=len(session.output)
                    pointer_button(session,line_point,1)
                    session.until("desktop Files pointer selection acknowledged",20,since=boundary)
                    pointer_button(session,line_point,0);move_pointer(session,line_point,center)
                    verify_text_pixels(shot("reader-pointer-logical-preview"),"files-browser-2","> 1:0/26 EOF")
                    acknowledged_key(session,"c",action)
                    verify_text_pixels(shot("reader-pointer-logical-nearest"),"files-browser-1","LINE 1/1 BYTE/LEN")
                    reader_click(30)
                    first_line=shot("reader-pointer-logical-jump")
                    verify_text_pixels(first_line,"files-browser-2","> ABCDEFGHIJKLMNOPQRST")
                    verify_text_pixels(first_line,"files-browser-5","LINE SELECTED")
                    acknowledged_key(session,"y",action)
                    verify_text_pixels(shot("reader-pointer-logical-travel-back"),"files-browser-3","> UVWXYZ")
                    acknowledged_key(session,"i",action)
                    reader_click(9*12+8);reader_click(30);reader_click(9*12+8)
                    review_line=shot("reader-pointer-mark-line-review")
                    verify_text_pixels(review_line,"files-browser-0","MARK LINE CONTENT")
                    verify_text_pixels(review_line,"files-browser-2","OLD START 1")
                    verify_text_pixels(review_line,"files-browser-3","OLD END 22")
                    verify_text_pixels(review_line,"files-browser-4","NEW 0 TO 25")
                    reader_click(9*12+8)
                    line_hex=shot("reader-pointer-line-content")
                    verify_text_pixels(line_hex,"files-browser-0","LINE HEX PREVIEW")
                    verify_text_pixels(line_hex,"files-browser-1","L1 PAGE 1/2")
                    verify_text_pixels(line_hex,"files-browser-2","0: 61 62 63 64 65 66")
                    reader_click(9*12+8)
                    final_line=shot("reader-pointer-line-content-next")
                    verify_text_pixels(final_line,"files-browser-1","L1 PAGE 2/2")
                    verify_text_pixels(final_line,"files-browser-3","24: 79 7A")
                    reader_click(30)
                    decimal=shot("reader-pointer-line-content-decimal")
                    verify_text_pixels(decimal,"files-browser-0","LINE DECIMAL VIEW")
                    verify_text_pixels(decimal,"files-browser-1","L1 PAGE 2/3")
                    acknowledged_key(session,"i",action)
                    crc=shot("reader-pointer-line-content-crc")
                    verify_text_pixels(crc,"files-browser-0","LINE CRC32")
                    verify_text_pixels(crc,"files-browser-1","LINE 26 BYTES")
                    verify_text_pixels(crc,"files-browser-2","CRC32 4C2750BD")
                    verify_text_pixels(crc,"files-browser-3","SPAN 0 TO 25")
                    reader_click(16*12+30,True)
                    verify_text_pixels(shot("reader-pointer-line-content-crc-back"),"files-browser-1","L1 PAGE 2/3")
                    reader_click(16*12+30,True)
                    line_back=shot("reader-pointer-line-content-back")
                    verify_text_pixels(line_back,"files-browser-0","MARK LINE CONTENT")
                    verify_text_pixels(line_back,"files-browser-2","OLD START 1")
                    verify_text_pixels(line_back,"files-browser-3","OLD END 22")
                    reader_click(16*12+30,True)
                    verify_text_pixels(shot("reader-pointer-mark-line-cancel"),"files-browser-0","LOGICAL LINES")
                    reader_click(9*12+8);reader_click(30)
                    marked_line=shot("reader-pointer-mark-line-confirmed")
                    verify_text_pixels(marked_line,"files-browser-1","START 0 END 25")
                    verify_text_pixels(marked_line,"files-browser-2","BYTES 26 PRINTABLE 26")
                    reader_click(16*12+30,True)
                    acknowledged_key(session,"y",action)
                    verify_text_pixels(shot("reader-pointer-mark-line-return"),"files-browser-3","> UVWXYZ")
                    for key in ("l","l","1"):acknowledged_key(session,key,action)
                    logical_target=shot("reader-logical-number-preview")
                    verify_text_pixels(logical_target,"files-browser-1","LINE > 1")
                    verify_text_pixels(logical_target,"files-browser-5","TARGET BYTE 0")
                    reader_click(30)
                    verify_text_pixels(shot("reader-logical-number-applied"),"files-browser-2","> ABCDEFGHIJKLMNOPQRST")
                    acknowledged_key(session,"y",action)
                    verify_text_pixels(shot("reader-logical-number-travel-back"),"files-browser-3","> UVWXYZ")
                    point=(x+16*12+35,y+7)
                    center=(reader[0]//2,reader[1]//2)
                    move_pointer(session,center,point)
                    start=len(session.output)
                    pointer_button(session,point,1)
                    session.until("desktop Files Reader action acknowledged",20,since=start)
                    pointer_button(session,point,0);move_pointer(session,point,center)
                    verify_text_pixels(shot(filename+"-back-selection"),"files-browser-2","> FILE LONGNOTE")
                else:
                    acknowledged_key(session,"tab",action)
            # This independent read-only fixture also has four numeric names
            # in intentionally nonnumeric source order. Sort through the
            # actual Overview pointer lane, without opening any captured file.
            start=len(session.output)
            for key in ("c","f",*"file","tab","g","b","c","f",*"file"):
                acknowledged_key(session,key,action)
            files_digit_key(session,"0")
            for key in ("2","tab","q"):
                acknowledged_key(session,key,action)
            bookmark=shot("bookmark-pointer-hidden")
            verify_text_pixels(bookmark,"files-browser-1","FILE10")
            verify_text_pixels(bookmark,"files-browser-3","BOOKMARK HIDDEN")
            verify_text_pixels(bookmark,"files-browser-6","GO ENT F SHOW   BACK")
            center=(bookmark[0]//2,bookmark[1]//2)
            x,y,_=text_field_bounds(bookmark,"files-browser-6")
            for dx in (30,9*12+8):
                point=(x+dx,y+7)
                move_pointer(session,center,point);boundary=len(session.output)
                pointer_button(session,point,1)
                session.until("desktop Files Reader tool acknowledged",20,since=boundary)
                pointer_button(session,point,0);move_pointer(session,point,center)
                if dx==30:
                    refused=shot("bookmark-pointer-refused")
                    verify_text_pixels(refused,"files-browser-0","FILES BOOKMARK")
                    verify_text_pixels(refused,"files-browser-5","BOOKMARK FILTERED")
                else:
                    revealed=shot("bookmark-pointer-revealed")
                    verify_text_pixels(revealed,"files-browser-2","> FILE FILE10")
                    verify_text_pixels(revealed,"files-browser-5","REVEALED W O R J BACK")
            for key in ("w","o","r","j","q","i"):
                acknowledged_key(session,key,action)
            rules=shot("bookmark-pointer-rules")
            verify_text_pixels(rules,"files-browser-4","NAME RULE BLOCKS")
            verify_text_pixels(rules,"files-browser-6","P SHOW R LIST   BACK")
            point=(x+16*12+30,y+7)
            move_pointer(session,center,point);boundary=len(session.output)
            pointer_button(session,point,1)
            session.until("desktop Files Reader action acknowledged",20,since=boundary)
            pointer_button(session,point,0);move_pointer(session,point,center)
            verify_text_pixels(shot("bookmark-pointer-rules-back"),"files-browser-0","FILES BOOKMARK")
            acknowledged_key(session,"i",action)
            point=(x+30,y+7)
            move_pointer(session,center,point);boundary=len(session.output)
            pointer_button(session,point,1)
            session.until("desktop Files Reader tool acknowledged",20,since=boundary)
            pointer_button(session,point,0);move_pointer(session,point,center)
            minimal=shot("bookmark-pointer-minimal")
            verify_text_pixels(minimal,"files-browser-2","> FILE FILE10")
            verify_text_pixels(minimal,"files-browser-5","MINIMAL W O R J BACK")
            for key in ("w","o","r","j"):
                acknowledged_key(session,key,action)
            verify_text_pixels(shot("bookmark-pointer-restored"),"files-browser-2","> FILE FILE02")

            def view_click(frame,dx,right=False):
                fx,fy,_=text_field_bounds(frame,"files-browser-6")
                target=(fx+dx,fy+7)
                move_pointer(session,center,target);boundary=len(session.output)
                pointer_button(session,target,1)
                session.until("desktop Files Reader action acknowledged" if right
                    else "desktop Files Reader tool acknowledged",20,since=boundary)
                pointer_button(session,target,0);move_pointer(session,target,center)

            # Save the narrow current view, then preview that preset against
            # four live matches. Empty slot and empty impact rows are inert.
            for key in ("w","s","tab","c","f",*"file","tab","g","w"):
                acknowledged_key(session,key,action)
            list_view=shot("saved-view-pointer-list")
            verify_text_pixels(list_view,"files-browser-1","> 1 SAVED")
            verify_text_pixels(list_view,"files-browser-6","NEXT   P VIEW   BACK")
            view_click(list_view,30)
            next_slot=shot("saved-view-pointer-next")
            verify_text_pixels(next_slot,"files-browser-2","> 2 EMPTY")
            view_click(next_slot,9*12+8)
            empty_view=shot("saved-view-pointer-empty")
            verify_text_pixels(empty_view,"files-browser-2","EMPTY VIEW SLOT")
            view_click(empty_view,30)
            verify_text_pixels(shot("saved-view-pointer-empty-inert"),"files-browser-2","EMPTY VIEW SLOT")
            view_click(empty_view,16*12+30,True)
            view_click(next_slot,30)
            view_click(list_view,9*12+8)
            preview_view=shot("saved-view-pointer-preview")
            verify_text_pixels(preview_view,"files-browser-1","SLOT 1 MATCHES 1")
            verify_text_pixels(preview_view,"files-browser-5","FILE02")
            view_click(preview_view,9*12+8)
            impact_view=shot("saved-view-pointer-impact")
            verify_text_pixels(impact_view,"files-browser-1","CURRENT MATCHES 4")
            verify_text_pixels(impact_view,"files-browser-2","SAVED MATCHES 1")
            verify_text_pixels(impact_view,"files-browser-3","WOULD SHOW 0")
            verify_text_pixels(impact_view,"files-browser-4","WOULD HIDE 3")
            view_click(impact_view,30)
            no_shown=shot("saved-view-pointer-no-shown")
            verify_text_pixels(no_shown,"files-browser-1","NO ENTRIES")
            view_click(no_shown,16*12+30,True)
            view_click(impact_view,9*12+8)
            hidden_view=shot("saved-view-pointer-hidden-first")
            verify_text_pixels(hidden_view,"files-browser-1","ENTRY 1 OF 3")
            verify_text_pixels(hidden_view,"files-browser-2","FILE10")
            view_click(hidden_view,9*12+8)
            next_hidden=shot("saved-view-pointer-hidden-second")
            verify_text_pixels(next_hidden,"files-browser-1","ENTRY 2 OF 3")
            verify_text_pixels(next_hidden,"files-browser-2","FILE2")
            view_click(next_hidden,30)
            verify_text_pixels(shot("saved-view-pointer-hidden-prev"),"files-browser-2","FILE10")
            view_click(hidden_view,16*12+30,True)
            view_click(impact_view,16*12+30,True)
            # Only the explicit Apply returns to the narrow actual listing.
            view_click(preview_view,30)
            applied_view=shot("saved-view-pointer-applied")
            verify_text_pixels(applied_view,"files-browser-2","> FILE FILE02")
            verify_text_pixels(applied_view,"files-browser-5","VIEW APPLIED")
            for key in ("w","o","r","j"):
                acknowledged_key(session,key,action)
            verify_text_pixels(shot("saved-view-pointer-original"),"files-browser-2","> FILE FILE10")
            for key in ("w","s"):
                acknowledged_key(session,key,action)
            update=shot("saved-view-pointer-update")
            verify_text_pixels(update,"files-browser-0","CONFIRM VIEW UPDATE")
            verify_text_pixels(update,"files-browser-6","YES ENT I RULES BACK")
            view_click(update,9*12+8)
            update_rules=shot("saved-view-pointer-update-rules")
            verify_text_pixels(update_rules,"files-browser-0","UPDATE RULE CHANGES")
            view_click(update_rules,16*12+30,True)
            view_click(update,16*12+30,True)
            canceled_update=shot("saved-view-pointer-update-canceled")
            verify_text_pixels(canceled_update,"files-browser-0","FILES SAVED VIEWS")
            verify_text_pixels(canceled_update,"files-browser-4","FIND FILE02")
            acknowledged_key(session,"s",action)
            view_click(update,30)
            updated=shot("saved-view-pointer-updated")
            verify_text_pixels(updated,"files-browser-0","VIEW UPDATED")
            verify_text_pixels(updated,"files-browser-6","R RECOV         BACK")
            view_click(updated,9*12+8)
            verify_text_pixels(shot("saved-view-pointer-done-inert"),"files-browser-0","VIEW UPDATED")
            view_click(updated,30)
            recover=shot("saved-view-pointer-recovery")
            verify_text_pixels(recover,"files-browser-2","U RESTORE SLOT 1")
            acknowledged_key(session,"u",action)
            for key in ("tab","tab"):
                acknowledged_key(session,key,action)
            verify_text_pixels(shot("saved-view-pointer-update-restored"),"files-browser-4","FIND FILE02")
            acknowledged_key(session,"u",action)
            clear_view=shot("saved-view-pointer-clear-review")
            verify_text_pixels(clear_view,"files-browser-2","NO FILES DELETED")
            verify_text_pixels(clear_view,"files-browser-6","YES ENT         BACK")
            view_click(clear_view,16*12+30,True)
            verify_text_pixels(shot("saved-view-pointer-clear-canceled"),"files-browser-1","> 1 SAVED")
            acknowledged_key(session,"tab",action)
            verify_text_pixels(shot("saved-view-pointer-listing-unchanged"),"files-browser-2","> FILE FILE10")
            acknowledged_key(session,"z",action)
            groups=shot("extension-pointer-group")
            verify_text_pixels(groups,"files-browser-0","FILE EXTENSION GROUPS")
            verify_text_pixels(groups,"files-browser-1","GROUP 1/1")
            verify_text_pixels(groups,"files-browser-3","FILES IN GROUP 4")
            verify_text_pixels(groups,"files-browser-6","SELECT NEXT     BACK")
            view_click(groups,9*12+8)
            verify_text_pixels(shot("extension-pointer-next-wrap"),"files-browser-1","GROUP 1/1")
            view_click(groups,30)
            group_selected=shot("extension-pointer-select")
            verify_text_pixels(group_selected,"files-browser-2","> FILE FILE10")
            verify_text_pixels(group_selected,"files-browser-5","GROUP RESULT SELECTED")
            for key in ("y","s"):
                acknowledged_key(session,key,action)
            unchanged_changes=shot("listing-pointer-unchanged")
            verify_text_pixels(unchanged_changes,"files-browser-1","NO LISTING CHANGES")
            verify_text_pixels(unchanged_changes,"files-browser-6","R LIST I INFO   BACK")
            view_click(unchanged_changes,9*12+8)
            summary_view=shot("listing-pointer-summary")
            verify_text_pixels(summary_view,"files-browser-0","LISTING CHANGE SUMMARY")
            verify_text_pixels(summary_view,"files-browser-2","ADDED 0")
            verify_text_pixels(summary_view,"files-browser-3","REMOVED 0")
            verify_text_pixels(summary_view,"files-browser-4","TYPE CHANGED 0")
            for row in (2,3,4):
                px,py,_=text_field_bounds(summary_view,f"files-browser-{row}")
                point=(px+30,py+7)
                move_pointer(session,center,point);boundary=len(session.output)
                pointer_button(session,point,1)
                session.until("desktop Files pointer selection acknowledged",20,since=boundary)
                pointer_button(session,point,0);move_pointer(session,point,center)
                verify_text_pixels(shot(f"listing-summary-empty-row-{row}"),"files-browser-0","LISTING CHANGE SUMMARY")
            view_click(summary_view,16*12+30,True)
            view_click(unchanged_changes,16*12+30,True)
            verify_text_pixels(shot("listing-pointer-back"),"files-browser-2","> FILE FILE10")

            for key in ("l","a"):
                acknowledged_key(session,key,action)
            blocked=shot("shortlist-capacity-blocked")
            verify_text_pixels(blocked,"files-browser-1","ADD 4 FREE 3")
            verify_text_pixels(blocked,"files-browser-2","TOO MANY ITEMS")
            center=(blocked[0]//2,blocked[1]//2)
            x,y,_=text_field_bounds(blocked,"files-browser-6")
            point=(x+30,y+7)
            move_pointer(session,center,point);boundary=len(session.output)
            pointer_button(session,point,1)
            session.until("desktop Files Reader tool acknowledged",20,since=boundary)
            pointer_button(session,point,0);move_pointer(session,point,center)
            verify_text_pixels(shot("shortlist-capacity-inert"),"files-browser-2","TOO MANY ITEMS")
            for key in ("tab","tab","c","f",*"file1","tab","l","a"):
                acknowledged_key(session,key,action)
            ready=shot("shortlist-pointer-preview")
            verify_text_pixels(ready,"files-browser-1","ADD 2 FREE 3")
            verify_text_pixels(ready,"files-browser-5","NO FILES WILL CHANGE")
            verify_text_pixels(ready,"files-browser-6","ADD ENT         BACK")
            x,y,_=text_field_bounds(ready,"files-browser-6")
            point=(x+16*12+30,y+7)
            move_pointer(session,center,point);boundary=len(session.output)
            pointer_button(session,point,1)
            session.until("desktop Files Reader action acknowledged",20,since=boundary)
            pointer_button(session,point,0);move_pointer(session,point,center)
            canceled=shot("shortlist-pointer-cancel")
            verify_text_pixels(canceled,"files-browser-1","0 OF 3 SAVED")
            verify_text_pixels(canceled,"files-browser-6","A ADD  ENTER GO BACK")
            # Explicit help returns to the same shortlist. Clicking Add
            # opens a review, and only the next Add commits the proposal.
            acknowledged_key(session,"h",action)
            help_frame=shot("shortlist-help")
            verify_text_pixels(help_frame,"files-browser-0","FILES SHORTLIST HELP")
            verify_text_pixels(help_frame,"files-browser-3","P FIRST U REMOVE")
            point=(x+16*12+30,y+7)
            move_pointer(session,center,point);boundary=len(session.output)
            pointer_button(session,point,1)
            session.until("desktop Files Reader action acknowledged",20,since=boundary)
            pointer_button(session,point,0);move_pointer(session,point,center)
            verify_text_pixels(shot("shortlist-help-return"),"files-browser-0","FILES SHORTLIST")
            point=(x+30,y+7)
            move_pointer(session,center,point);boundary=len(session.output)
            pointer_button(session,point,1)
            session.until("desktop Files Reader tool acknowledged",20,since=boundary)
            pointer_button(session,point,0);move_pointer(session,point,center)
            verify_text_pixels(shot("shortlist-pointer-open"),"files-browser-0","ADD VISIBLE ITEMS?")
            point=(x+30,y+7)
            move_pointer(session,center,point);boundary=len(session.output)
            pointer_button(session,point,1)
            session.until("desktop Files Reader tool acknowledged",20,since=boundary)
            pointer_button(session,point,0);move_pointer(session,point,center)
            added=shot("shortlist-pointer-added")
            verify_text_pixels(added,"files-browser-1","2 OF 3 SAVED VISIBLE")
            verify_text_pixels(added,"files-browser-5","ADDED ALL Z UNDO")
            # Pointer focus selects only a saved row, never live read/open.
            for row,label in ((3,"> FILE FILE1"),(4," "),(2,"> FILE FILE10")):
                px,py,_=text_field_bounds(added,f"files-browser-{row}")
                point=(px+30,py+7)
                move_pointer(session,center,point);boundary=len(session.output)
                pointer_button(session,point,1)
                session.until("desktop Files pointer selection acknowledged",20,since=boundary)
                pointer_button(session,point,0);move_pointer(session,point,center)
                focused=shot(f"shortlist-focus-row-{row}")
                verify_text_pixels(focused,"files-browser-0","FILES SHORTLIST")
                verify_text_pixels(focused,f"files-browser-{row}",label)
                if row==4:verify_text_pixels(focused,"files-browser-3","> FILE FILE1")
            point=(x+9*12+8,y+7)
            move_pointer(session,center,point);boundary=len(session.output)
            pointer_button(session,point,1)
            session.until("desktop Files Reader tool acknowledged",20,since=boundary)
            pointer_button(session,point,0);move_pointer(session,point,center)
            selected=shot("shortlist-pointer-go")
            verify_text_pixels(selected,"files-browser-0","SHARED FILES    F FIND")
            verify_text_pixels(selected,"files-browser-2","> FILE FILE10")
            verify_text_pixels(selected,"files-browser-5","SHORTLIST SELECTED")
            acknowledged_key(session,"l",action)
            acknowledged_key(session,"z",action)
            verify_text_pixels(shot("shortlist-pointer-undone"),"files-browser-1","0 OF 3 SAVED")
            # Independent priority review preserves membership, exact names,
            # and order until an explicit Apply. An undo restores order and focus.
            for key in ("a","ret","o"):
                acknowledged_key(session,key,action)
            initial_order=shot("shortlist-order-initial")
            verify_text_pixels(initial_order,"files-browser-0","SHORTLIST ORDER?")
            verify_text_pixels(initial_order,"files-browser-1","MOVE 1 TO 1")
            verify_text_pixels(initial_order,"files-browser-5","NO ORDER CHANGE")
            verify_text_pixels(initial_order,"files-browser-6","       N NEXT   BACK")
            acknowledged_key(session,"n",action)
            proposed_order=shot("shortlist-order-proposed")
            verify_text_pixels(proposed_order,"files-browser-1","MOVE 1 TO 2")
            verify_text_pixels(proposed_order,"files-browser-2","  FILE FILE1")
            verify_text_pixels(proposed_order,"files-browser-3","> FILE FILE10")
            acknowledged_key(session,"tab",action)
            unchanged=shot("shortlist-order-cancel")
            verify_text_pixels(unchanged,"files-browser-2","> FILE FILE10")
            verify_text_pixels(unchanged,"files-browser-3","  FILE FILE1")
            for key in ("o","n","r"):
                acknowledged_key(session,key,action)
            verify_text_pixels(shot("shortlist-order-refresh"),"files-browser-5","REVIEW AGAIN")
            acknowledged_key(session,"o",action)
            sx,sy,_=text_field_bounds(initial_order,"files-browser-3")
            point=(sx+30,sy+7)
            move_pointer(session,center,point);boundary=len(session.output)
            pointer_button(session,point,1)
            session.until("desktop Files pointer selection acknowledged",20,since=boundary)
            pointer_button(session,point,0);move_pointer(session,point,center)
            verify_text_pixels(shot("shortlist-order-pointer-proposed"),"files-browser-1","MOVE 1 TO 2")
            x,y,_=text_field_bounds(initial_order,"files-browser-6")
            point=(x+30,y+7)
            move_pointer(session,center,point);boundary=len(session.output)
            pointer_button(session,point,1)
            session.until("desktop Files Reader tool acknowledged",20,since=boundary)
            pointer_button(session,point,0);move_pointer(session,point,center)
            reordered=shot("shortlist-order-applied")
            verify_text_pixels(reordered,"files-browser-2","  FILE FILE1")
            verify_text_pixels(reordered,"files-browser-3","> FILE FILE10")
            verify_text_pixels(reordered,"files-browser-5","REORDERED Z UNDO")
            acknowledged_key(session,"z",action)
            original_order=shot("shortlist-order-undone")
            verify_text_pixels(original_order,"files-browser-2","> FILE FILE10")
            verify_text_pixels(original_order,"files-browser-3","  FILE FILE1")
            for key in ("u","u"):
                acknowledged_key(session,key,action)
            verify_text_pixels(shot("shortlist-order-cleared"),"files-browser-1","0 OF 3 SAVED")
            for key in ("tab","c","f",*"file","tab","a"):
                acknowledged_key(session,key,action)
            numeric=shot("numeric-overview")
            verify_text_pixels(numeric,"files-browser-0","FILES OVERVIEW  F RULE")
            verify_text_pixels(numeric,"files-browser-3","MATCHED FILES 4")
            verify_text_pixels(numeric,"files-browser-6","S SORT R REFRESH BACK")
            center=(numeric[0]//2,numeric[1]//2)
            x,y,_=text_field_bounds(numeric,"files-browser-6");point=(x+30,y+7)
            move_pointer(session,center,point);boundary=len(session.output)
            pointer_button(session,point,1)
            session.until("desktop Files Reader tool acknowledged",20,since=boundary)
            pointer_button(session,point,0);move_pointer(session,point,center)
            menu=shot("numeric-sort-chooser")
            verify_text_pixels(menu,"files-browser-0","FILES SORT 1/3")
            verify_text_pixels(menu,"files-browser-2","> A DISK ORDER 1/4")
            x,y,_=text_field_bounds(menu,"files-browser-6");point=(x+30,y+7)
            move_pointer(session,center,point);boundary=len(session.output)
            pointer_button(session,point,1)
            session.until("desktop Files Reader tool acknowledged",20,since=boundary)
            pointer_button(session,point,0);move_pointer(session,point,center)
            second=shot("numeric-sort-chooser-2")
            verify_text_pixels(second,"files-browser-0","FILES SORT 2/3")
            verify_text_pixels(second,"files-browser-4","  C NATURAL 4/4")
            x,y,_=text_field_bounds(second,"files-browser-4");point=(x+60,y+7)
            move_pointer(session,center,point);boundary=len(session.output)
            pointer_button(session,point,1)
            session.until("desktop Files pointer selection acknowledged",20,since=boundary)
            pointer_button(session,point,0);move_pointer(session,point,center)
            sorted_view=shot("numeric-sort-applied")
            verify_text_pixels(sorted_view,"files-browser-1","NATURAL NAME 4/4")
            verify_text_pixels(sorted_view,"files-browser-2","> FILE FILE10")
            verify_text_pixels(sorted_view,"files-browser-5","SORT APPLIED")
            acknowledged_key(session,"g",action)
            first=shot("numeric-first-page")
            verify_text_pixels(first,"files-browser-1","NATURAL NAME 1/4")
            verify_text_pixels(first,"files-browser-2","> FILE FILE1")
            verify_text_pixels(first,"files-browser-3","  FILE FILE02")
            verify_text_pixels(first,"files-browser-4","  FILE FILE2")
            acknowledged_key(session,"e",action)
            verify_text_pixels(shot("numeric-last"),"files-browser-2","> FILE FILE10")
            for key in ("w","o","r","j"):
                acknowledged_key(session,key,action)
            recovered=shot("numeric-source-restored")
            verify_text_pixels(recovered,"files-browser-1","DISK ORDER  1/4")
            verify_text_pixels(recovered,"files-browser-2","> FILE FILE10")
            verify_text_pixels(recovered,"files-browser-5","PREVIOUS VIEW RETURNED")
            for key in ("a","n","a"):
                acknowledged_key(session,key,action)
            undo_view=shot("numeric-overview-undo")
            verify_text_pixels(undo_view,"files-browser-6","S SORT U UNDO   BACK")
            x,y,_=text_field_bounds(undo_view,"files-browser-6");point=(x+8*12+20,y+7)
            move_pointer(session,center,point);boundary=len(session.output)
            pointer_button(session,point,1)
            session.until("desktop Files Reader tool acknowledged",20,since=boundary)
            pointer_button(session,point,0);move_pointer(session,point,center)
            verify_text_pixels(shot("numeric-pointer-undo"),"files-browser-1","DISK ORDER  1/4")
            # A review never changes the visible order, even across pages.
            for key in ("a","s","p","tab","tab"):
                acknowledged_key(session,key,action)
            canceled=shot("sort-review-canceled")
            verify_text_pixels(canceled,"files-browser-1","DISK ORDER  1/4")
            verify_text_pixels(canceled,"files-browser-2","> FILE FILE10")
            # Direct keyboard rules use the same exact previous view.
            for key in ("a","s","c"):
                acknowledged_key(session,key,action)
            desc=shot("direct-name-descending")
            verify_text_pixels(desc,"files-browser-1","NAME Z TO A 1/4")
            verify_text_pixels(desc,"files-browser-3","> FILE FILE10")
            verify_text_pixels(desc,"files-browser-5","SORT APPLIED")
            for key in ("a","s","c"):
                acknowledged_key(session,key,action)
            no_change=shot("direct-sort-no-change")
            verify_text_pixels(no_change,"files-browser-5","SORT UNCHANGED")
            for key in ("a","u"):
                acknowledged_key(session,key,action)
            restored=shot("direct-sort-undo")
            verify_text_pixels(restored,"files-browser-1","DISK ORDER  1/4")
            verify_text_pixels(restored,"files-browser-2","> FILE FILE10")
            for key in ("a","s","p","p"):
                acknowledged_key(session,key,action)
            third=shot("sort-extra-modes")
            verify_text_pixels(third,"files-browser-0","FILES SORT 3/3")
            verify_text_pixels(third,"files-browser-2","  A NUM DESC 1/4")
            verify_text_pixels(third,"files-browser-3","  B CASELESS A-Z 3/4")
            verify_text_pixels(third,"files-browser-4","  C CASELESS Z-A 2/4")
            acknowledged_key(session,"a",action)
            reversed_view=shot("direct-reverse-numeric")
            verify_text_pixels(reversed_view,"files-browser-1","NATURAL DESC 1/4")
            verify_text_pixels(reversed_view,"files-browser-2","> FILE FILE10")
            verify_text_pixels(reversed_view,"files-browser-3","  FILE FILE2")
            verify_text_pixels(reversed_view,"files-browser-4","  FILE FILE02")
            for key in ("a","u","a","s","p","p","b"):
                acknowledged_key(session,key,action)
            folded=shot("direct-caseless")
            verify_text_pixels(folded,"files-browser-1","CASELESS A-Z 1/4")
            verify_text_pixels(folded,"files-browser-4","> FILE FILE10")
            for key in ("a","u"):
                acknowledged_key(session,key,action)
            verify_text_pixels(shot("direct-extra-undo"),"files-browser-1","DISK ORDER  1/4")
            acknowledged_key(session,"a",action)
            overview=shot("filter-rules-entry")
            x,y,_=text_field_bounds(overview,"files-browser-0");point=(x+16*12+30,y+7)
            move_pointer(session,center,point);boundary=len(session.output)
            pointer_button(session,point,1)
            session.until("desktop Files filter action acknowledged",20,since=boundary)
            pointer_button(session,point,0);move_pointer(session,point,center)
            rules=shot("direct-filter-rules")
            verify_text_pixels(rules,"files-browser-0","FILES FILTER 1/3")
            verify_text_pixels(rules,"files-browser-2","> A ALL ENTRIES 1/4")
            verify_text_pixels(rules,"files-browser-3","  B FILES ONLY 1/4")
            verify_text_pixels(rules,"files-browser-4","  C FOLDERS ONLY 0/0")
            x,y,_=text_field_bounds(rules,"files-browser-4");point=(x+60,y+7)
            move_pointer(session,center,point);boundary=len(session.output)
            pointer_button(session,point,1)
            session.until("desktop Files pointer selection acknowledged",20,since=boundary)
            pointer_button(session,point,0);move_pointer(session,point,center)
            filtered=shot("direct-filter-no-visible-selection")
            verify_text_pixels(filtered,"files-browser-2","NO MATCH IN THIS VIEW")
            verify_text_pixels(filtered,"files-browser-5","FILTER APPLIED")
            for key in ("a","u","a","f","p","p"):
                acknowledged_key(session,key,action)
            exact=shot("direct-filter-exact-preview")
            verify_text_pixels(exact,"files-browser-0","FILES FILTER 3/3")
            verify_text_pixels(exact,"files-browser-2","  A EXACT 0/0")
            acknowledged_key(session,"a",action)
            verify_text_pixels(shot("direct-filter-exact"),"files-browser-2","NO MATCH")
            for key in ("a","u"):
                acknowledged_key(session,key,action)
            verify_text_pixels(shot("direct-filter-recovered"),"files-browser-2","> FILE FILE10")
            for key in ("a","f","b","a","f","p","p","b"):
                acknowledged_key(session,key,action)
            cleared_query=shot("direct-filter-clear-query")
            verify_text_pixels(cleared_query,"files-browser-1","DISK ORDER  4/7")
            verify_text_pixels(cleared_query,"files-browser-2","> FILE FILE10")
            for key in ("a","f"):
                acknowledged_key(session,key,action)
            verify_text_pixels(shot("direct-filter-scope-retained"),"files-browser-1","NOW FILES")
            for key in ("tab","u","a","f","p","p","c"):
                acknowledged_key(session,key,action)
            reset=shot("direct-filter-reset")
            verify_text_pixels(reset,"files-browser-1","DISK ORDER  4/7")
            for key in ("a","f"):
                acknowledged_key(session,key,action)
            verify_text_pixels(shot("direct-filter-scope-reset"),"files-browser-1","NOW ALL")
            for key in ("tab","u"):
                acknowledged_key(session,key,action)
            verify_text_pixels(shot("direct-filter-reset-undo"),"files-browser-1","DISK ORDER  1/4")
            if any(marker.encode() in session.output[start:] for marker in (NAMED_COMMIT,COMMITTED,READBACK,SHUTDOWN)):
                raise AssertionError("Natural filename sort issued an unrelated storage or power action")
            acknowledged_key(session,"v","desktop Files browser closed")
            shutdown_at=end_session_with_confirmation(session)
            session.until(STOPPED,20,since=shutdown_at)
            session.drain_serial(0.1)
            verify_runtime(bytes(session.output),shutdown_at)
        except Exception as error:
            capture_boot_failure(session,folder,"notes-content",error)
            raise
        finally:
            close(process,sock,session,folder/"notes-content.serial.log")
        if disk.read_bytes()!=before:
            raise AssertionError("Read-only Notes/Reader fallback changed disposable media")
        print("Notes content boundaries and exact Files Reader fallback PASS",flush=True)



LONGER_NOTE_FIRST = b"Abcdefghij+klmnopqrs\nsecond line here   "
LONGER_NOTE_SECOND = LONGER_NOTE_FIRST[:-1] + b"x"
LONGER_NOTE_COPY = b"z" + LONGER_NOTE_FIRST[1:]


def type_longer_document_text(session: QemuSession, text: str) -> None:
    # Fixed physical HMP key map, not an injected serial/text command.
    keys={**{c:c for c in "abcdefghijklmnopqrstuvwxyz"},
          **{c:"shift-"+c.lower() for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ"},
          " ":"spc","+":"shift-equal"}
    if not text or any(c not in keys for c in text):
        raise AssertionError("unsupported physical document text")
    for char in text:
        token=keys[char]
        if token.startswith("shift-"):
            start=len(session.output)
            session.hmp(f"sendkey {token} 80")
            session.until(ACK,20,since=start)
            if SHUTDOWN.encode() in session.output[start:]:
                raise AssertionError("document key escaped into shutdown")
        else:
            acknowledged_key(session,token)


def longer_document_cold_boots(qemu: str, iso: Path, ovmf: Path, fixture_tool: Path,
                               original: bytes, folder: Path, revision: str,
                               viewport: tuple[int,int]) -> None:
    """Real native editor and exact healthy-VFS cold readback on separate media."""
    first,second,copy=LONGER_NOTE_FIRST,LONGER_NOTE_SECOND,LONGER_NOTE_COPY
    assert len(first) == len(second) == len(copy) == 40
    read_marker = "desktop broker longer document read attempted"
    with tempfile.TemporaryDirectory(prefix="longer-document-") as temporary:
        disk = Path(temporary) / "longer-document.raw"
        disk.write_bytes(original)
        checked_run([str(fixture_tool), "--verify-long-note", str(disk), "absent"])
        for index, expected in enumerate((first, second, second)):
            boot_name = f"longer-document-cold-{index+1}"
            before = disk.read_bytes()
            proc, sock, session = spawn(qemu, iso, ovmf, disk, folder, boot_name)
            def shot(label):
                frame=settled_frame(session, folder / f"{boot_name}-{label}.ppm")
                if frame[:2]!=viewport:
                    raise AssertionError(f"Longer-document capture has wrong viewport: {frame[:2]}")
                return frame
            def click_text_cell(label,row,column,accepted=True):
                before=shot(label+"-before")
                center=(before[0]//2,before[1]//2)
                x,y,_=text_field_bounds(before,"terminal")
                point=(x+column*12+5,y+({1:-38,2:-19,3:0}[row])+7)
                move_pointer(session,center,point)
                start=len(session.output)
                pointer_button(session,point,1)
                if accepted:
                    session.until("desktop Notes longer local pointer acknowledged",20,since=start)
                    session.until("desktop Notes menu pointer acknowledged",20,since=start)
                pointer_button(session,point,0)
                move_pointer(session,point,center)
                result=shot(label+"-after")
                if not accepted and b"desktop Notes longer local pointer acknowledged" in session.output[start:]:
                    raise AssertionError("Read-only preview accepted a text-cell edit")
                if NAMED_COMMIT.encode() in session.output[start:]:
                    raise AssertionError("Pointer-only cursor placement committed storage")
                return result
            def menu():
                acknowledged_key(session,"n")
                verify_text_pixels(shot("menu"),"terminal","HOME CANVAS NOTES",(0,-58))
            def new_mode(label):
                acknowledged_key(session,"n")
                type_named_command(session,"longdoc")
                verify_text_pixels(shot(label+"-name"),"terminal","ENTER SHORT DOWN LONG")
                acknowledged_key(session,"down")
                verify_document_text_pixels(shot(label+"-editor"),"EDIT longdoc C01",(0,-58))
            def open_mode(label, name, body):
                acknowledged_key(session,"o")
                type_named_command(session,name)
                start=len(session.output)
                acknowledged_key(session,"down")
                confirm=shot(label+"-open-confirm")
                verify_text_pixels(confirm,"terminal","OPEN LONG NOTE",(0,-58))
                verify_document_text_pixels(confirm,name,(0,-38))
                if read_marker.encode() in session.output[start:]:
                    raise AssertionError("Longer document mode read before explicit Enter")
                start=acknowledged_key(session,"ret")
                session.until(read_marker,20,since=start)
                opened=shot(label+"-opened")
                verify_document_text_pixels(opened,"EDIT "+name+" C01",(0,-58))
                verify_document_text_pixels(opened,">"+body[:20].decode(),(0,-38))
                verify_document_text_pixels(opened," "+body[21:].decode(),(0,-19))
            def save():
                start=len(session.output)
                if index==1:
                    local=click_text_cell("pointer-save-preview",3,4)
                    verify_document_text_pixels(local,"SAVE longdoc",(0,-58))
                    inert=click_text_cell("pointer-write-inert",3,4,accepted=False)
                    verify_document_text_pixels(inert,"SAVE longdoc",(0,-58))
                    cancelled=click_text_cell("pointer-save-cancel",3,10)
                    verify_document_text_pixels(cancelled,"EDIT longdoc C20",(0,-58))
                acknowledged_key(session,"ret")
                preview=shot("save-preview")
                verify_document_text_pixels(preview,"SAVE longdoc",(0,-58))
                verify_text_pixels(preview,"terminal","ENT WRITE TAB L01/01R")
                if NAMED_COMMIT.encode() in session.output[start:]:
                    raise AssertionError("Longer-note preview committed content")
                if index==1:
                    frozen=click_text_cell("preview-text-cell-inert",1,3,accepted=False)
                    verify_document_text_pixels(frozen,"SAVE longdoc",(0,-58))
                    verify_text_pixels(frozen,"terminal","ENT WRITE TAB L01/01R")
                    for label,cell in (("review-page-next",20),("review-page-prev",14)):
                        boundary=click_text_cell(label,3,cell)
                        verify_text_pixels(boundary,"terminal","ENT WRITE TAB L01/01R")
                acknowledged_key(session,"tab")
                verify_document_text_pixels(shot("save-cancel"),"EDIT longdoc C20",(0,-58))
                if NAMED_COMMIT.encode() in session.output[start:]:
                    raise AssertionError("Cancel wrote a longer note")
                acknowledged_key(session,"ret")
                verify_document_text_pixels(shot("save-review-again"),"SAVE longdoc",(0,-58))
                start=acknowledged_key(session,"ret")
                session.until(NAMED_COMMIT,20,since=start)
                verify_document_text_pixels(shot("saved"),"SAVED longdoc",(0,-58))
            try:
                session.until(READY,45)
                acknowledged_key(session,"2","R031.1 user switched to Terminal app")
                menu()
                if index==0:
                    new_mode("creation")
                    start=len(session.output)
                    type_longer_document_text(session,first[:20].decode())
                    acknowledged_key(session,"down")
                    type_longer_document_text(session,first[21:].decode())
                    draft=shot("multiline-draft")
                    verify_document_text_pixels(draft," "+first[:20].decode(),(0,-38))
                    verify_document_text_pixels(draft,">"+first[21:].decode(),(0,-19))
                    if any(marker in session.output[start:] for marker in
                           (NAMED_COMMIT.encode(),read_marker.encode())):
                        raise AssertionError("Longer draft editing issued a storage request")
                    save()
                    acknowledged_key(session,"tab")  # receipt -> Notes menu
                    open_mode("copy-source","longdoc",first)
                    # Change the unsaved original locally; copy must contain
                    # that draft, not the previously saved original bytes.
                    acknowledged_key(session,"up")
                    acknowledged_key(session,"r")
                    acknowledged_key(session,"tab")
                    acknowledged_key(session,"backspace")
                    acknowledged_key(session,"z")
                    verify_document_text_pixels(shot("copy-unsaved-draft"),">"+copy[:20].decode(),(0,-38))
                    acknowledged_key(session,"up")
                    acknowledged_key(session,"c")
                    verify_text_pixels(shot("copy-name"),"terminal","COPY LONG NOTE",(0,-58))
                    type_named_command(session,"longcopy")
                    copy_begin=acknowledged_key(session,"ret")
                    verify_document_text_pixels(shot("copy-preview"),"COPY longcopy",(0,-58))
                    if NAMED_COMMIT.encode() in session.output[copy_begin:]:
                        raise AssertionError("Copy preview wrote before explicit Enter")
                    copy_begin=acknowledged_key(session,"ret")
                    session.until(NAMED_COMMIT,20,since=copy_begin)
                    verify_document_text_pixels(shot("copy-saved"),"COPIED longcopy",(0,-58))
                    acknowledged_key(session,"tab")
                    original_draft=shot("copy-returned-original")
                    verify_document_text_pixels(original_draft,"EDIT longdoc C02",(0,-58))
                    verify_document_text_pixels(original_draft,">"+copy[:20].decode(),(0,-38))
                    # Discarding the original unsaved change must leave its
                    # persisted body and the separate copy unchanged.
                    acknowledged_key(session,"tab")
                    acknowledged_key(session,"d")
                    # A second Create with the same name must refuse to
                    # overwrite, retain the unsaved draft and require discard.
                    new_mode("duplicate")
                    type_named_command(session,"no overwrite")
                    acknowledged_key(session,"ret")
                    duplicate_start=acknowledged_key(session,"ret")
                    verify_text_pixels(shot("duplicate-refused"),"terminal","NOT SAVED DRAFT KEPT")
                    if NAMED_COMMIT.encode() in session.output[duplicate_start:]:
                        raise AssertionError("Duplicate longer-note create overwrote existing data")
                    acknowledged_key(session,"tab")
                    verify_text_pixels(shot("duplicate-discard-review"),"terminal","D DISCARD TAB KEEP")
                    acknowledged_key(session,"d")
                else:
                    open_mode("original","longdoc",first if index==1 else second)
                    start=len(session.output)
                    acknowledged_key(session,"ret")
                    verify_text_pixels(shot("unchanged-inert"),"terminal","NO CHANGES TO SAVE")
                    if NAMED_COMMIT.encode() in session.output[start:]:
                        raise AssertionError("Unchanged longer document committed content")
                    if index==1:
                        local_nav=len(session.output)
                        acknowledged_key(session,"up")
                        acknowledged_key(session,"g")
                        verify_text_pixels(shot("goto-start"),"terminal","GO BYTE 000/040",(0,-58))
                        for k in "21":acknowledged_key(session,k)
                        verify_text_pixels(shot("goto-next-row-preview"),"terminal","ROW 002 COL 01",(0,-19))
                        acknowledged_key(session,"up")
                        verify_text_pixels(shot("goto-prev-row-preview"),"terminal","ROW 001 COL 01",(0,-19))
                        verify_text_pixels(shot("goto-preview-caret-inert"),"terminal","GO BYTE 000/040",(0,-58))
                        acknowledged_key(session,"down")
                        verify_text_pixels(shot("goto-next-again-preview"),"terminal","ROW 002 COL 01",(0,-19))
                        acknowledged_key(session,"tab")
                        verify_text_pixels(shot("goto-cancelled"),"terminal","TOOLS R01 C01 C COPY",(0,-58))
                        acknowledged_key(session,"g");acknowledged_key(session,"e")
                        verify_text_pixels(shot("goto-end-preview"),"terminal","ROW 002 COL 20",(0,-19))
                        acknowledged_key(session,"ret")
                        verify_text_pixels(shot("goto-end"),"terminal","TOOLS R02 C20 C COPY",(0,-58))
                        acknowledged_key(session,"tab")
                        if any(marker.encode() in session.output[local_nav:] for marker in (NAMED_COMMIT,read_marker)):
                            raise AssertionError("Go To issued storage traffic")
                        first_caret=click_text_cell("first-row-caret",1,6)
                        verify_document_text_pixels(first_caret,"EDIT longdoc C06",(0,-58))
                        acknowledged_key(session,"up")
                        verify_text_pixels(shot("first-row-cursor-tools"),"terminal","TOOLS R01 C06 C COPY",(0,-58))
                        acknowledged_key(session,"tab")
                        moved=click_text_cell("second-row-end-caret",2,20)
                        verify_document_text_pixels(moved,"EDIT longdoc C20",(0,-58))
                        verify_document_text_pixels(moved,">"+first[21:].decode(),(0,-19))
                        acknowledged_key(session,"up")
                        verify_text_pixels(shot("cursor-tools"),"terminal","TOOLS R02 C20 C COPY",(0,-58))
                        acknowledged_key(session,"tab")
                        acknowledged_key(session,"backspace")
                        acknowledged_key(session,"x")
                        verify_document_text_pixels(shot("updated-draft"),">"+second[21:].decode(),(0,-19))
                        save()
                    acknowledged_key(session,"tab")
                    if index==2:
                        open_mode("copy","longcopy",copy)
                        acknowledged_key(session,"tab")
                verify_text_pixels(shot("returned-menu"),"terminal","HOME CANVAS NOTES",(0,-58))
                acknowledged_key(session,"tab")
                verify_text_pixels(shot("closed"),"terminal","TERMINAL READY N NOTES")
                if index==2:
                    # Inspect the exact three trailing spaces of the independently
                    # persisted copy. Files never writes this read-only cold boot.
                    action="desktop Files browser action acknowledged"
                    acknowledged_key(session,"1","R031.1 user switched to Files app")
                    acknowledged_key(session,"v","desktop Files browser opened")
                    for k in ("f",*"longcopy","tab"):
                        if k=="o":session.drain_serial(0.1)
                        acknowledged_key(session,k,action)
                    verify_text_pixels(shot("byte-run-file"),"files-browser-2","> FILE LONGCOPY")
                    acknowledged_key(session,"o",action)
                    verify_text_pixels(shot("byte-run-reader"),"files-browser-1","LONGCOPY")
                    start_run=len(session.output)
                    for k in ("s","f","w","tab","i","o","e","m"):
                        acknowledged_key(session,k,action)
                    single=shot("byte-run-single")
                    verify_text_pixels(single,"files-browser-1","BYTE 20 AT 39")
                    verify_text_pixels(single,"files-browser-4","NEW 39 TO 39")
                    acknowledged_key(session,"r",action)
                    run=shot("byte-run-preview")
                    for row,value in enumerate(("MARK BYTE RUN","BYTE 20 AT 39","OLD START NONE","OLD END NONE",
                                                "NEW 37 TO 39","3B UP/DN NO WRITE","MARK   B BYTE   BACK")):
                        verify_text_pixels(run,f"files-browser-{row}",value)
                    acknowledged_key(session,"tab",action)
                    cancelled=shot("byte-run-cancel")
                    verify_text_pixels(cancelled,"files-browser-0","BYTE OCCURRENCES")
                    verify_text_pixels(cancelled,"files-browser-3","OFFSET 39")
                    for k in ("m","r","up"):acknowledged_key(session,k,action)
                    prior=shot("byte-run-prior")
                    verify_text_pixels(prior,"files-browser-1","BYTE 20 AT 32")
                    verify_text_pixels(prior,"files-browser-4","NEW 32 TO 32")
                    acknowledged_key(session,"up",action)
                    acknowledged_key(session,"up",action)
                    edge=shot("byte-run-first-clamped")
                    verify_text_pixels(edge,"files-browser-1","BYTE 20 AT 27")
                    verify_text_pixels(edge,"files-browser-4","NEW 27 TO 27")
                    for _ in range(3):acknowledged_key(session,"down",action)
                    restored=shot("byte-run-last-clamped")
                    verify_text_pixels(restored,"files-browser-1","BYTE 20 AT 37")
                    verify_text_pixels(restored,"files-browser-2","OLD START NONE")
                    verify_text_pixels(restored,"files-browser-4","NEW 37 TO 39")
                    acknowledged_key(session,"ret",action)
                    selected=shot("byte-run-marked")
                    verify_text_pixels(selected,"files-browser-0","READER BYTE RANGE")
                    verify_text_pixels(selected,"files-browser-1","START 37 END 39")
                    verify_text_pixels(selected,"files-browser-2","BYTES 3 PRINTABLE 3")
                    verify_text_pixels(selected,"files-browser-4","BYTE RANGE SELECTED")
                    if any(marker.encode() in session.output[start_run:] for marker in (NAMED_COMMIT,LARGER_COMMIT)):
                        raise AssertionError("Files byte-run preview or mark committed storage")
                    acknowledged_key(session,"tab",action)
                    acknowledged_key(session,"tab",action)
                    acknowledged_key(session,"v","desktop Files browser closed")
                commits=session.output.count(NAMED_COMMIT.encode())
                if commits != (2 if index==0 else 1 if index==1 else 0):
                    raise AssertionError(f"Unexpected longer-document commit count: {commits}")
                shutdown_at=end_session_with_confirmation(session)
                session.until(STOPPED,20,since=shutdown_at)
                session.drain_serial(0.1)
                verify_runtime(bytes(session.output),shutdown_at)
            except Exception as error:
                capture_boot_failure(session,folder,boot_name,error)
                raise
            finally:
                close(proc,sock,session,folder/f"{boot_name}.serial.log")
            actual=disk.read_bytes()
            verify_guard(original,actual)
            if index==2 and actual!=before:
                raise AssertionError("Read-only cold verification changed media")
            # Exact raw bytes, including LF, case and trailing spaces, are
            # verified through the real healthy GPT/COW VFS host mount.
            checked_run([str(fixture_tool),"--verify-long-note",str(disk),expected.hex(),copy.hex()])
            (folder/f"{boot_name}-exact-readback.json").write_text(json.dumps({
                "revision":revision,"viewport":list(viewport),
                "boot":index+1,"bytes":len(expected),"body_sha256":hashlib.sha256(expected).hexdigest(),
                "copy_sha256":hashlib.sha256(copy).hexdigest(),
                "fixture_sha256":hashlib.sha256(actual).hexdigest(),
                "exact_selected_volume_readback":True,"read_only_boot":index==2,
            },sort_keys=True)+"\n")
        files=sorted(p for p in folder.iterdir() if p.is_file() and p.name.startswith("longer-document-cold-"))
        if not all(any(p.name==f"longer-document-cold-{i}-exact-readback.json" for p in files) for i in (1,2,3)):
            raise AssertionError("Missing exact cold mount receipt")
        manifest={"revision":revision,"viewport":list(viewport),"boots":3,
            "iso_sha256":hashlib.sha256(iso.read_bytes()).hexdigest(),
            "artifacts":[{"name":p.name,"sha256":hashlib.sha256(p.read_bytes()).hexdigest()}
                         for p in files]}
        (folder/"longer-document-manifest.json").write_text(json.dumps(manifest,sort_keys=True,indent=2)+"\n")
        print("Longer Notes: explicit create/replace/copy, duplicate rejection, exact 40-byte cold readback and unchanged read-only media PASS",flush=True)


LARGER_NOTE_BODY = LONGER_NOTE_FIRST[:21] + b"abcdefghijklmnopqrst" * 11 + b"fifteenletters "
LARGER_COMMIT = "desktop broker committed complete fragmented named mutation and refreshed Files"
LARGER_READ = "desktop broker complete bounded descriptor snapshot"


def larger_document_cold_boots(qemu: str, iso: Path, ovmf: Path, fixture_tool: Path,
                              original: bytes, folder: Path, revision: str,
                              viewport: tuple[int,int]) -> None:
    """Physical 256-byte Notes create, explicit save, and read-only cold reopen."""
    body=LARGER_NOTE_BODY
    assert len(body)==256 and body[-1:]==b" "
    with tempfile.TemporaryDirectory(prefix="larger-document-") as temporary:
        disk=Path(temporary)/"larger-document.raw"
        disk.write_bytes(original)
        checked_run([str(fixture_tool),"--verify-long-note",str(disk),"absent"])
        for index in range(2):
            name=f"larger-document-cold-{index+1}"
            before=disk.read_bytes()
            proc,sock,session=spawn(qemu,iso,ovmf,disk,folder,name)
            def shot(label):
                frame=settled_frame(session,folder/f"{name}-{label}.ppm")
                if frame[:2]!=viewport:raise AssertionError("Larger document viewport mismatch")
                return frame
            def no_commit(since):
                if any(marker.encode() in session.output[since:] for marker in (NAMED_COMMIT,LARGER_COMMIT)):
                    raise AssertionError("Larger Notes issued a mutation without explicitly submitted save")
            try:
                session.until(READY,45)
                acknowledged_key(session,"2","R031.1 user switched to Terminal app")
                acknowledged_key(session,"n")
                verify_text_pixels(shot("menu"),"terminal","HOME CANVAS NOTES",(0,-58))
                acknowledged_key(session,"n" if index==0 else "o")
                type_named_command(session,"longdoc")
                choice=shot("mode")
                verify_text_pixels(choice,"terminal","UP 256 BYTE EDITOR",(0,-19))
                start=len(session.output)
                acknowledged_key(session,"up")
                if index==0:
                    verify_document_text_pixels(shot("editor"),"EDIT longdoc C01",(0,-58))
                    type_longer_document_text(session,body[:20].decode())
                    acknowledged_key(session,"down")
                    type_longer_document_text(session,body[21:].decode())
                    draft=shot("full-draft")
                    verify_document_text_pixels(draft,"EDIT longdoc C16",(0,-58))
                    verify_document_text_pixels(draft,">"+body[-15:].decode(),(0,-38))
                    acknowledged_key(session,"x")
                    verify_text_pixels(shot("limit"),"terminal","256 BYTE LIMIT")
                    no_commit(start)
                    if LARGER_READ.encode() in session.output[start:]:
                        raise AssertionError("Creating a larger draft requested a read")
                    # Select a backwards range of the last five bytes, cut
                    # only in RAM, then paste at the same exact cursor.
                    acknowledged_key(session,"up")
                    acknowledged_key(session,"s")
                    acknowledged_key(session,"a")
                    all_selected=shot("select-all-keyboard")
                    verify_text_pixels(all_selected,"terminal","SEL 000-256 C COPY ALL",(0,-58))
                    verify_document_selection(all_selected,">"+body[-15:].decode(),(0,-38),(1<<16)-2)
                    no_commit(start)
                    acknowledged_key(session,"tab")
                    acknowledged_key(session,"s")
                    for _ in range(5):acknowledged_key(session,"l")
                    selected=shot("selected-tail")
                    verify_text_pixels(selected,"terminal","SEL 251-256 C COPY ALL",(0,-58))
                    verify_document_selection(selected,">"+body[-15:].decode(),(0,-38),31<<11)
                    acknowledged_key(session,"x")
                    verify_text_pixels(shot("cut-local"),"terminal","RANGE CUT LOCAL")
                    no_commit(start)
                    acknowledged_key(session,"p")
                    verify_text_pixels(shot("pasted-local"),"terminal","PASTED LOCAL TEXT")
                    # Replace a ten-byte range with the exact five-byte
                    # clipboard; undo restores the original full body.
                    acknowledged_key(session,"s")
                    for _ in range(10):acknowledged_key(session,"l")
                    selection=shot("selected-paste-range")
                    verify_text_pixels(selection,"terminal","SEL 246-256 C COPY ALL",(0,-58))
                    verify_document_selection(selection,">"+body[-15:].decode(),(0,-38),((1<<16)-2)^((1<<6)-2))
                    acknowledged_key(session,"p")
                    verify_text_pixels(shot("selected-paste-local"),"terminal","RANGE PASTED LOCAL")
                    no_commit(start)
                    acknowledged_key(session,"u")
                    acknowledged_key(session,"s")
                    acknowledged_key(session,"a")
                    acknowledged_key(session,"tab")
                    acknowledged_key(session,"tab")
                    restored=shot("clipboard-restored")
                    verify_document_text_pixels(restored,"EDIT longdoc C16",(0,-58))
                    verify_document_selection(restored,">"+body[-15:].decode(),(0,-38),0)
                    no_commit(start)
                    acknowledged_key(session,"ret")
                    preview=shot("preview")
                    verify_document_text_pixels(preview,"SAVE longdoc",(0,-58))
                    verify_text_pixels(preview,"terminal","ENT SAVE TAB L007/007R")
                    no_commit(start)
                    acknowledged_key(session,"tab")
                    verify_document_text_pixels(shot("cancelled"),"EDIT longdoc C16",(0,-58))
                    no_commit(start)
                    acknowledged_key(session,"ret")
                    start=acknowledged_key(session,"ret")
                    session.until(LARGER_COMMIT,30,since=start)
                    saved=shot("saved")
                    verify_document_text_pixels(saved,"SAVED longdoc",(0,-58))
                    verify_document_text_pixels(saved," "+body[:20].decode(),(0,-38))
                else:
                    confirm=shot("confirm")
                    verify_text_pixels(confirm,"terminal","OPEN 256 BYTE NOTE",(0,-58))
                    verify_document_text_pixels(confirm,"longdoc",(0,-38))
                    if LARGER_READ.encode() in session.output[start:]:
                        raise AssertionError("Larger document read before explicit Enter")
                    start=acknowledged_key(session,"ret")
                    session.until(LARGER_READ,30,since=start)
                    opened=shot("opened")
                    verify_document_text_pixels(opened,"EDIT longdoc C01",(0,-58))
                    verify_document_text_pixels(opened,">"+body[:20].decode(),(0,-38))
                    # Walk the actual cursor vertically through every wrapped
                    # page without typing or dispatching another storage read.
                    acknowledged_key(session,"up")
                    for _ in range(12):acknowledged_key(session,"down")
                    verify_text_pixels(shot("last-row-tools"),"terminal","TOOLS R013 C01 C COPY",(0,-58))
                    goto_start=len(session.output)
                    acknowledged_key(session,"g");acknowledged_key(session,"e")
                    verify_text_pixels(shot("goto-end-preview"),"terminal","ROW 013 COL 16 B/W",(0,-19))
                    acknowledged_key(session,"ret")
                    verify_text_pixels(shot("goto-end"),"terminal","TOOLS R013 C16 C COPY",(0,-58))
                    acknowledged_key(session,"g")
                    verify_text_pixels(shot("goto-word-controls"),"terminal","TYPE BYTE B/W WORD",(0,-19))
                    acknowledged_key(session,"b")
                    back_word=shot("goto-previous-word-preview")
                    # The wrapped tail is one word: the literal LF at byte 20,
                    # not a soft row boundary, separates it from the first token.
                    verify_text_pixels(back_word,"terminal","BYTE 021 H HOME E END",(0,-38))
                    verify_text_pixels(back_word,"terminal","ROW 002 COL 01 B/W",(0,-19))
                    verify_text_pixels(back_word,"terminal","GO BYTE 256/256",(0,-58))
                    center=(viewport[0]//2,viewport[1]//2)
                    px,py,_=text_field_bounds(back_word,"terminal")
                    target=(px+17*12+5,py-19+7)
                    move_pointer(session,center,target)
                    pointer_button(session,target,1);pointer_button(session,target,0)
                    move_pointer(session,target,center)
                    next_word=shot("goto-next-word-preview")
                    verify_text_pixels(next_word,"terminal","BYTE 256 H HOME E END",(0,-38))
                    verify_text_pixels(next_word,"terminal","GO BYTE 256/256",(0,-58))
                    acknowledged_key(session,"tab")
                    verify_text_pixels(shot("goto-word-cancel"),"terminal","TOOLS R013 C16 C COPY",(0,-58))
                    acknowledged_key(session,"g")
                    for k in "221":acknowledged_key(session,k)
                    verify_text_pixels(shot("goto-previous-row-preview"),"terminal","ROW 012 COL 01 B/W",(0,-19))
                    acknowledged_key(session,"down")
                    verify_text_pixels(shot("goto-last-row-preview"),"terminal","ROW 013 COL 01 B/W",(0,-19))
                    verify_text_pixels(shot("goto-caret-held"),"terminal","GO BYTE 256/256",(0,-58))
                    acknowledged_key(session,"ret")
                    verify_text_pixels(shot("goto-last-row"),"terminal","TOOLS R013 C01 C COPY",(0,-58))
                    no_commit(goto_start)
                    if LARGER_READ.encode() in session.output[goto_start:]:
                        raise AssertionError("Go To unexpectedly read a file")
                    acknowledged_key(session,"tab")
                    last=shot("last-row")
                    verify_document_text_pixels(last,">"+body[-15:].decode(),(0,-38))
                    no_commit(start)
                    # Local Find previews an exact match and highlights only
                    # its selected bytes; it neither reads nor writes storage.
                    local_start=len(session.output)
                    acknowledged_key(session,"up")
                    acknowledged_key(session,"f")
                    # The first 20 bytes of the persisted document are a real
                    # uniquely matching query. An extra printable byte must
                    # never silently select that otherwise valid prefix.
                    type_longer_document_text(session,body[:20].decode())
                    full=shot("find-full-query")
                    verify_document_text_pixels(full,body[:20].decode(),(0,-38))
                    verify_text_pixels(full,"terminal","MATCHES 001",(0,-19))
                    acknowledged_key(session,"x")
                    rejected=shot("find-overflow")
                    verify_text_pixels(rejected,"terminal","FIND IN DRAFT",(0,-58))
                    verify_text_pixels(rejected,"terminal","MAX 20 USE BACKSPACE",(0,-19))
                    verify_text_pixels(rejected,"terminal","NO REVIEW  TAB BACK")
                    acknowledged_key(session,"ret")
                    verify_text_pixels(shot("find-overflow-enter"),"terminal","MAX 20 USE BACKSPACE",(0,-19))
                    center=(viewport[0]//2,viewport[1]//2)
                    px,py,_=text_field_bounds(rejected,"terminal")
                    target=(px+12,py+7)
                    move_pointer(session,center,target)
                    pointer_button(session,target,1);pointer_button(session,target,0)
                    move_pointer(session,target,center)
                    verify_text_pixels(shot("find-overflow-pointer"),"terminal","MAX 20 USE BACKSPACE",(0,-19))
                    acknowledged_key(session,"backspace")
                    recovered=shot("find-overflow-recovered")
                    verify_document_text_pixels(recovered,body[:20].decode(),(0,-38))
                    verify_text_pixels(recovered,"terminal","MATCHES 001",(0,-19))
                    acknowledged_key(session,"tab")
                    verify_text_pixels(shot("find-overflow-cancelled"),"terminal","TOOLS R013 C01 C COPY",(0,-58))
                    acknowledged_key(session,"f")
                    type_longer_document_text(session,"fifteenletters")
                    acknowledged_key(session,"ret")
                    review=shot("find-review")
                    verify_text_pixels(review,"terminal","FIND 001/001",(0,-58))
                    verify_document_text_pixels(review,"fifteenletters",(0,-38))
                    verify_text_pixels(review,"terminal","AT 241 C OFF W OFF",(0,-19))
                    acknowledged_key(session,"ret")
                    located=shot("find-selected")
                    verify_text_pixels(located,"terminal","SEL 241-255 C COPY ALL",(0,-58))
                    verify_document_selection(located,">"+body[-15:].decode(),(0,-38),(1<<15)-2)
                    # The title's visible ALL control selects the exact whole
                    # document locally. No read or write is admitted.
                    px,py,_=text_field_bounds(located,"terminal")
                    target=(px+20*12+5,py-58+7)
                    move_pointer(session,center,target)
                    title_start=len(session.output)
                    pointer_button(session,target,1)
                    session.until("desktop Notes menu pointer acknowledged",20,since=title_start)
                    pointer_button(session,target,0)
                    move_pointer(session,target,center)
                    all_selected=shot("select-all-pointer")
                    verify_text_pixels(all_selected,"terminal","SEL 000-256 C COPY ALL",(0,-58))
                    verify_document_selection(all_selected,">"+body[-15:].decode(),(0,-38),(1<<16)-2)
                    acknowledged_key(session,"tab")
                    acknowledged_key(session,"tab")
                    verify_document_selection(shot("find-cancelled"),">"+body[-15:].decode(),(0,-38),0)
                    if LARGER_READ.encode() in session.output[local_start:]:
                        raise AssertionError("Find unexpectedly read a file")
                    no_commit(local_start)
                    acknowledged_key(session,"ret")
                    verify_text_pixels(shot("unchanged"),"terminal","NO CHANGES TO SAVE")
                    no_commit(start)
                acknowledged_key(session,"tab")
                verify_text_pixels(shot("returned-menu"),"terminal","HOME CANVAS NOTES",(0,-58))
                acknowledged_key(session,"tab")
                verify_text_pixels(shot("closed"),"terminal","TERMINAL READY N NOTES")
                commits=session.output.count(LARGER_COMMIT.encode())
                if commits!=(1 if index==0 else 0) or session.output.count(NAMED_COMMIT.encode())!=0:
                    raise AssertionError("Unexpected larger document mutation count")
                shutdown_at=end_session_with_confirmation(session)
                session.until(STOPPED,20,since=shutdown_at)
                session.drain_serial(0.1);verify_runtime(bytes(session.output),shutdown_at)
            except Exception as error:
                capture_boot_failure(session,folder,name,error);raise
            finally:
                close(proc,sock,session,folder/f"{name}.serial.log")
            actual=disk.read_bytes()
            verify_guard(original,actual)
            if index==1 and actual!=before:raise AssertionError("Larger read-only cold boot changed media")
            checked_run([str(fixture_tool),"--verify-long-note",str(disk),body.hex()])
            (folder/f"{name}-exact-readback.json").write_text(json.dumps({
                 "revision":revision,"viewport":list(viewport),"boot":index+1,"bytes":len(body),
                 "body_sha256":hashlib.sha256(body).hexdigest(),"fixture_sha256":hashlib.sha256(actual).hexdigest(),
                 "exact_selected_volume_readback":True,"read_only_boot":index==1,
            },sort_keys=True)+"\n")
        files=sorted(p for p in folder.iterdir() if p.is_file() and p.name.startswith("larger-document-cold-"))
        manifest={"revision":revision,"viewport":list(viewport),"boots":2,
            "iso_sha256":hashlib.sha256(iso.read_bytes()).hexdigest(),
            "artifacts":[{"name":p.name,"sha256":hashlib.sha256(p.read_bytes()).hexdigest()} for p in files]}
        (folder/"larger-document-manifest.json").write_text(json.dumps(manifest,sort_keys=True,indent=2)+"\n")
        print("Larger Notes: explicit 256-byte create, exact cold readback and unchanged read-only media PASS",flush=True)


def write_failure_config(folder: Path) -> Path:
    path = folder / "reject-storage-writes.ini"
    path.write_text('[inject-error]\nevent = "write_aio"\nerrno = "5"\n'
                    'once = "off"\nimmediately = "on"\n')
    return path


def rejected_partitions(qemu: str, iso: Path, ovmf: Path, fixture_tool: Path,
                        folder: Path) -> None:
    fault = write_failure_config(folder)
    for kind in ("overlap", "duplicate-id", "protective-overflow",
                 "nil-disk-guid", "backup-disk-guid", "backup-table-mismatch"):
        disk = folder / f"partition-{kind}.raw"
        checked_run([str(fixture_tool), "--partition-fault", kind, "--output", str(disk)])
        # The protected backend prevents firmware from normalizing malformed
        # metadata before the kernel can inspect it. A valid-device positive
        # control uses the same backend in failed_write_boot below.
        denied_boot(qemu, iso, ovmf, disk, folder, f"partition-{kind}", write_fault=fault)


def verify_failed_write(output: bytes, since: int) -> None:
    if not 0 <= since < len(output):
        raise AssertionError("invalid failed-write evidence boundary")
    tail = output[since:]
    if b"desktop shutdown refused: selected volume sync failed" not in tail:
        raise AssertionError("uncertain storage did not refuse shutdown sync")
    if any(marker in tail for marker in (NAMED_COMMIT.encode(), COMMITTED.encode(),
                                         SHUTDOWN.encode(), STOPPED.encode())):
        raise AssertionError("failed storage mutation was advertised as durable")


def failed_write_boot(qemu: str, iso: Path, ovmf: Path, disk: Path, folder: Path) -> None:
    before = disk.read_bytes()
    fault = write_failure_config(folder)
    process, sock, session = spawn(qemu, iso, ovmf, disk, folder, "failed-ata-write",
                                   write_fault=fault)
    try:
        # This positive control proves the backend permits IDENTIFY, GPT/COW
        # reads and a genuine ring3 desktop; rejection is not a missing drive.
        session.until(READY, 45)
        acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
        acknowledged_key(session, "ret")
        since = len(session.output)
        type_named_command(session, "put readme=blocked")
        acknowledged_key(session, "ret")
        verify_text_pixels(session.shot(folder / "failed-ata-write-error.ppm"), "terminal", "IO ERROR")
        # Reads would succeed on the underlying device. Refusing this read
        # shows the uncertain selected mount was retired rather than retried.
        type_named_command(session, "cat readme")
        acknowledged_key(session, "ret")
        verify_text_pixels(session.shot(folder / "failed-ata-read-retired.ppm"), "terminal", "IO ERROR")
        acknowledged_key(session, "tab")
        acknowledged_key(session, "q", "desktop shutdown refused: selected volume sync failed")
        session.drain_serial(0.1)
        verify_failed_write(bytes(session.output), since)
    finally:
        close(process, sock, session, folder / "failed-ata-write.serial.log")
    if disk.read_bytes() != before:
        raise AssertionError("failed ATA write or shutdown changed selected media")
    print("Normal desktop actual ATA write failure: IO pixels, retired mount, refused sync and unchanged media PASS")



def rewrite_initramfs(raw: bytes, target: bytes, payload: bytes | None) -> bytes:
    """Fault fixture only: preserve every unrelated entry and header invariant."""
    if len(raw) < 16 or raw[:8] != b"INDRAM01":
        raise AssertionError("invalid source initramfs")
    count, total = struct.unpack_from("<II", raw, 8)
    if not 1 <= count <= 8 or total != len(raw):
        raise AssertionError("invalid source archive bounds")
    offset, found = 16, False
    entries = []
    seen = set()
    for _ in range(count):
        if offset + 8 > len(raw):
            raise AssertionError("truncated source archive entry")
        size, reserved, length = struct.unpack_from("<HHI", raw, offset)
        offset += 8
        if reserved or not 1 <= size <= 63 or offset + size + length > len(raw):
            raise AssertionError("invalid source archive entry")
        name = raw[offset:offset + size]
        data = raw[offset + size:offset + size + length]
        offset += size + length
        if name in seen:
            raise AssertionError("duplicate source archive entry")
        seen.add(name)
        if name == target:
            found = True
            if payload is None:
                continue
            data = payload
        entries.append((name, data))
    if not found or offset != len(raw) or not entries:
        raise AssertionError("missing fault target or trailing source bytes")
    body = b"".join(struct.pack("<HHI", len(name), 0, len(data)) + name + data
                    for name, data in entries)
    return b"INDRAM01" + struct.pack("<II", len(entries), 16 + len(body)) + body



def retained_service(raw: bytes, target: bytes) -> bytes:
    """Read a single service only after validating the complete source archive."""
    rewrite_initramfs(raw, target, None)
    offset = 16
    for _ in range(struct.unpack_from("<I", raw, 8)[0]):
        size, _, length = struct.unpack_from("<HHI", raw, offset)
        offset += 8
        if raw[offset:offset + size] == target:
            return raw[offset + size:offset + size + length]
        offset += size + length
    raise AssertionError("missing retained service")


def faulting_service(raw: bytes, target: bytes) -> bytes:
    """Keep a valid ELF and replace its actual entry instructions with UD2."""
    return service_entry_code(raw, target, b"\x0f\x0b")


def service_entry_code(raw: bytes, target: bytes, code: bytes) -> bytes:
    """Patch only executable entry bytes of an otherwise unchanged native ELF.

    These are disposable adversarial service images, not kernel test hooks.
    Every archive bound and duplicate is checked before using an entry.
    """
    if len(raw) < 16 or raw[:8] != b"INDRAM01" or not 1 <= len(code) <= 32:
        raise AssertionError("invalid executable fault source")
    count, total = struct.unpack_from("<II", raw, 8)
    if not 1 <= count <= 8 or total != len(raw):
        raise AssertionError("invalid executable fault archive bounds")
    offset = 16
    entries = {}
    for _ in range(count):
        if offset + 8 > len(raw):
            raise AssertionError("truncated executable fault archive")
        size, _, length = struct.unpack_from("<HHI", raw, offset)
        reserved = struct.unpack_from("<H", raw, offset + 2)[0]
        offset += 8
        if reserved or not 1 <= size <= 63 or offset + size + length > len(raw):
            raise AssertionError("invalid executable fault entry bounds")
        name = raw[offset:offset + size]
        if name in entries:
            raise AssertionError("duplicate executable fault entry")
        entries[name] = raw[offset + size:offset + size + length]
        offset += size + length
    if offset != len(raw) or target not in entries:
        raise AssertionError("fault service is missing or source has trailing bytes")
    data = bytearray(entries[target])
    if data[:7] != b"\x7fELF\x02\x01\x01" or len(data) < 64:
        raise AssertionError("fault source is not a native ELF")
    entry, phoff = struct.unpack_from("<QQ", data, 24)
    stride, count = struct.unpack_from("<HH", data, 54)
    if stride != 56 or not 1 <= count <= 64 or phoff + count * stride > len(data):
        raise AssertionError("fault source program headers are malformed")
    for index in range(count):
        at = phoff + index * stride
        kind, flags, file_offset, virtual = struct.unpack_from("<IIQQ", data, at)
        size = struct.unpack_from("<Q", data, at + 32)[0]
        if kind == 1 and flags & 1 and virtual <= entry and entry + len(code) <= virtual + size:
            start = file_offset + entry - virtual
            if start + len(code) > len(data):
                raise AssertionError("fault entry exceeds the ELF file")
            data[start:start + len(code)] = code
            return bytes(data)
    raise AssertionError("fault source has no file-backed executable entry")


# Syscall2 exits with status0. UD2 catches an erroneous kernel return instead
# of allowing unpatched original entry code to advertise readiness.
PREMATURE_EXIT = b"\xb8\x02\x00\x00\x00\x31\xff\x31\xf6\xcd\x80\x0f\x0b"
# Syscall3 cooperatively yields forever. Reset RAX each turn because the
# successful yield return is0; the short branch loops all13 instructions bytes.
UNREADY_YIELD = b"\xb8\x03\x00\x00\x00\x31\xff\x31\xf6\xcd\x80\xeb\xf3"


class GuestDebugger:
    """Small bounded ASCII subset of QEMU's local GDB remote protocol.

    This is host fault injection, never a production kernel test hook. The
    caller verifies the actual current process and privilege level before
    changing a register. Replacement-negative cases explicitly mutate bounded
    future ELF input; the staging-privacy case changes one PID4-private pixel.
    No disk or page table is written and production code remains unchanged.
    """
    def __init__(self, path: Path):
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.sock.settimeout(15)
        try:
            self.sock.connect(str(path))
        except BaseException:
            self.sock.close()
            raise

    def close(self) -> None:
        self.sock.close()

    def byte(self) -> bytes:
        value = self.sock.recv(1)
        if not value:
            raise AssertionError("QEMU debugger disconnected")
        return value

    def send(self, value: str) -> None:
        raw = value.encode("ascii")
        self.sock.sendall(b"$" + raw + b"#" + f"{sum(raw) % 256:02x}".encode())

    def response(self) -> str:
        # Only acknowledgements can precede a response packet. Never accept a
        # checksum failure, unbounded packet or unsupported empty response.
        lead = self.byte()
        if lead == b"+":
            lead = self.byte()
        if lead != b"$":
            raise AssertionError("invalid QEMU debugger acknowledgement")
        payload = bytearray()
        while True:
            char = self.byte()
            if char == b"#":
                break
            payload.extend(char)
            if len(payload) > 16384:
                raise AssertionError("QEMU debugger response exceeded bound")
        checksum = self.byte() + self.byte()
        if checksum != f"{sum(payload) % 256:02x}".encode():
            raise AssertionError("invalid QEMU debugger checksum")
        self.sock.sendall(b"+")
        return payload.decode("ascii")

    def command(self, value: str) -> str:
        self.send(value)
        return self.response()

    def memory(self, address: int, count: int) -> bytes:
        if count <= 0 or count > 64:
            raise AssertionError("debugger read outside bounded inspection")
        result = self.command(f"m{address:x},{count:x}")
        if len(result) != count * 2:
            raise AssertionError("QEMU debugger memory read failed")
        try:
            return bytes.fromhex(result)
        except ValueError as error:
            raise AssertionError("malformed debugger memory") from error

    def register(self, number: int) -> int:
        result = self.command(f"p{number:x}")
        if len(result) not in (8, 16):
            raise AssertionError("unsupported x86-64 debugger register")
        try:
            return int.from_bytes(bytes.fromhex(result), "little")
        except ValueError as error:
            raise AssertionError("malformed debugger register") from error


def executable_bytes(elf: bytes, address: int, length: int) -> bytes:
    if len(elf) < 64 or elf[:7] != b"\x7fELF\x02\x01\x01" or length < 1:
        raise AssertionError("invalid executable inspection source")
    phoff = struct.unpack_from("<Q", elf, 32)[0]
    stride, count = struct.unpack_from("<HH", elf, 54)
    if stride != 56 or count > 64 or phoff + stride * count > len(elf):
        raise AssertionError("invalid executable program headers")
    for index in range(count):
        at = phoff + index * stride
        kind, flags, offset, virtual = struct.unpack_from("<IIQQ", elf, at)
        size = struct.unpack_from("<Q", elf, at + 32)[0]
        if (kind == 1 and flags & 1 and virtual <= address and
                address + length <= virtual + size):
            begin = offset + address - virtual
            if begin + length <= len(elf):
                return elf[begin:begin + length]
    raise AssertionError("debugger address is not file-backed executable code")


def unique_symbol(nm: str, elf: Path, parts: tuple[str, ...]) -> int:
    result = subprocess.run([nm, "-n", "-C", str(elf)], check=True,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=15)
    matches = [line.split()[0] for line in result.stdout.decode("ascii").splitlines()
               if all(part in line for part in parts)]
    if len(matches) != 1:
        raise AssertionError("fault target lacks one unambiguous ELF symbol")
    return int(matches[0], 16)


def compositor_source_words(symbols: str) -> tuple[int, int]:
    # LLVM may split the private Rust tuple into two scalar globals with
    # the same demangled name. Inspect actual symbol sizes, never choose
    # an arbitrary match or assume which scalar contains the pointer.
    matches = []
    for line in symbols.splitlines():
        if "user_runtime::COMPOSITOR_ELF" in line:
            fields = line.split()
            if len(fields) < 4:
                raise AssertionError("malformed compositor source symbol")
            matches.append((int(fields[0], 16), int(fields[1], 16)))
    if len(matches) == 1 and matches[0][1] == 16:
        return matches[0][0], matches[0][0] + 8
    if len(matches) == 2 and all(size == 8 for _, size in matches) and matches[0][0] != matches[1][0]:
        return tuple(address for address, _ in matches)
    raise AssertionError("ambiguous compositor source storage")


def compositor_source_extent(debugger: GuestDebugger, words: tuple[int, int], length: int) -> tuple[int, int]:
    values = [struct.unpack("<Q", debugger.memory(address, 8))[0] for address in words]
    pointers = [value for value in values if value != length]
    if values.count(length) != 1 or len(pointers) != 1 or not 0xffff800000000000 <= pointers[0] <= (1 << 64) - length:
        raise AssertionError("invalid compositor source extent")
    return pointers[0], length


def stack_guard_records(symbols: str) -> list[tuple[int, int, int]]:
    records = []
    for name, count in (("interrupts::DF_STACK", 1), ("interrupts::USER_STACKS", 4)):
        matches = [line.split(maxsplit=3) for line in symbols.splitlines() if name in line]
        if len(matches) != 1 or len(matches[0]) != 4:
            raise AssertionError("kernel lacks unique sized trap-stack symbols")
        base, size = (int(value, 16) for value in matches[0][:2])
        if (base < 0xffff800000000000 or base + size > 1 << 64 or
                size % count or base % 4096):
            raise AssertionError("invalid kernel stack object bounds")
        stride = size // count
        if stride < 8192 or stride > 1024 * 1024 or stride % 4096:
            raise AssertionError("invalid kernel guarded stack size")
        records += [(base + i * stride, base + i * stride + 4096,
                     base + (i + 1) * stride) for i in range(count)]
    ordered = sorted(records)
    if any(left[2] > right[0] for left, right in zip(ordered, ordered[1:])):
        raise AssertionError("kernel stack objects overlap")
    return records


def verify_debug_stack_guards(debugger: GuestDebugger, records: list[tuple[int, int, int]],
                              evidence: list[str], phase: str) -> None:
    for guard, begin, end in records:
        if not debugger.command(f"m{guard:x},1").startswith("E"):
            raise AssertionError("kernel trap-stack guard remains readable")
        debugger.memory(begin, 1)
        debugger.memory(end - 1, 1)
        evidence.append(f"{phase}: guard {guard:#x} unreadable; usable {begin:#x}..{end:#x} readable")


def surface_guard_records(raw: bytes, payload_pages: int = 1) -> list[tuple[int, int, int, int]]:
    if len(raw) != 64 or payload_pages not in (1, 1188):
        raise AssertionError("surface guard ownership ledger is not 64 bytes")
    words = struct.unpack("<8Q", raw)
    records = [tuple(words[start:start + 4]) for start in (0, 4)]
    for lower, begin, end, upper in records:
        if (lower < 0xffff800000000000 or lower % 4096 or
                begin != lower + 4096 or end != begin + payload_pages * 4096 or
                upper != end or upper + 4096 > 1 << 64):
            raise AssertionError("invalid private surface guard geometry")
    ordered = sorted(records)
    if ordered[0][3] + 4096 > ordered[1][0]:
        raise AssertionError("private surface guard objects overlap")
    return records


def verify_pixel_startup(startup: bytes) -> None:
    """Fresh native pixel execution must precede each incarnation's readiness.

    These records complement actual glyph/pixel comparisons and mapping probes;
    serial assertions alone do not establish framebuffer ownership or rollback.
    """
    lines = startup.replace(b"\r", b"").split(b"\n")[:-1]
    for marker in PIXEL_APP_EVIDENCE:
        if lines.count(marker) != 1:
            raise AssertionError("pixel startup lacks fresh complete native app evidence")
    if lines.count(LIFECYCLE_READY.encode()) != 1:
        raise AssertionError("pixel startup lacks one complete lifecycle acknowledgment")
    ready = startup.find(LIFECYCLE_READY.encode())
    if ready < 0 or any(startup.find(marker) >= ready for marker in PIXEL_APP_EVIDENCE):
        raise AssertionError("pixel startup was not verified before lifecycle readiness")
    verify_frame_publication(startup)
    snapshot = startup.find(COMPOSITOR_SNAPSHOT)
    for pid, app in ((2, "Files"), (3, "Terminal")):
        guard = startup.find(f"IndianOS: PID {pid} PIXEL_GUARDS_READY".encode())
        scratch = startup.find(f"IndianOS user: desktop {app} private pixel scratch guards verified".encode())
        committed = startup.find(f"IndianOS user: desktop {app} ring3 raster pixels committed".encode())
        if not guard < scratch < committed < snapshot < ready:
            raise AssertionError("native app guards, pixel commits and compositor snapshots are out of order")


def app_scratch_records(raw: bytes, compositor_root: int, pages: int = 1) -> list[tuple[int, int, int, int]]:
    """Validate recorded owners, without reading app VAs through PID4's CR3."""
    if len(raw) != 64:
        raise AssertionError("app scratch ownership ledger is not 64 bytes")
    words = struct.unpack("<8Q", raw)
    records = [tuple(words[start:start + 4]) for start in (0, 4)]
    for root, lower, payload, upper in records:
        if (not 0 < root < 1 << 52 or root % 4096 or root == compositor_root or
                not 0x400000 <= lower < 0x00007ffff0000000 or lower % 4096 or
                payload != lower + 4096 or upper != payload + pages * 4096 or
                upper + 4096 > 0x00007ffff0000000):
            raise AssertionError("invalid app-owned scratch geometry or root")
    if records[0][0] == records[1][0]:
        raise AssertionError("independent apps share a scratch address-space root")
    return records


def physical_qword(session: QemuSession, address: int) -> int:
    """Read one actual guest-physical page-table entry without changing CR3."""
    if not 0 <= address < 1 << 52 or address % 8:
        raise AssertionError("invalid physical page-table address")
    response = session.hmp(f"xp /1gx 0x{address:x}")
    response = re.sub(r"\x1b\[[0-?]*[ -/]*[@-~]", "", response)
    words = re.findall(r"(?m)^\s*(?:0x)?([0-9a-fA-F]{1,16}):\s+0x([0-9a-fA-F]{16})(?:\s|$)", response)
    if len(words) != 1 or int(words[0][0], 16) != address:
        raise AssertionError("physical page-table read lacks one exact-address word")
    return int(words[0][1], 16)


def physical_mapping(session: QemuSession, root: int, address: int) -> tuple[int, bool, bool, bool] | None:
    """Bounded four-level walk of the owner's real tables, including ancestors."""
    if not 0 < root < 1 << 52 or root % 4096 or not 0 <= address < 0x00007ffff0000000:
        raise AssertionError("invalid app page-table walk")
    table, writable, user, nx = root, True, True, False
    for level, shift in enumerate((39, 30, 21, 12)):
        entry = physical_qword(session, table + ((address >> shift) & 511) * 8)
        if entry & 1 == 0:
            return None
        writable = writable and bool(entry & 2)
        user = user and bool(entry & 4)
        nx = nx or bool(entry & (1 << 63))
        if level < 3 and entry & 128:
            raise AssertionError("app scratch unexpectedly uses a huge/reserved mapping")
        table = entry & 0x000ffffffffff000
        if table == 0:
            raise AssertionError("app scratch walk references physical frame zero")
    return table + (address & 4095), writable, user, nx


def verify_app_scratch_mappings(session: QemuSession, records: list[tuple[int, int, int, int]],
                                compositor_root: int, evidence: list[str]) -> None:
    payload_frames = set()
    for pid, (root, lower, payload, upper) in zip((2, 3), records):
        for guard in (lower, upper):
            if physical_mapping(session, root, guard) is not None:
                raise AssertionError("app canvas guard remains mapped in its own root")
        foreign_roots = (compositor_root, *(record[0] for record in records if record[0] != root))
        for address in range(payload, upper, 4096):
            mapping = physical_mapping(session, root, address)
            if mapping is None or mapping[1:] != (True, True, True):
                raise AssertionError("app canvas page lacks effective user RW/NX rights")
            frame = mapping[0]
            if frame in payload_frames:
                raise AssertionError("app canvas pages share a physical frame")
            payload_frames.add(frame)
            for foreign in foreign_roots:
                other = physical_mapping(session, foreign, address)
                if other is not None and other[0] == frame:
                    raise AssertionError("another service maps an app's private canvas frame")
        evidence.append(f"PID{pid} CR3={root:#x}: {(upper-payload)//4096} private canvas pages "
                        "are user RW/NX, with absent guards and no peer/compositor alias at canvas VAs")


def verify_debug_surface_guards(debugger: GuestDebugger, records: list[tuple[int, int, int, int]],
                                evidence: list[str], phase: str) -> None:
    for index, (lower, begin, end, upper) in enumerate(records):
        for guard in (lower, upper):
            if not debugger.command(f"m{guard:x},1").startswith("E"):
                raise AssertionError("private app surface guard remains readable")
        debugger.memory(begin, 1)
        debugger.memory(end - 1, 1)
        evidence.append(f"{phase}: surface{index + 1} guards {lower:#x}/{upper:#x} unreadable; payload {begin:#x}..{end:#x} readable")


def stopped_root(session: QemuSession) -> int:
    roots = re.findall(r"\bCR3=([0-9a-fA-F]{1,16})\b", session.hmp("info registers"))
    if len(roots) != 1:
        raise AssertionError("missing or ambiguous stopped-guest CR3")
    root = int(roots[0], 16) & 0x000ffffffffff000
    if root == 0:
        raise AssertionError("stopped guest has no physical page root")
    return root


def client_incarnation_records(raw: bytes) -> tuple[tuple[int, int, int], ...]:
    if len(raw) != 72:
        raise AssertionError("client incarnation receipt is not 72 bytes")
    words = struct.unpack("<9Q", raw)
    records = tuple(tuple(words[at:at + 3]) for at in (0, 3, 6))
    for index, (generation, root, files) in enumerate(records):
        if (generation == 0 or root == 0 or root >= 1 << 52 or root % 4096
                or (index < 2 and files == 0) or (index == 2 and files != 0)):
            raise AssertionError("invalid live client incarnation receipt")
    if len({record[1] for record in records}) != 3:
        raise AssertionError("independent clients share an address space")
    return records


def verify_preserved_clients(before: bytes, after: bytes, old_roles: bytes, new_roles: bytes) -> None:
    client_incarnation_records(before)
    client_incarnation_records(after)
    if before != after or len(old_roles) != 32 or len(new_roles) != 32:
        raise AssertionError("PID4 recovery replaced or changed a live client")
    old = struct.unpack("<4Q", old_roles)
    new = struct.unpack("<4Q", new_roles)
    if any(value == 0 for value in old) or old[:3] != new[:3] or new[3] <= old[3]:
        raise AssertionError("PID4 recovery lacks one fresh compositor incarnation")
    if tuple(record[0] for record in client_incarnation_records(before)) != old[:3]:
        raise AssertionError("client and role generation receipts disagree")


def verify_transient_restart(output: bytes, injection_at: int) -> None:
    """Only PID4 may be replaced; original clients and readiness must survive."""
    if not 0 < injection_at < len(output) or output[:injection_at].count(READY.encode()) != 1:
        raise AssertionError("invalid live compositor injection boundary")
    tail = output[injection_at:]
    markers = (b"IndianOS: fault vector=0x000000000000000e",
               b"IndianOS: fault CR2=0x0000000060000000",
               b"IndianOS: PID 4 FAULTED", b"IndianOS: PID 4 REAPED",
               COMPOSITOR_PREPARED, COMPOSITOR.encode(), FRAME_ALLOCATED,
               STALE_COMPOSITOR_DENIED, SCRATCH_ALLOCATED, SCRATCH_SHARED, FRAME_PRESENTED, FRAME_PUBLISHED, COMPOSITOR_REPLACED)
    complete = tail.replace(b"\r", b"").split(b"\n")[:-1]
    if any(marker in line and line != marker for marker in markers for line in complete):
        raise AssertionError("PID4 recovery record has an untrusted prefix")
    restored = tail.find(COMPOSITOR_REPLACED)
    if restored < 0 or complete.count(COMPOSITOR_REPLACED) != 1:
        raise AssertionError("live compositor replacement did not become ready")
    phase = tail[:restored + len(COMPOSITOR_REPLACED)]
    phase_records = (phase + b"\n").replace(b"\r", b"").split(b"\n")[:-1]
    cursor = 0
    for marker in markers:
        if phase.count(marker) != 1 or phase_records.count(marker) != 1:
            raise AssertionError("PID4 recovery lacks exact fresh replacement evidence")
        position = phase.find(marker, cursor)
        if position < 0:
            raise AssertionError("PID4 recovery evidence is out of order")
        cursor = position + len(marker)
    for released in (FRAME_RELEASED, SCRATCH_RELEASED):
        if phase_records.count(released) != 1 or phase.find(released) > phase.find(COMPOSITOR_PREPARED):
            raise AssertionError("PID4 replacement lacks prior owned-buffer release")
    verify_frame_publication(phase + b"\n")
    forbidden = (b"IndianOS: kernel shared zero page ready",
                 b"IndianOS: kernel noncontiguous virtual arena ready",
                 b"IndianOS: desktop supervisor direct map shared with ownership receipt",
                 b"IndianOS: desktop private frame budget 512 enforced",
                 b"IndianOS: desktop broker image limit 64 pages enforced",
                 b"IndianOS: kernel heap BSP admission ready",
                 READY.encode(), LIFECYCLE_READY.encode(), SURFACES_GUARDED.encode(),
                 b"restarting retired service session", b"retired session verified restart-safe",
                 b"restart budget exhausted", b"reason=desktop-session-failed", b"FATAL",
                 LEASE_ACQUIRED)
    if any(marker in tail for marker in forbidden):
        raise AssertionError("PID4-only recovery restarted clients or fell back to full-session recovery")
    for pid in (1, 2, 3):
        for state in ("READY", "EXITED", "FAULTED", "REAPED"):
            marker = f"IndianOS: PID {pid} {state}".encode()
            if marker in phase:
                raise AssertionError("live client was retired or recreated during PID4 recovery")
    if tail.count(b"IndianOS: PID 4 FAULTED") != 1:
        raise AssertionError("unexpected repeated compositor fault")
    stopped = tail.find(STOPPED.encode())
    if stopped >= 0 and stopped < restored:
        raise AssertionError("recovered session stopped before compositor readiness")
    if tail.count(b"IndianOS: PID 4 REAPED") != (2 if stopped >= 0 else 1):
        raise AssertionError("PID4 recovery has unexpected process retirements")


def verify_recovered_shutdown(output: bytes, injection_at: int, shutdown_at: int) -> None:
    verify_transient_restart(output, injection_at)
    if not injection_at < shutdown_at < len(output):
        raise AssertionError("invalid recovered shutdown boundary")
    startup = output[:output.find(READY.encode())]
    verify_pixel_startup(startup)
    tail = output[shutdown_at:]
    markers = (DURABLE_SHUTDOWN.encode(), b"desktop selected volume synchronized", SHUTDOWN.encode())
    at = [tail.find(marker) for marker in markers]
    if min(at) < 0 or at != sorted(at) or tail.count(STOPPED.encode()) != 1:
        raise AssertionError("recovered session lacks one durable shutdown barrier")
    for pid in (1, 2, 3, 4):
        exited = f"IndianOS: PID {pid} EXITED".encode()
        reaped = f"IndianOS: PID {pid} REAPED".encode()
        if (tail.count(exited) != 1 or tail.count(reaped) != 1 or
                not at[0] < tail.find(exited) < tail.find(reaped) < tail.find(STOPPED.encode())):
            raise AssertionError("recovered session did not retire all original clients cleanly")


def verify_bounded_restart(output: bytes) -> None:
    """Require two real faulted sessions, with one fully bounded retry."""
    fault = b"IndianOS: PID 4 FAULTED"
    reap = b"IndianOS: PID 4 REAPED"
    restart = b"IndianOS normal desktop: restarting retired service session"
    verified = b"IndianOS normal desktop: retired session verified restart-safe"
    exhausted = b"IndianOS normal desktop: restart budget exhausted"
    recovery = b"IndianOS recovery: reason=desktop-session-failed"
    for marker, count in ((fault, 2), (reap, 2), (verified, 2), (restart, 1), (exhausted, 1)):
        if output.count(marker) != count:
            raise AssertionError("service restart lacked exact bounded lifecycle evidence")
    cursor = 0
    for marker in (fault, reap, verified, restart, fault, reap, verified, exhausted, recovery):
        position = output.find(marker, cursor)
        if position < 0:
            raise AssertionError("service restart lifecycle evidence is out of order")
        cursor = position + len(marker)
    if READY.encode() in output or b"FATAL" in output:
        raise AssertionError("faulted service became ready or escaped recovery")


def crashed_service_boot(qemu: str, iso: Path, ovmf: Path, disk: Path,
                         folder: Path) -> None:
    before = disk.read_bytes()
    process, sock, session = spawn(qemu, iso, ovmf, disk, folder, "crashed-compositor")
    try:
        session.until("IndianOS: PID 4 FAULTED", 45)
        session.until("IndianOS: PID 4 REAPED", 10)
        session.until("IndianOS recovery: reason=desktop-session-failed", 30)
        session.until("IndianOS recovery: read-only serial console ready", 10)
        verify_bounded_restart(bytes(session.output))
    finally:
        close(process, sock, session, folder / "crashed-compositor.serial.log")
    if disk.read_bytes() != before:
        raise AssertionError("service crash recovery modified selected storage")
    print("Normal desktop compositor #UD: two actual faults, one bounded restart and read-only recovery PASS")


DESKTOP_SERVICE_PIDS = {"init": 1, "files": 2, "terminal": 3, "compositor": 4}


def verify_unready_recovery(output: bytes, name: str) -> None:
    premature_pid = DESKTOP_SERVICE_PIDS.get(name.removeprefix("premature-")) if name.startswith("premature-") else None
    if premature_pid is not None:
        failure = b"IndianOS normal desktop: service exited before durable shutdown"
        session = (b"IndianOS: R031 scheduler process exit=0x0000000000000000",
                   f"IndianOS: PID {premature_pid} EXITED".encode(),
                   f"IndianOS: PID {premature_pid} REAPED".encode(), failure)
        for marker in session:
            if output.count(marker) != 2:
                raise AssertionError("premature clean-exit scenario lacks exact actual lifecycle")
        if any(f"PID {pid} FAULTED".encode() in output for pid in DESKTOP_SERVICE_PIDS.values()):
            raise AssertionError("premature exit returned to UD2 instead of exiting")
    elif name == "unready-compositor":
        failure = b"IndianOS normal desktop: startup dispatch budget exhausted"
        session = (failure,)
        if output.count(failure) != 2:
            raise AssertionError("unready service did not exhaust both startup budgets")
    else:
        raise AssertionError("unknown unready-service scenario")
    verified = b"IndianOS normal desktop: retired session verified restart-safe"
    restart = b"IndianOS normal desktop: restarting retired service session"
    exhausted = b"IndianOS normal desktop: restart budget exhausted"
    recovery = b"IndianOS recovery: reason=desktop-session-failed"
    for marker, count in ((verified, 2), (restart, 1), (exhausted, 1), (recovery, 1)):
        if output.count(marker) != count:
            raise AssertionError("unready service bypassed bounded rollback/recovery")
    cursor = 0
    for marker in (*session, verified, restart, *session, verified, exhausted, recovery):
        position = output.find(marker, cursor)
        if position < 0:
            raise AssertionError("unready-service lifecycle is out of order")
        cursor = position + len(marker)
    if any(marker in output for marker in (READY.encode(), LIFECYCLE_READY.encode(),
                                           DURABLE_SHUTDOWN.encode(), b"FATAL")):
        raise AssertionError("unready service was accepted or escaped controlled recovery")


def capture_boot_failure(session: QemuSession, folder: Path, name: str,
                            error: Exception) -> None:
    # Failure-only evidence: a missing serial marker cannot distinguish a
    # stalled guest, an emulator pause or a slow runner. Query the live HMP
    # before close() terminates QEMU; never resume, pause or mutate the guest.
    # These observations are diagnostic only and never enter acceptance output.
    records = [f"Original failure: {error}", f"Serial bytes: {len(session.output)}"]
    for command in ("info status", "info registers", "info block"):
        try:
            result = session.hmp(command)
        except Exception as diagnostic_error:
            result = f"Diagnostic unavailable: {diagnostic_error}"
        records.append(f"\n--- {command} ---\n{result}")
    try:
        (folder / f"{name}.failure-monitor.log").write_text(
            "\n".join(records) + "\n", encoding="utf-8", errors="replace")
    except OSError as diagnostic_error:
        # Do not replace the actual failed acceptance assertion.
        print(f"Could not retain {name} monitor diagnostics: {diagnostic_error}", flush=True)


def unready_service_boot(qemu: str, iso: Path, ovmf: Path, disk: Path,
                         folder: Path, name: str) -> None:
    before = disk.read_bytes()
    process, sock, session = spawn(qemu, iso, ovmf, disk, folder, name)
    try:
        session.until("IndianOS recovery: reason=desktop-session-failed", 45)
        session.until("IndianOS recovery: read-only serial console ready", 10)
        verify_unready_recovery(bytes(session.output), name)
    except Exception as error:
        capture_boot_failure(session, folder, name, error)
        raise
    finally:
        close(process, sock, session, folder / f"{name}.serial.log")
    if disk.read_bytes() != before:
        raise AssertionError("unready-service recovery modified selected storage")
    print(f"Normal desktop {name}: bounded actual failure, complete retirement and unchanged recovery PASS")


def bounded_debugger_read(debugger: GuestDebugger, address: int, count: int) -> bytes:
    if address <= 0 or not 1 <= count <= 128:
        raise AssertionError("debugger receipt exceeds bounded source inventory")
    return b"".join(debugger.memory(address + offset, min(64, count - offset))
                    for offset in range(0, count, 64))


def private_stage_pixel(value: int) -> int:
    # Clearing a set color bit yields a different pixel that remains within
    # the same validated native RGB mask, regardless of channel ordering.
    if not 0 < value <= 0xffffffff:
        raise AssertionError("private row fixture lacks a nonblack native pixel")
    return value & (value - 1)


def pending_frame_record(packet: bytes, geometry: tuple[int, int]) -> tuple[int, int, int, int]:
    if len(packet) != 128 or packet[:4] != b"IFR1":
        raise AssertionError("stopped compositor is not uploading a frame row")
    width, height, y, count, pixel_format = struct.unpack_from("<4HI", packet, 4)
    token, epoch, pointer, size, sequence = struct.unpack_from("<5Q", packet, 16)
    if ((width, height) != geometry or count != width or not 0 <= y < height
            or pixel_format != 1 or not token or not epoch or not sequence
            or pointer < 0x400000 or pointer >= 0x00007ffff0000000
            or size != width * 4 or packet[56:] != bytes(72)):
        raise AssertionError("stopped compositor lacks a genuine bounded pending frame")
    return y, token, epoch, sequence


def replacement_patch(original: bytes, replacement: bytes, failure: str) -> tuple[int, bytes]:
    """Only mutate future ELF input in an isolated debugger-controlled guest."""
    if len(original) < 64 or len(replacement) != len(original):
        raise AssertionError("replacement fixture changed ELF size")
    if failure == "load":
        if original[:4] != b"\x7fELF":
            raise AssertionError("replacement load fixture lacks a genuine ELF")
        return 0, b"\x00"
    if failure not in ("unready", "repeat"):
        raise AssertionError("invalid replacement source fixture")
    changed = [index for index, (old, new) in enumerate(zip(original, replacement)) if old != new]
    if not changed or changed[0] < 64 or changed[-1] - changed[0] >= 32:
        raise AssertionError("replacement fixture changed more than bounded entry instructions")
    return changed[0], replacement[changed[0]:changed[-1] + 1]


def verify_replacement_failure(output: bytes, injection_at: int, failure: str) -> None:
    if failure not in ("load", "unready", "repeat") or not 0 < injection_at < len(output):
        raise AssertionError("invalid failed replacement evidence boundary")
    if output[:injection_at].count(READY.encode()) != 1:
        raise AssertionError("replacement failure was not injected into a live session")
    tail = output[injection_at:]
    fault = b"IndianOS: PID 4 FAULTED"
    reap = b"IndianOS: PID 4 REAPED"
    recovery = b"IndianOS recovery: read-only serial console ready"
    ordered = (b"IndianOS: fault vector=0x000000000000000e",
               b"IndianOS: fault CR2=0x0000000060000000", fault, reap)
    complete = tail.replace(b"\r", b"").split(b"\n")[:-1]
    if any(marker in line and line != marker for marker in ordered + (recovery,) for line in complete):
        raise AssertionError("replacement failure record has an untrusted prefix")
    cursor = 0
    for marker in ordered:
        cursor = tail.find(marker, cursor)
        if cursor < 0 or complete.count(marker) < 1:
            raise AssertionError("replacement failure lacks the original controlled compositor fault")
        cursor += len(marker)
    if (READY.encode() in tail or COMPOSITOR_REPLACED in tail or
            complete.count(recovery) != 1 or not cursor < tail.find(recovery) or
            tail.count(RESTARTING_SESSION.encode()) > 1 or tail.count(fault) > 3):
        raise AssertionError("replacement failure escaped bounded read-only fallback")
    if any(f"IndianOS: PID {pid} FAULTED".encode() in tail for pid in (1, 2, 3)):
        raise AssertionError("compositor failure faulted an original client")
    prepared = tail.count(COMPOSITOR_PREPARED)
    if prepared != (0 if failure == "load" else 1):
        raise AssertionError("replacement failure used an unexpected local retry count")
    if failure == "load" and b"G4 compositor-only replacement failed; full-session recovery required" not in tail:
        raise AssertionError("replacement load failure did not enter the documented fallback")
    if failure == "unready" and b"compositor readiness budget exhausted" not in tail:
        raise AssertionError("withheld compositor readiness was not bounded")
    if failure == "repeat" and tail.count(fault) < 2:
        raise AssertionError("replacement fault was not actually exercised")


def transient_service_boot(qemu: str, iso: Path, ovmf: Path, disk: Path,
                           folder: Path, xorriso: str, nm: str = "nm",
                           failure: str | None = None, card_observer=None) -> None:
    if failure not in (None, "load", "unready", "repeat") or (failure is not None and card_observer is not None):
        raise AssertionError("unknown compositor replacement failure")
    name = "transient-compositor" + ("-" + failure if failure else "")
    sources = folder / (name + "-sources")
    sources.mkdir()
    kernel = sources / "kernel.elf"
    archive = sources / "initramfs.img"
    checked_run([xorriso, "-osirrox", "on", "-indev", str(iso),
                 "-extract", "/boot/indianos.elf", str(kernel),
                 "-extract", "/boot/initramfs.img", str(archive)])
    raw = archive.read_bytes()
    compositor = retained_service(raw, b"/bin/compositor")
    service = sources / "compositor.elf"
    service.write_bytes(compositor)
    active = unique_symbol(nm, kernel, ("user_runtime::ACTIVE_PROCESS",))
    target = unique_symbol(nm, service, ("indianos_desktop_frame_row",))
    expected = executable_bytes(compositor, target, 8)
    surface_ledger = unique_symbol(nm, kernel, ("DESKTOP_SURFACE_LAYOUT",))
    pixel_ledger = unique_symbol(nm, kernel, ("DESKTOP_PIXEL_SURFACE_LAYOUT",))
    scratch_ledger = unique_symbol(nm, kernel, ("DESKTOP_APP_PIXEL_GUARDS",))
    clients_ledger = unique_symbol(nm, kernel, ("DESKTOP_CLIENT_INCARNATIONS",))
    roles_ledger = unique_symbol(nm, kernel, ("DESKTOP_PROCESS_GENERATIONS",))
    symbols = subprocess.run([nm, "-S", "-n", "-C", str(kernel)], check=True,
                             stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=15)
    guards = stack_guard_records(symbols.stdout.decode("ascii"))
    source_words = compositor_source_words(symbols.stdout.decode("ascii")) if failure else None
    unmapped = 0x60000000
    original = disk.read_bytes()
    process, sock, session = spawn(qemu, iso, ovmf, disk, folder, name, debugger=True)
    path = session.debugger_path
    debugger = None
    evidence = [f"kernel ACTIVE_PROCESS={active:#x}; compositor ROW={target:#x}",
                f"expected code={expected.hex()}; injection RIP={unmapped:#x}"]
    try:
        session.until(READY, 45)
        verify_boot_stack(bytes(session.output))
        initial = session.shot(folder / (name + "-initial.ppm"))
        if initial[:2] == (640,480):
            check_compact_windows(initial)
        else:
            check_two_windows(initial)
        if card_observer is not None:
            session.until("R031.9 real file and directory contents rendered into Files window", 20)
            card_observer(session, folder, initial[:2], "before")
        # Keep a genuine PID2 read capability and PID3 committed state alive
        # across replacement. A new Files process cannot fake this token.
        held = len(session.output)
        acknowledged_key(session, "l", LEASE_CONTROL_ACK)
        session.until(LEASE_ACQUIRED.decode(), 20, since=held)
        acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
        acknowledged_key(session, "ret")
        for command in ("touch revived", "put revived=saved", "cat revived"):
            type_named_command(session, command)
            submitted = acknowledged_key(session, "ret")
            marker = NAMED_READBACK if command.startswith("cat ") else NAMED_COMMIT
            session.until(marker, 20, since=submitted)
        acknowledged_key(session, "tab")
        width, height = initial[:2]
        physical_focus(session, (width // 2, height // 2), (100, 90), "Files")
        pointer_button(session, (100, 90), 1)
        before_fault = settled_frame(session, folder / (name + "-before-fault.ppm"))
        verify_text_pixels(before_fault, "files-lock", "READ LOCKED")
        fault_media = disk.read_bytes()
        injection_at = len(session.output)
        evidence.append(f"G4 fault serial boundary: {injection_at}")
        session.hmp("stop")
        debugger = GuestDebugger(path)
        if not debugger.command("?").startswith(("S", "T")):
            raise AssertionError("debugger did not attach to stopped guest")
        debugger.command("qSupported:xmlRegisters=i386")
        if not debugger.command("qXfer:features:read:target.xml:0,fff").startswith(("l", "m")):
            raise AssertionError("QEMU lacks x86-64 target description")
        if debugger.command(f"Z1,{target:x},1") != "OK":
            raise AssertionError("QEMU refused temporary compositor execution breakpoint")
        # Input still enters through the emulated physical keyboard. Its
        # compositor reply is interrupted by a real page fault, not faked IPC.
        staged_identity = None
        for attempt in range(24):
            debugger.send("c")
            if attempt == 0:
                status = session.hmp("info status")
                if "running" not in status:
                    session.hmp("cont")
                    status = session.hmp("info status")
                evidence.append("guest resume status: " + status.strip())
                if "running" not in status:
                    raise AssertionError("guest did not resume for physical fault trigger")
                session.hmp("sendkey a 80")
            if not debugger.response().startswith(("S", "T")):
                raise AssertionError("debugger did not stop at compositor execution")
            rip, cs = debugger.register(16), debugger.register(18)
            current = int.from_bytes(debugger.memory(active, 8), "little")
            pid = int.from_bytes(debugger.memory(current, 4), "little") if current else 0
            evidence.append(f"break PID={pid}; CS={cs:#x}; RIP={rip:#x}")
            if pid == 4 and cs & 3 == 3 and rip == target:
                if debugger.memory(target, 8) != expected:
                    raise AssertionError("current compositor code differs from source ISO")
                packet = bounded_debugger_read(debugger, debugger.register(5), 128)
                y, token, epoch, sequence = pending_frame_record(packet, initial[:2])
                evidence.append(f"pending y={y} token={token:#x} epoch={epoch:#x} sequence={sequence:#x}")
                if y == 0:
                    pointer = struct.unpack_from("<Q", packet, 32)[0]
                    owner_root = stopped_root(session)
                    mapping = physical_mapping(session, owner_root, pointer)
                    if mapping is None or mapping[1:] != (True, True, True):
                        raise AssertionError("staging fixture is not a PID4 user RW/NX row")
                    for _, root, _ in client_incarnation_records(bounded_debugger_read(debugger, clients_ledger, 72)):
                        peer = physical_mapping(session, root, pointer)
                        if peer is not None and peer[0] == mapping[0]:
                            raise AssertionError("staging fixture aliases another client's page")
                    pixel = int.from_bytes(debugger.memory(pointer, 4), "little")
                    fixture = struct.pack("<I", private_stage_pixel(pixel))
                    if debugger.command(f"M{pointer:x},4:{fixture.hex()}") != "OK" or debugger.memory(pointer, 4) != fixture:
                        raise AssertionError("debugger could not alter the isolated private row fixture")
                    staged_identity = token, epoch, sequence
                    evidence.append(f"private row0 native pixel {pixel:#x}->{int.from_bytes(fixture, 'little'):#x}")
                if y == 1:
                    if staged_identity != (token, epoch, sequence):
                        raise AssertionError("row1 does not follow the altered private row0 transaction")
                    break
            # A virtual breakpoint may also match another process's code.
            # Advance that instruction unchanged, never inject into its context.
            if debugger.command(f"z1,{target:x},1") != "OK":
                raise AssertionError("failed to remove non-target breakpoint")
            if not debugger.command("s").startswith(("S", "T")):
                raise AssertionError("failed to advance non-target guest instruction")
            if debugger.command(f"Z1,{target:x},1") != "OK":
                raise AssertionError("failed to restore target breakpoint")
        else:
            raise AssertionError("bounded debugger search did not find ring3 PID4")
        staged = session.shot(folder / (name + "-private-staging.ppm"))
        if staged != before_fault:
            raise AssertionError("incomplete PID4 frame changed the visible framebuffer")
        clients_before = bounded_debugger_read(debugger, clients_ledger, 72)
        roles_before = debugger.memory(roles_ledger, 32)
        clients = client_incarnation_records(clients_before)
        if failure is not None:
            pointer, length = compositor_source_extent(debugger, source_words, len(compositor))
            if length != len(compositor) or debugger.memory(pointer, 64) != compositor[:64]:
                raise AssertionError("replacement source is not the current compositor ELF")
            replacement = (bytes(len(compositor)) if failure == "load" else
                           service_entry_code(raw, b"/bin/compositor",
                                              UNREADY_YIELD if failure == "unready" else b"\x0f\x0b"))
            start, payload = replacement_patch(compositor, replacement, failure)
            if debugger.memory(pointer + start, len(payload)) != compositor[start:start + len(payload)]:
                raise AssertionError("replacement mutation source changed before injection")
            if debugger.command(f"M{pointer + start:x},{len(payload):x}:{payload.hex()}") != "OK":
                raise AssertionError("debugger refused isolated replacement source mutation")
            if debugger.memory(pointer + start, len(payload)) != payload:
                raise AssertionError("replacement source mutation was not installed")
            evidence.append(f"future replacement {failure}: source offset {start:#x}, bytes {payload.hex()}")
        verify_debug_stack_guards(debugger, guards, evidence, "PID4 cloned root")
        surface_layout = debugger.memory(surface_ledger, 64)
        surfaces = surface_guard_records(surface_layout)
        verify_debug_surface_guards(debugger, surfaces, evidence, "PID4 cloned root")
        pixel_layout = debugger.memory(pixel_ledger, 64)
        pixel_surfaces = surface_guard_records(pixel_layout, 1188)
        verify_debug_surface_guards(debugger, pixel_surfaces, evidence, "PID4 retained pixels")
        cloned_root = stopped_root(session)
        # Reuse the existing checked client ledger and stopped PID4 CR3.
        # G4's dedicated receipt verifier owns the additional cross-role
        # condition; the existing shared isolation assertions stay strict.
        role_roots = (*(root for _, root, _ in clients), cloned_root)
        evidence.append("G4 process roots PID1 PID2 PID3 PID4: "
                        + " ".join(f"{root:#x}" for root in role_roots))
        scratch = app_scratch_records(debugger.memory(scratch_ledger, 64), cloned_root, pages=75)
        verify_app_scratch_mappings(session, scratch, cloned_root, evidence)
        evidence.append(f"PID4 cloned CR3={cloned_root:#x}")
        if not debugger.command(f"m{unmapped:x},1").startswith("E"):
            raise AssertionError("fault injection address is unexpectedly mapped")
        if debugger.command(f"z1,{target:x},1") != "OK":
            raise AssertionError("failed to remove compositor breakpoint")
        if debugger.command("P10=" + struct.pack("<Q", unmapped).hex()) != "OK":
            raise AssertionError("QEMU refused transient user RIP injection")
        if debugger.register(16) != unmapped:
            raise AssertionError("QEMU did not install requested user RIP")
        evidence.append("verified PID4 ring3 only; temporary breakpoint removed; RIP injected")
        if debugger.command("D") != "OK":
            raise AssertionError("QEMU debugger failed to detach")
        debugger.close()
        debugger = None
        session.hmp("cont")
        session.until("IndianOS: PID 4 FAULTED", 20, since=injection_at)
        if failure is not None:
            session.until("IndianOS recovery: read-only serial console ready", 45, since=injection_at)
            verify_replacement_failure(bytes(session.output), injection_at, failure)
            if disk.read_bytes() != fault_media:
                raise AssertionError("failed compositor replacement modified committed storage")
            verify_guard(original, disk.read_bytes())
            print(f"Normal desktop PID4-only replacement {failure}: controlled live fault, bounded fallback and unchanged media PASS")
            return
        session.until(COMPOSITOR_REPLACED.decode(), 30, since=injection_at)
        session.until("R031.1 application launcher OPEN", 20, since=injection_at)
        verify_transient_restart(bytes(session.output), injection_at)
        # Check genuine privileged generation/root receipts, not just a READY
        # line or an unchanged application VA (which a reload could reuse).
        session.hmp("stop")
        debugger = GuestDebugger(path)
        if not debugger.command("?").startswith(("S", "T")):
            raise AssertionError("replacement receipt inspection did not stop the guest")
        debugger.command("qSupported:xmlRegisters=i386")
        debugger.command("qXfer:features:read:target.xml:0,fff")
        verify_preserved_clients(clients_before, bounded_debugger_read(debugger, clients_ledger, 72),
                                 roles_before, debugger.memory(roles_ledger, 32))
        if debugger.memory(scratch_ledger, 64) != struct.pack("<8Q", *(word for row in scratch for word in row)):
            raise AssertionError("PID4-only restart recreated a client canvas")
        if debugger.command("D") != "OK":
            raise AssertionError("replacement receipt debugger failed to detach")
        debugger.close(); debugger = None
        session.hmp("cont")
        fresh = session.shot(folder / (name + "-restarted.ppm"))
        if fresh[:2] != initial[:2]:
            raise AssertionError("compositor replacement changed viewport")
        if fresh[:2] != (640,480):
            check_two_windows(fresh)
        # The interrupted toggle completes once. Close its popup before exact
        # glyph comparisons, including at the supported 640x480 geometry.
        acknowledged_key(session, "a", "R031.1 application launcher CLOSED")
        if fresh[:2] == (640,480):
            # The popup covers part of the compact Files client. After its
            # explicit close, verify exact separate client/desktop colors.
            check_compact_windows(settled_frame(session, folder / (name + "-restarted-uncovered.ppm")))
        # The titlebar was captured with the button held when PID4 faulted.
        # Two held motions distinguish latch quarantine from a spurious new
        # capture at the first motion. Only a release can rearm capture.
        move_pointer(session, (100, 90), (120, 95), 1)
        move_pointer(session, (120, 95), (140, 100), 1)
        verify_text_pixels(session.shot(folder / (name + "-capture-cancelled.ppm")),
                           "files-note", "HELLO INDIANOS")
        pointer_button(session, (140, 100), 0)
        move_pointer(session, (140, 100), (width // 2, height // 2))
        if card_observer is not None:
            card_observer(session, folder, (width, height), "after")
        # Continue normal physical launcher control after capture quarantine.
        acknowledged_key(session, "a", "R031.1 application launcher OPEN")
        acknowledged_key(session, "a", "R031.1 application launcher CLOSED")
        acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
        acknowledged_key(session, "ret")
        for command in ("put revived=saved", "cat revived"):
            type_named_command(session, command)
            submitted = acknowledged_key(session, "ret")
            marker = NAMED_READBACK if command.startswith("cat ") else NAMED_COMMIT
            session.until(marker, 20, since=submitted)
            if command.startswith("cat "):
                session.drain_serial(0.1)
                exact_terminal_line(bytes(session.output), submitted, marker)
            else:
                verify_lease_commit(bytes(session.output), submitted)
        readback = session.shot(folder / (name + "-saved-readback.ppm"))
        verify_text_pixels(readback, "terminal", "saved")
        # At the compact viewport the front Terminal obscures the tail of
        # the Files directory oracle. Require the identical full region
        # after explicitly bringing Files to front, rather than cropping it.
        if width != 640:
            verify_text_pixels(readback, "files-directory", "f:readme f:revived ")
        acknowledged_key(session, "tab")
        acknowledged_key(session, "1", "R031.1 user switched to Files app")
        if width == 640:
            verify_text_pixels(settled_frame(session, folder / (name + "-files-readback.ppm")),
                               "files-directory", "f:readme f:revived ")
        released = len(session.output)
        acknowledged_key(session, "u", LEASE_CONTROL_ACK)
        session.until(LEASE_RELEASED.decode(), 20, since=released)
        shutdown_at = len(session.output)
        acknowledged_key(session, "q", SHUTDOWN)
        session.until(STOPPED, 30, since=shutdown_at)
        session.drain_serial(0.1)
        verify_recovered_shutdown(bytes(session.output), injection_at, shutdown_at)
        # After all four mappings/PCBs were reclaimed, inspect the running
        # recovery kernel as well as the earlier actual user-process root.
        session.hmp("stop")
        debugger = GuestDebugger(path)
        if not debugger.command("?").startswith(("S", "T")):
            raise AssertionError("kernel guard inspection did not stop the guest")
        debugger.command("qSupported:xmlRegisters=i386")
        debugger.command("qXfer:features:read:target.xml:0,fff")
        if debugger.register(18) & 3:
            raise AssertionError("guard inspection did not return to kernel privilege")
        kernel_root = stopped_root(session)
        if kernel_root == cloned_root:
            raise AssertionError("reclaimed kernel still uses the retired user root")
        evidence.append(f"reclaimed kernel CR3={kernel_root:#x}")
        verify_debug_stack_guards(debugger, guards, evidence, "reclaimed recovery kernel")
        if debugger.memory(surface_ledger, 64) != surface_layout:
            raise AssertionError("desktop restart changed source-owned private surface identity")
        verify_debug_surface_guards(debugger, surfaces, evidence, "reclaimed recovery kernel")
        if debugger.memory(pixel_ledger, 64) != pixel_layout:
            raise AssertionError("desktop restart relocated private pixel backing")
        verify_debug_surface_guards(debugger, pixel_surfaces, evidence, "reclaimed retained pixels")
        if debugger.memory(scratch_ledger, 64) != bytes(64):
            raise AssertionError("retired app scratch authority survived final cleanup")
        if debugger.command("D") != "OK":
            raise AssertionError("kernel guard debugger failed to detach")
        debugger.close()
        debugger = None
        session.hmp("cont")
    finally:
        if debugger is not None:
            debugger.close()
        close(process, sock, session, folder / (name + ".serial.log"))
        (folder / (name + "-debugger.log")).write_text("\n".join(evidence) + "\n")
    verify_guard(original, disk.read_bytes())
    print("Normal desktop PID4-only page fault: original client incarnations/canvases/read lease, private staging, fresh compositor, physical input and durable shutdown PASS")


SHUTDOWN_STALL = "IndianOS user: desktop shutdown fixture withholding STOPPED"
SHUTDOWN_EXHAUSTED = "IndianOS normal desktop: shutdown dispatch budget exhausted"
RESTART_SAFE = "IndianOS normal desktop: retired session verified restart-safe"
RESTARTING_SESSION = "IndianOS normal desktop: restarting retired service session"
RESTART_EXHAUSTED = "IndianOS normal desktop: restart budget exhausted"
FAILED_SESSION = "IndianOS recovery: reason=desktop-session-failed"


def verify_shutdown_exhaustion(output: bytes) -> None:
    attempt = (READY, DURABLE_SHUTDOWN, SHUTDOWN_STALL, SHUTDOWN_EXHAUSTED, RESTART_SAFE)
    sequence = (*attempt, RESTARTING_SESSION, *attempt, RESTART_EXHAUSTED, FAILED_SESSION)
    for marker in set(sequence):
        if output.count(marker.encode()) != sequence.count(marker):
            raise AssertionError(f"unexpected shutdown exhaustion marker count: {marker}")
    cursor = 0
    for marker in sequence:
        position = output.find(marker.encode(), cursor)
        if position < 0:
            raise AssertionError(f"shutdown exhaustion markers out of order: {marker}")
        cursor = position + len(marker)
    for forbidden in (STOPPED.encode(), b"startup dispatch budget exhausted",
                      b"desktop compositor PID4 stopped", b"FAULTED", b"FATAL"):
        if forbidden in output:
            raise AssertionError(f"shutdown exhaustion took a different path: {forbidden!r}")


def shutdown_exhaustion_boot(qemu: str, iso: Path, ovmf: Path, disk: Path,
                             folder: Path) -> None:
    name = "shutdown-exhaustion"
    before = disk.read_bytes()
    process, sock, session = spawn(qemu, iso, ovmf, disk, folder, name)
    try:
        session.until(READY, 45)
        first_shutdown = len(session.output)
        session.hmp("sendkey q 80")
        session.until(RESTARTING_SESSION, 45, since=first_shutdown)
        restart_at = session.output.index(RESTARTING_SESSION.encode(), first_shutdown)
        session.until(READY, 45, since=restart_at)
        # Allow the first emulated key release to reach the fresh session.
        session.drain_serial(0.15)
        second_shutdown = len(session.output)
        session.hmp("sendkey q 80")
        session.until(FAILED_SESSION, 45, since=second_shutdown)
        session.until("IndianOS recovery: read-only serial console ready", 10, since=second_shutdown)
        verify_shutdown_exhaustion(bytes(session.output))
    except Exception as error:
        capture_boot_failure(session, folder, name, error)
        raise
    finally:
        close(process, sock, session, folder / f"{name}.serial.log")
    if disk.read_bytes() != before:
        raise AssertionError("shutdown exhaustion modified the selected storage")
    print("Normal desktop shutdown exhaustion: two durable shutdown attempts, one restart and read-only recovery PASS")


def bad_service_images(iso: Path, folder: Path, xorriso: str,
                       shutdown_fixture: Path | None = None, *, only: str | None = None,
                       startup_client_faults: bool = False):
    tree = folder / "fault-iso-tree"
    checked_run([xorriso, "-osirrox", "on", "-indev", str(iso), "-extract", "/", str(tree)])
    for directory in [tree, *(p for p in tree.rglob("*") if p.is_dir())]:
        directory.chmod(directory.stat().st_mode | 0o700)
    destination = tree / "boot/initramfs.img"
    original = destination.read_bytes()
    destination.chmod(destination.stat().st_mode | 0o200)
    cases = []
    # Init admission has its own normal-init recovery matrix. The other
    # three native Desktop roles must each fail closed before service launch.
    for role in ("files", "terminal", "compositor"):
        target = f"/bin/{role}".encode()
        cases.extend(((f"missing-{role}", target, None, "desktop-service-unavailable"),
                      (f"invalid-{role}", target, b"not an ELF", "desktop-service-invalid")))
    cases.extend((("invalid-selection", b"/etc/desktop-volume", bytes(64), "desktop-volume-selection-invalid"),
                  ("crashed-compositor", b"/bin/compositor", faulting_service(original, b"/bin/compositor"),
                   "desktop-session-failed")))
    # Every indispensable service exiting cleanly before readiness is a
    # failure, including PID1. Use the same actual ELF mutation and oracle.
    for role in DESKTOP_SERVICE_PIDS:
        target = f"/bin/{role}".encode()
        cases.append((f"premature-{role}", target, service_entry_code(original, target, PREMATURE_EXIT),
                      "desktop-session-failed"))
    cases.append(("unready-compositor", b"/bin/compositor",
                  service_entry_code(original, b"/bin/compositor", UNREADY_YIELD), "desktop-session-failed"))
    if shutdown_fixture is not None:
        # Detect fixture admission/startup mistakes before the long UI journey.
        cases.insert(0, ("shutdown-exhaustion", b"/bin/compositor",
                         shutdown_fixture.read_bytes(), "desktop-session-failed"))
    if startup_client_faults:
        # Separately retained G8 regression; leave the original desktop
        # matrix and its existing PID4 fixture unchanged.
        cases = []
        for role in ("init", "files", "terminal"):
            target = f"/bin/{role}".encode()
            cases.append((f"crashed-{role}", target, faulting_service(original, target),
                          "desktop-session-failed"))
    for name, target, payload, reason in cases:
        if only is not None and name != only:
            continue
        modified = folder / f"{name}.iso"
        try:
            destination.write_bytes(rewrite_initramfs(original, target, payload))
            # Fresh El Torito metadata avoids replaying Limine's hybrid BIOS MBR.
            checked_run([xorriso, "-as", "mkisofs", "-R", "-r", "-J",
                         "-b", "boot/limine/limine-bios-cd.bin", "-no-emul-boot",
                         "-boot-load-size", "4", "-boot-info-table", "--efi-boot",
                         "boot/limine/limine-uefi-cd.bin", "-efi-boot-part",
                         "--efi-boot-image", "--protective-msdos-label",
                         str(tree), "-o", str(modified)])
        finally:
            destination.write_bytes(original)
        yield name, modified, "IndianOS recovery: reason=" + reason


def begin_service_fault_matrix(qemu: str, iso: Path, ovmf: Path, disk: Path,
                               artifacts: Path, scratch: Path, xorriso: str,
                               shutdown_fixture: Path | None):
    """Run the real, short shutdown watchdog fixture early, then return all other cases."""
    cases = iter(bad_service_images(iso, scratch, xorriso, shutdown_fixture))
    if shutdown_fixture is not None:
        first = next(cases, None)
        if first is None or first[0] != "shutdown-exhaustion" or first[2] != FAILED_SESSION:
            raise AssertionError("Full matrix is missing its leading shutdown fixture")
        name, modified, _ = first
        # Same artifact name, real boot/restart/negative checks and disk
        # equality as before. Failure is terminal, never a skipped fixture.
        timed_phase(name, shutdown_exhaustion_boot, qemu, modified, ovmf, disk, artifacts)
    return cases


def unready_compositor_diagnostic(qemu: str, iso: Path, ovmf: Path, disk: Path,
                                   artifacts: Path, scratch: Path, xorriso: str) -> None:
    # A second, independent run of the same strict oracle. A failure leaves
    # the existing serial/monitor receipts and is never retried in this step.
    target = "unready-compositor"
    cases = bad_service_images(iso, scratch, xorriso, only=target)
    (name, modified, _), = cases
    if name != target:
        raise AssertionError("unexpected recovery fixture")
    unready_service_boot(qemu, modified, ovmf, disk, artifacts, target)


G4_ROLE_DENIALS = (
    b"IndianOS user: desktop PID1 denied compositor window authority",
    b"IndianOS user: desktop app denied compositor and physical input authority",
    b"IndianOS user: desktop compositor denied input and filesystem authority",
)


def verify_g4_retained_evidence(artifact_root: Path, revision: str) -> Path:
    """Require evidence from the completed real QEMU cases, not a green job alone."""
    if not re.fullmatch(r"[0-9a-f]{40}", revision):
        raise AssertionError("G4 requires the exact checkout revision")
    runs = [path for path in artifact_root.glob("run-*") if path.is_dir()]
    if len(runs) != 1:
        raise AssertionError("G4 requires one fresh full desktop matrix output directory")
    run, = runs
    receipt = run / "g4-acceptance.json"
    if receipt.exists():
        raise AssertionError("G4 receipt already exists")
    filenames = []

    def retained(filename: str) -> bytes:
        content = (run / filename).read_bytes()
        if not content:
            raise AssertionError(f"empty G4 evidence: {filename}")
        filenames.append(filename)
        return content

    for boot_index in range(2):
        prefix = f"desktop-{boot_index}"
        output = retained(f"{prefix}.serial.log")
        lines = output.replace(b"\r", b"").split(b"\n")[:-1]
        if lines.count(READY.encode()) != 1:
            raise AssertionError("G4 boot is missing its distinct-role readiness")
        startup = lines[:lines.index(READY.encode())]
        if any(startup.count(marker) != count for marker, count in zip(G4_ROLE_DENIALS, (1, 2, 1))):
            raise AssertionError("G4 boot is missing a distinct-role authority denial")
        verify_pixel_startup(b"\n".join(startup) + b"\n")
        cost = json.loads(retained(f"{prefix}-startup-cost.json"))
        image_name = f"{prefix}-initial.ppm"
        retained(image_name)
        geometry = parse_ppm(run / image_name)[:2]
        verify_retained_startup_cost(cost, output, geometry)

    def recovery_case(name: str) -> tuple[bytes, str, int]:
        output = retained(f"{name}.serial.log")
        debug = retained(f"{name}-debugger.log").decode("utf-8")
        boundaries = re.findall(r"^G4 fault serial boundary: ([1-9][0-9]*)$", debug, re.MULTILINE)
        if len(boundaries) != 1:
            raise AssertionError("G4 recovery lacks a unique observed serial boundary")
        return output, debug, int(boundaries[0])

    prefix = "transient-compositor"
    output, debug, boundary = recovery_case(prefix)
    verify_transient_restart(output, boundary)
    identities = re.findall(r"^G4 process roots PID1 PID2 PID3 PID4: (0x[0-9a-f]+) (0x[0-9a-f]+) (0x[0-9a-f]+) (0x[0-9a-f]+)$",
                            debug, re.MULTILINE)
    if len(identities) != 1:
        raise AssertionError("G4 requires one stopped-guest address-space separation receipt")
    roots = tuple(int(root, 16) for root in identities[0])
    if len(set(roots)) != 4 or any(not 0 < root < 1 << 52 or root % 4096 for root in roots):
        raise AssertionError("G4 receipt has invalid or shared address-space roots")
    for image in ("private-staging", "restarted", "capture-cancelled", "saved-readback"):
        retained(f"{prefix}-{image}.ppm")

    for mode in ("load", "unready", "repeat"):
        output, _, boundary = recovery_case(f"{prefix}-{mode}")
        verify_replacement_failure(output, boundary, mode)

    receipt.write_text(json.dumps({"schema": 1, "gate": "G4", "revision": revision,
                                   "evidence": filenames}, indent=2) + "\n", encoding="utf-8")
    return receipt


G5_KEYBOARD_LOSS = "IndianOS user: desktop input loss invalidated pending Terminal command"
G5_FRESH_READ = "IndianOS user: R051 Terminal readback: HELLO INDIANOS"


def i8042_status(response: str) -> int:
    hits = re.findall(r"^portb\[0x0064\] = 0x([0-9a-fA-F]{2})\s*$",
                      response.replace("\r", ""), re.MULTILINE)
    if len(hits) != 1:
        raise AssertionError("cannot establish QEMU i8042 status: " + repr(response[-400:]))
    return int(hits[0], 16)


def wait_i8042_idle(session: QemuSession) -> None:
    deadline = time.monotonic() + 5
    while i8042_status(session.hmp("i /b 0x64")) & 3:
        if time.monotonic() >= deadline:
            raise AssertionError("QEMU i8042 did not drain its controller buffers")
        session.drain_serial(0.08)


def i8042_loss_fixture(session: QemuSession, aux: bool) -> None:
    # D2/D3 enqueue test bytes on the emulated controller's keyboard/AUX
    # output buffer. The production ISR still owns the read and receives the
    # normal status/routing; do not write guest memory or use guest COM1.
    command, payload = (0xd3, (0x49, 0, 0)) if aux else (0xd2, (0xff,))
    wait_i8042_idle(session)
    for byte in payload:
        session.hmp(f"o /b 0x64 {command:#x}")
        session.hmp(f"o /b 0x60 {byte:#x}")
        wait_i8042_idle(session)


def verify_g5_suppression(output: bytes, start: int, end: int, forbidden: tuple[bytes, ...]) -> None:
    if not 0 <= start < end <= len(output):
        raise AssertionError("missing bounded live G5 suppression interval")
    if any(marker in output[start:end] for marker in forbidden):
        raise AssertionError("discarded PS/2 input reached the desktop")


def verify_g5_keyboard_rearm(output: bytes, stale: int, delimiter: int) -> None:
    # A correctly discarded suffix can leave no serial bytes at all before
    # Enter. Use the fresh Enter acknowledgement as the positive end fence.
    if not 0 <= stale <= delimiter < len(output):
        raise AssertionError("missing bounded live G5 keyboard rearm interval")
    ack = ("IndianOS user: " + ACK).encode()
    matches = tuple(re.finditer(rb"^" + re.escape(ack) + rb"\r?\n",
                                output[stale:], re.MULTILINE))
    if (len(matches) != 1 or stale + matches[0].start() < delimiter or
            output[stale:].count(ACK.encode()) != 1):
        raise AssertionError("stale keyboard input leaked or Enter failed to rearm input")


def await_launcher_close_redraw(session: QemuSession, since: int) -> None:
    # Init first acknowledges the launcher key, then submits its normal
    # presentation before reading the next input. Drain that complete frame
    # before taking the byte offset for a new physical pointer receipt.
    closed = b"IndianOS user: R031.1 application launcher CLOSED"
    session.until(closed.decode(), 20, since=since)
    start = session.output.index(closed, since)
    session.until("\n", 20, since=start + len(closed))
    end = session.output.index(b"\n", start + len(closed))
    line_start = session.output.rfind(b"\n", 0, start) + 1
    if bytes(session.output[line_start:end]).rstrip(b"\r") != closed:
        raise AssertionError("launcher close receipt is not an exact serial line")
    boundary = end + 1
    session.until(FRAME_PUBLISHED.decode(), 20, since=boundary)
    publication = session.output.index(FRAME_PUBLISHED, boundary)
    session.until("\n", 20, since=publication + len(FRAME_PUBLISHED))
    end = session.output.index(b"\n", publication + len(FRAME_PUBLISHED)) + 1
    verify_frame_publication(bytes(session.output[:end]), boundary)


def g5_irq_recovery_boot(qemu: str, iso: Path, ovmf: Path, disk: Path,
                         folder: Path, revision: str) -> None:
    name = "g5-irq-recovery"
    original = disk.read_bytes()
    process, sock, session = spawn(qemu, iso, ovmf, disk, folder, name)
    try:
        session.until(READY, 65)
        session.until("R031.9 real file and directory contents rendered into Files window", 20)
        initial = session.shot(folder / "g5-initial.ppm")
        check_two_windows(initial)
        verify_text_pixels(initial, "files-note", "HELLO INDIANOS")
        width, height = initial[:2]
        # Prove the titlebar is genuinely captured before inducing loss.
        origin, held = (100, 90), (130, 106)
        ingress = len(session.output)
        acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
        physical_focus(session, (width // 2, height // 2), origin, "Files")
        pointer_button(session, origin, 1)
        move_pointer(session, origin, held, 1)
        before = session.shot(folder / "g5-mouse-captured.ppm")
        verify_text_pixels(before, "files-note", "HELLO INDIANOS", (30, 16))
        verify_irq_ingress(bytes(session.output), ingress)

        # No mouse-up was sent. The reject-on-overflow path must publish a
        # zero-motion release from the real auxiliary ingress instead.
        mouse_fault = len(session.output)
        i8042_loss_fixture(session, aux=True)
        await_pointer(session, *held, 0, mouse_fault)
        released = session.shot(folder / "g5-mouse-cancelled.ppm")
        verify_text_pixels(released, "files-note", "HELLO INDIANOS", (30, 16))

        # The physical left button is still held. Deliver separate movements,
        # wait for the controller to drain, and fence with live keyboard UI
        # responses. Neither movement may be forwarded as a pointer event.
        quarantine = len(session.output)
        for dx, dy in ((20, 8), (17, 9)):
            session.hmp(f"mouse_move {dx} {dy}")
            session.drain_serial(0.2)
            wait_i8042_idle(session)
        acknowledged_key(session, "a", "R031.1 application launcher OPEN")
        closed = acknowledged_key(session, "a", "R031.1 application launcher CLOSED")
        await_launcher_close_redraw(session, closed)
        ignored = settled_frame(session, folder / "g5-mouse-quarantined.ppm")
        verify_g5_suppression(bytes(session.output), quarantine, len(session.output),
                              (b"desktop physical pointer",))
        verify_text_pixels(ignored, "files-note", "HELLO INDIANOS", (30, 16))

        session.hmp("mouse_button 0")  # recovery delimiter; discarded, not replayed
        session.drain_serial(0.2)
        wait_i8042_idle(session)
        pointer_button(session, held, 1)
        move_pointer(session, held, origin, 1)
        pointer_button(session, origin, 0)
        fresh = session.shot(folder / "g5-mouse-fresh-files.ppm")
        verify_text_pixels(fresh, "files-note", "HELLO INDIANOS")
        physical_focus(session, origin, (width - 100, height - 150), "Terminal")

        # An interrupted write would change a visible persisted note if its
        # suffix slipped through. Enter ends keyboard quarantine; then a
        # newly typed command must present the original bytes in both apps.
        acknowledged_key(session, "ret")
        type_command(session, "write bad")
        key_fault = len(session.output)
        i8042_loss_fixture(session, aux=False)
        session.until(G5_KEYBOARD_LOSS, 20, since=key_fault)
        session.drain_serial(0.1)
        exact_terminal_line(bytes(session.output), key_fault, G5_KEYBOARD_LOSS)
        stale = len(session.output)
        session.hmp("sendkey z 80")
        session.drain_serial(0.2)
        wait_i8042_idle(session)
        delimiter = acknowledged_key(session, "ret")
        session.drain_serial(0.1)
        verify_g5_keyboard_rearm(bytes(session.output), stale, delimiter)
        if COMMITTED.encode() in session.output[key_fault:]:
            raise AssertionError("the interrupted command mutated the Files note")
        cancelled = session.shot(folder / "g5-key-cancelled.ppm")
        verify_text_pixels(cancelled, "terminal", "INVALID COMMAND")
        verify_text_pixels(cancelled, "files-note", "HELLO INDIANOS")
        type_command(session, "cat")
        submitted = acknowledged_key(session, "ret")
        session.until(G5_FRESH_READ, 20, since=submitted)
        session.drain_serial(0.1)
        exact_terminal_line(bytes(session.output), submitted, G5_FRESH_READ)
        recovered = session.shot(folder / "g5-key-fresh-readback.ppm")
        verify_text_pixels(recovered, "terminal", "HELLO INDIANOS")
        verify_text_pixels(recovered, "files-note", "HELLO INDIANOS")
    finally:
        close(process, sock, session, folder / f"{name}.serial.log")

    if disk.read_bytes() != original:
        raise AssertionError("G5 read-only qualification changed disposable media")
    # Write only after every live assertion and artifact capture succeeded.
    names = (f"{name}.serial.log", "g5-mouse-captured.ppm", "g5-mouse-cancelled.ppm",
             "g5-mouse-quarantined.ppm", "g5-mouse-fresh-files.ppm",
             "g5-key-cancelled.ppm", "g5-key-fresh-readback.ppm")
    contents = {filename: (folder / filename).read_bytes() for filename in names}
    if not all(contents.values()):
        raise AssertionError("missing retained G5 evidence")
    (folder / "g5-receipt.json").write_text(json.dumps({
        "schema": 1, "gate": "G5", "revision": revision,
        "faults": ["i8042-aux-overflow", "i8042-keyboard-overrun"],
        "sha256": {filename: hashlib.sha256(data).hexdigest() for filename, data in contents.items()},
    }, indent=2) + "\n")
    print("G5 PASS: live production PS/2 mouse and keyboard loss, quarantine and visible recovery", flush=True)



def preview_parallel_budget(affinity: int, cpu_limits: list[str], available_kib: int) -> bool:
    """Reserve at least one effective CPU for the runner and capture work."""
    if affinity < 3 or available_kib < 2 * 1024 * 1024:
        return False
    try:
        for value in cpu_limits:
            quota, period = value.split()
            period = int(period)
            if period <= 0 or (quota != "max" and int(quota) < 3 * period):
                return False
    except (ValueError, TypeError):
        return False
    return True


def can_parallel_preview_repeat() -> bool:
    # Linux runner-specific, conservative resource admission. Unknown
    # availability keeps the original sequential path, not fewer tests.
    try:
        affinity = len(os.sched_getaffinity(0))
        available_kib = int(next(line.split()[1] for line in
                                 Path("/proc/meminfo").read_text().splitlines()
                                 if line.startswith("MemAvailable:")))
        member = next(line[3:] for line in Path("/proc/self/cgroup").read_text().splitlines()
                      if line.startswith("0::"))
        relative = Path(member.lstrip("/"))
        if ".." in relative.parts:
            return False
        root = Path("/sys/fs/cgroup")
        path = root / relative
        if not path.is_dir():
            return False
        limits = []
        for group in (path, *path.parents):
            if group != root and root not in group.parents:
                break
            limit = group / "cpu.max"
            if limit.is_file():
                limits.append(limit.read_text())
            if group == root:
                break
        return preview_parallel_budget(affinity, limits, available_kib)
    except (AttributeError, OSError, StopIteration, ValueError, IndexError):
        return False


def timed_phase(label: str, operation, *args):
    """Report host wall time for this exact invocation without inferring guest success.

    Existing guest checks and completion receipts remain authoritative. Start
    markers also expose the running phase while the long CI step is incomplete.
    """
    began = time.monotonic()
    print(f"Desktop phase START {label}", flush=True)
    try:
        result = operation(*args)
    except BaseException:
        print(f"Desktop phase FAIL {label}: {time.monotonic() - began:.2f}s", flush=True)
        raise
    print(f"Desktop phase DONE {label}: {time.monotonic() - began:.2f}s", flush=True)
    return result


def primary_healthy_boots(qemu: str, iso: Path, ovmf: Path, disk: Path,
                          artifacts: Path, original: bytes) -> None:
    # The persistence pair MUST stay together and sequential on one disk.
    for index in (0, 1):
        before = disk.read_bytes()
        timed_phase(f"primary-persistence-boot-{index+1}", boot,
                    qemu, iso, ovmf, disk, artifacts, index)
        verify_guard(original, disk.read_bytes())
        if index == 1 and disk.read_bytes() != before:
            raise AssertionError("read-only reboot commands changed persistent storage")


def native_preview_repeat(qemu: str, iso: Path, ovmf: Path, disk: Path,
                          repeated: Path, original: bytes) -> None:
    # Identical full healthy boot, not a shortened test or failure retry.
    if disk.read_bytes() != original:
        raise AssertionError("native preview repeat requires fresh selected storage")
    timed_phase("independent-preview-boot", boot, qemu, iso, ovmf, disk, repeated, 0)
    verify_guard(original, disk.read_bytes())


def preview_repeat_worker(qemu: str, iso: Path, ovmf: Path, disk: Path,
                          repeated: Path, original: bytes, log: Path,
                          content_fixture_tool: Path | None = None,
                          content_artifacts: Path | None = None) -> None:
    # The second process has private serial/monitor sockets, screenshots,
    # disk and log. Keep its exact receipt lines separate until it finishes,
    # preserving the existing combined workflow's grep-based evidence.
    with log.open("x", buffering=1, encoding="utf8") as stream:
        with contextlib.redirect_stdout(stream), contextlib.redirect_stderr(stream):
            try:
                began = time.monotonic()
                native_preview_repeat(qemu, iso, ovmf, disk, repeated, original)
                print(f"Independent native preview repeat elapsed: {time.monotonic()-began:.2f}s", flush=True)
                print("Independent native preview repeat PASS", flush=True)
                if content_fixture_tool is not None:
                    # The content-limit suite allocates its own fresh selected
                    # volume; it never uses either healthy persistence disk.
                    if content_artifacts is None:
                        raise AssertionError("Missing independent Notes evidence destination")
                    timed_phase("notes-content-limits",notes_content_limits_boot,
                                qemu,iso,ovmf,content_fixture_tool,original,content_artifacts)
                    print("Independent Notes content limits PASS",flush=True)
            except Exception:
                traceback.print_exc()
                raise SystemExit(1)


def healthy_desktop_boots(qemu: str, iso: Path, ovmf: Path, disk: Path,
                          artifacts: Path, original: bytes, parallel: bool,
                          content_fixture_tool: Path | None = None) -> None:
    """Preserve all required boots; only independent timing may change."""

    repeated = artifacts / "native-preview-repeat"
    if not parallel:
        primary_healthy_boots(qemu, iso, ovmf, disk, artifacts, original)
        disk.write_bytes(original)
        repeated.mkdir()
        native_preview_repeat(qemu, iso, ovmf, disk, repeated, original)
        if content_fixture_tool is not None:
            timed_phase("notes-content-limits",notes_content_limits_boot,
                        qemu,iso,ovmf,content_fixture_tool,original,artifacts)
        return

    repeated.mkdir()
    repeat_disk = disk.with_name("native-preview-repeat.raw")
    # Exclusive creation guarantees the repeat never aliases the persistence
    # pair, golden input, or a pre-existing volume.
    with repeat_disk.open("xb") as output:
        output.write(original)
    log = repeated / "parallel-guest.log"
    process = multiprocessing.get_context("spawn").Process(
        target=preview_repeat_worker,
        args=(qemu, iso, ovmf, repeat_disk, repeated, original, log,
              content_fixture_tool, artifacts if content_fixture_tool is not None else None),
        name="indianos-native-preview-repeat",
    )
    process.start()
    primary_error = None
    try:
        primary_healthy_boots(qemu, iso, ovmf, disk, artifacts, original)
    except Exception as error:
        primary_error = error
    finally:
        # Never substitute a sequential retry after a guest failure. Retain
        # both independent results and fail the original required step if
        # either one fails. All remaining recovery scenarios start afterward.
        process.join()
        if log.is_file():
            print(log.read_text(encoding="utf8", errors="replace"), end="", flush=True)
    if primary_error is not None:
        if process.exitcode != 0:
            raise AssertionError(f"Primary desktop and independent preview repeat both failed: {process.exitcode}") from primary_error
        raise primary_error
    if process.exitcode != 0:
        raise AssertionError(f"Independent native preview repeat failed: {process.exitcode}")
    if not log.is_file() or log.read_text(encoding="utf8", errors="replace").splitlines().count(
            "Independent native preview repeat PASS") != 1:
        raise AssertionError("Independent native preview repeat lacks one fresh completion receipt")
    if content_fixture_tool is not None and log.read_text(encoding="utf8",errors="replace").splitlines().count(
            "Independent Notes content limits PASS")!=1:
        raise AssertionError("Independent Notes content limits lacks one fresh completion receipt")
    verify_guard(original, repeat_disk.read_bytes())


def isolated_preview_and_content(qemu: str, iso: Path, ovmf: Path, disk: Path,
                                 artifacts: Path, original: bytes, fixture_tool: Path) -> None:
    """Same independent full repeat and content-limit matrix, on a separate runner."""
    repeated = artifacts / "native-preview-repeat"
    repeated.mkdir()
    native_preview_repeat(qemu, iso, ovmf, disk, repeated, original)
    print("Independent native preview repeat PASS", flush=True)
    timed_phase("notes-content-limits", notes_content_limits_boot,
                qemu, iso, ovmf, fixture_tool, original, artifacts)
    print("Independent Notes content limits PASS", flush=True)


def larger_document_worker(qemu: str, iso: Path, ovmf: Path, fixture_tool: Path,
                           original: bytes, artifacts: Path, revision: str,
                           viewport: tuple[int,int], log: Path) -> None:
    # Two distinct suites each allocate their own fresh temporary selected
    # disk and sockets. Their screenshot and manifest prefixes never overlap.
    with log.open("x", buffering=1, encoding="utf8") as stream:
        with contextlib.redirect_stdout(stream), contextlib.redirect_stderr(stream):
            try:
                timed_phase("larger-document-cold-boots",larger_document_cold_boots,
                            qemu,iso,ovmf,fixture_tool,original,artifacts,revision,viewport)
                print("Independent larger document suite PASS",flush=True)
            except Exception:
                traceback.print_exc()
                raise SystemExit(1)


def native_document_cold_boots(qemu: str, iso: Path, ovmf: Path, fixture_tool: Path,
                               original: bytes, artifacts: Path, revision: str,
                               viewport: tuple[int,int], parallel: bool) -> None:
    """Preserve both required cold-boot suite bodies; overlap only their timing."""
    common=(qemu,iso,ovmf,fixture_tool,original,artifacts,revision,viewport)
    longer_manifest=artifacts/"longer-document-manifest.json"
    larger_manifest=artifacts/"larger-document-manifest.json"
    if longer_manifest.exists() or larger_manifest.exists():
        raise AssertionError("Document suites require fresh evidence names")
    if not parallel:
        timed_phase("longer-document-cold-boots",longer_document_cold_boots,*common)
        timed_phase("larger-document-cold-boots",larger_document_cold_boots,*common)
    else:
        log=artifacts/"parallel-larger-document.log"
        process=multiprocessing.get_context("spawn").Process(
            target=larger_document_worker,args=(*common,log),
            name="indianos-native-larger-document",
        )
        process.start()
        primary_error=None
        try:
            timed_phase("longer-document-cold-boots",longer_document_cold_boots,*common)
        except Exception as error:
            primary_error=error
        finally:
            process.join()
            if log.is_file():
                print(log.read_text(encoding="utf8",errors="replace"),end="",flush=True)
        if primary_error is not None:
            if process.exitcode!=0:
                raise AssertionError(f"Both native document suites failed: {process.exitcode}") from primary_error
            raise primary_error
        if process.exitcode!=0:
            raise AssertionError(f"Independent larger document suite failed: {process.exitcode}")
        if not log.is_file() or log.read_text(encoding="utf8",errors="replace").splitlines().count(
                "Independent larger document suite PASS")!=1:
            raise AssertionError("Independent larger document suite has no fresh completion")
    # The workflow independently verifies exact revision, viewport, disk
    # readback and indexed frame hashes/pixels from BOTH manifests afterwards.
    if not longer_manifest.is_file() or not larger_manifest.is_file():
        raise AssertionError("Both independent document manifests are required")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--iso", type=Path, required=True)
    parser.add_argument("--disk", type=Path, required=True, help="preprovisioned golden fixture; never modified")
    parser.add_argument("--qemu", required=True)
    parser.add_argument("--ovmf", type=Path, required=True)
    parser.add_argument("--artifact-dir", type=Path, required=True)
    parser.add_argument("--xorriso", default="xorriso")
    parser.add_argument("--nm", default="nm")
    parser.add_argument("--fixture-tool", type=Path,
                        default=Path("tools/rust/target/release/indianos-desktop-fixture"),
                        help="actual COW writer for checksummed namespace rejection media")
    parser.add_argument("--shutdown-fixture", type=Path,
                        help="compositor ELF that withholds STOPPED after a durable shutdown")
    parser.add_argument("--parallel-preview-repeat", action="store_true",
                        help="overlap the independent full preview repeat when the runner has spare resources")
    parser.add_argument("--unready-compositor-only", action="store_true",
                        help="run the standalone strict G3 unready-compositor diagnostic")
    parser.add_argument("--g5-irq-recovery-revision",
                        help="run only G5 loss/recovery on the exact checkout revision")
    parser.add_argument("--longer-document-revision",
                        help="Run only the separate longer-document cold boot journey at the exact revision")
    parser.add_argument("--longer-document-viewport",choices=("640x480","1280x800"))
    parser.add_argument("--parallel-document-boots",action="store_true",
                        help="overlap the independent 40-byte and 256-byte cold-boot suites when resources permit")
    split = parser.add_mutually_exclusive_group()
    split.add_argument("--separate-primary-revision",
                       help="Run full persistence pair and fault matrix; independent preview/content is required in a distinct CI lane")
    split.add_argument("--independent-preview-revision",
                       help="Run the unchanged full preview repeat and content limits on a distinct exact-revision runner")
    args = parser.parse_args()
    split_revision = args.separate_primary_revision or args.independent_preview_revision
    if split_revision is not None:
        if (args.unready_compositor_only or args.g5_irq_recovery_revision is not None
                or args.longer_document_revision is not None or args.longer_document_viewport is not None
                or args.parallel_document_boots or args.parallel_preview_repeat
                or not re.fullmatch(r"[0-9a-f]{40}", split_revision)
                or subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() != split_revision):
            parser.error("Split desktop qualification requires an exclusive exact checkout revision")
        if (args.separate_primary_revision is not None) != (args.shutdown_fixture is not None):
            parser.error("Split primary requires its shutdown fixture; independent preview does not accept one")
    revision = args.g5_irq_recovery_revision
    longer_revision=args.longer_document_revision
    if longer_revision is not None:
        if (args.unready_compositor_only or revision is not None or args.parallel_preview_repeat
                or args.longer_document_viewport is None or not re.fullmatch(r"[0-9a-f]{40}",longer_revision)
                or subprocess.check_output(["git","rev-parse","HEAD"],text=True).strip()!=longer_revision):
            parser.error("Longer document qualification requires an exclusive exact revision and viewport")
    elif args.longer_document_viewport is not None:
        parser.error("Longer document viewport requires its exclusive revision")
    if args.parallel_document_boots and longer_revision is None:
        parser.error("parallel document boots requires the exclusive exact document revision")
    if args.parallel_preview_repeat and (args.unready_compositor_only or revision is not None):
        parser.error("parallel preview repeat requires the full normal desktop journey")
    if revision is not None and (args.unready_compositor_only or not re.fullmatch(r"[0-9a-f]{40}", revision)
                                 or subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() != revision):
        parser.error("G5 requires an exclusive diagnostic at the exact checkout revision")
    if args.shutdown_fixture is not None and not args.shutdown_fixture.is_file():
        parser.error(f"missing artifact {args.shutdown_fixture}")
    required = (args.iso, args.disk, args.ovmf)
    if not args.unready_compositor_only and revision is None:
        required += (args.fixture_tool,)
    for path in required:
        if not path.is_file():
            parser.error(f"missing artifact {path}")
    args.artifact_dir.mkdir(parents=True, exist_ok=True)
    # New artifact paths prevent prior runs from satisfying screenshot checks.
    artifacts = Path(tempfile.mkdtemp(prefix="run-", dir=args.artifact_dir)).resolve()
    print(f"Retaining normal desktop evidence in {artifacts}", flush=True)
    original = args.disk.read_bytes()
    verify_guard(original, original)
    # Keep logs and screenshots, but temporary mutable storage stays disposable.
    with tempfile.TemporaryDirectory(prefix="normal-desktop-disk-") as temporary:
        disk = Path(temporary) / "selected.raw"
        shutil.copyfile(args.disk, disk)
        if args.unready_compositor_only:
            unready_compositor_diagnostic(args.qemu, args.iso.resolve(), args.ovmf.resolve(),
                                          disk, artifacts, Path(temporary), args.xorriso)
            return
        if revision is not None:
            g5_irq_recovery_boot(args.qemu, args.iso.resolve(), args.ovmf.resolve(), disk, artifacts, revision)
            return
        if longer_revision is not None:
            viewport=tuple(map(int,args.longer_document_viewport.split("x")))
            parallel=args.parallel_document_boots and can_parallel_preview_repeat()
            print("Native document schedule: "+("parallel independent suites" if parallel else "sequential"),flush=True)
            native_document_cold_boots(args.qemu,args.iso.resolve(),args.ovmf.resolve(),
                                      args.fixture_tool.resolve(),original,artifacts,
                                      longer_revision,viewport,parallel)
            return
        if args.independent_preview_revision is not None:
            isolated_preview_and_content(args.qemu, args.iso.resolve(), args.ovmf.resolve(),
                                         disk, artifacts, original, args.fixture_tool.resolve())
            return
        # The shutdown fixture used to fail only after hours of physical
        # desktop testing. Start it with the untouched selected-volume
        # fixture; the same generator retains every remaining fault case.
        service_faults = begin_service_fault_matrix(
            args.qemu, args.iso.resolve(), args.ovmf.resolve(), disk,
            artifacts, Path(temporary), args.xorriso, args.shutdown_fixture)
        # A guest-only read/unlock retirement escaped host model tests.
        # Preserve the independent full repeat, including its own disk and
        # screenshots, regardless of scheduling. Only overlap it when an
        # explicitly opted-in runner has spare CPU and memory.
        if args.separate_primary_revision is not None:
            print("Healthy desktop schedule: same-disk persistence pair; independent preview/content required in separate CI lane", flush=True)
            timed_phase("primary-persistence-pair", primary_healthy_boots,
                        args.qemu, args.iso.resolve(), args.ovmf.resolve(), disk, artifacts, original)
        else:
            parallel = args.parallel_preview_repeat and can_parallel_preview_repeat()
            print("Healthy desktop schedule: " + ("independent preview repeat parallel" if parallel
                                                  else "sequential"), flush=True)
            timed_phase("healthy-repeat-and-content",healthy_desktop_boots,args.qemu,args.iso.resolve(),args.ovmf.resolve(),
                        disk,artifacts,original,parallel,args.fixture_tool.resolve())
        disk.write_bytes(original)
        timed_phase("abrupt-reboot", abrupt_reboot, args.qemu, args.iso.resolve(), args.ovmf.resolve(), disk, artifacts)
        disk.write_bytes(original)
        timed_phase("interrupted-publication", interrupted_publication, args.qemu, args.iso.resolve(), args.ovmf.resolve(), disk,
                                artifacts, args.xorriso, args.nm)
        disk.write_bytes(original)
        timed_phase("shared-read-lease", shared_read_lease_boots, args.qemu, args.iso.resolve(), args.ovmf.resolve(), disk, artifacts)
        disk.write_bytes(original)
        timed_phase("transient-compositor", transient_service_boot, args.qemu, args.iso.resolve(), args.ovmf.resolve(), disk,
                               artifacts, args.xorriso, args.nm)
        for failure in ("load", "unready", "repeat"):
            disk.write_bytes(original)
            timed_phase(f"transient-compositor-{failure}", transient_service_boot, args.qemu, args.iso.resolve(), args.ovmf.resolve(), disk,
                                   artifacts, args.xorriso, args.nm, failure)
        timed_phase("rejected-namespaces", rejected_namespaces, args.qemu, args.iso.resolve(), args.ovmf.resolve(),
                            args.fixture_tool.resolve(), original, artifacts)
        timed_phase("rejected-partitions", rejected_partitions, args.qemu, args.iso.resolve(), args.ovmf.resolve(),
                            args.fixture_tool.resolve(), artifacts)
        disk.write_bytes(original)
        timed_phase("failed-write", failed_write_boot, args.qemu, args.iso.resolve(), args.ovmf.resolve(), disk, artifacts)
        corrupt = bytearray(original)
        # OVMF can repair one bad GPT header from its valid mirror before the
        # kernel starts. Corrupt both CRCs to test kernel fail-closed admission
        # rather than accidentally exercising firmware's automatic repair.
        for lba in (1, TOTAL - 1):
            corrupt[lba * 512 + 16] ^= 1
        cow = bytearray(original)
        for lba in (START, START + 1):
            cow[lba * 512 + 24] ^= 0x5a
        for name, payload in (("corrupt-gpt", bytes(corrupt)),
                              ("changed-guid", rotate_guid(original)),
                              ("corrupt-cow", bytes(cow))):
            disk.write_bytes(payload)
            timed_phase(name, denied_boot, args.qemu, args.iso.resolve(), args.ovmf.resolve(), disk,
                        artifacts, name)
        disk.write_bytes(original)
        for name, modified, reason in service_faults:
            if name == "shutdown-exhaustion":
                raise AssertionError("Duplicate shutdown fixture in remaining fault matrix")
            elif name == "crashed-compositor":
                timed_phase(name, crashed_service_boot, args.qemu, modified, args.ovmf.resolve(), disk, artifacts)
            elif name.startswith("premature-") or name == "unready-compositor":
                timed_phase(name, unready_service_boot, args.qemu, modified, args.ovmf.resolve(), disk, artifacts, name)
            else:
                timed_phase(name, denied_boot, args.qemu, modified, args.ovmf.resolve(), disk, artifacts, name, reason)
    print("PASS: normal four-service desktop, selected GPT persistence, physical input, guarded shutdown and corruption recovery")


if __name__ == "__main__":
    main()
