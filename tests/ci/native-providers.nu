^nu tests/ci/run-native.nu menu_typography_qml -- ...[
    (artifact 'desktop-policy-fixture/bin/menu-typography') --launcher $shell --font-config
    (artifact 'owned-font-config') --output artifacts/menu-typography
]
^nu tests/ci/run-native.nu essential_dialog_typography_qml -- ...[
    (artifact 'desktop-policy-fixture/bin/essential-dialog-qml') --launcher $shell
    --font-config (artifact 'owned-font-config') --output artifacts/essential-dialog-qml
]
^nu tests/ci/run-native.nu widget_catalogue_light -- ...[
    (artifact 'widget-catalogue-fixture/bin/lumen-widget-catalogue-fixture') --launcher $shell
    --sway $basic --pointer-tool $pointer --source $env.PWD --theme light --output artifacts/widget-catalogue-light
]
^nu tests/ci/run-native.nu network_connectivity_provider -- ...[
    (artifact 'network-connectivity-provider-fixture/bin/lumen-network-connectivity-provider-fixture')
    --output artifacts/network-connectivity-provider --client
    (artifact 'network-connectivity-client/bin/lumen-network-connectivity')
]
^nu tests/ci/run-native.nu battery_provider -- ...[
    (artifact 'power-provider-fixture/bin/lumen-power-provider-fixture') --output artifacts/power-provider
]
^nu tests/ci/run-native.nu status_clock_input -- ...[
    (artifact 'status-clock-fixture/bin/lumen-status-clock-fixture') --launcher $shell
    --sway $basic --pointer-tool $pointer --output artifacts/status-clock
]
^nu tests/ci/run-native.nu input_settings_native -- ...[
    (artifact 'input-settings-fixture/bin/lumen-input-settings-fixture') --launcher $shell
    --sway $basic --pointer-tool $pointer --output artifacts/input-settings
]
^nu tests/ci/run-native.nu wallpaper_settings_native -- ...[
    (artifact 'wallpaper-settings-fixture/bin/lumen-wallpaper-settings-fixture')
    --launcher $shell --sway $basic --pointer-tool $pointer --output artifacts/wallpaper-settings
]
^nu tests/ci/run-native.nu screen_saver_native -- ...[
    (artifact 'screen-saver-fixture/bin/lumen-screen-saver-fixture') --launcher $shell
    --sway $basic --pointer-tool $pointer --lock $lock --output artifacts/screen-saver
]
^nu tests/ci/run-native.nu screen_saver_native_effects -- ...[
    (artifact 'screen-saver-fixture/bin/lumen-screen-saver-fixture') --effects
    --launcher $shell --sway $effects --pointer-tool $pointer --lock $lock --output artifacts/screen-saver-effects
]
