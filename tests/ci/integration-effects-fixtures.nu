^nu tests/ci/run-native.nu live_appearance -- ...[
    ($root | path join artifacts live-appearance-fixture bin lumen-live-appearance-fixture)
    --launcher $launcher --sway $sway --appearance
    ($root | path join artifacts appearance-runtime bin lumen-appearance) --output artifacts/live-appearance
]
^nu tests/ci/run-native.nu window_layout_menu_qml -- ...[
    ($root | path join artifacts window-layout-menu-fixture bin lumen-window-layout-menu-fixture)
    --launcher $launcher --sway $sway --output artifacts/window-layout-menu
]
^nu tests/ci/run-native.nu window_overview_lifecycle -- ...[
    ($root | path join artifacts window-overview-fixture bin lumen-window-overview-fixture)
    --launcher $launcher --sway $sway --output artifacts/overview-lifecycle
]
^nu tests/ci/run-native.nu smoke_installed -- ...[
    ($root | path join artifacts installed-smoke-fixture bin lumen-installed-smoke-fixture)
    --launcher $launcher --sway $sway --output artifacts/shell
]
