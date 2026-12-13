# Application desktop assignment

Window Overview offers No assignment, All desktops on current display, a logical
desktop, or a connected display. The advertised application identity is exact
(`wayland:app_id` or `x11:class`), persisted in the existing private state file;
it is a placement hint, not an authenticated application identity.

The supported native provider presents ordinary tiled, floating and grouped
windows on the visible desktop of their owning display. The original container,
foreign identity, workspace, parent, sibling order, tiling ratios and saved
placement remain structural origin facts. A tiled window uses a floating
presentation in the existing floating scene layer; this deliberately does not
promise reference geometry or animation. It shares ordinary floating stacking,
raising and hit testing rather than using a permanent topmost overlay. No scene
or native window is cloned, floated structurally or automatically ungrouped.

Off-origin tiled pointer move/resize and ambiguous nonview floating-ancestor
gestures are declined before starting a native seat operation. Direct floating
view gestures can move and resize the presentation: same-output movement retains
structural origin, while an explicit cross-output drag updates owning output and
revision. Off-origin edge-layout preview/commit is suppressed; the ordinary
origin-desktop edge gesture remains available. These pointer rules do not change
the separate direct native geometry command interface.

Group selection and one-at-a-time presentation, application hide, minimize,
Show Desktop and native session-lock shielding remain independent. Projection
overrides only workspace visibility. A foreground fullscreen request deliberately
activates the retained origin desktop, then enters normal fullscreen. Background
or unsupported requests cannot move the window or silently activate its origin.
Saved fullscreen restoration remains an internal placement operation; restoring
without focus preserves the current desktop and focused application.

Each instance keeps its owning display. Explicit user moves and output fallback
update the origin and invalidate stale presentation witnesses. The provider
reports bounded versioned origin/effective metadata and a monotonic revision;
typed changes require the exact foreign identity, PID, origin workspace/output
and revision. Effective placement is separate from structural occupancy and
restoration. Unsupported or suspended metadata remains an inventory member,
while affected scoped actions refuse unavailable placement. Global activation
retains normal native restore behavior.

Known nonmodal owned families retain one structural origin/output, with at most
16 members and a bounded parent chain. Each member needs its own direct flag;
the exact `owned-family-pending` state permits staging that member's explicit
intent after all native static checks. An application's assignment never grants
authority over another application's utility child. A modal member suspends the
whole family at its retained origin, where normal foreground/global activation
remains usable. Foreground owned-child mapping deliberately activates that
origin; background mapping preserves the existing focused application and
desktop. Unknown relationships and over-bound families do not gain projection.
Clearing a currently presented foreground member keeps its affected family usable
at origin; unrelated background changes do not steal focus. Membership, parent,
direct flags and origin facts revise the observation independently of raise order.

Managed X11 projection requires the provider's native role support and a known
XRes process identity. Genuine older providers and the exact older
`native-view-required` X11 role discriminator retain the independent-floating sticky path.
Those legacy paths' unsupported grouped/tiled, relationship and saved-placement constraints
remain explicit pending states. The public assignment route admits intact
native groups only when valid native projection metadata is present; missing,
malformed or unsupported-version metadata does not waive legacy constraints.
Multiple instances remain on their own displays, and no window is copied onto
a different physical display.

The watcher subscribes with an acknowledged native IPC handshake before its
initial snapshot. It reconciles current eligible instances after restart, new
windows, layout/output events, and pending role changes that do not emit events.
A one-second fallback checks only active membership policies. Assignment changes
through Overview and the existing command adapter also reconcile immediately.

Only native projection or sticky changes owned by this policy are reversed when
clearing or replacing an assignment. A suspended native instance retains its
claim until an exact checked clear becomes possible. Ownership records bind
the compositor socket session, container ID, PID and process start time. Existing
sticky windows remain sticky; reused native IDs or process instances never
inherit an old ownership record. Native IPC does not expose the author of a
concurrent sticky change; the policy owns the property it enabled while the
assignment remains active. It does not claim to arbitrate simultaneous external
writers. Closing/restarting the compositor drops old ownership without sending
commands to replacement windows.

## Verification

