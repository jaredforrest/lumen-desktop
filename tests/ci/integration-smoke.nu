source native-tools.nu

def main [] {
    mkdir artifacts
    build shell shell-package
    build test-offscreen-font-config offscreen-font-config
    build test-calendar-qa calendar-qa
    build test-files-share-menu-fixture files-share-menu-fixture
    build test-shortcut-editor-data shortcut-editor-data
    build test-owned-font-config shortcut-font-config
    let root = $env.PWD
    let launcher = ($root | path join artifacts shell-package bin lumen-desktop-shell)
    let font_config = ($root | path join artifacts offscreen-font-config)
    source integration-smoke-fixtures.nu
}
