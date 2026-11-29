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
