# Source-tree fixtures resolve imports beside their QML. Refresh only our
# generated copies. Refuse user edits, foreign files and symbolic links.
def generated [body: string] {
    let hash = ($body | hash sha256)
    $body + (char nl) + '// Generated from TypeScript by Lumen: ' + $hash
}

def managed [path: path] {
    let kind = ($path | path type | default absent)
    if $kind == absent { return true }
    if $kind != file { return false }
    let source = (open --raw $path)
    let body = ($source | split row (char nl) | drop 1 | str join (char nl))
    $source == (generated $body)
}

def main [models: path] {
    let shell = ('res/lumen-desktop/shell' | path expand)
    if not ('res/lumen-desktop/tsconfig.json' | path exists) { return }
    for model in (glob ($models | path join shell '*.js')) {
        let path = ($shell | path join ($model | path basename))
        if not (managed $path) {
            error make {msg: $'Refusing to replace an unmanaged script: ($path)'}
        }
        let contents = (generated (open --raw $model))
        $contents | save --force $path
    }
}
