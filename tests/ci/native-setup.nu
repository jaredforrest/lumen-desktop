^(artifact 'switcher-fixture/bin/lumen-switcher-coverage-fixture') ...[
    --quickshell (artifact 'switcher-runtime/bin/quickshell') --source ($env.PWD | path join res lumen-desktop shell)
    --fontconfig (artifact 'switcher-font-config') --output (artifact 'switcher-coverage')
]
^nu tests/ci/run-native.nu nix_settings_transaction -- ...[
    (artifact 'nix-settings-fixture/bin/lumen-nix-settings-fixture')
    (artifact 'settings-runtime/bin/lumen-nix-settings')
    (nix eval --raw --option eval-cache false .#packages.x86_64-linux.settings-adapter.schema)
    (nix eval --raw --option eval-cache false .#lib.source.inputs.nixpkgs.outPath)
]
let basic = (artifact 'compositor/bin/sway')
let effects = (artifact 'compositor-effects/bin/sway')
let legacy = (artifact 'compositor-legacy/bin/sway')
let display_legacy = (artifact 'compositor-display-legacy/bin/sway')
let pointer = (artifact 'pointer/bin/wlrctl')
let lock = (artifact 'session-lock/bin/lumen-test-session-lock')
let client = (artifact 'window-relationships-client/bin/lumen-test-window-relationships')
let pipewire = (artifact 'capture-pipewire/bin')
let atspi = (artifact 'screen-reader-atspi-package')
^nu tests/ci/run-native.nu auth_render -- ...[
    (artifact 'auth-render-fixture/bin/lumen-auth-render-fixture') --source $env.PWD
    --launcher $shell --sway $basic --output artifacts/auth-render
]
^nu tests/ci/run-native.nu auth_render_timing -- ...[
    (artifact 'auth-render-fixture/bin/lumen-auth-render-fixture') --source $env.PWD
    --launcher $shell --sway $basic --startup-timing --output artifacts/auth-render-timing
]
^nu tests/ci/run-native.nu app_switcher_model -- ...[
    (artifact 'switcher-fixture/bin/lumen-switcher-fixture') model --sway $basic
    --wtype wtype --output artifacts/app-switcher-model
]
