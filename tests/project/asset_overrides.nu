def assert_same [source: path, installed: path] {
    let result = (^cmp $source $installed | complete)
    if $result.exit_code != 0 {
        error make {msg: $'Asset differs from its override: ($installed)'}
    }
}

def assert_nonempty [file: path] {
    let result = (^test -s $file | complete)
    if $result.exit_code != 0 {
        error make {msg: $'Missing or empty asset: ($file)'}
    }
}

def check_installed_models [launcher: path] {
    let prefix = 'LUMEN_DESKTOP_ASSETS='
    let roots = (^$launcher --print-env0 | decode utf-8 | split row (char nul)
        | where {|entry| $entry | str starts-with $prefix })
    if ($roots | length) != 1 { error make {msg: 'Expected exactly one launcher assets path'} }
    let folder = ($roots | first | str substring ($prefix | str length).. | path join shell)
    assert_nonempty ($folder | path join ReferenceDock.js)
    let qml = (glob ($folder | path join '*.qml'))
    if ($qml | is-empty) { error make {msg: 'Missing installed QML components'} }
    for source in $qml {
        let imports = (open --raw $source | parse --regex '(?m)^import\s+"(?<model>[^"]+\.js)"')
        for row in $imports {
            assert_nonempty ($folder | path join $row.model)
        }
    }
}

def main [icons: path, mark: path, wallpaper: path, assets: path, login: path, launcher: path] {
    check_installed_models $launcher
    assert_same ($icons | path join files.svg) ($assets | path join shell reference-icons files.svg)
    assert_same $mark ($assets | path join shell icons lumen.svg)
    assert_same $wallpaper ($assets | path join shell wallpaper.png)
    assert_nonempty ($assets | path join shell reference-icons calendar.svg)
    assert_nonempty ($assets | path join shell reference-icons calendar.svg.png)
    for name in [fonted.svg external.svg] {
        assert_same ($icons | path join $name) ($assets | path join shell reference-icons $name)
        let cache = ($assets | path join shell reference-icons $"($name).png")
        if ($cache | path exists) { error make {msg: $"Dynamic artwork was cached: ($name)"} }
    }
    assert_same $wallpaper ($login | path join wallpaper.png)
    for file in [AuthView.qml AuthClock.qml AuthAction.qml PowerIcon.qml greeter.qml lock.qml] {
        assert_same ($assets | path join auth $file) ($login | path join $file)
    }
    mkdir $env.out
}
