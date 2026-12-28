# Normal IndianOS desktop — actual QEMU on merged main

**Source:** [47704e039116b30a9c100743590a18c71a970dc6](https://github.com/pramod07info/indianos/commit/47704e039116b30a9c100743590a18c71a970dc6)
**Physical desktop test:** [combined reliability job 161255891625, attempt 1](https://github.com/pramod07info/indianos/actions/runs/52149199082/job/161255891625), completed successfully at 21:37:49 UTC on December 27, 2026.
**Artifact:** [18003826700](https://github.com/pramod07info/indianos/actions/runs/52149199082/artifacts/18003826700);
SHA-256 `6eb5232a361f172d14cc6b557d1285b0fec32a780387c378c0243b933fc884ae`.

The physical input, selected GPT, distinct cold reboot, compositor and recovery
step passed. The overall job was **cancelled** at its 240-minute limit during
a subsequent G8 mixed PS/2 and ATA workload collection, before the final two
G8 verifiers. These images demonstrate the successfully completed desktop
portion, not a complete release qualification. Job 161349279894 was restarted
at the same exact merged revision.

The eight images below are raw 1280 × 800 framebuffer screendumps from the
primary actual QEMU run, converted from PPM to lossless PNG with exact full
RGB pixel equality and distinct pixel digests. No resize, mockup, concept
render, hosted Slint preview, or synthetic screenshot has been substituted.
The file names, original relative artifact paths, PPM/PNG/pixel SHA-256,
exact source receipt and physical-test log hashes are recorded in
[metadata.json](metadata.json). This is not the frozen Home Canvas alpha
or proof of support for a physical laptop.

| Actual scenario | Frame |
|---|---|
| Default two-window native Ring 3 desktop | [01 Native desktop](01-Native-desktop.png) |
| Existing Notes draft shelf review; replacement is explicit | [02 Notes draft shelf](02-Notes-draft-shelf.png) |
| Active Notes Browse filter rules and preview/reset | [03 Notes Browse rules](03-Notes-browse-rules.png) |
| Actual focused native window switcher | [04 Window switcher](04-Window-switcher.png) |
| Accessibility pointer preset review | [05 Pointer preset review](05-Pointer-preset-review.png) |
| Command review of Open Notes before launch | [06 Notes command review](06-Notes-command-review.png) |
| Search rule recovery after an empty result | [07 Command filter recovery](07-Command-filter-recovery.png) |
| Apps Search resolves the Browse alias to File Manager | [08 Apps search alias](08-Apps-search-alias.png) |
