^nu tests/ci/run-native.nu $'pointer_retirement_($variant)' -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') pointer-retirement
    --launcher $shell --sway $sway --pointer-tool $pointer ...$flags --output
    $'artifacts/pointer-retirement-($variant)'
]
let motion_output = ($env.PWD | path join artifacts $'reduced-motion-($variant)')
mkdir $motion_output
^chmod 700 $motion_output
let isolated_graphics = if $variant == 'effects' { ['--software-graphics'] } else { [] }
^nu tests/ci/run-native.nu $'reduced_motion_($variant)' -- ...[
    (artifact 'application-isolation-package/bin/lumen-application-isolation') run
    --source $env.PWD --output $motion_output ...$isolated_graphics --
    ((artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') | path expand) reduced-motion
    --launcher ($shell | path expand) --sway ($sway | path expand) --keyboard
    ((artifact 'physical-keyboard/bin/lumen-test-physical-keyboard') | path expand)
    --pointer-tool ($pointer | path expand) --font-config ((artifact 'owned-font-config') | path expand)
    --software-driver ((artifact 'software-driver') | path expand) ...$flags --output /artifacts
]
^nu tests/ci/run-native.nu $'window_controls_($variant)' -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') window-controls
    --launcher $shell --sway $sway --pointer-tool $pointer --client
    (artifact 'constraint-client/bin/lumen-test-constraint-client') ...$flags --output
    $'artifacts/window-controls-($variant)'
]
^nu tests/ci/run-native.nu $'minimized_dock_($variant)' -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') minimized-dock
    --launcher $shell --sway $sway --pointer-tool $pointer ...$flags --output $'artifacts/minimized-dock-($variant)'
]
^nu tests/ci/run-native.nu $'owned_typography_($variant)' -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') typography
    --launcher $shell --sway $sway --font-config (artifact 'owned-font-config') ...$flags
    --output $'artifacts/owned-typography-native-($variant)'
]
^nu tests/ci/run-native.nu $'desktop_typography_($variant)' -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') desktop-typography
    --launcher $shell --sway $sway --pointer-tool $pointer --font-config (artifact 'owned-font-config') ...$flags
    --output $'artifacts/desktop-typography-native-($variant)'
]
^nu tests/ci/run-native.nu $'semantic_state_($variant)' -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') semantic-state
    --launcher $shell --sway $sway --pointer-tool $pointer --font-config (artifact 'owned-font-config') ...$flags
    --output $'artifacts/semantic-state-native-($variant)'
]
