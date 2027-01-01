#!/usr/bin/env nu
use typography_environment.nu *
use typography_ink.nu ink-count

def main [] {
    let repository = ($env.FILE_PWD | path join .. .. | path expand)
    let font_config = (package $repository 'test-owned-font-config')
    let provider_package = (package $repository 'test-desktop-policy-fixture')
    let sandbox = (^mktemp -d -t lumen-overview-text.XXXXXX | str trim)
    cp -r ($repository | path join res lumen-desktop shell) ($sandbox | path join desktop)
    private-dirs $sandbox --bin
    let provider = ($provider_package | path join bin overview_typography_provider)
    ln -s $provider ($sandbox | path join bin lumen-window-overview)
    let palette = (open ($repository | path join res lumen-desktop appearance palette.json))
    appearance $palette | save ($sandbox | path join appearance.json)
    let cases = (frame-grid {width: 560, height: 480} {width: 880, height: 560})
    (open --raw ($repository | path join tests desktop overview_typography_qml.qml)
        | str replace '__CASES__' ($cases | to json --raw)
        | str replace '__PALETTES__' ($palette | to json --raw)
        | str replace '__OUTPUT__' $sandbox) | save ($sandbox | path join fixture.qml)
    let settings = (environment $sandbox $font_config | merge {
        PATH: ($env.PATH | prepend ($sandbox | path join bin))
    })
    let run = (with-env $settings { ^timeout 60s quickshell -p ($sandbox | path join fixture.qml) | complete })
    check-frames $run $palette
    rm --recursive --force $sandbox
    print 'PASS 48 production Overview typography frames with focus and painted ink'
}

def check-frames [run: record, palette: record] {
    let log = ($run.stdout + $run.stderr)
    if (invalid-log $run $log OVERVIEW_TEXT_FAILURE) {
        error make {msg: $'Overview typography QML failed: ($log)'}
    }
    let receipt = ($log | lines | where {|line| $line | str contains 'OVERVIEW_TEXT_RESULT '})
    if ($receipt | length) != 1 { error make {msg: $'Overview typography result missing: ($log)'} }
    let rows = ($receipt | first | split row 'OVERVIEW_TEXT_RESULT ' | last | from json)
    if ($rows | length) != 48 { error make {msg: $'Overview expected 48 frames, got ($rows | length)'} }
    mut identities = []
    for row in $rows {
        let entry = $row.entry
        let identity = $'($entry.mode):($entry.scale):($entry.width):($row.phase)'
        if $identity in $identities or $row.font != (12 * $entry.scale | math round) or ($row.focusName | is-empty) {
            error make {msg: $'Overview font, focus or identity wrong: ($identity)'}
        }
        $identities = ($identities | append $identity)
        if not ($row.capture | path exists) { error make {msg: $'Missing Overview frame: ($row.capture)'} }
        ink-count $row.capture $row.paintedText $row.paintedColor 32 --limit
    }
}
