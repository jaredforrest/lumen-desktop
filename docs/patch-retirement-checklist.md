# Patch retirement and rollout checklist

## Verified baseline

- [x] Build NixOS candidate `2973e97` for both machines on `jalio-desk`.
- [x] Move compositor, Qt, Quickshell, receiver consent, phone integration, and Dell PID 1 changes into source commits.
- [x] Drop the unused Realtek experiment and the bundled json-c, SwayFX opacity, systemd console, and Remmina toolbar backports.
- [x] Preserve the Dell's pending local edits. NixOS candidate `2973e97` has zero tracked patch files.

## Lumen and host overrides

The verified Lumen baseline `7ee6211` has 38 patch files. The first cleanup branch has 25. The first cleanup landed on main with 21 patch files. The WordCraft source pins brought the count to 19. The GridCraft source pins brought it to 17. The DeckCraft source pin brought it to 14. The WordCraft chooser pin brought it to 13. The WordCraft export-copy and GridCraft atomic publication pins brought it to 10. The three Craft history source pins brought it to five. The PyGObject, QGnomePlatform, and polkit-gnome source pins bring it to zero. Each removal needs a checked source pin, an upstream release that contains the fix, or a test showing the old behavior is unnecessary.

- [x] Replace the rbw copy with the exact commit from [rbw PR #319](https://github.com/doy/rbw/pull/319) and build the package.
- [x] Move the image-only rembg CLI into its source branch and run the packaged CLI checks.
- [x] Move the two Remmina and two LibVNCServer patches into source branches. Build the remote client and pass the peer identity check.
- [x] Pin the D-Bus Python source fix and retire the duplicate-registration patch covered by PyGObject 3.58.1. Build both bindings.
- [x] Pin the three PyGObject fixes and the release’s bundled Meson test dependencies to source. Verify the binding-test scope, GI deprecations, GLib asyncio, Gio callbacks, and Orca package tests on jalio-desk.
- [x] Pin QGnomePlatform live palette and polkit-gnome password visibility to source. Build both Qt variants and the authorization agent and pass the appearance fixture on jalio-desk.
- [ ] Port and test the Deckcraft, Gridcraft, and Wordcraft changes by feature against each current release. The packaged Craft builds use source pins. Keep the current WordCraft package until its remaining behavior is verified on the new release.
- [x] Port the WordCraft print handoff to v0.19.1 and pass the keyboard regression test on jalio-desk. Keep the current package pinned to source commits carrying the print and version ownership fixes.
- [x] Build the current WordCraft package and pass its print, chooser, atomic output, version ownership, copy confirmation, and durable history tests after the two source pins.
- [x] Pass the WordCraft v0.19.1 upstream version ownership tests and the GridCraft v0.20.0 native-close regression on jalio-desk.
- [x] Build and test Lumen’s current GridCraft package with the native-close fix supplied by its source pin. Keep that pin until the other GridCraft changes are verified on v0.20.0.
- [x] Port GridCraft PDF output to v0.20.0 and pass 1,181 engine tests and 22 File menu integration tests on jalio-desk. Build and test the current Lumen GridCraft package from the PDF source pin until its remaining changes are ported.
- [x] Verify DeckCraft v0.20.0 output formats, Save As, Export, and host save on jalio-desk. Build and test Lumen’s current DeckCraft package after moving its output-format, PDF, and atomic-output patch files into source commits.
- [x] Pass the WordCraft v0.19.1 chooser regression suite on jalio-desk, with 36 dialog and 19 built-in browser tests. The broader UI run reproduced the same nine failures as the pre-port baseline. Build and test Lumen’s current package after replacing its chooser patch with a source pin.
- [x] Verify packaged WordCraft export-copy and atomic publication on jalio-desk. The checks cover format-loss cancellation and continuation, preserving the draft, and existing or changed overwrite destinations. Both patches now come from the WordCraft source pin.
- [ ] Finish the WordCraft v0.19.1 confirmed overwrite and Save As port. The export-format prompt and native DOCX copy passed the 78 file-related tests on jalio-desk.
- [x] Verify the GridCraft v0.20.0 staging-file regression and all 52 I/O tests on jalio-desk. Build and test the current GridCraft package after moving its atomic workbook publication patch into the source pin.
- [x] Build and test the packaged WordCraft, GridCraft, and DeckCraft history source pins on jalio-desk. Their source trees reproduce the existing history behavior, and no Craft patch files remain in Lumen.
- [x] Move the five isolated pointer patches into source pins and remove the unused hold fixture. Build the remaining pointer variants.
- [x] Pin the x11vnc and dasbus fixture fixes to source commits. Both fixture expressions evaluate and the source contract check passes.
- [x] Build the x11vnc and Orca fixtures on jalio-desk. Pass the isolated legacy clipboard scenario and Orca's 80 package tests.
- [x] Pass the private Speech Dispatcher transport and Gio closure callback tests.
- [x] Pass the full Orca 51.1 workflow on jalio-desk with both basic and effects compositors at d4086bc. The fixture simulates a restart failure without launching a command. Verify live reader commands and locked-session behavior, and pass all ten older-provider compatibility checks.
- [x] Pin the ported Orca 51.1 changes and the configurable Speech Dispatcher shell to their source commits. All four fixture patch files are retired.
- [x] Move the inline Owly changes into Owly and AirDrop helper source commits. Keep adapter selection in the desktop host configuration and preserve the compatible legacy helper interface.
- [x] Verify the packaged Desktop wrapper defaults to hci1 and keeps an explicit adapter override.
- [x] Build both NixOS closures at bb8756e on jalio-desk with the Lumen and Owly source pins. Keep both build results rooted.

## FFmpeg RVRA

- [x] Port the FFmpeg 8.1.2 patch to development HEAD and compile its HEVC decoder object. Keep the prototype out of the deployed dependency graph.
- [ ] Ask rPlayHub's patch authors to confirm contribution and sample permissions. A documented link to a local iPhone capture does not make the clip publishable.
- [ ] Obtain a short capture of a synthetic screen with at least one RVRA resolution transition, and verify stock FFmpeg reproduces the corruption.
- [ ] Agree on detection or an explicit decoder option, threading behavior, and hardware decoder handling with FFmpeg maintainers.
- [x] Compile a local prototype with an explicit, default-off decoder option and single-thread guard. The existing trailer heuristic and shared reference-buffer ownership still need review.
- [ ] Validate regular HEVC and RVRA with FATE before submitting to [FFmpeg](https://ffmpeg.org/developer.html). Keep the existing rPlayHub build pin until a supported release decodes the sample correctly.

## Deployment

- [ ] Confirm the fresh restore-verified backup and known-good boot for each machine.
- [ ] Rehearse the signed boot-manager and TPM policy update. Verify both the new boot path and the fallback keep disk unlock and the current PCR protection.
- [ ] Update the Dell through the supported maintenance procedure with local recovery available. Verify the physical boot and recovery entry.
- [ ] Update `jalio-desk` only once its running and staged boot state is understood and recovery has been rehearsed locally.
- [ ] Advance the shared release branch only when publishing it is safe for both automatic updaters.
