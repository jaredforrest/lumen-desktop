#!/usr/bin/env nu
use typography_environment.nu [private-dirs appearance environment package]
use paint_pixels.nu *
let repository = ($env.FILE_PWD | path join .. .. | path expand)
let appearance_package = (package $repository appearance-runtime)
let appearance_binary = ($appearance_package | path join bin lumen-appearance)
let sandbox = (^mktemp -d -t lumen-semantic-paint.XXXXXX | str trim)
cp -r ($repository | path join res lumen-desktop shell) ($sandbox | path join assets)
private-dirs $sandbox
let palette = (open ($repository | path join res lumen-desktop appearance palette.json))
appearance $palette | save ($sandbox | path join appearance.json)
mut cases = []
for mode in [light dark] {
    for high_contrast in [false true] {
        let colors = (^$appearance_binary --resolve-palette $mode blue ($high_contrast | into string) | from json)
        for width in [580 220] {
            $cases = ($cases | append {mode: $mode, contrast: $high_contrast, width: $width, colors: $colors})
        }
    }
}
let qml = ($sandbox | path join shell.qml)
(open --raw ($repository | path join tests desktop semantic_state_paint.qml)
    | str replace '__CASES__' ($cases | to json --raw)) | save $qml
let run = (with-env (environment $sandbox | merge {
    LUMEN_SEMANTIC_CAPTURE_DIR: $sandbox
}) { ^timeout 20s quickshell -p $qml | complete })
let log = ($run.stdout + $run.stderr)
if ($run.exit_code != 0 or
    ($log | str contains SEMANTIC_PAINT_FAILURE) or
    ($log | str contains ReferenceError) or
    ($log | str contains TypeError)) {
    error make {msg: $'Semantic QML capture failed: ($log)'}
}
let receipt = ($log | lines | where {|line| $line | str contains 'SEMANTIC_PAINT_RESULT '})
if ($receipt | length) != 1 { error make {msg: $'Missing semantic paint receipt: ($log)'} }
let cases = ($receipt | first | split row 'SEMANTIC_PAINT_RESULT ' | last | from json)
if ($cases | length) != 8 { error make {msg: 'Expected eight semantic theme, contrast and width cases'} }
for case in $cases {
    if $case.checkedThumb != 16 or not $case.disabled or not ($case.radio | str contains Connected) {
        error make {msg: 'Non-hue switch, radio or disabled state missing'}
    }
    for row in $case.statuses {
        let ratio = (contrast-ratio $row.foreground $row.background)
        if $ratio < 4.5 { error make {msg: $'Status contrast below 4.5:1: ($case.mode), ($row.severity), ($ratio)'} }
        if $row.severity != info {
            let prefix = ($row.severity | str capitalize) + ':'
            if ($row.padding <= 0 or
                $row.padding >= ($row.rect.width / 2) or
                not ($row.visibleTexts | any {|text| $text | str starts-with $prefix})) {
                error make {msg: $'Visible non-hue status label missing: ($row.severity)'}
            }
        }
        let rect = $row.rect
        let x = (($rect.x * 2) | math round | into int)
        let y = (($rect.y * 2) | math round | into int)
        let width = (($rect.width * 2) | math round | into int)
        let height = (($rect.height * 2) | math round | into int)
        let geometry = $'($width)x($height)+($x)+($y)'
        let histogram = (^magick $case.capture -crop $geometry +repage -format '%c' histogram:info: | lines)
        mut ink = 0
        for line in $histogram {
            let parsed = ($line | parse -r 'srgba?\((?<r>\d+),(?<g>\d+),(?<b>\d+)(?:,[^)]+)?\)')
            if ($parsed | is-empty) { continue }
            let pixel = ($parsed | first)
            let actual = (rgb $pixel)
            let distance = (distance $actual $row.foreground)
            if $distance <= 3 { $ink += ($line | split row ':' | first | str trim | into int) }
        }
        if $ink < 10 { error make {msg: $'Status text was not painted: ($case.mode), ($row.severity), pixels=($ink)'} }
    }
}
rm --recursive --force $sandbox
print 'PASS eight production semantic states with painted text contrast and visible non-hue labels'
