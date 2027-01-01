#!/usr/bin/env nu
use model_sandbox.nu run-model
let repository = ($env.FILE_PWD | path join .. .. | path expand)
let sandbox = (^mktemp -d -t lumen-navigation-model.XXXXXX | str trim)
let model = 'DesktopNavigationModel.js'
cp ($repository | path join res lumen-desktop shell $model) ($sandbox | path join $model)
cp ($repository | path join tests desktop desktop_navigation_model.qml) ($sandbox | path join shell.qml)
let run = (run-model $sandbox '10s')
let log = ($run.stdout + $run.stderr)
rm --recursive --force $sandbox
if $run.exit_code != 0 or not ($log | str contains 'PASS navigation') or ($log | str contains 'FAIL ') {
    error make {msg: $'Desktop navigation QML model failed: ($log)'}
}
print 'PASS navigation geometry, hidden exclusion, stack identity and replacement'
