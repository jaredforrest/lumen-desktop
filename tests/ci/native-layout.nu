for mode in [base layout multi] {
    let flags = match $mode {
        'base' => []
        'layout' => ['--layout']
        _ => ['--layout' '--multi-drag']
    }
    ^nu tests/ci/run-native.nu $'desktop_files_($mode)' -- ...[
        (artifact 'desktop-surface-fixture/bin/lumen-desktop-surface-fixture') files
        --launcher $shell --sway $basic --pointer-tool $pointer --output $'artifacts/desktop-files-($mode)' ...$flags
    ]
}
for case in [{name: basic, sway: $basic, flags: []} {name: effects, sway: $effects, flags: [--effects]}] {
    ^nu tests/ci/run-native.nu $'edge_layouts_input_($case.name)' -- ...[
        (artifact 'edge-layouts-fixture/bin/lumen-edge-layouts-fixture') ...$case.flags
        --sway $case.sway --pointer $pointer --keyboard wtype --lock $lock --quickshell
        (artifact 'shell-runtime/bin/quickshell') --constraint-client
        (artifact 'constraint-client/bin/lumen-test-constraint-client') --font-config (artifact 'owned-font-config')
        --software-driver (artifact 'software-driver') --output $'artifacts/edge-layouts-($case.name)'
    ]
}
^nu tests/ci/run-native.nu paired_layouts_input -- ...[
    (artifact 'paired-layouts-fixture/bin/lumen-paired-layouts-fixture') --sway $basic
    --pointer $pointer --keyboard wtype --constraint-client
    (artifact 'constraint-client/bin/lumen-test-constraint-client') --state-bin
    (artifact 'desktop-state/bin/lumen-desktop-state') --output artifacts/paired-layouts
]
^nu tests/ci/run-native.nu paired_layouts_input_effects -- ...[
    (artifact 'paired-layouts-fixture/bin/lumen-paired-layouts-fixture') --sway $effects
    --pointer $pointer --keyboard wtype --constraint-client
    (artifact 'constraint-client/bin/lumen-test-constraint-client') --state-bin
    (artifact 'desktop-state/bin/lumen-desktop-state') --effects --output artifacts/paired-layouts-effects
]
^nu tests/ci/run-native.nu paired_picker_qml -- ...[
    (artifact 'paired-picker-fixture/bin/lumen-paired-picker-fixture') --launcher $shell
    --sway $basic --assets ($env.PWD | path join res lumen-desktop) --output artifacts/paired-picker
]
^nu tests/ci/run-native.nu notification_recovery_basic -- ...[
    (artifact 'notification-native-fixture/bin/lumen-notification-native-fixture') recovery
    --launcher $shell --sway $basic --output artifacts/notification-recovery-basic
]
^nu tests/ci/run-native.nu notification_recovery_effects -- ...[
    (artifact 'notification-native-fixture/bin/lumen-notification-native-fixture') recovery
    --launcher $shell --sway $effects --effects --output artifacts/notification-recovery-effects
]
^nu tests/ci/run-native.nu notification_lock_basic -- ...[
    (artifact 'notification-native-fixture/bin/lumen-notification-native-fixture') lock
    --launcher $shell --sway $basic --lock-client $lock --frame-tool
    (artifact 'transport-frame-fixture/bin/lumen-transport-frame-fixture') --output artifacts/notification-lock-basic
]
^nu tests/ci/run-native.nu notification_lock_effects -- ...[
    (artifact 'notification-native-fixture/bin/lumen-notification-native-fixture') lock
    --launcher $shell --sway $effects --lock-client $lock --frame-tool
    (artifact 'transport-frame-fixture/bin/lumen-transport-frame-fixture') --effects
    --output artifacts/notification-lock-effects
]
^nu tests/ci/run-native.nu focus_presentation_basic -- ...[
    (artifact 'notification-native-fixture/bin/lumen-notification-native-fixture') focus-presentation
    --launcher $shell --sway $basic --output artifacts/focus-expiry-presentation-basic
]
^nu tests/ci/run-native.nu focus_presentation_effects -- ...[
    (artifact 'notification-native-fixture/bin/lumen-notification-native-fixture') focus-presentation
    --launcher $shell --sway $effects --effects --output artifacts/focus-expiry-presentation-effects
]
^nu tests/ci/run-native.nu desktop_native_drag -- ...[
    (artifact 'desktop-surface-fixture/bin/lumen-desktop-surface-fixture') drag
    --launcher $shell --sway $basic --pointer-tool $pointer --output artifacts/file-drag
]
