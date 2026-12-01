# Normal desktop lifecycle boundary

The normal desktop runtime treats PID1, Files, Terminal and compositor as
critical services for the whole session. Syscall 38 is available only in the
normal-desktop profile. Both operations require argument 1 to be zero and
authenticate the active ring-3 PID1 process and its current filesystem identity.
Success returns zero; refusal returns `u64::MAX`.

* `38(0, 0)` publishes kernel-verified readiness once. All four current tasks
  must retain their live PCB, loaded image, attached address space and authority.
  Each peer must have actually run and saved a ring-3 context. PID1 calls this
  after the application/compositor handshakes, before its user-visible READY.
* `38(1, 0)` arms clean shutdown once, after readiness. While holding the BSP
  filesystem permit it synchronizes the authenticated selected volume. A failed
  flush leaves shutdown unarmed. PID1 sends service exit messages only after
  success.

After successful arming the real syscall dispatcher refuses every path mutation
and every handle open/write/truncate. Existing descriptors may read, seek and
close; path read/list/range-read and an additional flush remain permitted.
Unknown operations on both storage ABIs are refused. This single-BSP admission
fence prevents a peer from dirtying the selected volume after the successful
shutdown barrier. IPC, logging, compositor redraw and process exit remain usable
to finish the shutdown handshake.

Physical keyboard reads (syscall 6) and pointer polling (syscall 25) require the
authenticated PID1 broker after verified readiness and before armed shutdown.
Client event delivery (syscall 21) belongs only to Files/PID2 and Terminal/PID3,
including their startup notifications, and is refused after arming. These
admission checks precede port polling, event peek/acknowledgement and user
copy-out. A refusal cannot consume physical input or acknowledge a queued
client notification. Queue revocation remains part of trusted process
retirement on both ordinary exit and rollback. Compositor frame commits and
IPC shutdown acknowledgements remain usable after input delivery is withdrawn.

Any critical service exit before shutdown is armed, including status zero,
aborts the session. Faults and nonzero exits always abort. Restart permission is
issued only by the existing verified authority retirement and frame rollback;
this contract does not grant retries on uncertain teardown. Startup has a budget
of 256 cooperative dispatches until verified readiness. It does not bound wall
clock time or contain a task which never enters the kernel.
Armed shutdown has a separate budget of 256 cooperative dispatches. A peer
which keeps yielding instead of exiting aborts the session through the same
verified cleanup/restart boundary; it cannot hold shutdown open indefinitely by
yielding. Neither budget substitutes for hardware timer preemption.

The two GUI command stores expose their actual guard/payload geometry through
`gui::surface_guard_layout`. The runtime freezes those addresses in
`DESKTOP_SURFACE_LAYOUT`, removes all four guard mappings in the source CR3
before PMM accounting and task clones, and checks guard absence plus effective
supervisor RW/NX payload permissions in both source and cloned CR3s. Restarts
must retain the same geometry. Source page-table split ownership lasts until
reboot; a refused table release quarantines frames and denies further retries.

Regression source covers startup dispatch boundaries, one-shot transitions,
failed flush state, premature zero exits, fault/nonzero exits after arming,
malformed syscall arguments and overlapping/overflowed surface layouts.
Additional regression source covers every storage action at the armed fence,
unknown action values, failed-sync behavior and shutdown dispatch exhaustion.
Input regression source checks each principal before readiness, during a live
session, after failed sync and after armed shutdown, plus malformed destinations
and lengths that must fail before hardware or queue consumption.
These tests were added without local execution at the user's request. Passing
host tests alone would not establish working boot, flush durability, page-fault
containment or hardware support; GitHub/QEMU acceptance remains required.

## G8: guest power operations on the supported QEMU profile

On the normal desktop, **Shift+R** requests a machine restart and **Shift+S**
requests power-off when a Terminal editor is not consuming the keyboard.
The old **q** session stop remains unchanged and enters read-only recovery.
Syscall 38 operation 1 uses selectors 0 (session only), 1 (restart), or
2 (power-off). PID1 authentication, readiness, selected-volume sync, the mutation
fence, and clean retirement/reclamation still precede every actual transition.
Unqualified platforms refuse the two new operations without arming shutdown.
If the transition returns, the stopped session does not regain write access.

Early in boot, revision-6 Limine supplies an already-virtual RSDP. Firmware
discovery validates full table ranges in ACPI-specific memory, reuses the
checksummed ACPI decoders, and keeps no firmware pointers. We admit the
bounded QEMU TCG pc/i440FX/PIIX4 profile only. Restart uses validated reset
information or the known PIIX legacy i8042 pulse; power-off uses the verified
static S5 package and the fixed PM1 control port. This is not a general AML
interpreter, MMIO power implementation, or physical platform qualification.

The normal desktop job retains serial and QMP evidence for a guest RESET,
a fresh boot and exact file readback from the same disposable disk, and a
guest SHUTDOWN after clean retirement. Host reset, reset-to-shutdown
conversion, panic and a bare STOP cannot count. Separate retained QEMU
fixtures use the existing deliberate service-fault mechanism for PID1,
PID2 and PID3 before readiness; each verifies one bounded retry, read-only
recovery, unchanged selected media, and a healthy fresh boot reading it
back. These complement the established PID4 and ATA checks, but do not
establish arbitrary overflow/stress coverage, ACPI on other chipsets,
physical device qualification, or full G8 acceptance.

### Bounded QEMU workload checks

The mixed-device workload uses the normal production boot and an isolated
QEMU PC with no NIC. It repeatedly switches Files and Terminal via PS/2
mouse input and drives twelve distinct keyboard-delivered positioned ATA
saves in one boot. Each save verifies its committed generation, exact file
bytes and graphical readback; the final value is verified again after a
clean cold boot. The disposable GPT and unrelated records must not
change.

The trap-stack check takes read-only debugger observations during three
ordinary Terminal saves in a fresh VM. It requires real ATA read and write
entry points in supervisor mode on PID1's owned trap stack. Each sample
must show at least 8 KiB of stack use and 16 KiB remaining, with guard
pages absent; the original permissions and guard configuration are not
modified. The same writes must commit and the final value must survive a
cold boot. These are path-specific stack samples, not worst-case peak or
kernel overflow containment results. Neither test changes full G8
acceptance or substitutes for physical device or firmware qualification.
