def fail [message: string] { error make {msg: $message} }

def method_header [action: string, name: string] {
    let newline = (char newline)
    let prefix = $'<method name="($name)"($newline)              c:identifier="atspi_action_($name)"'
    let parts = ($action | split row $prefix)
    if ($parts | length) != 2 { fail $'Expected one Action method ($name)' }
    $parts | get 1 | split row '>' | first
}

def verify-pair [action canonical legacy] {
    let modern = (method_header $action $canonical)
    let old = (method_header $action $legacy)
    if not ($modern | str contains $'shadowed-by="($legacy)"') or ($modern | str contains 'deprecated=') {
        fail $'Unexpected metadata on Action.($canonical)'
    }
    if (not ($old | str contains $'shadows="($canonical)"') or
        not ($old | str contains 'deprecated="1"') or
        not ($old | str contains 'deprecated-version="2.10"')) {
        fail $'Unexpected deprecation metadata on Action.($legacy)'
    }
}

def remove-alias [source name attribute value] {
    let newline = (char newline)
    let prefix = $'<method name="($name)"($newline)              c:identifier="atspi_action_($name)"'
    let alias = $'($prefix)($newline)              ($attribute)="($value)"'
    if ($source | split row $alias | length) != 2 { fail $'Expected one ($attribute) attribute on ($name)' }
    $source | str replace $alias $prefix
}

def main [source: path, target: path, proof: path] {
    let original = (open --raw $source)
    let sections = ($original | split row '<interface name="Action"')
    if ($sections | length) != 2 { fail 'Expected one Action interface' }
    let action = ($sections | get 1 | split row '</interface>' | first)
    mut fixed = $original
    mut changes = []

    for pair in [
        {canonical: get_action_name, legacy: get_name}
        {canonical: get_action_description, legacy: get_description}
    ] {
        verify-pair $action $pair.canonical $pair.legacy
        $fixed = (remove-alias $fixed $pair.canonical shadowed-by $pair.legacy)
        $changes = ($changes | append {method: $pair.canonical, removed: 'shadowed-by', value: $pair.legacy})
        $fixed = (remove-alias $fixed $pair.legacy shadows $pair.canonical)
        $changes = ($changes | append {method: $pair.legacy, removed: 'shadows', value: $pair.canonical})
    }

    $fixed | save --raw --force $target
    {sourceSha256: ($original | hash sha256), correctedSha256: ($fixed | hash sha256),
        changes: $changes, deprecatedAliasesRetained: true}
        | to json --indent 2 | save --force $proof
}
