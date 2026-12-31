# Home Canvas: path to a competitive everyday desktop

IndianOS aims to compete with established desktop operating systems through
a familiar, dependable desktop, low resource use, accessibility and a useful
application ecosystem. The existing native Rust Ring 3 PID4 compositor is
the foundation. This is an execution-priority view of the existing
[delivery milestones](../docs/DELIVERY_MILESTONES.md),
[graphics ledger](GRAPHICS_TASK_LEDGER.md) and
[compatibility architecture](../docs/COMPATIBILITY.md), not another gate
registry. It does not imply current market readiness or Windows, Linux or
macOS binary compatibility. The frozen Home Canvas alpha remains unchanged.

## Prioritize in this order

| Priority | User outcome | Acceptance evidence and remaining work |
| --- | --- | --- |
| P0 | Start, discover and launch existing apps without learning internal controls | Native Apps and Command Palette use one route index; verify everyday search terms, an unambiguous selection, cancel, focus restoration and no key-through at both existing viewport sizes. Next: improve onboarding from the actual desktop, discoverability of common workflows and consistent navigation. |
| P0 | Read, edit and safely reopen a document | Files -> Notes handoff, explicit Save/Save a Copy, cancel, busy draft preservation and exact cold readback. Existing bounded note format and read-only Files are limitations: expand document capability only with a reviewed storage/service contract, never by bypassing the broker. |
| P0 | Work with multiple windows comfortably | Physical keyboard/pointer, visible focus, high contrast, minimized and restored windows, split layout and predictable back/cancel. Test both 640x480 and 1280x800 with genuine QEMU frames; add larger/resizable native surfaces only against the graphics and memory budget. |
| P0 | Recover without losing work | Retain existing two-boot storage/recovery and process isolation checks. Add explicit user-visible recovery paths as supported; physical media loss, devices and firmware are separate hardware qualification. |
| P1 | A polished, responsive display | Measure startup wall time, PID4 drawing calls/cycles and verified pixel output separately, on pinned equivalent runs. Preserve native fallback. Use optional Slint and bounded tiny-skia experiments only after target, license, memory, input and recovery evidence; WGSL/GPU follows identified drivers. |
| P1 | Accessible everyday use | Keyboard-only journey, contrast, larger labels and predictable focus; measure task completion at both viewports. Existing Hindi labels are a pilot, not a general input/font or screen-reader implementation. Plan those with an accessible text/input contract. |
| P1 | Useful native application ecosystem | Native SDK, packaging, safe install/update/rollback and real apps; require signed manifests, sandbox and crash recovery. Prioritize text/document, browser/network and media workflows after their runtime dependencies, not placeholder apps. |
| P2 | Users can bring existing applications | Follow the compatibility architecture: reproduce one legal static Linux x86-64 program first, then broaden tested POSIX/API coverage; evaluate a Windows compatibility runtime/VM separately; macOS-specific apps require supported ports/web/authorized remote routes. Publish app-by-app results rather than promising universal compatibility. |
| P2 | Use IndianOS on real PCs | Qualify an explicitly chosen hardware matrix, storage durability, graphics, networking, power/suspend, security updates and safe installation. Do not advertise daily-driver readiness based on QEMU alone. |

Home Canvas (normal desktop) receives the first usable end-to-end flows.
Orbit (developer workstation) reuses verified shared capabilities with
developer tooling; Ops Plane (server) stays headless by default. See
[edition profiles](../docs/EDITION_PROFILES_AND_ALL_IN_ONE.md).

## Delivery discipline

Keep building locally during CI; merge only exact-head green modules that
preserve the existing safety boundaries. Count separately tested, meaningful
changes rather than lines or arbitrary file counts. Report a task as complete
only at its actual evidence level: host, target link, QEMU, or qualified real
device. A PR, screenshot or checklist alone is not proof of a completed
product capability. For each delivered user journey, retain an exact revision,
input and pixel evidence, negative tests, and a clear explanation of gaps.
Use [performance goals](../docs/PERFORMANCE_GOALS.md) for measurement; do not
claim superiority without comparable real workloads.

## Current document module checkpoint

The native 20-byte, 40-byte multiline and optional 256-byte document
routes now share the existing Ring 3 desktop, not a separate mock editor.
The two multiline capacities reuse one actual renderer and editor model.
The 256-byte route is integrated and host/target-link tested, **not live
QEMU acceptance or market readiness**.

| Existing priority | Current result | Next real acceptance work |
| --- | --- | --- |
| P0 documents | Enter for the short editor, Down for the existing 40-byte editor, Up for the 256-byte editor from a validated Notes name or Files confirmation. Native multiline text, exact named read, explicit Save and Save a Copy, and Files handoff preserve shared-leaf authority. | Complete independent, exact-revision QEMU cold boots at both viewports, verify raw original/copy bytes and no-write cancellation. |
| P0 recovery | Immutable review, one actual authenticated Enter admission, bounded ACK transport, duplicate-create rejection, dirty discard and uncertain-save explicit readback. The new route stages a complete document before one selected-volume create/replace; it never writes fragments. | Verify guest behavior and existing storage fault scenarios independently; no physical durability claim. |
| P1 graphics/resource use | Scoped LTO and single native multiline editor eliminate duplicate code; both tested Rust compilers fit the unchanged 128-page PID3 normal, lock and two-writer profiles (126–127 pages). | Measure guest latency; preserve native fallback and service budgets. |
| P1 everyday usability | The 256-byte editor has keyboard/pointer range selection, contrast-safe native highlights, private copy/cut/paste with single-step undo, exact case/whole-word Find, ranked match review and explicit match selection. The 20/40-byte modes, name validation and exact printable ASCII face remain intact. | Qualify the new local editing journeys in live QEMU at both viewports. General Unicode/font/input support, larger working surfaces and broader application workflows require measured memory and security boundaries. |
| P1 desktop work organization | Reversible Focus Layout centers one existing app, hides its peer and retains an exact session-local restore reference across explicit, reviewable peer switches. It is available from Window Organizer, command search and confirmed dock pins; the app extents are pinned and the preview is never an implicit apply. | Verify actual guest review/cancel, peer switching, keyboard restore and original baseline at both viewports; no resize or app suspension claim. |
| P1 everyday number utilities | Completed integer division/remainder records have exact signed identity, reduced fraction and explicitly exact/truncated review. Native fixed-point decimal mode supports three fractional places, exact add/subtraction and explicit multiply/divide truncation, preserving integer work across mode changes. | Verify real guest review, decimal typing, range/precision recovery and mode return; no unbounded or scientific calculation claim. |
| P1 predictable Files navigation | Nine directly selectable order rules (including numeric and case-insensitive), prospective exact selection rank, direct scope/name-rule/clear/reset preview and one-shot recovery. Saved-view comparison includes exact current and saved rule values. No new file read or write authority. | Verify the real numeric filename fixture, keyboard/pointer order/filter review, exact saved-view values, cancellation and undo without changing selected media; preserve all older Files acceptance. |

A 256-byte editor is still a bounded early document capability, not a
competitive general-purpose word processor. Progress is a usable, tested
workflow rather than a percent derived from code lines or commit counts.

The larger editor currently reaches the unchanged 128-page service limit
in the lock and two-writer builds. Do not add more PID3 code without
measuring the actual link footprint and retaining all service checks.
