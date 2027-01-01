source source_checks/files.nu
source source_checks/desktop.nu
source source_checks/workflows.nu

def source-errors [root: path] {
    let brand = (([('a' + 'pple') ('m' + 'acos') ('m' + 'acintosh') ('(^|[^a-z])m' + 'ac([^a-z]|$)')] | str join '|'))
    let forbidden = '(?i)' + $brand
    let machine_path = '/home/' + 'jalio'
    mut errors = []
    let paths = (glob $'($root)/**/*' --no-dir --no-symlink --exclude [
        **/.git/** **/__pycache__/** **/artifacts/** **/target/**
    ])
    for path in $paths {
        let relative = ($path | str replace $'($root)/' '')
        if ($relative =~ $forbidden) {
            $errors = ($errors | append $'Branded path: ($relative)')
        }
        let content = (try { open --raw $path | decode utf-8 } catch { null })
        if $content == null { continue }
        if ($content =~ $forbidden) {
            $errors = ($errors | append $'Branded text: ($relative)')
        }
        if ($content | str contains $machine_path) {
            $errors = ($errors | append $'Machine-specific path: ($relative)')
        }
        $errors = ($errors | append (language-errors $path $relative))
        $errors = ($errors | append (compiler-errors $path $relative $content))
        if ($path | str ends-with '.nix') {
            $errors = ($errors | append (nix-errors $path $relative $content))
        }
    }
    $errors
}

def main [root: path] {
    let root = ($root | path expand)
    let errors = (source-errors $root
        | append (fixture-errors $root)
        | append (module-errors $root)
        | append (status-errors $root)
        | append (workflow-errors $root))
    if not ($errors | is-empty) {
        error make {msg: ($errors | str join (char nl))}
    }
    [
        'PASS: neutral source, Rust/Nushell runtime with scoped QML and Electron TypeScript,'
        'no first-party Python or C++, local Nix imports, semantic labels, artifact retention and publication boundary'
    ] | str join ' ' | print
    'passed' | save --force $env.out
}
