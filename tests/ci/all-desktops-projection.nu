# Production projection journeys on disposable displays and private providers.
def main [launcher: string, basic: string, effects: string, --only: string = 'all', --run-id: string = ''] {
    let scenarios = [
        projection projection-interaction projection-focus projection-protocol
        projection-lock projection-family projection-family-bounds projection-drag
    ]
    if $only != 'all' and $only not-in $scenarios {error make {msg:'Unknown projection acceptance scenario'}}
    if $run_id != '' and ($run_id !~ '^[a-z0-9][a-z0-9-]{0,63}$') {error make {msg:'Invalid projection run identifier'}}
    let context = (prepare-context $launcher)
    for backend in [
        {name: basic, provider: ($basic | path expand), flags: []}
        {name: effects, provider: ($effects | path expand), flags: [--effects]}
    ] {
        for scenario in ($scenarios | where {|scenario| $only == 'all' or $scenario == $only}) {
            run-scenario $context $backend $scenario $run_id
        }
    }
}

def save-pins [scenario: string, backend: record, context: record, result: record, output: path] {
    {
        sourceRevision: (^git rev-parse HEAD | str trim)
        scenario: $scenario
        backend: $backend.name
        launcher: $context.shell
        launcherSha256: (open --raw $context.shell | hash sha256)
        provider: $backend.provider
        providerSha256: (open --raw $backend.provider | hash sha256)
        fixture: $context.fixture
        fixtureSha256: (open --raw $context.fixture | hash sha256)
        environment: $context.environment
        font: $context.font
        softwareDriver: $context.driver
        result: $result
    } | to json | save -f ($output | path join exact-pins.json)
}

def run-scenario [context: record, backend: record, scenario: string, run_id: string] {
    let suffix = if $run_id == '' {''} else {$'-($run_id)'}
    let output = ($context.root | path join artifacts $'native-projection-($backend.name)-($scenario)($suffix)')
    if ($output | path exists) {error make {msg:$'Projection output already exists: ($output)'}}
    mkdir $output
    ^nu tests/ci/run-native.nu $'projection_($backend.name)_($scenario)' -- ...[
        $context.boundary 'run' '--source' $context.root
        '--output' $output '--software-graphics' '--' ($context.environment | path join bin env)
        $'PATH=($context.environment)/bin'
        $'FONTCONFIG_FILE=($context.font)'
        $'LIBGL_DRIVERS_PATH=($context.driver)/lib/dri'
        $'__EGL_VENDOR_LIBRARY_FILENAMES=($context.driver)/share/glvnd/egl_vendor.d/50_mesa.json'
        'GALLIUM_DRIVER=llvmpipe'
        $context.fixture $scenario
        '--launcher' $context.shell '--sway' $backend.provider ...$backend.flags
        '--output' '/artifacts/result'
    ]
    if $env.LAST_EXIT_CODE != 0 {
        error make {msg:$'Projection boundary or fixture failed: ($scenario) / ($backend.name)'}
    }
    let result = (open ($output | path join result result.json))
    if $result.passed != true {error make {msg:'Projection acceptance did not pass'}}
    save-pins $scenario $backend $context $result $output
}

def prepare-context [launcher: string] {
    let root = $env.PWD
    ^nix build .#test-projection-environment --out-link artifacts/projection-environment ...[
        '--option' 'abort-on-warn' 'true'
    ]
    if $env.LAST_EXIT_CODE != 0 {error make {msg:'Projection environment build failed'}}
    let environment = (($root | path join artifacts projection-environment) | path expand)
    let fixture = (($root
        | path join artifacts lifecycle-native-fixture bin lumen-lifecycle-native-fixture) | path expand)
    let boundary = (($root
        | path join artifacts application-isolation-package bin lumen-application-isolation) | path expand)
    let font = (($root | path join artifacts owned-font-config) | path expand)
    let driver = (($root | path join artifacts software-driver) | path expand)
    {
        root: $root, shell: ($launcher | path expand), fixture: $fixture
        boundary: $boundary, environment: $environment, font: $font, driver: $driver
    }
}