`tests/ci/all-desktops-projection.nu` runs the real production shell and native
providers sequentially inside the existing application-isolation boundary. It
covers group/guard/fullscreen transitions, physical stacking and global restore,
effective-desktop close/hide behavior, real protocol requests and output changes,
native lock input, bounded owned families, and physical pointer policy. Every
case retains its exact immutable pins and full native receipts beneath
`artifacts/native-projection-*`. `--only projection-drag` selects the finite
pointer corpus; `--run-id` chooses a fresh output suffix and never reuses results.

The physical pointer corpus has thirteen checks per provider, including a real
green-button fullscreen control, declined off-origin tiled and ancestor gestures,
ordinary floating move/resize, an actual on-origin edge preview and commit,
cross-output ownership change and stale-origin refusal. Explicit desktop
navigation and automatic back-and-forth use the effective focused desktop.
The core corpus separately proves foreground clear remains usable at origin
with an instrumented GTK pointer recipient, while background clear preserves an
independent application's focus, geometry and desktop. The production AppSwitcher
corpus freezes the exact selected foreign identity before commit, including
direct fullscreen away/back and suspended assigned-pair activation. These last
actions invoke the production switcher command interface; they are not a claim
about physical shortcut delivery. Native capture is additionally required for
the supported native cases; the paired fallback keeps the exact QObject identity.

Foreground-clear pointer checks wait for a fresh enter or motion event from the
exact owned GTK window at the intended client-local coordinate and client size
before pressing. Pending tree geometry, keyboard focus and a pointer-driver
roundtrip alone do not establish that a scene transaction has applied. The
existing core and interaction journeys enforce this on both providers, retaining
the raw press coordinate and exact recipient count afterward.

`lumen-lifecycle-native-fixture projection-clear-readiness` is a manual causal
diagnostic, with the same launcher/provider/output arguments as other projection
journeys. It briefly pauses an independently owned configure participant through
a pidfd while the input target remains runnable, showing that an immediate press
at pending geometry can miss, then requiring a fresh target witness and exact
press after resumption. All error paths resume the participant before fixture
cleanup. This diagnostic deliberately retains the ordinary compositor timeout;
if scheduling lets that timeout expire before the negative, it refuses to claim
the reproduction. It is not an automatic CI negative or a retry-until-pass test.
The historical interaction timeout lacked a hit-event trace and is retained as
separate evidence rather than asserting its precise cause from a later pass.

```sh
nix-shell -p cargo rustc --run 'CARGO_TARGET_DIR=/tmp/lumen-spaces-target cargo test --offline --manifest-path res/lumen-desktop/spaces/Cargo.toml'
nix build .#shell .#compositor-basic .#compositor .#test-window-relationships
```

Run `lumen-desktop-policy-fixture application` with `--launcher` pointing to
the built shell launcher, `--sway` to the basic or effects compositor, `--client`
to the built `lumen-test-window-relationships`, and a new `--output` directory.
Add `--effects` for the effects compositor. The fixture records the actual
GET_VERSION response and selects a separate capability-aware corpus. An unknown
capability version fails closed. CI runs both renderers with native projection
and both genuinely capability-absent providers built with
`allDesktopProjection = false`; it never fabricates an absent capability on a
modern provider. The legacy nine-check sticky/tiled/group-refusal corpus remains
intact. The seven-check native corpus checks origin/effective separation,
preexisting sticky ownership, tiled/fullscreen eligibility, opposing group
visibility masks, actual parent/modal changes, watcher restart and survival,
future instances and output lifecycle. It asserts native metadata and structure;
the provider's separate acceptance covers scene paint and hit testing.
CI retains snapshots,
Overview captures and the result manifest. The fixture uses private HOME/XDG,
activation-free D-Bus, synthetic application processes and nested outputs. It
uses the production Overview assignment control with real keyboard input and
never contacts a host compositor or personal application.

## Session package baseline

Consumers on an older OS package set can set `services.lumen-desktop.packageSet`
to Lumen's locked `nixpkgs` input. Session applications and their Qt runtime then
use that validated baseline without changing the host kernel or base packages.
Keep the Lumen `nixpkgs` input independent rather than making it follow the host
input when using this option. Use Lumen's exported `compositor` and
`compositor-basic` packages for the separately pinned compositor baseline.
