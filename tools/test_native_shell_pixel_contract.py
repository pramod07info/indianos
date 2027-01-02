#!/usr/bin/env python3
"""Run the actual native host policy and the guest harness's pixel oracles.

This is early host-only regression evidence, never substituted for QEMU
input, client surfaces, guest frame publication, or storage evidence.
"""
from pathlib import Path
import subprocess
import tempfile
import sys

from test_normal_desktop_qemu import (
    verify_switcher_hover, verify_launcher_hover, verify_dock_hover, verify_dock_tooltip, verify_action_tooltip, verify_wallpaper_profile, verify_large_theme_gallery, verify_large_theme_compare, verify_layout_review_header, verify_map_free, verify_recipe_comparison_swatches, verify_drag_lock_pin,
    verify_text_pixels, verify_hindi_title, verify_hindi_switcher, verify_capacity_decimal, verify_utility_family_large, verify_large_capacity_primary, verify_large_converter_primary, verify_calculator_large, verify_calculator_large_history, verify_calculator_large_memory, verify_large_window_switcher, verify_switcher_cancel_button, verify_large_session, verify_status_pointer_edges, verify_converter_bit_review, verify_converter_duration_review, verify_converter_radix_review, verify_display_preset, verify_large_layout_fields, verify_large_display_fields, verify_large_native_fields,
)
from test_r029_desktop_qemu import parse_ppm, color_at


