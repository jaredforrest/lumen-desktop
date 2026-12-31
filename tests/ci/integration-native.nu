source native-tools.nu

def main [] {
    source native-builds.nu
    let shell = (artifact 'shell-package/bin/lumen-desktop-shell')
    source native-setup.nu
    source native-services.nu

    for compositor in [compositor compositor-effects] {
        let flags = if $compositor == 'compositor-effects' { ['--effects'] } else { [] }
        let sway = (artifact $'($compositor)/bin/sway')
        source native-input.nu
        source native-search.nu
        source native-relationships.nu
        source native-menu.nu
    }

    source native-providers.nu
    source native-widgets.nu
    source native-settings.nu
    source native-visuals.nu
}
