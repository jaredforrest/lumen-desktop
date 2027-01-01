use typography_environment.nu invalid-log
use typography_cases.nu identity
use typography_ink.nu ink-count

def save-evidence [output, run, log] {
    $run.stdout | save --force ($output | path join stdout.log)
    $run.stderr | save --force ($output | path join stderr.log)
    {
        exit_code: $run.exit_code,
        stdout_bytes: ($run.stdout | str length --utf-8-bytes),
        stderr_bytes: ($run.stderr | str length --utf-8-bytes)
    } | to json | save --force ($output | path join process.json)
    $log | save --force ($output | path join fixture.log)
}

export def check-frames [run, output, palette, identities, batch] {
    mut seen = $identities
    let log = ($run.stdout + $run.stderr)
    save-evidence $output $run $log
    if (invalid-log $run $log OWNED_TYPOGRAPHY_FAILURE) {
        error make {msg: $'Owned typography QML failed ($batch), exit=($run.exit_code), evidence=($output): ($log)'}
    }
    let receipt = ($log | lines | where {|line| $line | str contains 'OWNED_TYPOGRAPHY_RESULT '})
    if ($receipt | length) != 1 { error make {msg: $'Owned typography receipt missing ($batch): ($log)'} }
    let records = ($receipt | first | split row 'OWNED_TYPOGRAPHY_RESULT ' | last | from json)
    if ($records | length) != 16 { error make {msg: $'Owned typography segment has ($records | length) records'} }
    for row in $records {
        let identity = (identity $row.entry)
        if ($identity in $seen or
            $row.resolvedFamily != $palette.font or
            not $row.focusedAndRevealed or
            $row.focusable <= 0) {
            error make {msg: $'Owned typography identity, font or focus failed: ($identity)'}
        }
        $seen = ($seen | append $identity)
        if not ($row.capture | path exists) { error make {msg: $'Owned typography capture missing: ($row.capture)'} }
        let dimensions = (^magick identify -format '%w %h' $row.capture | str trim)
        if $dimensions != $'($row.entry.width) ($row.entry.height)' {
            error make {msg: $'Owned typography frame dimensions wrong: ($identity), ($dimensions)'}
        }
        ink-count $row.capture $row.paintedText $row.paintedText.color 6
        if $row.paintedEvent != null { ink-count $row.capture $row.paintedEvent $row.paintedEvent.color 6 }
    }
    $seen
}

export def render [fixture: string] {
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
