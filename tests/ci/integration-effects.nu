source native-tools.nu

def main [] {
    mkdir artifacts
    build compositor compositor-effects
    ^nu tests/ci/prepare-software-effects.nu artifacts/software-effects-kernel
    build test-effects-software-render effects-software-render-bin
    let root = $env.PWD
    let launcher = ($root | path join artifacts shell-package bin lumen-desktop-shell)
    let effects = ($root | path join artifacts compositor-effects bin sway)
    let render = ($root | path join artifacts effects-software-render-bin bin lumen-effects-software-render)
    ^nu tests/ci/run-native.nu effects_software_render -- ...[
        $render --sway $effects --output artifacts/effects-software-render
    ]
    build shell-runtime shell-runtime
    build test-typography typography-probe
    build test-typography-corpus typography-corpus
    build test-window-layout-menu-fixture window-layout-menu-fixture
    build test-window-overview-fixture window-overview-fixture
    build appearance-runtime appearance-runtime
    build test-live-appearance-fixture live-appearance-fixture
    build test-installed-smoke-fixture installed-smoke-fixture
    let probe = ($root | path join artifacts typography-probe bin typography-probe)
    let corpus = ($root | path join artifacts typography-corpus bin lumen-typography-corpus)
    ^nu tests/ci/run-native.nu typography_corpus -- ...[
        $corpus --launcher $launcher --probe $probe --output artifacts/typography
    ]
    build compositor-basic compositor
    let sway = ($root | path join artifacts compositor bin sway)
    source integration-effects-fixtures.nu
}
