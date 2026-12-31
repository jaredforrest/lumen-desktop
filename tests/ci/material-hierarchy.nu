source native-tools.nu

def main [] {
    mkdir artifacts
    build shell material-shell
    build compositor-basic material-basic
    build compositor material-effects
    build test-application-font material-font
    build test-application-software-driver material-driver
    build test-material-hierarchy-fixture material-hierarchy-fixture
    ^nu tests/ci/prepare-software-effects.nu artifacts/material-software-effects
    let root = $env.PWD
    let launcher = ($root | path join artifacts material-shell bin lumen-desktop-shell)
    let font = ($root | path join artifacts material-font share fonts truetype)
    let driver = ($root | path join artifacts material-driver)
    for variant in [basic effects] {
        let flags = if $variant == 'effects' { ['--effects'] } else { [] }
        let sway = ($root | path join artifacts $'material-($variant)' bin sway)
        let output = $'artifacts/material-hierarchy-($variant)'
        ^nu tests/ci/run-native.nu $'material_hierarchy_($variant)' -- ...[
            ($root | path join artifacts material-hierarchy-fixture bin lumen-material-hierarchy-fixture)
            --source $root --launcher $launcher --sway $sway --font-directory $font
            --software-driver $driver ...$flags --output $output
        ]
    }
}
