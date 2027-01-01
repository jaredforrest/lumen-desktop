#!/usr/bin/env nu
use typography_environment.nu *
use typography_ink.nu ink-count

let repository = ($env.FILE_PWD | path join .. .. | path expand)
let font_config = (package $repository 'test-owned-font-config')
let sandbox = (^mktemp -d -t lumen-utility-text.XXXXXX | str trim)
cp -r ($repository | path join res lumen-desktop shell) ($sandbox | path join desktop)
private-dirs $sandbox
let palette = (open ($repository | path join res lumen-desktop appearance palette.json))
appearance $palette | save ($sandbox | path join appearance.json)
mut count = 0
for consumer in [TextTools Remote Info] {
    let views = (if $consumer == TextTools { [Dictionary Dictation Shortcuts] }
        else if $consumer == Remote { [Connections] }
        else { [Information] })
    for mode in [light dark] {
        let output = ($sandbox | path join $'($consumer)-($mode)')
        mkdir $output
        mut cases = []
        for scale in [1.0 1.15 1.3 1.5] {
            for small in [false true] {
                for view in $views {
                    $cases = ($cases | append {
                        consumer: $consumer, mode: $mode, scale: $scale, small: $small, view: $view
                    })
                }
            }
        }
        (open --raw ($repository | path join tests desktop owned_utility_typography_qml.qml)
            | str replace '__CASES__' ($cases | to json --raw)
            | str replace '__PALETTE__' ($palette | to json --raw)
            | str replace '__OUTPUT__' $output) | save --force ($sandbox | path join fixture.qml)
        let settings = (environment $sandbox $font_config | merge {
            LUMEN_UNIFIED_OWNED_HEADERS: '1'
            LUMEN_NATIVE_WINDOW_CONTROLS: '0'
        })
        let run = (with-env $settings { ^timeout 30s quickshell -p ($sandbox | path join fixture.qml) | complete })
        let log = ($run.stdout + $run.stderr)
        if (invalid-log $run $log UTILITY_TYPOGRAPHY_FAILURE) {
            error make {msg: $'Utility typography QML failed ($consumer) ($mode): ($log)'}
        }
        let receipt = ($log | lines | where {|line| $line | str contains 'UTILITY_TYPOGRAPHY_RESULT '})
        if ($receipt | length) != 1 { error make {msg: $'Utility typography receipt missing: ($log)'} }
        let rows = ($receipt | first | split row 'UTILITY_TYPOGRAPHY_RESULT ' | last | from json)
        if ($rows | length) != ($cases | length) {
            error make {msg: $'Utility typography case count wrong: ($consumer) ($mode)'}
        }
        for index in 0..(($rows | length) - 1) {
            let row = ($rows | get $index)
            if ($row.entry != ($cases | get $index) or
                $row.resolvedFamily != $palette.font or
                $row.pixelSize <= 0 or
                $row.target.width <= 0 or
                $row.target.height <= 0) {
                error make {msg: $'Utility text metrics wrong: ($row)'}
            }
            let frame = ($output | path join $'($index).png')
            if not ($frame | path exists) { error make {msg: $'Utility painted frame missing: ($frame)'} }
            ink-count $frame $row.textBounds $row.color 2
            $count += 1
        }
    }
}
if $count != 80 { error make {msg: $'Expected 80 utility typography cases, got ($count)'} }
rm --recursive --force $sandbox
print 'PASS 80 production utility typography frames with focus, roles and painted ink'
