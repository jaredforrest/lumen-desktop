source native-tools.nu

def main [] {
    build test-network-provider network-provider
    build network-locations network-locations-client
    build test-network-provider-fixture network-provider-fixture
    let provider = ($env.PWD | path join artifacts network-provider)
    let client = ($env.PWD | path join artifacts network-locations-client bin lumen-network-locations)
    let fixture = ($env.PWD | path join artifacts network-provider-fixture bin lumen-network-provider-fixture)
    let result = (^nu tests/ci/run-native.nu network_locations_provider -- ...[
        $fixture --provider $provider --client $client
    ] | complete)
    let output = $result.stdout + $result.stderr
    $output | save --raw --force artifacts/network-provider.log
    print --no-newline $output
    if $result.exit_code != 0 { exit $result.exit_code }
}
