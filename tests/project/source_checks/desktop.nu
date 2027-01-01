def fixture-errors [root: path] {
    mut errors = []
    let desktop = ($root | path join tests desktop)
    let providers = [
        capture-native-rust/src/main.rs native-input-rust/src/bin/clock.rs
        fullscreen-menu-rust/src/main.rs surface-matrix-rust/src/main.rs icon-render-rust/src/main.rs
        lifecycle-native-rust/src/harness.rs system-popover-rust/src/main.rs
        owned-window-context-rust/src/main.rs search-history-rust/src/main.rs switcher-rust/src/installed.rs
        menu-native-rust/src/harness/setup.rs shortcut-hints-rust/src/main.rs smoke-rust/src/setup.rs
    ]
    for relative in $providers {
        let path = ($desktop | path join $relative)
        if not ($path | path exists) or not ((open --raw $path) | str contains 'lumen-fixture-providers') {
            $errors = ($errors | append $'Missing private fixture provider in ($relative)')
        }
    }
    let smoke = ($desktop | path join smoke-rust/src/setup.rs)
    if not ($smoke | path exists) or not ((open --raw $smoke) | str contains 'LUMEN_FILE_JOBS_BIN') {
        $errors = ($errors | append 'Smoke fixture lost its File Jobs boundary')
    }
    let consumer = ($desktop | path join consumer-fit-rust/src/main.rs)
    if not ($consumer | path exists) or not ((open --raw $consumer) | str contains 'calendar_helper') {
        $errors = ($errors | append 'Consumer-fit fixture lost its Rust calendar responder')
    }
    $errors
}

def module-errors [root: path] {
    mut errors = []
    let module = (glob ($root | path join modules "**" "*.nix") | each {|path| open --raw $path } | str join (char nl))
    for policy in ['boot.kernel' 'swapDevices' 'hardware.i2c' 'services.udev'
        'environment.persistence' 'xdg.userDirs' 'kb_layout' 'max-items'] {
        if ($module | str contains $policy) {
            $errors = ($errors | append $'Host policy in desktop module: ($policy)')
        }
    }
    for obsolete in ['pkgs.hyprland' 'baseBar =' 'programs.waybar.style'] {
        if ($module | str contains $obsolete) {
            $errors = ($errors | append 'Obsolete session stack dependency')
        }
    }
    if ($module | str contains 'lumen-night.png') {
        $errors = ($errors | append 'Removed wallpaper referenced by desktop module')
    }
    $errors
}

def status-errors [root: path] {
    mut errors = []
    let status = (open --raw ($root | path join res lumen-desktop shell StatusMessage.qml))
    for required in ['Accessible.description: severity' '"Error: "' '"Success: "' '"Warning: "'
        'Theme.errorText' 'Theme.successText' 'Theme.warningText'] {
        if not ($status | str contains $required) {
            $errors = ($errors | append $'Status message lost textual severity: ($required)')
        }
    }
    let force_quit = (open --raw ($root | path join res lumen-desktop shell ForceQuitDialog.qml))
    if not ($force_quit | str contains 'parent.enabled?Theme.errorText') {
        $errors = ($errors | append 'Force Quit lost its error foreground')
    }
    $errors
}
