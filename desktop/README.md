# desktop/

R029 now includes a real opt-in, single-BSP graphical QEMU demo implemented
in `rust/kernel_core/src/gui.rs`, with bounded window state in `desktop.rs`
and real PS/2 auxiliary mouse decoding in `ps2_mouse.rs`. The live QEMU test
captures actual VGA screenshots and checks mouse/keyboard-driven pixel updates.
The compositor is still a **privileged kernel experiment**, not yet a
privilege-separated user-space window server. This directory remains the
planned home for ring-3 compositor, launcher, settings and app surfaces.

See [R029 QEMU graphics evidence](../docs/R029_GRAPHICAL_DESKTOP.md)
and [desktop design](../docs/DESKTOP.md).

## Crystal Light preview

The native Desktop uses a light, crystal-inspired first-party palette in the
existing ring-3 compositor: pearl chrome, a lavender background wash and a
clear focus accent. The Terminal stays dark for legibility. Panels are opaque;
this preview does not add compositor blur, new window controls, a theme picker,
or saved preferences. Theme Gallery and Theme Creator remain tracked by #582
and #583. The normal Desktop QEMU run saves `desktop-0-initial.ppm` and verifies
the header, divider and dock colors from that running build. Files draws its
live directory, note and lock state in dark ink on an uncluttered pale canvas;
the same boot test checks the exact glyph and background pixels.

## Appearance preview

Open the native launcher with **A** or click **Apps**, then choose
**Appearance**. Select **Light**, **Dark**, the warmer **Minimal Pearl**,
**Aurora Nature** (mint and sunrise), **Prism** (Prism Night, violet chrome),
or **Focus** (Workgrid Focus, muted charcoal and teal). All six options share
one screen. **Revert** restores the palette that was active when you opened
Appearance, without closing the screen. **Default** restores Crystal Light
without changing what **Revert** restores. **Back** returns to the
launcher and keeps the preview for this session. Each option shows its background, chrome, and control colors before you
select it. The active preview is marked with **ON** and a filled button. **T** switches between the Crystal
palettes, returning to Crystal Light first from any other palette. **A** closes
the launcher without changing the preview. The **Session Only** badge indicates the preview is temporary. The preview changes the shell
and window chrome, not the Files or Terminal app-surface colors. It resets
to Crystal Light when the compositor restarts or the system reboots. This
is a step toward #582, not a Settings gallery or a saved theme preference.
The normal QEMU scenario records actual dark and restored-light frames.
Click **File Manager** or **Terminal** in Apps to focus it and close the
launcher. Selecting Terminal there also restores its minimized window.
With Apps open, **Tab** or **Down** moves forward through the current screen,
and **Up** moves backward. Both directions wrap around. A two-tone
amber and dark marker shows keyboard focus independently of the selected theme. **Enter**
activates the focused choice; **A** closes the launcher. Clicking outside Apps
also dismisses it without focusing or dragging the window below the pointer.
The dock buttons keep their normal shortcuts.

## Desktop dock

Click **Apps** to open the launcher without changing the focused app. While
it is open, the dock button is underlined and labeled **Close**; click it
again to dismiss the launcher.
The dock shows the existing keyboard shortcuts: **A** opens Apps, **1**
focuses Files, and **2** focuses or restores Terminal. The active app gets
an underline and a filled tile in both shell palettes. When Terminal is
minimized, its tile shows **2 RESTORE**. Click either app tile to focus it
and dismiss an open launcher. The Terminal tile also restores it if minimized. **A** remains
the keyboard shortcut for opening Apps.

Click **−** on the Terminal title bar to minimize it without closing it.
The dock restores the existing window and its content; **M** still works
as a keyboard shortcut.
