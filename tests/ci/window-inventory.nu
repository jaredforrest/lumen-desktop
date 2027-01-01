use inventory-diagnostics.nu check-diagnostics
# Real full-shell preview and dispatch decisions in disposable owned sessions.
use native-fixture.nu [build-fixture binary run-fixture]

def main [launcher: string, basic: string, effects: string] {
    let seat = (prepare-seat $launcher)
    for case in [
        {name: basic, scenario: window-mru-inventory, provider: ($basic | path expand), flags: []}
        {name: effects, scenario: window-mru-inventory, provider: ($effects | path expand), flags: [--effects]}
        {name: window-mru-basic, scenario: window-mru, provider: ($basic | path expand), flags: []}
        {name: window-mru-effects, scenario: window-mru, provider: ($effects | path expand), flags: [--effects]}
    ] {
        let output = ($env.PWD | path join artifacts $'native-window-inventory-($case.name)')
        mkdir $output
        run-fixture $'window_inventory_($case.name)' $seat $case $output
        check-result $output $case
        save-pins $output $case $seat
    }
}

def check-result [output: string, case: record] {
    if not (open ($output | path join result result.json)).passed {
        error make {msg: 'Window inventory decisions failed'}
    }
    check-diagnostics $output
    let renderer = (open --raw ($output | path join result sway.log))
    if ('--effects' in $case.flags) and not ($renderer | str contains 'llvmpipe') {
        error make {msg: 'Effects inventory fixture did not prove software renderer'}
    }
}

def save-pins [output: string, case: record, seat: record] {
    {
        sourceRevision: (^git rev-parse HEAD | str trim)
        launcher: $seat.launcher
        provider: $case.provider
        providerSha256: (open --raw $case.provider | hash sha256)
        fixture: $seat.fixture
        fixtureSha256: (open --raw $seat.fixture | hash sha256)
        font: $seat.font
        softwareDriver: $seat.driver
    } | to json | save -f ($output | path join exact-pins.json)
}

def prepare-seat [launcher: string] {
    let root = $env.PWD
    build-fixture window-inventory-environment
    let environment = (binary window-inventory-environment env)
    let boundary = (binary application-isolation-package lumen-application-isolation)
    let fixture = (binary lifecycle-native-fixture lumen-lifecycle-native-fixture)
    let font = (($root | path join artifacts owned-font-config) | path expand)
    let driver = (($root | path join artifacts software-driver) | path expand)
    let assignments = [
        $'PATH=($environment | path dirname)'
        $'FONTCONFIG_FILE=($font)'
        $'__EGL_VENDOR_LIBRARY_FILENAMES=($driver)/share/glvnd/egl_vendor.d/50_mesa.json'
        $'LIBGL_DRIVERS_PATH=($driver)/lib/dri'
        'GALLIUM_DRIVER=llvmpipe'
        # Use local compose input in this private seat without an input method.
        'QT_IM_MODULE=compose'
    ]
    {
        font: $font, driver: $driver
        environment: $environment, assignments: $assignments, boundary: $boundary
        fixture: $fixture, launcher: ($launcher | path expand)
    }
}
