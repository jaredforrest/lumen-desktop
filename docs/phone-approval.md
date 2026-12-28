# Phone approval

The optional Rust broker serves one action over a private Tailscale connection.
The host imports `packages/phone-approval-service.nix` with a fixed system
oneshot unit, packaged broker, trusted description, host IPv4 and port,
peer IPv4, stable node ID, numeric owner, requesting login and dedicated
service account. Each action needs a separate locked account, port and
exact Polkit start rule. Never grant a command runner or allow the browser
to supply a unit. Do not enable a public proxy. The service uses HTTP inside
the encrypted tailnet and binds exclusively to tailscale0.

Start the broker on demand and wait for Pending in its current journal
invocation. Read /run/<account>/code as the requesting login. Deliver that
six-digit code privately, separately from the URL. Never log it or include
it in a URL. The requester and enrolled phone are both trusted. The code
does not prove user presence or provide hardware-backed authentication.

The page validates the peer through local tailscaled on each request.
A token binds the form to the current request. Three bad codes, denial,
expiry after ten minutes or a successful decision end the challenge.
The service reports the systemd job result for 30 seconds. Verify the
target's own postconditions before claiming a deployment or recovery.
Size the runtime limit to include the approval window, job and result.
A timeout or disconnected browser does not imply cancellation of the job.

## Testing

Build the phone-approval check, then exercise the packaged binary with
isolated network interfaces, a synthetic identity and a fake service manager.
The fixture needs Linux user and network namespaces, iproute2, curl, acl,
which, coreutils and Rust.

    nix build .#phone-approval --out-link /tmp/lumen-approval-package
    rustc --edition 2024 -D warnings tests/auth/phone_approval.rs -o /tmp/lumen-approval-fixture
    /tmp/lumen-approval-fixture /tmp/lumen-approval-package/bin/lumen-phone-approval

This fixture does not exercise a real phone, Polkit or privileged action.
