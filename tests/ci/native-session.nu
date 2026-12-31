for variant in [modern legacy] {
    let sway = if $variant == 'legacy' { $legacy } else { $basic }
    let suffix = if $variant == 'legacy' { '-legacy' } else { '' }
    let display_sway = if $variant == 'legacy' { $display_legacy } else { $basic }
    ^nu tests/ci/run-native.nu $'display_recovery_($variant)' -- ...[
        (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') $'display-recovery($suffix)'
        --launcher $shell --sway $display_sway --output $'artifacts/display-spaces-recovery-($variant)'
    ]
    ^nu tests/ci/run-native.nu $'owned_geometry_($variant)' -- ...[
        (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') $'owned-geometry($suffix)'
        --launcher $shell --sway $sway --pointer-tool $pointer --output $'artifacts/owned-geometry-($variant)'
    ]
    ^nu tests/ci/run-native.nu $'owned_components_($variant)' -- ...[
        (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') $'owned-components($suffix)'
        --launcher $shell --sway $sway --output $'artifacts/owned-components-($variant)'
    ]
}
^nu tests/ci/run-native.nu application_lifecycle -- ...[
    (artifact 'lifecycle-native-fixture/bin/lumen-lifecycle-native-fixture') lifecycle
    --launcher $shell --sway $basic --output artifacts/application-lifecycle
]
^nu tests/ci/window-inventory.nu $shell $basic $effects
^nu tests/ci/run-native.nu session_end -- ...[
    (artifact 'lifecycle-native-fixture/bin/lumen-lifecycle-native-fixture') session
    --launcher $shell --sway $basic --output artifacts/session-end
]
^nu tests/ci/run-native.nu session_end_effects -- ...[
    (artifact 'lifecycle-native-fixture/bin/lumen-lifecycle-native-fixture') session
    --launcher $shell --sway $effects --effects --output artifacts/session-end-effects
]
^nu tests/ci/run-native.nu session_recovery_basic -- ...[
    (artifact 'lifecycle-native-fixture/bin/lumen-lifecycle-native-fixture') recovery
    --launcher $shell --sway $basic --output artifacts/session-recovery-basic
]
^nu tests/ci/run-native.nu session_recovery_effects -- ...[
    (artifact 'lifecycle-native-fixture/bin/lumen-lifecycle-native-fixture') recovery
    --launcher $shell --sway $effects --effects --output artifacts/session-recovery-effects
]
^nu tests/ci/toplevel-identity.nu $shell $basic $effects
^nu tests/ci/native-focus-guard.nu
^nu tests/ci/files-native-drop.nu
^nu tests/ci/files-copy-undo.nu
