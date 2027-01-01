#!/usr/bin/env nu
use typography_environment.nu [private-dirs appearance environment package]
use paint_pixels.nu *
let repository = ($env.FILE_PWD | path join .. .. | path expand)
let appearance_package = (package $repository appearance-runtime)
let appearance_binary = ($appearance_package | path join bin lumen-appearance)
let sandbox = (^mktemp -d -t lumen-switch-paint.XXXXXX | str trim)
cp -r ($repository | path join res lumen-desktop shell) ($sandbox | path join assets)
private-dirs $sandbox
let palette = (open ($repository | path join res lumen-desktop appearance palette.json))
appearance $palette | save ($sandbox | path join appearance.json)
mut cases = []
for mode in [light dark] {
    for accent in [blue purple pink red orange yellow green graphite] {
        for contrast in [false true] {
            let resolved = (^$appearance_binary --resolve-palette $mode $accent ($contrast | into string) | from json)
            for checked in [false true] {
                $cases = ($cases | append {mode: $mode, accent: $accent, contrast: $contrast, checked: $checked,
                    colors: $resolved})
            }
        }
    }
}
let qml = ($sandbox | path join shell.qml)
(open --raw ($repository | path join tests desktop switch_indicator_paint.qml)
    | str replace '__CASES__' ($cases | to json --raw)) | save $qml
let run = (with-env (environment $sandbox | merge {
    LUMEN_SWITCH_CAPTURE_DIR: $sandbox
}) { ^timeout 30s quickshell -p $qml | complete })
let log = ($run.stdout + $run.stderr)
if ($run.exit_code != 0 or
    ($log | str contains SWITCH_PAINT_FAILURE) or
    ($log | str contains ReferenceError) or
    ($log | str contains TypeError)) {
    error make {msg: $'Switch QML capture failed: ($log)'}
}
let receipt = ($log | lines | where {|line| $line | str contains 'SWITCH_PAINT_RESULT '})
if ($receipt | length) != 1 { error make {msg: $'Missing switch paint receipt: ($log)'} }
let rows = ($receipt | first | split row 'SWITCH_PAINT_RESULT ' | last | from json)
if ($rows | length) != ($cases | length) { error make {msg: 'Switch paint case count changed'} }
for row in $rows {
    let rect = $row.rect
    let x = (($rect.x * 3) | math round | into int)
    let y = (($rect.y * 3) | math round | into int)
    let width = (($rect.width * 3) | math round | into int)
    let height = (($rect.height * 3) | math round | into int)
    let geometry = $'($width)x($height)+($x)+($y)'
    let histogram = (^magick $row.capture -crop $geometry +repage -format '%c' histogram:info: | lines)
    mut best = 0.0
    mut best_pixels = 0
    for color in [$row.thumb $row.boundary] {
        mut matching = 0
        mut weakest = 1000.0
        for line in $histogram {
            let parts = ($line | split row ':')
            let parsed = ($line | parse -r 'srgba?\((?<r>\d+),(?<g>\d+),(?<b>\d+)(?:,[^)]+)?\)')
            if ($parsed | is-empty) { continue }
            let pixel = ($parsed | first)
            let actual = (rgb $pixel)
            let difference = (distance $actual $color)
            if $difference <= 16 {
                let count = ($parts.0 | str trim | into int)
                $matching += $count
                let ratio = (contrast-ratio $actual $row.fill)
                if $ratio < $weakest { $weakest = $ratio }
            }
        }
        if $matching >= 5 and $weakest > $best {
            $best = $weakest
            $best_pixels = $matching
        }
    }
    if $best < 3 or $best_pixels < 5 {
        let id = $'($row.mode), ($row.accent), checked=($row.checked)'
        error make {msg: $'Switch boundary failed: ($id), contrast=($best), pixels=($best_pixels)'}
    }
}
rm --recursive --force $sandbox
print $'PASS (($rows | length)) production switch accent, mode, contrast and on/off paint cases'
