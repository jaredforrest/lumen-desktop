# Exercise the actual card/handle and guarded family transfer in a disposable seat.
def build-provider [package: string, link: string] {
    ^nix build $'.#($package)' --out-link $'artifacts/($link)' --option abort-on-warn true --option eval-cache false
}

def transfer-tools [launcher: string] {
    let tools = ('artifacts/space-transfer-environment/bin' | path expand)
    let pins = {
        tools: $tools
        environment: ($tools | path join env)
        boundary: ('artifacts/application-isolation-package/bin/lumen-application-isolation' | path expand)
        fixture: ('artifacts/native-groups-fixture/bin/lumen-native-groups-fixture' | path expand)
        font: ('artifacts/owned-font-config' | path expand)
        driver: ('artifacts/software-driver' | path expand)
        client: ('artifacts/window-relationships-client/bin/lumen-test-window-relationships' | path expand)
        pointer: ('artifacts/pointer/bin/wlrctl' | path expand)
        locker: ('artifacts/session-lock/bin/lumen-test-session-lock' | path expand)
        pinned_launcher: ($launcher | path expand)
    }
    for helper in [
        $pins.environment $pins.boundary $pins.fixture $pins.font $pins.client
        $pins.pointer $pins.locker $pins.pinned_launcher
        ($tools | path join dbus-daemon) ($tools | path join grim) ($tools | path join wtype) ($tools | path join sh)
    ] {
        if not ($helper | path exists) {error make {msg:$'Missing immutable transfer helper ($helper)'}}
    }
    $pins
}

def cases [basic: string, effects: string] {
    let legacy = {|kind| $'artifacts/space-transfer-legacy-($kind)-provider/bin/sway' | path expand }
    [
        {name: basic, provider: ($basic | path expand), flags: [], scenario: desktop-transfer}
        {name: effects, provider: ($effects | path expand), flags: [--effects], scenario: desktop-transfer}
        {name: layer-basic, provider: ($basic | path expand), flags: [], scenario: desktop-transfer-layer}
        {name: layer-effects, provider: ($effects | path expand), flags: [--effects], scenario: desktop-transfer-layer}
        {name: legacy-projection, provider: (do $legacy projection), flags: [], scenario: desktop-transfer}
        {name: legacy-focus, provider: (do $legacy focus), flags: [], scenario: desktop-transfer-unsupported}
        {name: legacy-display, provider: (do $legacy display), flags: [], scenario: desktop-transfer-unsupported}
    ]
}

def run-case [root: string, case: record, pins: record] {
    if not ($case.provider | path exists) {error make {msg:'Missing immutable transfer provider'}}
    let output = ($root | path join artifacts $'desktop-transfer-($case.name)')
    if ($output | path exists) {error make {msg:'Transfer output must be fresh'}}
    mkdir $output
    let boundary_args = [
        run --source $root --output $output --private-pty --software-graphics -- $pins.environment
        $'PATH=($pins.tools)' $'FONTCONFIG_FILE=($pins.font)'
        $'__EGL_VENDOR_LIBRARY_FILENAMES=($pins.driver)/share/glvnd/egl_vendor.d/50_mesa.json'
        $'LIBGL_DRIVERS_PATH=($pins.driver)/lib/dri' GALLIUM_DRIVER=llvmpipe
    ]
    let fixture_args = [
        $pins.fixture $case.scenario ...$case.flags --launcher $pins.pinned_launcher --sway $case.provider
        --client $pins.client --pointer-tool $pins.pointer --locker $pins.locker --output /artifacts/result
    ]
    ^nu tests/ci/run-native.nu $'desktop_transfer_($case.name)' -- $pins.boundary ...$boundary_args ...$fixture_args
    {
        source: (^git rev-parse HEAD | str trim), launcher: $pins.pinned_launcher, provider: $case.provider
        fixture: $pins.fixture, font: $pins.font, softwareDriver: $pins.driver, environment: $pins.environment
        client: $pins.client, pointer: $pins.pointer, locker: $pins.locker
    } | to json | save -f ($output | path join exact-pins.json)
}

def main [launcher: string, basic: string, effects: string, --scope: string = 'all'] {
    if not ($scope in [all unsupported projection-legacy]) {error make {msg:'Unknown transfer acceptance scope'}}
    let root = $env.PWD
    build-provider test-space-transfer-environment space-transfer-environment
    build-provider test-native-focus-legacy-compositor space-transfer-legacy-focus-provider
    build-provider test-display-spaces-legacy-compositor space-transfer-legacy-display-provider
    build-provider test-all-desktops-legacy-compositor space-transfer-legacy-projection-provider
    let pins = (transfer-tools $launcher)
    for case in (cases $basic $effects) {
        if $scope == unsupported and $case.scenario != desktop-transfer-unsupported {continue}
        if $scope == projection-legacy and $case.name != legacy-projection {continue}
        run-case $root $case $pins
    }
}
