def native-sources [path: path] {
    let includes = open --raw $path | lines | parse -r '^\s*source (?<file>[\w-]+\.nu)$'
    let children = $includes | each {|row| native-sources ($path | path dirname | path join $row.file) } | flatten
    [$path ...$children]
}

def verify-fixtures [native: string] {
    for name in [
        gi_closure_callbacks atspi_action_metadata accessibility_protocol battery_provider
        network_connectivity_provider reader_commands_provider screen_reader_transport
        force_quit_surface calendar_card calendar_window calendar_popover
    ] {
        let guarded = ("^nu tests/ci/run-native.nu " + $name + " -- (artifact")
        require ($native | str contains $guarded) $'Rust ($name) fixture lost its diagnostic guard'
    }
    let reader = "accessibility-workflows-fixture/bin/lumen-accessibility-workflows-fixture"
    let orca = $"-- (char lparen)artifact '($reader)'(char rparen) screen-reader-input"
    require ($native | str contains $orca) 'Rust Orca fixture lost its diagnostic guard'
    let search = "-- (artifact 'settings-search-fixture/bin/lumen-settings-search-fixture')"
    require ($native | str contains $search) 'Rust settings search fixture lost its diagnostic guard'
}

def fixture-commands [sources: list<path>] {
    $sources | each {|file| open --raw $file } | str join (char nl)
        | str replace --all --regex ' -- \.\.\.\[\s+' ' -- '
}

def verify-inventory [root: path] {
    let native = native-sources ($root | path join tests ci integration-native.nu)
    let smoke_files = native-sources ($root | path join tests ci integration-smoke.nu)
    let effects = native-sources ($root | path join tests ci integration-effects.nu)
    let workflows = $root | path join .github workflows
    let workflow = [check.yml check.yml.disabled] | each {|name| $workflows | path join $name }
        | where {|file| $file | path exists } | first
    let sources = [
        $workflow ...$native
        ...$smoke_files ...$effects
        ($root | path join tests ci integration-network.nu)
        ($root | path join tests ci material-hierarchy.nu)
    ]
    let invocations = $sources | each {|source| open --raw $source | lines } | flatten
        | where {|line| $line | str contains 'run-native.nu ' }
    require (($invocations | length) >= 130) 'Direct native workflow inventory is unexpectedly small'
    for line in $invocations {
        let hosted = $line | str contains 'nix develop --command nu tests/ci/run-native.nu '
        let local = $line | str contains '^nu tests/ci/run-native.nu '
        require ($hosted or $local) 'Native invocation skipped the diagnostic guard'
        require ($line | str contains ' -- ') 'Native invocation lost the guarded command boundary'
    }
    verify-fixtures (fixture-commands $native)
    let smoke = fixture-commands $smoke_files
    let calendar = '^nu tests/ci/run-native.nu calendar_toggle_contrast -- '
    let fixture = '($root | path join artifacts calendar-qa bin lumen-calendar-qa) toggle'
    require ($smoke | str contains ($calendar + $fixture)) 'Rust Calendar toggle fixture lost its diagnostic guard'
}
