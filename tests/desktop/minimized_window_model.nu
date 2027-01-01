#!/usr/bin/env nu
use model_sandbox.nu run-model
let repository = ($env.FILE_PWD | path join .. .. | path expand)
let sandbox = (^mktemp -d -t lumen-minimized-model.XXXXXX | str trim)
for name in [MinimizedWindowState.qml DockModel.js DockInteraction.js] {
    cp ($repository | path join res lumen-desktop shell $name) ($sandbox | path join $name)
}
cp ($repository | path join tests desktop minimized_window_model.qml) ($sandbox | path join shell.qml)
let run = (run-model $sandbox '12s')
let log = ($run.stdout + $run.stderr)
if ($run.exit_code != 0 or
    not ($log | str contains 'PASS retained minimized capabilities') or
    ($log | str contains 'Fontconfig error:')) {
    error make {msg: $'Minimized window QML model failed: ($log)'}
}
rm --recursive --force $sandbox
print 'PASS retained minimized capabilities, live bindings, stale pointer/replacement refusal and application default'
