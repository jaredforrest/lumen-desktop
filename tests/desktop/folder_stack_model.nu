#!/usr/bin/env nu
use model_sandbox.nu run-model
let repository = ($env.FILE_PWD | path join .. .. | path expand)
let sandbox = (^mktemp -d -t lumen-folder-model.XXXXXX | str trim)
cp ($repository | path join res lumen-desktop shell FolderStackModel.js) ($sandbox | path join FolderStackModel.js)
cp ($repository | path join tests desktop folder_stack_model.qml) ($sandbox | path join shell.qml)
let run = (run-model $sandbox '10s')
let log = ($run.stdout + $run.stderr)
if $run.exit_code != 0 or not ($log | str contains 'PASS stack captured') or ($log | str contains 'FAIL ') {
    error make {msg: $'Folder stack QML model failed: ($log)'}
}
rm --recursive --force $sandbox
print 'PASS captured row/generation/folder/version, footer and uint64 strings'
