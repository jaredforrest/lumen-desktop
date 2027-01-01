#!/usr/bin/env nu
use typography_environment.nu *
use typography_cases.nu *

use owned_typography_frames.nu [check-frames render]

def main [consumer?: string, width?: int, mode?: string] {
    let repository = ($env.FILE_PWD | path join .. .. | path expand)
    let font_config = (package $repository 'test-owned-font-config')
    let sandbox = (^mktemp -d -t lumen-owned-text.XXXXXX | str trim)
    let documents = (prepare-documents $repository $sandbox)
    let palette = (open ($repository | path join res lumen-desktop appearance palette.json))
    appearance $palette | save ($sandbox | path join appearance.json)
    let batches = (segments $consumer $width $mode)
    let evidence = ($repository | path join artifacts owned-typography-qml ($sandbox | path basename))
    mkdir $evidence
    let tools = {
        files_package: (package $repository file-surfaces-rust-wip)
        tags_package: (package $repository file-tags)
        jobs_package: (package $repository file-jobs-rust)
    }
    mut identities = []
    for batch in $batches {
        let output = ($evidence | path join $'($batch.consumer)-($batch.width)-($batch.mode)')
        mkdir $output
        let run = (capture $repository $sandbox $output $palette
            $font_config $batch $documents $tools)
        $identities = (check-frames $run $output $palette $identities $batch)
    }
    if ($identities | length) != (($batches | length) * 16) {
        error make {msg: 'Owned typography corpus omitted cases'}
    }
    rm --recursive --force $sandbox
    print $'PASS ($identities | length) production Files/Calendar typography frames with focus and painted ink'
}

def capture [repository sandbox output palette font_config batch documents tools] {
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
        LUMEN_FILES_BIN: ($tools.files_package | path join bin lumen-files-rust-wip)
        LUMEN_FILE_TAGS_BIN: ($tools.tags_package | path join bin lumen-file-tags)
        LUMEN_FILE_JOBS_BIN: ($tools.jobs_package | path join bin lumen-file-jobs)
    })
    (with-env $settings { render ($sandbox | path join fixture.qml) })
}

def prepare-documents [repository sandbox] {
    cp -r ($repository | path join res lumen-desktop shell) ($sandbox | path join desktop)
    private-dirs $sandbox
    let documents = ($sandbox | path join home Documents)
    mkdir $documents
    'Synthetic private document' | save ($documents | path join 'An ordinary document.txt')
    'Second private document' | save ($documents | path join 'Another document.txt')
    $documents
}
