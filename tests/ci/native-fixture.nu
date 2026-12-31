# Shared commands for the disposable window inventory and identity seats.
export def build-fixture [name: string] {
    ^nix build $'.#test-($name)' --out-link $'artifacts/($name)' --option abort-on-warn true
}

export def binary [package: string, name: string] {
    ($env.PWD | path join artifacts $package | path expand) | path join bin $name
}

export def run-fixture [label: string, seat: record, case: record, output: string] {
    let boundary_args = [
        run --source $env.PWD --output $output --software-graphics -- $seat.environment ...$seat.assignments
    ]
    let args = [
        $seat.fixture $case.scenario --launcher $seat.launcher --sway $case.provider ...$case.flags
        --output /artifacts/result
    ]
    ^nu tests/ci/run-native.nu $label -- $seat.boundary ...$boundary_args ...$args
}
