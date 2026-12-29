for mode in [base layout multi] {
    let flags = (if $mode == 'base' { [] } else if $mode == 'layout' { ['--layout'] } else { ['--layout' '--multi-drag'] })
    ^nu tests/ci/run-native.nu $'desktop_files_($mode)' -- (artifact 'desktop-surface-fixture/bin/lumen-desktop-surface-fixture') files --launcher $shell --sway $basic --pointer-tool $pointer --output $'artifacts/desktop-files-($mode)' ...$flags
}
for case in [{name: basic, sway: $basic, flags: []} {name: effects, sway: $effects, flags: [--effects]}] {
    ^nu tests/ci/run-native.nu $'edge_layouts_input_($case.name)' -- (artifact 'edge-layouts-fixture/bin/lumen-edge-layouts-fixture') ...$case.flags --sway $case.sway --pointer $pointer --keyboard wtype --lock $lock --quickshell (artifact 'shell-runtime/bin/quickshell') --constraint-client (artifact 'constraint-client/bin/lumen-test-constraint-client') --font-config (artifact 'owned-font-config') --software-driver (artifact 'software-driver') --output $'artifacts/edge-layouts-($case.name)'
}
^nu tests/ci/run-native.nu paired_layouts_input -- (artifact 'paired-layouts-fixture/bin/lumen-paired-layouts-fixture') --sway $basic --pointer $pointer --keyboard wtype --constraint-client (artifact 'constraint-client/bin/lumen-test-constraint-client') --state-bin (artifact 'desktop-state/bin/lumen-desktop-state') --output artifacts/paired-layouts
^nu tests/ci/run-native.nu paired_layouts_input_effects -- (artifact 'paired-layouts-fixture/bin/lumen-paired-layouts-fixture') --sway $effects --pointer $pointer --keyboard wtype --constraint-client (artifact 'constraint-client/bin/lumen-test-constraint-client') --state-bin (artifact 'desktop-state/bin/lumen-desktop-state') --effects --output artifacts/paired-layouts-effects
^nu tests/ci/run-native.nu paired_picker_qml -- (artifact 'paired-picker-fixture/bin/lumen-paired-picker-fixture') --launcher $shell --sway $basic --assets ($env.PWD | path join res lumen-desktop) --output artifacts/paired-picker
^nu tests/ci/run-native.nu notification_recovery_basic -- (artifact 'notification-native-fixture/bin/lumen-notification-native-fixture') recovery --launcher $shell --sway $basic --output artifacts/notification-recovery-basic
^nu tests/ci/run-native.nu notification_recovery_effects -- (artifact 'notification-native-fixture/bin/lumen-notification-native-fixture') recovery --launcher $shell --sway $effects --effects --output artifacts/notification-recovery-effects
^nu tests/ci/run-native.nu notification_lock_basic -- (artifact 'notification-native-fixture/bin/lumen-notification-native-fixture') lock --launcher $shell --sway $basic --lock-client $lock --frame-tool (artifact 'transport-frame-fixture/bin/lumen-transport-frame-fixture') --output artifacts/notification-lock-basic
^nu tests/ci/run-native.nu notification_lock_effects -- (artifact 'notification-native-fixture/bin/lumen-notification-native-fixture') lock --launcher $shell --sway $effects --lock-client $lock --frame-tool (artifact 'transport-frame-fixture/bin/lumen-transport-frame-fixture') --effects --output artifacts/notification-lock-effects
^nu tests/ci/run-native.nu focus_presentation_basic -- (artifact 'notification-native-fixture/bin/lumen-notification-native-fixture') focus-presentation --launcher $shell --sway $basic --output artifacts/focus-expiry-presentation-basic
^nu tests/ci/run-native.nu focus_presentation_effects -- (artifact 'notification-native-fixture/bin/lumen-notification-native-fixture') focus-presentation --launcher $shell --sway $effects --effects --output artifacts/focus-expiry-presentation-effects
^nu tests/ci/run-native.nu desktop_native_drag -- (artifact 'desktop-surface-fixture/bin/lumen-desktop-surface-fixture') drag --launcher $shell --sway $basic --pointer-tool $pointer --output artifacts/file-drag
for mode in [light dark] {
    for frame in [off on] {
        ^nu tests/ci/run-native.nu $'surface_matrix_($mode)_($frame)' -- (artifact 'surface-matrix-fixture/bin/lumen-surface-matrix-fixture') --launcher $shell --sway $basic --theme $mode --native-frame $frame --source res/lumen-desktop --output $'artifacts/surfaces-($mode)-($frame)'
    }
}
^nu tests/ci/run-native.nu native_hot_corners -- (artifact 'hot-corners-fixture/bin/lumen-hot-corners-fixture') --sway $basic --pointer $pointer --keyboard wtype --lock $lock --output artifacts/hot-corners
^nu tests/ci/run-native.nu dock_matrix -- (artifact 'dock-matrix-fixture/bin/lumen-dock-matrix-fixture') --sway $basic --pointer $pointer --assets ($env.PWD | path join res lumen-desktop shell) --output artifacts/dock-matrix
^nu tests/ci/run-native.nu window_frames_render -- (artifact 'window-frames-fixture/bin/lumen-window-frames-fixture') --core-only --launcher $shell --sway $basic --pointer-tool $pointer --output artifacts/native-layouts
^nu tests/ci/run-native.nu icon_render_bootstrap -- (artifact 'icon-render-fixture/bin/lumen-icon-render-fixture') --bootstrap-check
^nu tests/ci/run-native.nu icon_render -- (artifact 'icon-render-fixture/bin/lumen-icon-render-fixture') --assets ($env.PWD | path join res lumen-desktop shell) --launcher $shell --sway $basic --output artifacts/icon-grid
^nu tests/ci/run-native.nu mixed_output_scale_native -- (artifact 'display-visual-fixtures/bin/lumen-mixed-output-scale-fixture') --launcher $shell --sway $basic --pointer-tool $pointer --source res/lumen-desktop --output artifacts/mixed-output-scale-basic
^nu tests/ci/run-native.nu mixed_output_scale_native_effects -- (artifact 'display-visual-fixtures/bin/lumen-mixed-output-scale-fixture') --launcher $shell --sway $effects --pointer-tool $pointer --source res/lumen-desktop --effects --output artifacts/mixed-output-scale-effects
for variant in [basic effects] {
    let sway = if $variant == 'effects' { $effects } else { $basic }
    let flags = if $variant == 'effects' { ['--effects'] } else { [] }
    ^nu tests/ci/run-native.nu $'preferred_zoom_native_($variant)' -- (artifact 'preferred-zoom-fixture/bin/lumen-preferred-zoom-fixture') --source $env.PWD --rapid --launcher $shell --sway $sway --pointer-tool $pointer ...$flags --output $'artifacts/preferred-zoom-($variant)'
    for backend in [software opengl] {
        for frame in [on off] {
            ^nu tests/ci/run-native.nu $'content_clipping_($variant)_($backend)_($frame)' -- (artifact 'content-clipping-fixture/bin/lumen-content-clipping-fixture') --source $env.PWD --launcher $shell --sway $sway --pointer-tool $pointer ...$flags --native-frame $frame --content-backend $backend --output $'artifacts/content-clipping-($variant)-($backend)-($frame)'
        }
    }
    for frame in [on off] {
        ^nu tests/ci/run-native.nu $'consumer_fit_($variant)_($frame)' -- (artifact 'consumer-fit-fixture/bin/lumen-consumer-fit-fixture') --launcher $shell --sway $sway ...$flags --native-frame $frame --output $'artifacts/consumer-fit-($variant)-($frame)'
    }
}
^nu tests/ci/run-native.nu interaction_regression -- (artifact 'dock-interaction-fixture/bin/lumen-dock-interaction-fixture') interaction --launcher $shell --sway $basic --pointer-tool $pointer --source $env.PWD --output artifacts/interactions
^nu tests/ci/run-native.nu accessibility_protocol -- (artifact 'accessibility-protocol-fixture/bin/lumen-accessibility-protocol-fixture') --launcher $shell --sway $basic --at-spi-prefix $atspi --output artifacts/accessibility --full-shell
^nu tests/ci/run-native.nu force_quit_surface -- (artifact 'force-quit-native/bin/lumen-force-quit-native') --sway $basic --wtype wtype --shell-source ($env.PWD | path join res lumen-desktop shell) --output artifacts/force-quit
^nu tests/ci/run-native.nu force_quit_broker -- (artifact 'force-quit-native/bin/lumen-force-quit-native') --acceptance --broker (artifact 'application-control/bin/lumen-application-control') --sway $basic --wtype wtype --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard') --shell-source ($env.PWD | path join res lumen-desktop shell) --output artifacts/force-quit-native-basic
^nu tests/ci/run-native.nu force_quit_broker_effects -- (artifact 'force-quit-native/bin/lumen-force-quit-native') --acceptance --broker (artifact 'application-control/bin/lumen-application-control') --sway $effects --wtype wtype --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard') --shell-source ($env.PWD | path join res lumen-desktop shell) --software-driver (artifact 'software-driver') --effects --output artifacts/force-quit-native-effects
^nu tests/ci/run-native.nu spaces_placement -- (artifact 'spaces-placement-fixture/bin/lumen-spaces-placement-fixture') --launcher $shell --sway $basic --output artifacts/spaces
^nu tests/ci/run-native.nu application_desktops_basic -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') application --launcher $shell --sway $basic --client $client --output artifacts/application-desktops-basic
^nu tests/ci/run-native.nu application_desktops_effects -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') application --launcher $shell --sway $effects --client $client --effects --output artifacts/application-desktops-effects
^nu tests/ci/run-native.nu application_desktops_legacy_basic -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') application --launcher $shell --sway (artifact 'compositor-all-desktops-legacy/bin/sway') --client $client --output artifacts/application-desktops-legacy-basic
^nu tests/ci/run-native.nu application_desktops_legacy_effects -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') application --launcher $shell --sway (artifact 'compositor-all-desktops-legacy-effects/bin/sway') --client $client --effects --output artifacts/application-desktops-legacy-effects
^nu tests/ci/all-desktops-projection.nu $shell $basic $effects
^nu tests/ci/run-native.nu display_spaces_native -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') display --launcher $shell --sway $basic --client $client --output artifacts/display-spaces-native
for variant in [basic effects] {
    let sway = if $variant == 'effects' { $effects } else { $basic }
    let flags = if $variant == 'effects' { ['--effects'] } else { [] }
    ^nu tests/ci/run-native.nu $'pointer_retirement_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') pointer-retirement --launcher $shell --sway $sway --pointer-tool $pointer ...$flags --output $'artifacts/pointer-retirement-($variant)'
    let motion_output = ($env.PWD | path join artifacts $'reduced-motion-($variant)')
    mkdir $motion_output
    ^chmod 700 $motion_output
    let isolated_graphics = if $variant == 'effects' { ['--software-graphics'] } else { [] }
    ^nu tests/ci/run-native.nu $'reduced_motion_($variant)' -- (artifact 'application-isolation-package/bin/lumen-application-isolation') run --source $env.PWD --output $motion_output ...$isolated_graphics -- ((artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') | path expand) reduced-motion --launcher ($shell | path expand) --sway ($sway | path expand) --keyboard ((artifact 'physical-keyboard/bin/lumen-test-physical-keyboard') | path expand) --pointer-tool ($pointer | path expand) --font-config ((artifact 'owned-font-config') | path expand) --software-driver ((artifact 'software-driver') | path expand) ...$flags --output /artifacts
    ^nu tests/ci/run-native.nu $'window_controls_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') window-controls --launcher $shell --sway $sway --pointer-tool $pointer --client (artifact 'constraint-client/bin/lumen-test-constraint-client') ...$flags --output $'artifacts/window-controls-($variant)'
    ^nu tests/ci/run-native.nu $'minimized_dock_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') minimized-dock --launcher $shell --sway $sway --pointer-tool $pointer ...$flags --output $'artifacts/minimized-dock-($variant)'
    ^nu tests/ci/run-native.nu $'owned_typography_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') typography --launcher $shell --sway $sway --font-config (artifact 'owned-font-config') ...$flags --output $'artifacts/owned-typography-native-($variant)'
    ^nu tests/ci/run-native.nu $'desktop_typography_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') desktop-typography --launcher $shell --sway $sway --pointer-tool $pointer --font-config (artifact 'owned-font-config') ...$flags --output $'artifacts/desktop-typography-native-($variant)'
    ^nu tests/ci/run-native.nu $'semantic_state_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') semantic-state --launcher $shell --sway $sway --pointer-tool $pointer --font-config (artifact 'owned-font-config') ...$flags --output $'artifacts/semantic-state-native-($variant)'
    ^nu tests/ci/run-native.nu $'live_overlay_appearance_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') live-overlay-appearance --launcher $shell --sway $sway --font-config (artifact 'owned-font-config') ...$flags --output $'artifacts/live-overlay-appearance-($variant)'
    ^nu tests/ci/run-native.nu $'utility_typography_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') utility-typography --launcher $shell --sway $sway --font-config (artifact 'owned-font-config') ...$flags --output $'artifacts/owned-utility-native-($variant)'
    ^nu tests/ci/run-native.nu $'calendar_detail_typography_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') calendar-detail-typography --launcher $shell --sway $sway --font-config (artifact 'owned-font-config') ...$flags --output $'artifacts/calendar-detail-native-($variant)'
    ^nu tests/ci/run-native.nu $'overview_typography_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') overview-typography --launcher $shell --sway $sway --pointer-tool $pointer --font-config (artifact 'owned-font-config') ...$flags --output $'artifacts/overview-typography-native-($variant)'
    ^nu tests/ci/run-native.nu $'dock_motion_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') dock-motion --launcher $shell --sway $sway --pointer-tool $pointer --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard') --font-config (artifact 'owned-font-config') ...$flags --output $'artifacts/dock-motion-($variant)'
    ^nu tests/ci/run-native.nu $'folder_stack_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') folder-stack --launcher $shell --sway $sway --client (artifact 'file-surfaces-rust-wip/bin/lumen-files-rust-wip') --pointer-tool $pointer --font-config (artifact 'owned-font-config') ...$flags --output $'artifacts/folder-stack-($variant)'
    ^nu tests/ci/run-native.nu $'launcher_typography_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') launcher-typography --launcher $shell --sway $sway --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard') --pointer-tool $pointer --font-config (artifact 'owned-font-config') ...$flags --output $'artifacts/launcher-typography-native-($variant)'
    ^nu tests/ci/run-native.nu $'shared_control_typography_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') shared-control-typography --launcher $shell --sway $sway --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard') --pointer-tool $pointer --font-config (artifact 'owned-font-config') ...$flags --output $'artifacts/shared-control-native-($variant)'
    ^nu tests/ci/run-native.nu $'essential_dialog_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') essential-dialog --launcher $shell --sway $sway --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard') --font-config (artifact 'owned-font-config') ...$flags --output $'artifacts/essential-dialog-native-($variant)'
    for scenario in [resize-hit-targets resize-hit-targets-rapid] {
        ^nu tests/ci/run-native.nu $'($scenario)_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') $scenario --launcher $shell --sway $sway --client (artifact 'force-quit-native/bin/resize-hit-target-client') --pointer-tool $pointer --font-config (artifact 'owned-font-config') ...$flags --output $'artifacts/($scenario)-($variant)'
    }
    for scenario in [dock-offer dock-offer-busy] {
        ^nu tests/ci/run-native.nu $'($scenario)_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') $scenario --launcher $shell --sway $sway --pointer-tool $pointer ...$flags --output $'artifacts/($scenario)-($variant)'
    }
}
for variant in [modern legacy] {
    let sway = if $variant == 'legacy' { $legacy } else { $basic }
    let suffix = if $variant == 'legacy' { '-legacy' } else { '' }
    let display_sway = if $variant == 'legacy' { $display_legacy } else { $basic }
    ^nu tests/ci/run-native.nu $'display_recovery_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') $'display-recovery($suffix)' --launcher $shell --sway $display_sway --output $'artifacts/display-spaces-recovery-($variant)'
    ^nu tests/ci/run-native.nu $'owned_geometry_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') $'owned-geometry($suffix)' --launcher $shell --sway $sway --pointer-tool $pointer --output $'artifacts/owned-geometry-($variant)'
    ^nu tests/ci/run-native.nu $'owned_components_($variant)' -- (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') $'owned-components($suffix)' --launcher $shell --sway $sway --output $'artifacts/owned-components-($variant)'
}
^nu tests/ci/run-native.nu application_lifecycle -- (artifact 'lifecycle-native-fixture/bin/lumen-lifecycle-native-fixture') lifecycle --launcher $shell --sway $basic --output artifacts/application-lifecycle
^nu tests/ci/window-inventory.nu $shell $basic $effects
^nu tests/ci/run-native.nu session_end -- (artifact 'lifecycle-native-fixture/bin/lumen-lifecycle-native-fixture') session --launcher $shell --sway $basic --output artifacts/session-end
^nu tests/ci/run-native.nu session_end_effects -- (artifact 'lifecycle-native-fixture/bin/lumen-lifecycle-native-fixture') session --launcher $shell --sway $effects --effects --output artifacts/session-end-effects
^nu tests/ci/run-native.nu session_recovery_basic -- (artifact 'lifecycle-native-fixture/bin/lumen-lifecycle-native-fixture') recovery --launcher $shell --sway $basic --output artifacts/session-recovery-basic
^nu tests/ci/run-native.nu session_recovery_effects -- (artifact 'lifecycle-native-fixture/bin/lumen-lifecycle-native-fixture') recovery --launcher $shell --sway $effects --effects --output artifacts/session-recovery-effects
^nu tests/ci/toplevel-identity.nu $shell $basic $effects
^nu tests/ci/native-focus-guard.nu
^nu tests/ci/files-native-drop.nu
^nu tests/ci/files-copy-undo.nu
