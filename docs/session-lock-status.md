# Session lock status

Lumen publishes the compositor's session lock state for desktop applications. A screen locker, a blank display and the decorative screen saver are separate things. Only the compositor's confirmed lock state drives normal transitions.

The Lumen module starts `lumen-session-lock-status.service` with the Sway session. It is independent of the shell and runs before the shell starts. The unit uses the session bus name for readiness. It cannot replace an existing owner and will not let a subsequent instance replace it. A host with a different owner should set `services.lumen-desktop.integrations.sessionLockStatus.enable = false`. A single graphical session per user bus is assumed.

## Contract

At `/org/freedesktop/ScreenSaver` on the session bus, name and interface `org.freedesktop.ScreenSaver`, the service provides two read-only operations.

* `GetActive() → boolean` returns the last confirmed state. Unknown state is reported as active.
* `ActiveChanged(boolean)` reports lock and release. A consumer should subscribe, check the owner, read initial state, and repeat on owner changes. A missed interval can result in an active notification followed immediately by an inactive one. Treat active as a request to lock. Inactive grants no permission to reveal protected data.

The interface does not implement idle inhibition, lock commands, authentication or credential exchange. The name is also used for [idle inhibition](https://specifications.freedesktop.org/idle-inhibit-spec/latest/). Consumers requiring an existing inhibition service should retain that owner. A session bus event cannot prove that any other process acted on it. Applications must keep their own security policy.

## Delivery and failure handling

The service subscribes to tick and shutdown messages before reading `GET_VERSION` on the same Sway IPC connection. Both pinned compositor builds send the `lumen-session-lock` tick. Other local processes can send ticks, so the service treats each matching tick only as a reason to read `lumen_session_lock`. It checks protocol version, availability, revision, state, socket identity and peer user. Same-user clients are not an authenticated security boundary.

A changed revision between two unlocked samples causes a protective lock notification before reporting the current inactive state. The same conservative replay applies on restart after a prior transition. Duplicate snapshots do not change state. Lock abandonment keeps the session active. Missed transitions, outages and restarts can therefore trigger an extra application lock.

Sway replies and partial frames have a one-second deadline. The five-second health check detects a silent compositor stall even without a tick. If the connection is lost, state is inconsistent or the socket changes, the service reports active and retries at one-second intervals. The service manager restarts the process after a bus failure. This does not make delivery synchronous with the Wayland lock. The compositor never waits for the service or for an application.

## Tests

```sh
nix build .#session-lock-status --no-link -L
nix build .#checks.x86_64-linux.consumer-boundary .#checks.x86_64-linux.source-contracts --no-link -L
```

The package tests run against a private bus without activation and a synthetic Unix socket. They cover malformed responses, revision gaps, conflicting owners, untrusted wake-ups, timeout, disconnect and socket replacement. The module check covers ordering and opting out. For end-to-end checks use a separate headless compositor and private session. Observe the bus before acquiring a real session lock. Confirm the same state through the compositor and the bus, including service restart during lock, abandoned lock takeover and compositor loss. Never exercise power actions or personal profiles from the test suite.
