# The whole journey is disposable; artifact aliases are resolved before entry.
def main [launcher: string, basic: string, effects: string] {
    let context = (prepare-context $launcher)
    for case in [
        {name: basic, provider: ($basic | path expand), flags: []}
        {name: effects, provider: ($effects | path expand), flags: [--effects]}
    ] {
        run-case $context $case
    }
}

def prepare-context [launcher: string] {
    let root = $env.PWD
    ^nix build .#test-group-presentation-environment --out-link artifacts/group-presentation-environment ...[
        '--option' 'abort-on-warn' 'true' '--option' 'eval-cache' 'false'
    ]
    let environment = (('artifacts/group-presentation-environment' | path expand) | path join bin env)
    let tools = (('artifacts/group-presentation-environment' | path expand) | path join bin)
    let boundary = (('artifacts/application-isolation-package' | path expand)
        | path join bin lumen-application-isolation)
    let fixture = (('artifacts/native-groups-fixture' | path expand)
        | path join bin lumen-native-groups-fixture)
    let font = ('artifacts/owned-font-config' | path expand)
    let driver = ('artifacts/software-driver' | path expand)
    let client = (('artifacts/window-relationships-client' | path expand)
        | path join bin lumen-test-window-relationships)
    let pointer = (('artifacts/pointer' | path expand) | path join bin wlrctl)
    let locker = (('artifacts/session-lock' | path expand)
        | path join bin lumen-test-session-lock)
    let pinned_launcher = ($launcher | path expand)
    {
        root: $root, pinned_launcher: $pinned_launcher, fixture: $fixture
        boundary: $boundary, environment: $environment, tools: $tools
        font: $font, driver: $driver, client: $client
        pointer: $pointer, locker: $locker
    }
}

def run-case [context: record, case: record] {
    let output = ($context.root | path join artifacts $'group-presentation-($case.name)')
    mkdir $output
    ^nu tests/ci/run-native.nu $'group_presentation_($case.name)' -- ...[
        $context.boundary 'run' '--source' $context.root
        '--output' $output '--private-pty' '--software-graphics' '--' $context.environment
        $'PATH=($context.tools)'
        $'FONTCONFIG_FILE=($context.font)'
        $'__EGL_VENDOR_LIBRARY_FILENAMES=($context.driver)/share/glvnd/egl_vendor.d/50_mesa.json'
        $'LIBGL_DRIVERS_PATH=($context.driver)/lib/dri' 'GALLIUM_DRIVER=llvmpipe'
        $context.fixture 'presentation' ...$case.flags
        '--launcher' $context.pinned_launcher '--sway' $case.provider '--client' $context.client
        '--pointer-tool' $context.pointer '--locker' $context.locker
        '--output' '/artifacts/result'
    ]
    {
        source: (^git rev-parse HEAD | str trim)
        launcher: $context.pinned_launcher, provider: $case.provider
        fixture: $context.fixture, font: $context.font, softwareDriver: $context.driver
        environment: $context.environment
    } | to json | save -f ($output | path join exact-pins.json)
}
