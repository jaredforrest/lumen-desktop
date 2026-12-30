# The Qt script engine consumes namespace imports and library pragmas.
# Do not emit module wrappers or strict mode into an existing QML context.
def qt_script [source: string, model: path] {
    let script = ($source
        | str replace --all --regex '(?m)^// \.pragma library$' ''
        | str replace --all --regex '(?m)^import \* as (\w+) from "\./(\w+\.js)";$' '.import "$2" as $1'
        | str replace --all --regex '(?m)^export (function |const )' '$1')
    if $script =~ '(?m)^(import|export) ' {
        error make {msg: 'Unsupported module syntax in a QML model'}
    }
    if (open --raw $model) =~ '(?m)^// \.pragma library$' { $".pragma library(char nl)($script)" } else { $script }
}

def main [source: path] {
    let destination = $env.out
    let build = ($env.TMPDIR | path join generated)
    ^tsc -p $source --outDir $build
    mkdir ($destination | path join shell) ($destination | path join global-menu)
    for path in (glob ($build | path join '*' '*.js')) {
        let script = (open --raw $path | str replace --regex '(?m)^export \{\};$' '')
        let name = ($path | path basename)
        if $name == 'menu-adapter.js' {
            let adapter = ($destination | path join global-menu menu-adapter.cjs)
            $script | save $adapter
            ^node --check $adapter
        } else {
            let model = ($source | path join shell ($name | str replace -r '\.js$' '.ts'))
            qt_script $script $model | save ($destination | path join shell $name)
        }
    }
    for source_file in (glob ($source | path join shell '*.ts')) {
        let name = ($source_file | path parse | get stem)
        let script = ($destination | path join shell $'($name).js')
        if not ($script | path exists) { error make {msg: $'Missing generated model ($name)'} }
    }
}
