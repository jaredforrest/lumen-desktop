One-shot real-login capture

Enable services.lumen-desktop.diagnostics.profileLogin for one diagnostic boot.
The shell launcher execs normally, retaining systemd's MainPID. On its first
launch it records QML creation, compilation, bindings, signals, JavaScript and
scene graph work, plus shell/profiler CPU and concurrent user-service counters.
No input-event, memory or debug-message features are requested. The upstream
profiling mode binds only to loopback and advertises profiler services, not the
JavaScript debugger or inspector. Recording still adds diagnostic overhead.

The private directory is $XDG_STATE_HOME/lumen-desktop/login-profile-v1 (normally
~/.local/state/lumen-desktop/login-profile-v1). Keep these files local: source
locations and binding details can contain application context. Metadata records
the boot ID, source system and monotonic start. shell.qtd is Qt's XML profile;
samples.jsonl has monotonic timestamps and raw kernel CPU counters. result.json
reports completion separately from whether desktop readiness was reached.

Capture ends just after the existing readiness check, with a 15-second limit.
A collector failure terminates only a shell still blocked before IPC/GUI startup;
the normal on-failure policy restarts it without profiling. An existing attempted
marker prevents every subsequent launch from enabling profiling. Disable the
option after collection. Do not use instrumented timings to claim a speed gain;
compare repeated normal logins after the measured change.

The separate `resources PID READY_FILE` mode does not attach a QML profiler,
open a listener, stop a process, or request debugging. It samples CPU, scheduler
wait, page-fault and I/O counters every100ms for at most8seconds. Start it before
the authenticated compositor to capture the interval omitted by a shell-only
profile. READY_FILE must contain this boot's ID after the normal functional
desktop-ready check passes; a stale marker does not end the capture.

Output is private under login-resources-v1/BOOT_ID alongside login-profile-v1.
Each boot is attempted once. Metadata identifies the observed Sway process;
samples also include user/system service CPU counters and per-thread counters
for the shell, WirePlumber and AirPods companion (at most64threads per process,
with an explicit truncation flag). Process arguments, input and window contents
are not collected. Use the counters to separate CPU work, runnable delay and
file faults; do not infer a boot improvement from a quiet private session.