def verify(output: Path, width: int, height: int) -> None:
    def frame(name):
        image = parse_ppm(output / f"{width}x{height}-{name}.ppm")
        if image[:2] != (width, height):
            raise AssertionError("host shell fixture viewport mismatch")
        return image

    files_before=frame("files-title-before-minimize")
    files_hidden=frame("files-title-minimized")
    files_restored=frame("files-title-restored")
    ww=338 if width==640 else 627
    if color_at(frame("files-title-hover"),ww-7,97)!=bytes((247,159,60)):
        raise AssertionError("Files title hover did not paint its separate cue")
    verify_text_pixels(frame("files-title-hover"),"desktop-active-app","FILES ACTIVE")
    verify_action_tooltip(frame("files-title-hover"),max(8,min(ww-120,width-248)),110,"MINIMIZE FILES")
    if frame("files-title-hover-cleared")!=files_before or frame("files-title-tile-cleared")!=files_before:
        raise AssertionError("Title hover changed the native window or its active state")
    tile=frame("files-title-tile-hover")
    expected=bytes((247,159,60)) if width==1280 else color_at(files_before,ww+17,97)
    if color_at(tile,ww+17,97)!=expected:
        raise AssertionError("Title cue ignored tile availability")
    if width==1280:
        verify_action_tooltip(tile,max(8,min(ww+24-120,width-248)),110,"TILE WINDOWS")
    elif color_at(tile,ww+24-110,116)!=color_at(files_before,ww+24-110,116):
        raise AssertionError("Unavailable tile action displayed a tooltip")
    if color_at(files_before,ww,91)!=bytes((255,255,255)):
        raise AssertionError("Files title minimize glyph missing")
    verify_text_pixels(files_hidden,"desktop-active-app","TERMINAL ACTIVE")
    if color_at(files_hidden,49,76)==color_at(files_before,49,76):
        raise AssertionError("Files minimize did not hide its frame")
    if files_restored!=files_before:
        raise AssertionError("Files Dock restore changed the actual native host frame")
    for name,label in (("drag-axis-free","AXIS FREE"),("drag-axis-x","AXIS X"),("drag-axis-y","AXIS Y"),("drag-axis-free-restored","AXIS FREE")):
        verify_text_pixels(frame(name),"organizer-drag-axis",label)
    for name,position in (("drag-axis-x-edge",(4,76)),("drag-axis-y-edge",(49,49))):
        if color_at(frame(name),*position)!=bytes((255,255,255)):
            raise AssertionError("Constrained drag did not retain its other title coordinate")
    if frame("drag-axis-final")!=frame("drag-axis-baseline"):
        raise AssertionError("Axis-only drag recovery changed original desktop")
    verify_text_pixels(frame("drag-lock-files-on"),"organizer-drag-lock-files-on","FILES LOCKED")
    verify_text_pixels(frame("drag-lock-files-off"),"organizer-drag-lock-files-off","FILES DRAG ON")
    verify_drag_lock_pin(frame("drag-lock-baseline"),frame("drag-lock-pin"),ww)
    if frame("drag-lock-motion-inert")!=frame("drag-lock-pin") or frame("drag-lock-restored")!=frame("drag-lock-baseline"):
        raise AssertionError("Drag lock motion or exact unlock recovery changed desktop")
    for name,label in (("drag-reset-ready","RESET DRAG"),("drag-reset-applied","UNDO RESET"),("drag-reset-undone","RESET DRAG")):
        verify_text_pixels(frame(name),"organizer-drag-reset",label)
    verify_text_pixels(frame("drag-reset-applied"),"organizer-drag-lock-files-off","FILES DRAG ON")
    verify_text_pixels(frame("drag-reset-undone"),"organizer-drag-lock-files-on","FILES LOCKED")
    if frame("drag-reset-final")!=frame("drag-reset-baseline"):
        raise AssertionError("Reset drag preferences moved a client")
    for name in ("drag-settings-default","drag-settings-reset","drag-settings-changed","drag-settings-undone"):
        f=frame(name)
        verify_text_pixels(f,"organizer-title","DRAG SETTINGS")
        changed=name in ("drag-settings-changed","drag-settings-undone")
        expected=(("snap-on","DRAG SNAP ON"),("range","SNAP 16 PX"),("scope","SNAP AREA"),("axis","AXIS X"),("files-locked","FILES LOCKED"),("term-locked","TERM LOCKED")) if changed else (("snap-off","DRAG SNAP OFF"),("range","SNAP 8 PX"),("scope","SNAP BOTH"),("axis","AXIS FREE"),("files-free","FILES DRAG ON"),("term-free","TERM DRAG ON"))
        for field,label in expected:
            verify_text_pixels(f,"drag-settings-"+field,label)
    if frame("drag-settings-final")!=frame("drag-settings-baseline"):
        raise AssertionError("Consolidated preferences failed exact baseline recovery")
    result=frame("visibility-command-result")
    verify_text_pixels(result,"palette-visibility-result","WINDOW VISIBILITY")
    verify_text_pixels(result,"palette-count","1 RESULTS  1/1 ")
    view=frame("visibility-command-open")
    verify_text_pixels(view,"organizer-title","WINDOW VISIBILITY")
    verify_text_pixels(view,"organizer-visibility-files-state","ACTIVE")
    verify_text_pixels(view,"organizer-visibility-term-state","VISIBLE")
    for name,files_state,term_state in (("visibility-open","ACTIVE","VISIBLE"),
                                        ("visibility-files-hidden","MINIMIZED","ACTIVE"),
                                        ("visibility-undo","ACTIVE","VISIBLE"),
                                        ("visibility-redo","MINIMIZED","ACTIVE"),
                                        ("visibility-files-restored","ACTIVE","VISIBLE"),
                                        ("visibility-term-hidden","ACTIVE","MINIMIZED"),
                                        ("visibility-both-restored","ACTIVE","VISIBLE")):
        visible=frame(name)
        verify_text_pixels(visible,"organizer-title","WINDOW VISIBILITY")
        verify_text_pixels(visible,"organizer-visibility-files-state",files_state)
        verify_text_pixels(visible,"organizer-visibility-term-state",term_state)
    for name,values in (("visibility-open",("NONE","NONE","NONE","NONE")),
                        ("visibility-files-hidden",("ACTIVE","VISIBLE","NONE","NONE")),
                        ("visibility-undo",("NONE","NONE","MINIMIZED","ACTIVE")),
                        ("visibility-redo",("ACTIVE","VISIBLE","NONE","NONE"))):
        for field,value in zip(("undo-files","undo-term","redo-files","redo-term"),values):
            verify_text_pixels(frame(name),"organizer-visibility-"+field,value)
    verify_text_pixels(frame("visibility-undo"),"organizer-visibility-history-status","VISIBILITY UNDONE")
    verify_text_pixels(frame("visibility-redo"),"organizer-visibility-history-status","VISIBILITY REDONE")
    if frame("visibility-final")!=frame("visibility-baseline"):
        raise AssertionError("Visibility operations failed exact baseline recovery")
    for name in ("drag-snap-off","drag-snap-disabled"):
        verify_text_pixels(frame(name),"organizer-drag-snap-off","DRAG SNAP OFF")
    verify_text_pixels(frame("drag-snap-on"),"organizer-drag-snap-on","DRAG SNAP ON")
    for name,label in (("drag-snap-off","SNAP 8 PX"),("drag-snap-wide","SNAP 16 PX"),
                       ("drag-snap-fine","SNAP 4 PX"),("drag-snap-standard","SNAP 8 PX")):
        verify_text_pixels(frame(name),"organizer-drag-strength",label)
    for name,label in (("drag-scope-both","SNAP BOTH"),("drag-scope-area","SNAP AREA"),
                       ("drag-scope-peer","SNAP PEER"),("drag-scope-restored","SNAP BOTH")):
        verify_text_pixels(frame(name),"organizer-drag-scope",label)
    if color_at(frame("drag-snap-edge"),4,65)!=bytes((255,255,255)):
        raise AssertionError("Host native drag did not snap to legal edge")
    if color_at(frame("drag-snap-restored"),49,76)!=bytes((255,255,255)):
        raise AssertionError("Host native snap undo did not restore original position")
    verify_text_pixels(frame("tour-organizer-lesson"),"help-tour-title","WINDOW ORGANIZER")
    verify_text_pixels(frame("tour-organizer-practice"),"organizer-title","WINDOW ORGANIZER")
    for name in ("tour-organizer-pair-empty","tour-organizer-preview","tour-organizer-cascade"):
        verify_text_pixels(frame(name),"organizer-title","PAIR FIT")
    verify_text_pixels(frame("tour-organizer-pair-empty"),"organizer-pair-files-next","NONE")
    verify_text_pixels(frame("tour-organizer-cascade"),"organizer-pair-status","REVIEW BEFORE APPLY")
    verify_text_pixels(frame("tour-organizer-return"),"help-tour-title","WINDOW ORGANIZER")
    verify_text_pixels(frame("tour-visibility-lesson"),"help-tour-title","WINDOW VISIBILITY")
    verify_text_pixels(frame("tour-visibility-lesson"),"help-tour-progress","13/13 0 READ")
    verify_text_pixels(frame("tour-visibility-lesson"),"desktop-active-app","FILES ACTIVE")
    practice=frame("tour-visibility-practice")
    verify_text_pixels(practice,"organizer-title","WINDOW VISIBILITY")
    verify_text_pixels(practice,"desktop-active-app","FILES ACTIVE")
    verify_text_pixels(practice,"organizer-visibility-files-state","ACTIVE")
    verify_text_pixels(practice,"organizer-visibility-term-state","VISIBLE")
    verify_text_pixels(frame("tour-visibility-return"),"desktop-active-app","FILES ACTIVE")
    verify_text_pixels(frame("tour-visibility-return"),"help-tour-title","WINDOW VISIBILITY")
    verify_text_pixels(frame("tour-visibility-return"),"help-tour-progress","13/13 0 READ")
    for name in ("placement-preview-empty","placement-preview-center","placement-preview-selected","placement-preview-return"):
        f=frame(name)
        verify_text_pixels(f,"organizer-title","PLACEMENT PREVIEW")
        verify_text_pixels(f,"organizer-placement-live","45 X 75")
    empty=frame("placement-preview-empty")
    verify_text_pixels(empty,"organizer-placement-next","NONE")
    verify_text_pixels(empty,"organizer-placement-status","SELECT A PRESET")
    ww=min(max(width*49//100,338),786,width-80)
    wh=min(max(height*50//100,294),822,height-110)
    verify_text_pixels(frame("placement-preview-center"),"organizer-placement-next",f"{(width-ww)//2} X {48+(height-90-wh)//2}")
    for name in ("placement-preview-selected","placement-preview-return"):
        verify_text_pixels(frame(name),"organizer-placement-next",f"{width-ww} X {height-42-wh}")
        verify_text_pixels(frame(name),"organizer-placement-status","REVIEW BEFORE APPLY")
    for name in ("placement-map-empty","placement-map-selected"):
        verify_text_pixels(frame(name),"organizer-title","PLACEMENT MAP")
    verify_text_pixels(frame("placement-map-empty"),"placement-map-empty","NO VALID PROPOSAL")
    origin=(width-ww-36,height-wh-65)
    windows=((45,75,ww,wh,False),(*origin,ww,wh,False))
    moved=((width-ww,height-42-wh,ww,wh,False),windows[1])
    verify_map_free(frame("placement-map-empty-free"),windows,None)
    verify_map_free(frame("placement-map-selected-free"),windows,moved)
    verify_text_pixels(frame("placement-preview-canceled"),"organizer-title","PLACE WINDOW")
    old, rounded = frame("launcher-before"), frame("launcher-soft-panel")
    for tile in (20,120,252,412,528,582):
        if color_at(old,tile,height-34)!=bytes((236,241,253)):
            raise AssertionError("Native dock corner did not retain the dock background")
    if color_at(old,22,height-34)!=bytes((83,65,145)) or color_at(old,122,height-10)!=bytes((255,255,255)):
        raise AssertionError("Rounded dock button or active indicator lost its interior")
    for x in (*range(20, 24), *range(356, 360)):
        if color_at(old, x, height - 225) != color_at(rounded, x, height - 225):
            raise AssertionError("Soft panel rounded corner changed underlying pixels")
    for x in (24, 100, 355):
        if color_at(rounded, x, height - 225) != bytes((155, 171, 204)):
            raise AssertionError("Soft panel border is missing")
    large_query=frame("app-search-large-query")
    verify_large_native_fields(large_query,((42,173,192,"DOCUMENTS"),))
    if any(color_at(large_query,x,height-151)!=bytes((38,53,80)) for x in range(95,98)):
        raise AssertionError("Host large App Search caret did not match pointer stop")
    ww,wh,tx,ty=(338,294,266,121) if width==640 else (627,400,617,335)
    center=f"{(width-ww)//2} X {48+(height-90-wh)//2}"
    live_files="45 X 75";live_term=f"{tx} X {ty}"
    for label in ("focus-layout-empty","focus-layout-terminal-review","focus-layout-terminal-applied",
                  "focus-layout-restored","focus-layout-files-review"):
        verify_text_pixels(frame(label),"organizer-title","FOCUS LAYOUT")
    review=frame("focus-layout-terminal-review")
    for field,value in (("files-live",live_files),("term-live",live_term),("files-next",live_files),
                        ("term-next",center),("files-state","HIDDEN"),("term-state","ACTIVE"),
                        ("status","REVIEW BEFORE APPLY")):
        verify_text_pixels(review,"organizer-focus-"+field,value)
    applied=frame("focus-layout-terminal-applied")
    for field,value in (("term-live",center),("term-next",live_term),("files-state","ACTIVE"),
                        ("term-state","VISIBLE"),("status","SWITCH OR RESTORE")):
        verify_text_pixels(applied,"organizer-focus-"+field,value)
    switch=frame("focus-layout-switch-review")
    for field,value in (("files-live",live_files),("term-live",center),("files-next",center),
                        ("term-next",live_term),("files-state","ACTIVE"),("term-state","HIDDEN"),
                        ("status","REVIEW SWITCH")):
        verify_text_pixels(switch,"organizer-focus-"+field,value)
    switched=frame("focus-layout-switch-applied")
    for field,value in (("files-live",center),("term-live",live_term),("files-next",live_files),
                        ("term-next",live_term),("status","SWITCH OR RESTORE")):
        verify_text_pixels(switched,"organizer-focus-"+field,value)
    restored=frame("focus-layout-restored")
    for field,value in (("files-live",live_files),("term-live",live_term),("files-next","NONE"),
                        ("term-next","NONE"),("status","CHOOSE FOCUS APP")):
        verify_text_pixels(restored,"organizer-focus-"+field,value)
    review=frame("focus-layout-files-review")
    verify_text_pixels(review,"organizer-focus-files-next",center)
    verify_text_pixels(review,"organizer-focus-term-state","HIDDEN")
    verify_text_pixels(frame("focus-layout-cancelled"),"organizer-title","WINDOW ORGANIZER")
    for scenario,fields in [
        ("decimal-mode-open",(("title","DECIMAL CALC"),("first","NONE"),("value","0"))),
        ("decimal-mode-exact",(("value","0.3"),("status","RESULT"))),
        ("decimal-mode-truncated",(("value","2.333"),("status","RESULT TRUNCATED"))),
    ]:
        for field,value in fields:
            verify_text_pixels(frame(scenario),"decimal-calc-"+field,value)
    integer=frame("decimal-mode-integer-return")
    for field,value in (("first","9"),("operator","ADD"),("value","0"),("status","ENTER SECOND NUMBER")):
        verify_text_pixels(integer,"calculator-"+field,value)

    verify_action_tooltip(frame("status-tooltip-hover"),width-248,49,"DESKTOP STATUS")
    verify_text_pixels(frame("status-tooltip-cleared"),"desktop-active-app","FILES ACTIVE")
    if frame("status-tooltip-cleared")!=frame("status-tooltip-before"):
        raise AssertionError("Status tooltip changed persistent desktop state")
    verify_text_pixels(frame("status-tooltip-open"),"status-tray-title","DESKTOP STATUS")
    ready=frame("focus-status-ready")
    verify_text_pixels(ready,"status-tray-title","DESKTOP STATUS")
    verify_text_pixels(ready,"status-tray-detail","FOCUS RESTORE READY",(0,69))
    pin_live=frame("focus-layout-pin-live")
    verify_text_pixels(pin_live,"desktop-active-app","FOCUS TERMINAL")
    stale=frame("focus-layout-pin-stale")
    verify_text_pixels(stale,"desktop-active-app","FLOATING LAYOUT")
    verify_text_pixels(stale,"status-tray-detail","FOCUS REFERENCE STALE",(0,69))
    verify_hindi_title(frame("hindi-files-title"),"FILES",enabled=True)
    verify_hindi_switcher(frame("hindi-window-switcher"),enabled=True)
    verify_hindi_title(frame("hindi-terminal-title"),"TERMINAL",enabled=True)
    verify_hindi_title(frame("hindi-title-restored"),"FILES",enabled=False)
    for name,mode in (("wallpaper-baseline","GRADIENT"),("wallpaper-horizon","HORIZON"),("wallpaper-glow","GLOW")):
        verify_wallpaper_profile(frame(name),mode)
    verify_wallpaper_profile(frame("wallpaper-canceled"),"GRADIENT",style_ui=False)
    verify_launcher_hover(frame("launcher-hover-before"),False)
    verify_launcher_hover(frame("launcher-hover-terminal"),True)
    verify_launcher_hover(frame("launcher-hover-cleared"),False)
    verify_text_pixels(frame("launcher-hover-keyboard-files"),"desktop-active-app","FILES ACTIVE")
    verify_dock_hover(frame("dock-hover-terminal"),True)
    verify_dock_tooltip(frame("dock-hover-terminal"),(252,150),"SWITCH TO TERMINAL")
    for name,tile,label in (("dock-tooltip-active-files",(120,122),"FILES IS ACTIVE"),
        ("dock-tooltip-restore",(252,150),"RESTORE TERMINAL"),("dock-tooltip-apps",(20,90),"OPEN APPS"),
        ("dock-tooltip-settings",(412,110),"DESKTOP SETTINGS"),("dock-tooltip-more",(528,50),"MORE ACTIONS"),
        ("dock-tooltip-windows",(582,50),"WINDOW ORGANIZER")):
        verify_dock_tooltip(frame(name),tile,label)
    verify_dock_tooltip(frame("dock-tooltip-large"),(252,150),"SWITCH TO TERMINAL",large=True)
    verify_dock_hover(frame("dock-hover-cleared"),False)
    if frame("dock-hover-cleared")!=frame("launcher-hover-keyboard-files"):
        raise AssertionError("Dock hover left a persistent frame change")
    verify_large_theme_compare(frame("theme-large-baseline"),False)
    verify_large_theme_compare(frame("theme-large-preview"),True)
    verify_large_theme_compare(frame("theme-large-stopped"),False)
    verify_large_native_fields(frame("style-large-baseline"),((42,254,145,"FOCUS ACCENT"),
        (205,254,145,"WALLPAPER"),(65,231,120,"AMBER"),(205,231,100,"GRADIENT"),(310,231,42,"1/5")))
    for name in ("style-large-horizon","style-large-return"):
        verify_large_native_fields(frame(name),((65,231,120,"MINT"),(205,231,100,"HORIZON"),(310,231,42,"4/5")))
    verify_large_theme_gallery(frame("gallery-large-focus"),False)
    verify_large_theme_gallery(frame("gallery-large-live"),True)
    verify_large_native_fields(frame("gallery-large-return"),((65,231,120,"MINT"),(205,231,100,"HORIZON"),(310,231,42,"4/5")))
    verify_large_native_fields(frame("recipe-large-empty"),((42,254,145,"SLOT A"),(205,254,145,"SLOT B"),(42,231,100,"EMPTY"),(205,231,100,"EMPTY")))
    for name in ("recipe-large-draft","recipe-large-preview","recipe-large-stop"):
        # Slot A holds the actual light/amber state; Slot B holds the dark
        # Focus candidate and the original private mint/Horizon draft.
        f=frame(name)
        ink=bytes((236,246,255)) if name=="recipe-large-preview" else bytes((38,53,80))
        verify_large_native_fields(f,((42,231,100,"LIGHT"),(205,231,100,"DARK")),ink)
        for x,rgb in ((152,(247,159,60)),(315,(105,215,193))):
            if color_at(f,x,height-220)!=bytes(rgb):
                raise AssertionError("Enlarged recipe slot changed its private accent token")
    verify_large_native_fields(frame("recipe-large-recovery"),((42,249,145,"UNDO SLOTS"),(205,249,145,"REDO SLOTS"),
        (66,226,121,"LIGHT"),(66,203,121,"EMPTY"),(205,226,145,"NONE")))
    for name in ("recipe-large-compare","recipe-large-compare-return"):
        verify_large_native_fields(frame(name),((42,249,145,"SLOT A"),(205,249,145,"SLOT B"),(42,226,145,"LIGHT"),(205,226,145,"DARK"),
            (42,180,145,"WALL GRAD"),(205,180,145,"WALL HORIZON"),(42,111,145,"APPLIED"),(205,111,145,"DIFFERS")))
    tokens=frame("recipe-large-tokens")
    for i,(a,b) in enumerate((("DBE7FC","0D152A"),("F6E9F8","0D152A"),("F7F9FF","141E34"),
                             ("ECF1FD","1C2742"),("534191","395099"),("F79F3C","69D7C1"))):
        # Horizon keeps the original palette stops; no state is applied.
        if i==1:b="1B2644"
        verify_large_native_fields(tokens,((162,230-24*i,90,a),(264,230-24*i,90,b)))
    verify_wallpaper_profile(frame("style-large-canceled"),"GRADIENT",style_ui=False)

    verify_text_pixels(frame("tour-start"),"help-tour-progress","1/13 0 READ")
    index=frame("tour-index-second")
    verify_text_pixels(index,"help-tour-index-lesson-4","DESKTOP TOOLS")
    verify_text_pixels(index,"help-tour-index-status-4","NEW")
    for name in ("tour-tools-lesson","tour-tools-return"):
        verify_text_pixels(frame(name),"help-tour-title","DESKTOP TOOLS")
        verify_text_pixels(frame(name),"help-tour-detail","MATH RADIX AND DATA SIZE")
        verify_text_pixels(frame(name),"help-tour-progress","10/13 0 READ")
    verify_text_pixels(frame("tour-tools-catalog"),"settings-title","DESKTOP TOOLS")
    verify_text_pixels(frame("tour-data-size"),"capacity-title","DATA SIZE")
    verify_text_pixels(frame("tour-reset-preview"),"settings-title","RESET TOUR?")
    verify_text_pixels(frame("tour-reset-preview"),"help-tour-detail","10/13 0 READ")
    verify_text_pixels(frame("tour-reset-canceled"),"help-tour-progress","10/13 0 READ")
    verify_text_pixels(frame("tour-reset"),"help-tour-title","APPLICATION LAUNCHER")
    verify_text_pixels(frame("tour-reset"),"help-tour-progress","1/13 0 READ")
    verify_text_pixels(frame("tour-reset-undone"),"help-tour-title","DESKTOP TOOLS")
    verify_text_pixels(frame("tour-reset-undone"),"help-tour-detail","MATH RADIX AND DATA SIZE")
    verify_text_pixels(frame("tour-reset-undone"),"help-tour-progress","10/13 0 READ")
    for name in ("layout-review", "layout-review-return"):
        f = frame(name)
        verify_layout_review_header(f)
        verify_text_pixels(f, "organizer-memory", "NO SAVED POSITIONS")
    saved = frame("empty-saved-map")
    verify_text_pixels(saved, "organizer-title", "SAVED LAYOUT MAP")
    verify_text_pixels(saved, "placement-map-live", "LIVE WINDOWS")
    verify_text_pixels(saved, "placement-map-proposed", "SAVED PROJECTION")
    verify_map_free(frame("empty-saved-map-free"),windows,None)
    for name in ("recipe-comparison", "recipe-comparison-return"):
        f = frame(name)
        verify_text_pixels(f, "appearance-title", "SLOT COMPARE")
        verify_recipe_comparison_swatches(f)
    tokens = frame("recipe-tokens")
    verify_text_pixels(tokens, "appearance-title", "RECIPE TOKENS")
    for side, values in (
        ("a", ("DBE7FC","F6E9F8","F7F9FF","ECF1FD","534191","F79F3C")),
        ("b", ("0D152A","1B2644","141E34","1C2742","395099","F79F3C")),
    ):
        for i,value in enumerate(values):
            verify_text_pixels(tokens, f"recipe-token-{side}-{i}", value)
    delta=frame("contrast-delta")
    verify_text_pixels(delta,"appearance-title","RATIO CHANGES")
    verify_text_pixels(delta,"contrast-delta-header","NEXT MINUS BASE")
    for i,(role,value) in enumerate(zip(("SHELL","DOCK","ACTIVE","INACTIVE","ACTION"),("UP 03.49","UP 02.66","UP 00.26","UP 01.67","DN 00.74"))):
        verify_text_pixels(delta,f"contrast-delta-role-{i}",role)
        verify_text_pixels(delta,f"contrast-delta-value-{i}",value)
        verify_text_pixels(delta,f"contrast-delta-pass-{i}","SAME")
    verify_text_pixels(frame("contrast-delta-return"),"appearance-title","CONTRAST")
    recent = frame("recent-routes")
    verify_text_pixels(recent, "settings-title", "RECENT COMMANDS", (0,-35))
    verify_text_pixels(recent, "search-files", "WINDOW OVERLAP", (0,-85))
    verify_text_pixels(recent, "search-files", "DISPLAY TOOLS", (0,-53))
    for name in ("query-history","query-clear-cancel"):
        verify_text_pixels(frame(name),"settings-title","RECENT QUERIES",(0,-35))
        verify_text_pixels(frame(name),"search-files","LIVE MAP",(0,-85))
        verify_text_pixels(frame(name),"search-files","GRID SPOTLIGHT",(0,-53))
    verify_text_pixels(frame("query-history-summary"),"palette-recent-detail","ALL SMART BEST ALIAS")
    verify_text_pixels(frame("query-recalled"),"search-query","LIVE MAP",(0,-81))
    verify_text_pixels(frame("query-recalled"),"search-files","WINDOW OVERLAP",(0,-85))
    verify_text_pixels(frame("query-undo"),"search-query","HELP",(0,-81))
    verify_text_pixels(frame("query-undo"),"search-files","SHORTCUTS",(0,-85))
    verify_text_pixels(frame("query-clear-confirm"),"settings-title","CLEAR QUERIES?",(0,-35))
    verify_text_pixels(frame("query-clear-confirm"),"palette-review-effect","NO APP OR FILE CHANGES")
    verify_text_pixels(frame("query-cleared"),"palette-recent-detail","NO RECENT QUERIES")
    verify_text_pixels(frame("favorite-preview"), "favorite-toggle", "FAVORITE")
    verify_text_pixels(frame("favorite-added"), "favorite-toggle", "UNFAVORITE")
    for name, first, second in (
        ("favorite-list","DISPLAY TOOLS","WINDOW OVERLAP"),
        ("favorite-priority","WINDOW OVERLAP","DISPLAY TOOLS"),
    ):
        f=frame(name)
        verify_text_pixels(f,"settings-title","FAVORITE COMMANDS",(0,-35))
        verify_text_pixels(f,"search-files",first,(0,-85))
        verify_text_pixels(f,"search-files",second,(0,-53))
    verify_text_pixels(frame("favorite-clear-confirm"),"settings-title","CLEAR FAVORITES?",(0,-35))
    verify_text_pixels(frame("favorite-clear-cancel"),"search-files","WINDOW OVERLAP",(0,-85))
    verify_text_pixels(frame("favorite-cleared"),"palette-recent-detail","NO FAVORITE COMMANDS")
    verify_text_pixels(frame("favorite-undo-preview"),"palette-recent-detail","RESTORE PREVIOUS LIST")
    restored=frame("favorite-undo-restored")
    verify_text_pixels(restored,"search-files","WINDOW OVERLAP",(0,-85))
    verify_text_pixels(restored,"search-files","DISPLAY TOOLS",(0,-53))
    verify_text_pixels(restored,"favorite-undo","NO UNDO")
    tones = frame("screen-tones")
    colors = frame("screen-colors")
    # Same exact title-strip oracle as Home Canvas, including trailing blank cells.
    for f in (tones, colors, frame("screen-pixels"), frame("screen-endpoints")):
        verify_text_pixels(f,"settings-title","SCREEN CHECK")
    channels=frame("screen-pixels")
    verify_text_pixels(channels,"settings-title","COLOR PIXEL ALIGNMENT",(6,29))
    prim=(bytes((255,0,0)),bytes((0,255,0)),bytes((0,0,255)))
    sec=(bytes((0,255,255)),bytes((255,0,255)),bytes((255,255,0)))
    for dy in range(38):
        for x in range(144):
            if color_at(channels,42+x,height-227+dy)!=prim[x%3] or color_at(channels,192+x,height-227+dy)!=sec[(x//2+dy//2)%3]:
                raise AssertionError("host color pixel alignment mismatch")
    for value in range(256):
        if color_at(tones,42+value,height-157)!=bytes((value,)*3):
            raise AssertionError("host grayscale ramp pixel mismatch")
        for channel in range(3):
            expected=bytes(value if i==channel else 0 for i in range(3))
            if color_at(colors,42+value,height-157+5*channel)!=expected:
                raise AssertionError("host primary ramp pixel mismatch")
    ends = frame("screen-endpoints")
    for offset, levels in ((225,(0,1,2,4,8,16)),(173,(239,247,251,253,254,255))):
        for i, value in enumerate(levels):
            if any(color_at(ends,x,height-offset)!=bytes((value,)*3) for x in range(43+50*i,86+50*i)):
                raise AssertionError("host near-endpoint step mismatch")
    preview=frame("calculator-memory-undo-preview")
    verify_text_pixels(preview,"calculator-memory-sub-label","SUB FROM MEM")
    verify_text_pixels(preview,"calculator-memory-register","EMPTY")
    verify_text_pixels(preview,"calculator-memory-current","9")
    verify_text_pixels(preview,"calculator-memory-undo-label","UNDO TO")
    verify_text_pixels(preview,"calculator-memory-undo-value","9")
    restored=frame("calculator-memory-undo")
    verify_text_pixels(restored,"calculator-memory-register","9")
    verify_text_pixels(restored,"calculator-memory-current","9")
    verify_text_pixels(restored,"calculator-memory-status","MEMORY RESTORED")
    redo=frame("calculator-memory-redo-preview")
    verify_text_pixels(redo,"calculator-memory-register","9")
    verify_text_pixels(redo,"calculator-memory-undo-label","REDO TO")
    verify_text_pixels(redo,"calculator-memory-undo-value","EMPTY")
    redone=frame("calculator-memory-redone")
    verify_text_pixels(redone,"calculator-memory-register","EMPTY")
    verify_text_pixels(redone,"calculator-memory-current","9")
    verify_text_pixels(redone,"calculator-memory-status","MEMORY REDONE")
    verify_text_pixels(frame("calculator-memory-undo-again"),"calculator-memory-register","9")
    verify_text_pixels(frame("calculator-memory-clear-again"),"calculator-memory-register","EMPTY")
    for name,value,status in (("calculator-repeat-ready","15","RESULT"),("calculator-repeat-result","18","REPEAT RESULT")):
        f=frame(name)
        verify_text_pixels(f,"calculator-first-label","REPEAT")
        verify_text_pixels(f,"calculator-first","3")
        verify_text_pixels(f,"calculator-operator","ADD")
        verify_text_pixels(f,"calculator-value",value)
        verify_text_pixels(f,"calculator-status",status)
    cleared=frame("calculator-repeat-cleared")
    verify_text_pixels(cleared,"calculator-first-label","FIRST")
    verify_text_pixels(cleared,"calculator-first","NONE")
    verify_text_pixels(cleared,"calculator-value","7")
    verify_text_pixels(cleared,"calculator-status","CHOOSE AN OPERATOR")
    verify_text_pixels(cleared,"calculator-clear-entry","CE")
    for entry in ("key","pointer"):
        f=frame("calculator-clear-entry-"+entry)
        verify_text_pixels(f,"calculator-first","12")
        verify_text_pixels(f,"calculator-operator","ADD")
        verify_text_pixels(f,"calculator-value","0")
        verify_text_pixels(f,"calculator-status","ENTER SECOND NUMBER")
    verify_text_pixels(frame("calculator-clear-entry-result"),"calculator-value","15")
    verify_text_pixels(frame("calculator-cancel-op-ready"),"calculator-clear-entry","UNDO")
    for name in ("calculator-cancel-op-pointer","calculator-cancel-op-key"):
        f=frame(name)
        verify_text_pixels(f,"calculator-first","NONE")
        verify_text_pixels(f,"calculator-value","12")
        verify_text_pixels(f,"calculator-status","OPERATOR CANCELED")
    busy=frame("calculator-cancel-op-busy")
    verify_text_pixels(busy,"calculator-first","12")
    verify_text_pixels(busy,"calculator-value","9")
    summary=frame("calculator-history-summary")
    verify_text_pixels(summary,"settings-title","CALC SUMMARY")
    for field,value in (("count","2"),("min","5"),("max","9"),("total","14")):
        verify_text_pixels(summary,"calculator-summary-"+field,value)
    stats=frame("calculator-history-statistics")
    verify_text_pixels(stats,"settings-title","CALC STATISTICS")
    for i,value in enumerate(("7","0","2","7","0","2")):
        verify_text_pixels(stats,f"calculator-stats-{i}",value)
    verify_text_pixels(frame("calculator-statistics-back"),"settings-title","CALC SUMMARY")
    verify_text_pixels(frame("unit-conversions-search"),"search-files","UNIT CONVERSIONS",(0,-85))
    verify_text_pixels(frame("unit-conversions-opened"),"settings-title","UNIT CONVERTER")
    verify_text_pixels(frame("unit-conversions-edit"),"decimal-calc-title","DECIMAL CALC")
    verify_text_pixels(frame("unit-conversions-edit"),"decimal-calc-unit-entry","UNITS")
    verify_text_pixels(frame("unit-conversions-direct"),"settings-title","UNIT CONVERTER")
    verify_text_pixels(frame("unit-conversions-value"),"unit-review-result","212")
    verify_text_pixels(frame("unit-conversions-return"),"decimal-calc-title","DECIMAL CALC")
    verify_text_pixels(frame("unit-conversions-return"),"decimal-calc-unit-entry","UNITS")
    verify_text_pixels(frame("unit-conversions-return"),"decimal-calc-value","100")
    verify_text_pixels(frame("unit-extra-menu"),"settings-title","ADDITIONAL UNITS")
    for name,forward,reverse in (("grams","3.527","2834.952"),("millilitres","3.381","2957.352"),
                                 ("pressure","1","10000"),("energy","360","27.777")):
        verify_text_pixels(frame("unit-extra-"+name),"unit-review-result",forward)
        verify_text_pixels(frame("unit-extra-"+name+"-reverse"),"unit-review-result",reverse)
    formula=frame("unit-extra-energy-formula")
    verify_text_pixels(formula,"unit-formula-numerator","18")
    verify_text_pixels(formula,"unit-formula-denominator","5")
    verify_text_pixels(frame("unit-extra-input-kept"),"decimal-calc-value","100")
    for name in ("converter-word-halves","converter-word-inert"):
        f=frame(name)
        for offset,label in ((254,"16 BIT WORD HALVES"),(230,"HIGH WORD"),(158,"LOW WORD")):
            verify_text_pixels(f,"converter-byte-order",label,(0,254-offset))
        for offset,label in ((206,"32768"),(182,"8000"),(134,"1"),(110,"1")):
            verify_text_pixels(f,"converter-word-half-value",label,(0,206-offset))
    signed=frame("converter-word-signed")
    verify_text_pixels(signed,"converter-byte-order","SIGNED WORD HALVES")
    for offset,label in ((206,"-32768"),(182,"8000"),(134,"1"),(110,"1")):
        verify_text_pixels(signed,"converter-word-half-value",label,(0,206-offset))
    swapped=frame("converter-swap-preview")
    verify_text_pixels(swapped,"converter-byte-order","SWAP PREVIEW ONLY")
    for offset,label in ((206,"16777344"),(182,"1000080"),(134,"98304"),(110,"18000")):
        verify_text_pixels(swapped,"converter-word-half-value",label,(0,206-offset))
    for name in ("converter-byte-order","converter-word-back","converter-swap-back"):
        verify_text_pixels(frame(name),"settings-title","CONVERTER")

        verify_text_pixels(frame(name),"converter-byte-order","80 00 00 01",(0,52))
    extraction=frame("converter-field-extract-review")
    for offset,label in ((0,"REVIEW EXTRACT"),(23,"CURRENT HEX"),(46,"80000001"),(69,"PROPOSED HEX"),(92,"1")):
        verify_text_pixels(extraction,"converter-bit-edit",label,(0,offset))
    canceled=frame("converter-field-extract-canceled")
    verify_text_pixels(canceled,"converter-bit-range-title","LOW 00 HIGH 30 WIDTH 31",(0,23))
    verify_text_pixels(canceled,"converter-bit-range-value","7FFFFFFF")
    for name,value in (("applied","1"),("undone","80000001"),("redone","1"),("restored","80000001")):
        verify_text_pixels(frame("converter-field-extract-"+name),"converter-bit-edit",value,(0,69))
    for name,label,value in (("undo","UNDO EXTRACT","80000001"),("redo","REDO EXTRACT","1")):
        review=frame("converter-field-extract-"+name)
        verify_text_pixels(review,"converter-bit-edit",label,(0,23))
        verify_text_pixels(review,"converter-bit-edit",value,(0,115))
    for name in ("converter-bit-review","converter-bit-review-inert"):
        verify_converter_bit_review(frame(name),2147483649)
    returned=frame("converter-bit-review-return")
    verify_text_pixels(returned,"converter-binary-hi","1000000000000000")
    verify_text_pixels(returned,"converter-binary-lo","0000000000000001")
    verify_text_pixels(returned,"converter-binary-dec","2147483649")
    for name in ("converter-duration-review","converter-duration-inert"):
        verify_converter_duration_review(frame(name),4294967295)
    for name,heading,result,status in (("overflow","REVIEW ADD","NONE","TOTAL OUT OF RANGE"),
                                       ("subtract","REVIEW SUB","4294967294","READY TO APPLY")):
        review=frame("converter-duration-math-"+name)
        verify_text_pixels(review,"converter-math-heading",heading)
        for i,value in enumerate(("4294967295","1",result)):
            verify_text_pixels(review,"converter-math-value",value,(0,23*i))
        verify_text_pixels(review,"converter-math-status",status)
        verify_text_pixels(review,"converter-math-policy","NO CLOCK READ")
    verify_text_pixels(frame("converter-duration-math-edit-back"),"converter-math-operand-total","1")
    for name,value in (("applied","4294967294"),("undone","4294967295"),("redone","4294967294"),("restored","4294967295")):
        verify_text_pixels(frame("converter-duration-math-"+name),"converter-input",value)
    verify_text_pixels(frame("converter-duration-math-applied"),"converter-status","UNDO TO 4294967295")
    returned=frame("converter-duration-return")
    verify_text_pixels(returned,"converter-input","4294967295")
    verify_text_pixels(returned,"converter-output","1193046H 28M 15S")
    for name,value,status in (("duration-zero-applied","0","UNDO TO 4294967295"),
                              ("duration-zero-undone","4294967295","REDO TO 0"),
                              ("duration-zero-redone","0","UNDO TO 4294967295")):
        f=frame(name)
        verify_text_pixels(f,"converter-input",value)
        verify_text_pixels(f,"converter-status",status)
    for name,value in (("converter-radix-255",255),("converter-radix-inert",255),("converter-radix-max",4294967295)):
        verify_converter_radix_review(frame(name),value)
    verify_text_pixels(frame("converter-radix-return"),"converter-input","255")
    verify_text_pixels(frame("converter-radix-blocked"),"converter-output","NONE")
    verify_text_pixels(frame("converter-radix-blocked"),"converter-status","OUT OF RANGE DEL OR CLR")
    verify_text_pixels(frame("converter-radix-recovered"),"converter-output","FFFFFFFF")
    verify_text_pixels(frame("converter-hex-bases"),"converter-hex-bases","BASES")
    for name in ("converter-hex-all-radices","converter-hex-all-radices-inert"):
        verify_converter_radix_review(frame(name),255)
    for f,v in (("converter-hex-review-return","FF"),("converter-hex-digit-after-review","FFA")):
        verify_text_pixels(frame(f),"converter-input-name","HEX INPUT")
        verify_text_pixels(frame(f),"converter-input",v)

    capacity=frame("capacity-all")
    verify_text_pixels(capacity,"capacity-all-title","ALL UNITS")
    verify_text_pixels(capacity,"capacity-bytes","1099511627899")
    for index,whole in enumerate((1073741824,1048576,1024,1)):
        verify_text_pixels(capacity,f"capacity-all-whole-{index}",str(whole))
        verify_text_pixels(capacity,f"capacity-all-rem-{index}","123")
    verify_text_pixels(capacity,"capacity-transfer","DECIMAL KB TO TB")
    verify_capacity_decimal(frame("capacity-si"),1099511627899)
    verify_switcher_hover(frame("switcher-hover-files"),"files")
    verify_switcher_hover(frame("switcher-hover-cancel"),"cancel")
    if frame("switcher-hover-cleared")!=frame("switcher-hover-before"):
        raise AssertionError("Cleared ordinary hover changed the chooser baseline")
    verify_switcher_hover(frame("switcher-hover-large-files"),"files",large=True)
    if frame("switcher-hover-large-cleared")!=frame("window-switcher-large-labels"):
        raise AssertionError("Cleared enlarged hover changed the chooser baseline")
    verify_large_window_switcher(frame("window-switcher-large-labels"),exact_geometry=True)
    verify_switcher_cancel_button(frame("window-switcher-large-labels"),large=True)
    verify_text_pixels(frame("window-switcher-large-pointer-activated"),"desktop-active-app","TERMINAL ACTIVE")
    for name,page in (("menu","menu"),("confirm","confirm"),("armed","armed"),("disarmed","confirm"),("guide","guide")):
        verify_large_session(frame("session-large-"+name),page)
    if frame("session-large-guide-inert")!=frame("session-large-guide"):
        raise AssertionError("Host guide input changed state")
    verify_utility_family_large(frame("utility-family-large-labels"))
    verify_large_capacity_primary(frame("capacity-large-max-byte-input"),"18446744073709551615","TB","18446744","REM","73709551615")
    verify_large_capacity_primary(frame("capacity-large-reverse-exact"),"2","BYTES","2199023255552","EXACT")
    verify_large_capacity_primary(frame("capacity-large-reverse-si"),"2","BYTES","2000000000000","EXACT")
    verify_calculator_large(frame("calculator-large-overflow"),"FIRST","-2147483648","-1","DIV","NUMBER OUT OF RANGE")
    verify_calculator_large(frame("calculator-large-repeat"),"REPEAT","3","18","ADD","REPEAT RESULT")
    verify_calculator_large_history(frame("calculator-large-history-detail"))
    verify_calculator_large_memory(frame("calculator-large-memory-preview"),restored=False)
    verify_calculator_large_memory(frame("calculator-large-memory-restored"),restored=True)
    verify_large_converter_primary(frame("converter-large-decimal"),"DEC",4294967295)
    verify_large_converter_primary(frame("converter-large-binary"),"BIN",4294967295)
    verify_large_converter_primary(frame("converter-large-hex-overflow"),"HEX",4294967295,invalid=True)
    verify_large_converter_primary(frame("converter-large-seconds"),"TIME",4294967295)
    for page in ("guide","details","gaps"):
        verify_large_layout_fields(frame("layout-"+page+"-large"),page)
    large_tools=frame("display-tools-large-labels")
    verify_large_display_fields(large_tools,"home")
    verify_large_display_fields(frame("display-preset-large-review"),"review")
    verify_large_display_fields(frame("display-overlap-large-details"),"overlap")
    verify_text_pixels(large_tools,"display-tools-hint","TAB ENTER  A CLOSE")
    verify_text_pixels(large_tools,"display-tools-presets-label","DISPLAY PRESETS")
    forward_si=frame("capacity-forward-si")
    for field,value in (("bytes","1099511627899"),("unit","TB"),("whole","1"),("remainder","99511627899"),("forward-family","TO IEC")):
        verify_text_pixels(forward_si,"capacity-"+field,value)
    verify_capacity_decimal(frame("capacity-forward-si-review"),1099511627899)
    forward_iec=frame("capacity-forward-iec-restored")
    for field,value in (("unit","TIB"),("remainder","123"),("forward-family","TO SI")):
        verify_text_pixels(forward_iec,"capacity-"+field,value)
    verify_text_pixels(frame("capacity-reverse-iec"),"capacity-family","SET SI")
    reverse_si=frame("capacity-reverse-si")
    verify_text_pixels(reverse_si,"capacity-mode","GB COUNT")
    verify_text_pixels(reverse_si,"capacity-bytes","2")
    verify_text_pixels(reverse_si,"capacity-whole","2000000000")
    verify_text_pixels(reverse_si,"capacity-family","SET IEC")
    verify_capacity_decimal(frame("capacity-reverse-si-review"),2000000000,"BYTE INPUT BUSY")
    verify_text_pixels(frame("capacity-reverse-iec-restored"),"capacity-whole","2147483648")
    verify_text_pixels(frame("capacity-fit-button"),"capacity-plan-fit-button","FIT")
    exact_input=2_000_000_000
    sizes=(512,4096,8192,65536)
    for size in sizes:
        f=frame("capacity-block-"+str(size))
        count=(exact_input+size-1)//size
        for field,value in (("plan-title","BLOCK PLAN"),("input",str(exact_input)),("scale-label","BLOCK B"),
                            ("scale",str(size)),("count",str(count)),("padding",str(count*size-exact_input)),("total",f"TOT {count*size}")):
            verify_text_pixels(f,"capacity-block-"+field,value)
    for name,mode in (("count","NEEDED BLOCKS"),("padding","PADDING BYTES"),("total","TOTAL BYTES")):
        f=frame("capacity-block-compare-"+name)
        verify_text_pixels(f,"capacity-block-title","BLOCK COMPARE")
        verify_text_pixels(f,"capacity-block-compare-heading","PRESET BLOCK BYTES")
        verify_text_pixels(f,"capacity-block-compare-mode",mode)
        for i,size in enumerate(sizes):
            count=(exact_input+size-1)//size
            value=count if name=="count" else count*size-exact_input if name=="padding" else count*size
            verify_text_pixels(f,"capacity-block-compare-size",str(size),(0,23*i))
            verify_text_pixels(f,"capacity-block-compare-value",str(value),(0,23*i))
    verify_text_pixels(frame("capacity-block-compare-back"),"capacity-block-scale","65536")
    required=1099511627899;padded=((required+65535)//65536)*65536
    fit=frame("capacity-block-fit-shortfall")
    verify_text_pixels(fit,"capacity-block-title","BLOCK FIT")
    for i,label in enumerate(("REVERSE LIMIT","2000000000","FORWARD PADDED",str(padded),"PADDED SHORTFALL",str(padded-exact_input))):
        verify_text_pixels(fit,"capacity-block-fit-fields",label,(0,23*i))
    limit=frame("capacity-block-limit-entered")
    verify_text_pixels(limit,"capacity-block-title","BLOCK LIMIT")
    whole,rem=divmod(exact_input,65536)
    for i,label in enumerate(("REQUIRED BLOCKS",str((required+65535)//65536),"LIMIT WHOLE BLOCKS",str(whole),"LIMIT REM BYTES",str(rem))):
        verify_text_pixels(limit,"capacity-block-limit-fields",label,(0,23*i))
    gap=frame("capacity-block-gap-entered")
    verify_text_pixels(gap,"capacity-block-gap-title","COMPARE FIT")
    verify_text_pixels(gap,"capacity-block-gap-heading","PRESET BLOCK BYTES")
    verify_text_pixels(gap,"capacity-block-gap-mode","SPARE / - SHORT BYTES")
    for i,size in enumerate((512,4096,8192,65536)):
        verify_text_pixels(gap,"capacity-block-gap-size",str(size),(0,23*i))
        verify_text_pixels(gap,"capacity-block-gap-value",f"{exact_input-((required+size-1)//size)*size:d}",(0,23*i))
    verify_text_pixels(frame("capacity-block-gap-return"),"capacity-block-limit-fields","LIMIT REM BYTES",(0,92))
    verify_text_pixels(frame("capacity-block-limit-back"),"capacity-block-fit-fields","PADDED SHORTFALL",(0,92))
    verify_text_pixels(frame("capacity-block-fit-back"),"capacity-block-scale","65536")
    for name,value,status in (("seeded","65536","UNCHANGED"),("rejected","104857","DEL OR CLR"),
                              ("recovered","1048576","READY"),("zero","0","ZERO INVALID")):
        custom=frame("capacity-custom-block-"+name)
        verify_text_pixels(custom,"capacity-custom-title","CUSTOM BLOCK")
        verify_text_pixels(custom,"capacity-custom-value",value)
        verify_text_pixels(custom,"capacity-custom-range","1-1048576")
        verify_text_pixels(custom,"capacity-custom-status",status)
    verify_text_pixels(frame("capacity-custom-block-initial-cancel"),"capacity-block-scale","65536")
    custom=frame("capacity-custom-block-applied");count=(exact_input+1048575)//1048576
    for field,value in (("scale","1048576"),("count",str(count)),("padding",str(count*1048576-exact_input)),("total",f"TOT {count*1048576}")):
        verify_text_pixels(custom,"capacity-block-"+field,value)
    preset=frame("capacity-custom-block-preset-comparison")
    verify_text_pixels(preset,"capacity-block-title","BLOCK COMPARE")
    verify_text_pixels(preset,"capacity-block-compare-heading","PRESET BLOCK BYTES")
    verify_text_pixels(preset,"capacity-block-compare-value",str((exact_input+511)//512))
    for name in ("compare-back","zero-cancel"):
        verify_text_pixels(frame("capacity-custom-block-"+name),"capacity-block-scale","1048576")
    verify_text_pixels(frame("capacity-block-plan-back"),"capacity-plan-title","ROUND UP")
    for name in ("capacity-fit-shortfall","capacity-fit-inert"):
        for field,value in (("title","FIT CHECK"),("required","1099511627899"),("limit","2000000000"),
                            ("status","SHORTFALL B"),("amount",str(1099511627899-2000000000))):
            verify_text_pixels(frame(name),"capacity-fit-"+field,value)
    for name,rows in (
        ("capacity-fit-usage",("USED FLOOR PERCENT","OVER CAPACITY","SHORTFALL B",str(1099511627899-2000000000),"COVERAGE FLOOR PERCENT","0")),
        ("capacity-fit-limit-units",("LIMIT UNIT COUNT","WHOLE UNITS ONLY","GB","2","GIB","1")),
        ("capacity-rounded-limit-fit",("ROUNDED LIMIT FIT","GB","PADDED BYTES","1100000000000","PADDED SHORTFALL","1098000000000")),
        ("capacity-rounded-limit-inert",("ROUNDED LIMIT FIT","GB","PADDED BYTES","1100000000000","PADDED SHORTFALL","1098000000000")),
        ("capacity-rounded-limit-return",("LIMIT UNIT COUNT","WHOLE UNITS ONLY","GB","2","GIB","1")),
    ):
        f=frame(name)
        for offset,label in zip((254,231,208,185,162,139),rows):
            verify_text_pixels(f,"capacity-unit-counts",label,(0,254-offset))
    for name,value,action in (("capacity-reverse-iec-boundary","18446744073709550592","SET SI"),
                              ("capacity-reverse-si-boundary","18014398509481983000","SET IEC")):
        verify_text_pixels(frame(name),"capacity-whole",value)
        verify_text_pixels(frame(name),"capacity-family",action)
    back=frame("capacity-si-return")
    verify_text_pixels(back,"capacity-all-title","ALL UNITS")
    verify_text_pixels(back,"capacity-bytes","1099511627899")
    for index,whole in enumerate((1073741824,1048576,1024,1)):
        verify_text_pixels(back,f"capacity-all-whole-{index}",str(whole))
        verify_text_pixels(back,f"capacity-all-rem-{index}","123")
    for name in ("capacity-transfer-blocked","capacity-transfer-inert","capacity-transfer-ready"):
        f=frame(name)
        verify_text_pixels(f,"capacity-transfer","USE BYTES" if name.endswith("ready") else "BYTE INPUT BUSY")
        verify_text_pixels(f,"capacity-bytes","2147483648")
    transferred=frame("capacity-transferred")
    verify_text_pixels(transferred,"capacity-bytes","2147483648")
    verify_text_pixels(transferred,"capacity-unit","TIB")
    verify_text_pixels(transferred,"capacity-whole","0")
    verify_text_pixels(transferred,"capacity-remainder","2147483648")
    area=frame("overlap-details")
    verify_text_pixels(area,"settings-title","OVERLAP DETAILS")
    verify_text_pixels(area,"overlap-detail-front","FILES")
    verify_text_pixels(area,"overlap-detail-rear","TERMINAL")
    ww,wh,tx,ty=(338,294,266,121) if width==640 else (627,400,617,335)
    covered=max(0,min(45+ww,tx+ww)-max(45,tx))*max(0,min(75+wh,ty+wh)-max(75,ty))
    for name,value in (("covered",covered),("uncovered",ww*wh-covered),("total",ww*wh)):
        verify_text_pixels(area,f"overlap-detail-{name}",str(value))
    usage=frame("workspace-usage")
    verify_text_pixels(usage,"settings-title","WORK AREA USAGE")
    work_area=width*(height-90);used=2*ww*wh-covered
    for label,value in (("area",work_area),("used",used),("free",work_area-used),("percent",used*100//work_area)):
        verify_text_pixels(usage,"workspace-usage-"+label,str(value))
    verify_text_pixels(usage,"workspace-usage-units","WINDOW BOUNDS ONLY")
    verify_text_pixels(frame("workspace-usage-arrange"),"organizer-title","WINDOW ORGANIZER")
    returned_usage=frame("workspace-usage-arrange-back")
    verify_text_pixels(returned_usage,"settings-title","WORK AREA USAGE")
    for label,value in (("area",work_area),("used",used),("free",work_area-used),("percent",used*100//work_area)):
        verify_text_pixels(returned_usage,"workspace-usage-"+label,str(value))
    verify_text_pixels(frame("workspace-usage-return"),"settings-title","WINDOW OVERLAP")
    fine=frame("display-grid-fine")
    off=frame("display-grid-fine-off")
    verify_text_pixels(fine,"settings-title","GRID EVERY 16 PIXELS",(6,37))
    x=width-16
    if color_at(fine,x,49)==color_at(off,x,49) or color_at(fine,x+1,49)!=color_at(off,x+1,49):
        raise AssertionError("host 16-pixel grid spacing mismatch")
    for name,grid in (("display-grid-fine-home","GRID 16"),("display-grid-fine-reset","GRID OFF"),("display-grid-fine-undo","GRID 16")):
        verify_text_pixels(frame(name),"display-tools-grid",grid)
    verify_display_preset(frame("display-fine-preset-review"),"FINE WORK",("32 PX","OFF","OFF"),("16 PX","OFF","ON"))
    verify_text_pixels(frame("display-fine-preset-cancel"),"settings-title","DISPLAY PRESETS")
    verify_text_pixels(frame("display-fine-preset-applied"),"display-tools-grid","GRID 16")
    verify_text_pixels(frame("display-fine-preset-applied"),"display-tools-area","AREA ON")
    verify_text_pixels(frame("display-fine-preset-undo"),"display-tools-grid","GRID 32")
    verify_display_preset(frame("display-preset-review"),"FOCUS WORK",
                          ("32 PX","OFF","OFF"),("OFF","ON","ON"))
    verify_text_pixels(frame("display-preset-cancel"),"settings-title","DISPLAY PRESETS")
    for name,grid,undo in (("display-preset-applied","GRID OFF","UNDO READY"),
                           ("display-preset-undo","GRID 32","REDO READY")):
        f=frame(name)
        verify_text_pixels(f,"display-tools-grid",grid)
        enabled=name.endswith("applied")
        verify_text_pixels(f,"display-tools-spot","SPOT ON" if enabled else "SPOT OFF")
        verify_text_pixels(f,"display-tools-area","AREA ON" if enabled else "AREA OFF")
        verify_text_pixels(f,"display-tools-undo",undo)
    verify_display_preset(frame("display-preset-redo-review"),"REDO DISPLAY",
                          ("32 PX","OFF","OFF"),("OFF","ON","ON"))
    verify_text_pixels(frame("display-preset-redo-cancel"),"settings-title","DISPLAY PRESETS")
    redone=frame("display-preset-redone")
    verify_text_pixels(redone,"display-tools-grid","GRID OFF")
    verify_text_pixels(redone,"display-tools-spot","SPOT ON")
    verify_text_pixels(redone,"display-tools-area","AREA ON")
    verify_text_pixels(redone,"display-tools-undo","UNDO READY")
    verify_text_pixels(redone,"display-tools-hint","TAB ENTER  A CLOSE")
    verify_text_pixels(redone,"display-tools-presets-label","DISPLAY PRESETS")
    for group,title,statuses in (
        (1,"DESKTOP AIDS",("OFF > OFF","OFF > ON","OFF > ON","OFF > ON")),
        (2,"MENU AND TITLE AIDS",("OFF > ON","OFF > OFF","OFF > OFF","OFF > OFF")),
        (3,"WINDOW AIDS",("OFF > OFF","OFF > OFF")),
    ):
        f=frame(f"reading-review-{group}")
        verify_text_pixels(f,"settings-title","READING REVIEW")
        verify_text_pixels(f,"access-preset-name","SHELL CLARITY")
        verify_text_pixels(f,"access-preset-group",title)
        verify_text_pixels(f,"access-preset-page",f"{group}/3")
        for slot,status in enumerate(statuses):
            verify_text_pixels(f,f"access-preset-state-{slot}",status)
        if color_at(f,width-6,4)!=bytes((247,249,255)):
            raise AssertionError("host reading review mutated actual top bar")
    for name,color in (("reading-canceled",(247,249,255)),("reading-applied",(10,12,18)),
                       ("reading-undone",(247,249,255))):
        f=frame(name)
        verify_text_pixels(f,"settings-title","READING AIDS")
        if color_at(f,width-6,4)!=bytes(color):
            raise AssertionError("host reading preset apply/cancel/undo mismatch")
    verify_text_pixels(frame("pin-preview"),"desktop-active-app","FILES ACTIVE")
    verify_text_pixels(frame("pin-applied"),"desktop-active-app","FLOATING LAYOUT")
    verify_text_pixels(frame("pin-undo-preview"),"status-tray-detail","UNDO TO FLOATING LAYOUT",(0,69))
    verify_text_pixels(frame("pin-undo-preview"),"desktop-active-app","FILES ACTIVE")
    verify_text_pixels(frame("pin-undo-applied"),"status-tray-detail","REDO TO FILES ACTIVE",(0,69))
    verify_text_pixels(frame("pin-undo-applied"),"desktop-active-app","FLOATING LAYOUT")
    verify_text_pixels(frame("pin-redo-applied"),"desktop-active-app","FILES ACTIVE")
    verify_text_pixels(frame("pin-undo-reset"),"desktop-active-app","FILES ACTIVE")
    verify_status_pointer_edges(frame("held-pointer-edges"),(width-434+244,226),True)
    verify_status_pointer_edges(frame("live-pointer-edges"),(width-8,100),False)
    print(f"Native shell host render and shared glyph/pixel oracles: {width}x{height} PASS")


def frame_receipt(directory, expected_per_view, destination):
    # Retain exact host evidence, not megabytes of PPM files and not a
    # claim that the guest rendered these frames.
    import json
    from verify_native_shell_frame_profiles import frame_manifest
    frames = frame_manifest(directory, expected_per_view)
    destination.write_text(json.dumps({
        "measurement": "native host framebuffer oracle, not QEMU",
        "expected_per_view": expected_per_view,
        "frame_count": len(frames),
        "frames_sha256": frames,
    }, sort_keys=True, indent=2) + "\n")
    print(f"Retained {len(frames)} exact host frame hashes")


def main():
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixture")
    parser.add_argument("--receipt", type=Path)
    parser.add_argument("--expected-per-view", type=int)
    args = parser.parse_args()
    if bool(args.receipt) != (args.expected_per_view is not None):
        parser.error("--receipt and --expected-per-view must be supplied together")
    if args.expected_per_view is not None and args.expected_per_view <= 0:
        parser.error("expected frame count must be positive")
    with tempfile.TemporaryDirectory(prefix="native-shell-pixel-contract-") as tmp:
        output=Path(tmp)
        subprocess.run([args.fixture, str(output)], check=True, timeout=30)
        for width,height in ((640,480),(1280,800)):
            verify(output,width,height)
        if args.receipt:
            frame_receipt(output, args.expected_per_view, args.receipt)


if __name__=="__main__":
    main()
