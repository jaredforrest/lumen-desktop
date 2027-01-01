# Actual optional identity bridge acceptance in disposable boundaries.
use native-fixture.nu [build-fixture binary run-fixture]

def main [launcher: string, basic: string, effects: string] {
    let seat = (prepare-seat $launcher)
    for case in [
        {name: basic, provider: ($basic | path expand), scenario: identity, flags: []}
        {name: effects, provider: ($effects | path expand), scenario: identity, flags: [--effects]}
        {name: absent, provider: $seat.legacy, scenario: identity-absent, flags: []}
    ] {
        let output = ($env.PWD | path join artifacts $'native-identity-($case.name)')
        mkdir $output
        run-fixture $'toplevel_identity_($case.name)' $seat $case $output
        save-pins $output $case $seat
    }
}

def save-pins [output: string, case: record, seat: record] {
    let result = (open ($output | path join result result.json))
    {
        sourceRevision: (^git rev-parse HEAD | str trim)
        launcher: $seat.launcher
        provider: $case.provider
        providerSha256: (open --raw $case.provider | hash sha256)
        quickshell: $result.quickshell
        quickshellSha256: (open --raw $result.quickshell | hash sha256)
        wire: $seat.wire
        wireSha256: (open --raw $seat.wire | hash sha256)
        font: $seat.font
        softwareDriver: $seat.driver
        scope: $result.scope
    } | to json | save -f ($output | path join exact-pins.json)
}

def prepare-seat [launcher: string] {
    let root = $env.PWD
    build-fixture toplevel-identity-wire
    build-fixture toplevel-identity-environment
    build-fixture toplevel-identity-legacy-compositor
    let environment = (binary toplevel-identity-environment env)
    let wire = (binary toplevel-identity-wire lumen-toplevel-identity-wire)
    let fixture = (binary lifecycle-native-fixture lumen-lifecycle-native-fixture)
    let boundary = (binary application-isolation-package lumen-application-isolation)
    let font = (($root | path join artifacts owned-font-config) | path expand)
    let driver = (($root | path join artifacts software-driver) | path expand)
    let assignments = [
        $'LUMEN_IDENTITY_WIRE=($wire)'
        $'FONTCONFIG_FILE=($font)'
        $'__EGL_VENDOR_LIBRARY_FILENAMES=($driver)/share/glvnd/egl_vendor.d/50_mesa.json'
        $'LIBGL_DRIVERS_PATH=($driver)/lib/dri'
        'GALLIUM_DRIVER=llvmpipe'
    ]
    {
        legacy: (binary toplevel-identity-legacy-compositor sway)
        font: $font, driver: $driver, wire: $wire
        environment: $environment, assignments: $assignments, boundary: $boundary
        fixture: $fixture, launcher: ($launcher | path expand)
    }
}
