export def check-diagnostics [output: string] {
    let absent = [
        'WARN: PulseAudioService: pa_context_connect() failed'
        'ERROR quickshell.service.pipewire.loop: Failed to connect pipewire context. Errno: 112'
        'WARN quickshell.bluetooth: Could not connect to DBus. Bluetooth integration is not available.'
    ]
    let diagnostics = (glob ($output | path join result 'desktop*.log') | each {|path|
        let normalized = (open --raw $path | ansi strip | lines
            | where {|line| $line =~ '\b(WARN|ERROR)\b' }
            | each {|line| $line | str trim | str replace --regex '\s+:' ':' })
        for diagnostic in $normalized {
            if not ($diagnostic in $absent) {
                error make {msg: $'Unexpected desktop diagnostic in ($path): ($diagnostic)'}
            }
        }
        for diagnostic in $absent {
            if ($normalized | where {|line| $line == $diagnostic } | length) > 1 {
                error make {msg: 'Repeated unavailable hardware diagnostics'}
            }
        }
        {source: $path, diagnostics: $normalized}
    })
    {logs: $diagnostics, allowed: $absent, reason: ([
        'The disposable namespace has no audio graph, audio server or Bluetooth system service. '
        'These are unrelated to the native window identity and dispatch assertions; '
        'no host service is accessed.'
    ] | str join)} | to json | save -f ($output | path join unavailable-hardware-diagnostics.json)
}
