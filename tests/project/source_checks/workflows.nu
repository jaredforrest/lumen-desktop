def retained-outputs [root: path, workflow: path, lines: list<string>] {
    mut errors = []
    mut retained = ($lines
        | where { |line| $line | str starts-with '            artifacts/' }
        | each { |line| $line | str trim })
    if ($retained | length) != ($retained | uniq | length) {
        $errors = ($errors | append $'Duplicate raw artifact retention in ($workflow)')
    }
    let pattern = 'lumen-stage-artifacts\s+\.\s+(?<policy>tests/ci/[\w.-]+\.txt)\s+(?<output>artifacts-upload/[\w.-]+)'
    for line in ($lines | where {|line| $line | str contains 'lumen-stage-artifacts '}) {
        for match in ($line | parse -r $pattern) {
            if not ($lines | any {|value| ($value | str trim) == $'path: ($match.output)'}) {
                $errors = ($errors | append $'Artifact staging output is not uploaded: ($match.output)')
            }
            let policy = ($root | path join $match.policy)
            if not ($policy | path exists) {
                $errors = ($errors | append $'Missing artifact staging policy: ($match.policy)')
            } else {
                let entries = (open --raw $policy | lines | str trim | where {|value| $value != ''})
                if ($entries | length) != ($entries | uniq | length) {
                    $errors = ($errors | append $'Duplicate artifact retention in ($match.policy)')
                }
                $retained = ($retained | append $entries)
            }
        }
    }
    {errors: $errors, retained: $retained}
}

def output-errors [workflow: path, lines: list<string>, retained: list<string>] {
    mut errors = []
    mut declared = []
    for line in ($lines | where { |line| $line | str contains '--output ' }) {
        for match in ($line | parse -r '--output\s+"?(?<output>(?:\$PWD/)?artifacts/[^\s"]+)') {
            let output = ($match.output | str replace '$PWD/' ''
                | str replace -a -r '\$\{[^}]+\}|\$[A-Za-z_][A-Za-z_0-9]*' 'fixture')
            $declared = ($declared | append $output)
        }
    }
    if ($declared | is-empty) {
        $errors = ($errors | append $'No native outputs declared in ($workflow)')
    }
    for output in $declared {
        let covered = ($retained | any { |pattern|
            if ($pattern | str ends-with '*') {
                $output | str starts-with ($pattern | str replace -r '\*$' '')
            } else {
                $output == $pattern
            }
        })
        if not $covered {
            $errors = ($errors | append $'Missing diagnostic retention in ($workflow): ($output)')
        }
    }
    $errors
}

def workflow-errors [root: path] {
    mut errors = []
    for workflow in (glob ($root | path join .github workflows '*.yml')) {
        # A read-only call to the structural checker has no native diagnostic outputs.
        if ($workflow | path basename) == 'shared-quality.yml' {
            let config = (open $workflow)
            let checker = {uses: 'jaredforrest/code-quality/.github/workflows/quality.yml@main'}
            if $config.jobs != {quality: $checker} or $config.permissions != {contents: 'read'} {
                $errors = ($errors | append 'Shared quality must only call the read-only structural checker')
            }
            continue
        }
        let lines = (open --raw $workflow | lines)
        let result = (retained-outputs $root $workflow $lines)
        $errors = ($errors | append $result.errors)
        $errors = ($errors | append (output-errors $workflow $lines $result.retained))
    }
    $errors
}
