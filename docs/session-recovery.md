# Shell recovery

The shell is a compositor client. Ordinary applications run independently. The user service restarts a failed shell after two seconds, with at most three starts within sixty seconds. After repeated failures, an independent recovery terminal explains how to inspect logs and manually retry the shell. Applications survive an ordinary shell restart. Persistent failure can end the login. The terminal service has no automatic restart and only opens when the shell reports `start-limit-hit`.

Consumers can disable the automatic terminal with `services.lumen-desktop.integrations.shellRecovery.enableFallback = false` while retaining the restart bound. `fallbackPackage` may supply a different package exposing `bin/lumen-session-recovery`.

## Supervised recovery

Lumen enables supervision, automatic logout and lock confirmation before sleep by default. The example below keeps recovery and sleep protection while disabling forced logout. Setting `supervise = false` also disables automatic logout unless explicitly overridden. Explicitly enabling logout without supervision is invalid. Set `requireLockBeforeSleep = false` independently to leave sleep policy to the host.

```nix
services.lumen-desktop.integrations.shellRecovery = {
  terminateOnFailure = false;
};
```

Use one graphical login per user manager, Home Manager's Sway systemd integration, the Lumen compositor and a Linux kernel supporting SO_PEERPIDFD. The IPC and Wayland sockets must belong to the same user and Sway process. A second graphical login on that bus is unsupported. Check the effective desktop units after a fresh login.

With supervision, an unexpected clean shell exit is retried too. An explicit service stop remains stopped. Lumen services and the launcher's app-lumen-desktop-*.scope units follow sway-session.target directly. App scopes survive shell restarts. Management stops at those ownership boundaries. Apps in foreign scopes, including browser helpers, can outlive the display. No user-wide logout or process-name kill is used.

The independent user service has a 24-second systemd watchdog. It observes the compositor and shell at two-second intervals after each probe completes. Three timed-out UI probes spanning at least six seconds allow a shell restart after rechecking the service PID. Missing commands, malformed state, a failed user bus query and an intentional stop cannot authorize logout. Monitoring the shell pauses under confirmed lock. A short healthy interval interrupts consecutive failures, and five seconds of good observations clear the incident. Probe time and scheduling add to the thresholds.

**Automatic logout can destroy unsaved work.** With terminateOnFailure enabled the guard can end the pinned login after at least 30 seconds of shell start-limit exhaustion or sustained timeouts on both Sway IPC and a separate Wayland client. It checks again before acting. It signals the original compositor by pidfd and gives it four seconds before escalating. A frozen compositor cannot present a warning. The standard recovery terminal warns about the grace period when it opens. Recover the shell manually during that interval to preserve work. A custom fallback must provide its own warning.

The guard is part of the Sway target. It cannot repair loss of the entire user manager, an externally stopped target, or the Home Manager session activation process. A failing startup prerequisite can prevent a first shell launch without exhausting the restart budget. Deliberately unknown states favor preserving work. Check the user journal for lumen-session-guard.service and lumen-desktop-shell.service.

## Sleep admission

The optional system service runs as the configured user before [sleep.target](https://www.freedesktop.org/software/systemd/man/latest/systemd.special.html#sleep.target). This avoids depending solely on the finite [logind delay](https://www.freedesktop.org/software/systemd/man/latest/logind.conf.html#InhibitDelayMaxSec=). The service skips users with no Sway process, rejects ambiguous ownership and asks the user manager to check the matching display. A locker runs in its own cgroup so it can survive the launcher's exit. Confirmation requires a current, locked compositor snapshot. Admission fails on timeout or unavailable authority. Test the service with disposable credentials before enabling this on a laptop. A failed check can leave a closed laptop awake.

Keep the host idle and before-sleep rules. This gate covers systemd sleep transactions. Physical firmware, a direct kernel sleep request and release of a lock after a successful check are outside its control. A dead locker can leave a secure lock without an authentication surface. Never infer an unlock from its death. The host must retain an authenticated recovery route.

## Validation

Run the session-lock-status, consumer-boundary, recovery-policy-vm, session-recovery-fallback, lock-launcher, greeter-wrapper and source-contracts checks. Verify the actual consumer in an isolated graphical login. Exercise deliberate stops, freezes, missing probe tools, a second output while locked, denied sleep, scoped and unrelated background jobs, normal logout and subsequent login. Test real suspend and first-frame privacy separately before authorizing host deployment.

The Rust `lumen-lifecycle-native-fixture recovery` scenario starts two actual GTK text documents, enters synthetic unsaved text with physical keyboard events, then kills the actual shell with SIGKILL while a menu and then the Dock hold keyboard input. Each restart must expose a working menu within five seconds after the explicit supervisor start. Both client process identities, compositor container identities and modified text remain; exactly two client windows are reported. Real input must work during the outage and after the recovered menu and Dock dismiss. The fixture supplies private audio and explicit unavailable unrelated hardware producers in a detached namespace. All child logs are checked after reaping.

The native fixture explicitly starts the replacement process; it does not run a systemd user manager. The compiled Rust recovery helper has a separate eight-case endpoint check covering healthy and failed statuses, malformed or unavailable status, terminal failure, instruction text and interactive-shell handoff. Test endpoints replace only the immutable status, terminal and shell executables. Production commands use the user manager explicitly and never retry automatically.

`nix build .#checks.x86_64-linux.recovery-policy-vm` exercises the real systemd user manager in a disposable software-emulated VM. The fixture derives the restart budget, fallback and session ownership policy from the public module, substitutes disposable process endpoints, and asserts the user manager's unit lookup scope before starting them. Three crashes must exhaust the budget, start a separate held recovery process and preserve an independent client process identity. Explicit reset/start must recover the shell; the recovery process must remain independent. A second service proves the disabled fallback has no handler. Stopping the graphical target must retire all session-owned processes. The serial log is retained in the check output; failed-service diagnostics are expected evidence of the injected crashes.

The VM has no host filesystem shares or external network. Software-emulated boot has a bounded 600-second outer budget; the guest's state assertions retain separate thirty-second deadlines. CI runs checks with one build job and two compiler cores so boot does not compete with other compiler jobs on its runner. These are test resource bounds, not boot-performance targets. The VM proves supervisor policy, not a real recovery terminal's appearance, physical power loss, login recovery or live-system activation. Native client-survival and endpoint tests establish their separate boundaries; none alone establishes all recovery behavior.
