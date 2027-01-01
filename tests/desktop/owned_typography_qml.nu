#!/usr/bin/env nu
use typography_environment.nu *
use typography_cases.nu *

use owned_typography_frames.nu check-frames

def render [fixture: string] {
    let socket = ($env.XDG_RUNTIME_DIR | path join lumen-file-operations.sock)
    let server = (job spawn { ^($env.LUMEN_FILE_JOBS_BIN) serve })
    try {
        for _ in 1..100 {
            if ($socket | path exists) { break }
            sleep 20ms
        }
        if not ($socket | path exists) { error make {msg: 'Private file jobs service did not start'} }
        let run = (^timeout --kill-after=5s 30s quickshell -p $fixture | complete)
        job kill $server
        $run
    } catch {|err|
        try { job kill $server }
        error make $err.raw
    }
}

def main [consumer?: string, width?: int, mode?: string] {
    let repository = ($env.FILE_PWD | path join .. .. | path expand)
    let font_config = (package $repository 'test-owned-font-config')
    let files_package = (package $repository 'file-surfaces-rust-wip')
    let tags_package = (package $repository 'file-tags')
    let jobs_package = (package $repository 'file-jobs-rust')
    let sandbox = (^mktemp -d -t lumen-owned-text.XXXXXX | str trim)
    cp -r ($repository | path join res lumen-desktop shell) ($sandbox | path join desktop)
    private-dirs $sandbox
    let documents = ($sandbox | path join home Documents)
    mkdir $documents
    'Synthetic private document' | save ($documents | path join 'An ordinary document.txt')
    'Second private document' | save ($documents | path join 'Another document.txt')
    let palette = (open ($repository | path join res lumen-desktop appearance palette.json))
    appearance $palette | save ($sandbox | path join appearance.json)
    let batches = (segments $consumer $width $mode)
    let evidence = ($repository | path join artifacts owned-typography-qml ($sandbox | path basename))
    mkdir $evidence
    mut identities = []
    for batch in $batches {
        let output = ($evidence | path join $'($batch.consumer)-($batch.width)-($batch.mode)')
        mkdir $output
        let expected = (cases $batch.consumer $batch.width $batch.mode)
        (open --raw ($repository | path join tests desktop owned_typography_qml.qml)
            | str replace '__CASES__' ($expected | to json --raw)
            | str replace '__FAMILY__' ($palette.font | to json --raw)
            | str replace '__PALETTES__' ($palette | to json --raw)
            | str replace --all '__DOCUMENTS__' $documents
            | str replace '__OUTPUT__' $output) | save --force ($sandbox | path join fixture.qml)
        let runtime = ($sandbox | path join runtime ($output | path basename))
        mkdir $runtime
        ^chmod 700 $runtime
        let settings = (environment $sandbox $font_config | merge {
            XDG_RUNTIME_DIR: $runtime
            LUMEN_FILES_BIN: ($files_package | path join bin lumen-files-rust-wip)
            LUMEN_FILE_TAGS_BIN: ($tags_package | path join bin lumen-file-tags)
            LUMEN_FILE_JOBS_BIN: ($jobs_package | path join bin lumen-file-jobs)
        })
        let run = (with-env $settings { render ($sandbox | path join fixture.qml) })
        $identities = (check-frames $run $output $palette $identities $batch)
    }
    if ($identities | length) != (($batches | length) * 16) {
        error make {msg: 'Owned typography corpus omitted cases'}
    }
    rm --recursive --force $sandbox
    print $'PASS ($identities | length) production Files/Calendar typography frames with focus and painted ink'
}
