#!/usr/bin/env nu
use typography_environment.nu *
use typography_ink.nu ink-count

def main [] {
    let repository = ($env.FILE_PWD | path join .. .. | path expand)
    let font_config = (package $repository 'test-owned-font-config')
    let files_package = (package $repository 'file-surfaces-rust-wip')
    let tags_package = (package $repository 'file-tags')
    let jobs_package = (package $repository 'file-jobs-rust')
    let sandbox = (^mktemp -d -t lumen-document-tabs.XXXXXX | str trim)
    cp -r ($repository | path join res lumen-desktop shell) ($sandbox | path join desktop)
    private-dirs $sandbox
    let documents = ($sandbox | path join home Documents)
    mkdir $documents
    'Disposable private item' | save ($documents | path join 'Retained selection.txt')
    let palette = (open ($repository | path join res lumen-desktop appearance palette.json))
    appearance $palette | save ($sandbox | path join appearance.json)
    let cases = (frame-grid {width: 480, height: 360} {width: 1060, height: 720})
    (open --raw ($repository | path join tests desktop document_tabs_typography.qml)
        | str replace '__CASES__' ($cases | to json --raw)
        | str replace '__PALETTES__' ($palette | to json --raw)
        | str replace --all '__DOCUMENTS__' $documents
        | str replace '__OUTPUT__' $sandbox) | save ($sandbox | path join fixture.qml)
    let settings = (environment $sandbox $font_config | merge {
        LUMEN_FILES_BIN: ($files_package | path join bin lumen-files-rust-wip)
        LUMEN_FILE_TAGS_BIN: ($tags_package | path join bin lumen-file-tags)
        LUMEN_FILE_JOBS_BIN: ($jobs_package | path join bin lumen-file-jobs)
    })
    let run = (with-env $settings { ^timeout 60s quickshell -p ($sandbox | path join fixture.qml) | complete })
    check-frames $run $palette
    rm --recursive --force $sandbox
    print 'PASS 16 production Files tab typography frames with active identity and painted ink'
}

def check-frames [run: record, palette: record] {
    let log = ($run.stdout + $run.stderr)
    if (invalid-log $run $log TABS_FAILURE) {
        error make {msg: $'Document tabs typography QML failed: ($log)'}
    }
    let receipt = ($log | lines | where {|line| $line | str contains 'TABS_RESULT '})
    if ($receipt | length) != 1 { error make {msg: $'Document tabs result missing: ($log)'} }
    let rows = ($receipt | first | split row 'TABS_RESULT ' | last | from json)
    if ($rows | length) != 16 { error make {msg: $'Document tabs expected 16 frames, got ($rows | length)'} }
    mut identities = []
    for row in $rows {
        let entry = $row.entry
        let identity = $'($entry.mode):($entry.scale):($entry.width)'
        if ($identity in $identities or
            $row.resolvedFamily != $palette.font or
            $row.pixelSize != (12 * $entry.scale | math round)) {
            error make {msg: $'Document tab metrics or identity wrong: ($identity)'}
        }
        $identities = ($identities | append $identity)
        if not ($row.capture | path exists) { error make {msg: $'Missing painted tab frame: ($row.capture)'} }
        let dimensions = (^magick identify -format '%w %h' $row.capture | str trim)
        if $dimensions != $'($entry.width) ($entry.height)' { error make {msg: $'Tab frame size wrong: ($dimensions)'} }
        ink-count $row.capture $row.label $row.color 32 --limit
    }
}
