# ZIP extraction in Files

Opening a local ZIP invokes the desktop's hidden Extract ZIP intent. It opens
Files at the archive's parent and queues an `extract` operation in the existing
window-independent file-operation service. Files displays bytes processed and
Cancel. Successful extraction opens the resulting folder in the active Files
window at that location. Browser downloads and file URLs use the same handler.

The archive is preserved. Contents are written inside a private sibling directory;
only a completed extraction is published, atomically, as an archive-named folder.
An existing destination is preserved and a numbered name is chosen instead.
Cancellation, read/CRC errors and invalid entries remove unpublished output.
Absolute paths, parent traversal, symlinks, hardlinks and special files are
rejected. No existing files are replaced. Extraction reserves 64 MiB free space
and limits an individual ZIP to 100,000 entries. Password-protected archives
currently report the archive library's error; this change does not add a password
prompt or archive-content browsing.

`file-jobs` package checks cover nesting, keeping existing destinations,
publication races, cancellation, corruption and unsafe paths. The native
`archive_launcher` integration check starts a private worker, passes a file URL
with spaces through the actual desktop-entry helper, observes progress/completion
and verifies the extracted files. Its Files launcher is a stub, and its user,
runtime directory and session bus are isolated from the real desktop.
