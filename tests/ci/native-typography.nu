^nu tests/ci/run-native.nu $'live_overlay_appearance_($variant)' -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') live-overlay-appearance
    --launcher $shell --sway $sway --font-config (artifact 'owned-font-config') ...$flags
    --output $'artifacts/live-overlay-appearance-($variant)'
]
^nu tests/ci/run-native.nu $'utility_typography_($variant)' -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') utility-typography
    --launcher $shell --sway $sway --font-config (artifact 'owned-font-config') ...$flags
    --output $'artifacts/owned-utility-native-($variant)'
]
^nu tests/ci/run-native.nu $'calendar_detail_typography_($variant)' -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') calendar-detail-typography
    --launcher $shell --sway $sway --font-config (artifact 'owned-font-config') ...$flags
    --output $'artifacts/calendar-detail-native-($variant)'
]
^nu tests/ci/run-native.nu $'overview_typography_($variant)' -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') overview-typography
    --launcher $shell --sway $sway --pointer-tool $pointer --font-config (artifact 'owned-font-config') ...$flags
    --output $'artifacts/overview-typography-native-($variant)'
]
^nu tests/ci/run-native.nu $'dock_motion_($variant)' -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') dock-motion
    --launcher $shell --sway $sway --pointer-tool $pointer --keyboard
    (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard') --font-config (artifact 'owned-font-config')
    ...$flags --output $'artifacts/dock-motion-($variant)'
]
^nu tests/ci/run-native.nu $'folder_stack_($variant)' -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') folder-stack
    --launcher $shell --sway $sway --client (artifact 'file-surfaces-rust-wip/bin/lumen-files-rust-wip')
    --pointer-tool $pointer --font-config (artifact 'owned-font-config') ...$flags
    --output $'artifacts/folder-stack-($variant)'
]
^nu tests/ci/run-native.nu $'launcher_typography_($variant)' -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') launcher-typography
    --launcher $shell --sway $sway --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard')
    --pointer-tool $pointer --font-config (artifact 'owned-font-config') ...$flags
    --output $'artifacts/launcher-typography-native-($variant)'
]
^nu tests/ci/run-native.nu $'shared_control_typography_($variant)' -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') shared-control-typography
    --launcher $shell --sway $sway --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard')
    --pointer-tool $pointer --font-config (artifact 'owned-font-config') ...$flags
    --output $'artifacts/shared-control-native-($variant)'
]
^nu tests/ci/run-native.nu $'essential_dialog_($variant)' -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') essential-dialog
    --launcher $shell --sway $sway --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard')
    --font-config (artifact 'owned-font-config') ...$flags --output $'artifacts/essential-dialog-native-($variant)'
]
for scenario in [resize-hit-targets resize-hit-targets-rapid] {
    ^nu tests/ci/run-native.nu $'($scenario)_($variant)' -- ...[
        (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') $scenario
        --launcher $shell --sway $sway --client (artifact 'force-quit-native/bin/resize-hit-target-client')
        --pointer-tool $pointer --font-config (artifact 'owned-font-config') ...$flags
        --output $'artifacts/($scenario)-($variant)'
    ]
}
for scenario in [dock-offer dock-offer-busy] {
    ^nu tests/ci/run-native.nu $'($scenario)_($variant)' -- ...[
        (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') $scenario
        --launcher $shell --sway $sway --pointer-tool $pointer ...$flags --output $'artifacts/($scenario)-($variant)'
    ]
}
