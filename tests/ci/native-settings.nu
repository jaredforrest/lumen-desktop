^nu tests/ci/run-native.nu media_control_native_effects -- ...[
    (artifact 'media-control-fixture/bin/lumen-media-control-fixture') --effects
    --launcher $shell --sway $effects --pointer-tool $pointer --provider
    (artifact 'mpris-mock-fixture/bin/lumen-mpris-mock-fixture') --atspi $atspi
    --output artifacts/media-controls-effects
]
^nu tests/ci/run-native.nu dock_drag_out -- ...[
    (artifact 'dock-interaction-fixture/bin/lumen-dock-interaction-fixture') drag
    --launcher $shell --sway $basic --pointer-tool $pointer --source $env.PWD --output artifacts/dock-drag-out
]
^nu tests/ci/run-native.nu dock_drag_out_effects -- ...[
    (artifact 'dock-interaction-fixture/bin/lumen-dock-interaction-fixture') drag
    --effects --launcher $shell --sway $effects --pointer-tool $pointer --source $env.PWD
    --output artifacts/dock-drag-out-effects
]
^nu tests/ci/run-native.nu system_popover_reflow_native -- ...[
    (artifact 'system-popover-fixture/bin/lumen-system-popover-fixture') --launcher $shell
    --sway $basic --mpris-provider (artifact 'mpris-mock-fixture/bin/lumen-mpris-mock-fixture')
    --output artifacts/system-popover-reflow
]
^nu tests/ci/run-native.nu system_popover_reflow_native_effects -- ...[
    (artifact 'system-popover-fixture/bin/lumen-system-popover-fixture') --effects
    --theme light --native-frame on --launcher $shell --sway $effects --mpris-provider
    (artifact 'mpris-mock-fixture/bin/lumen-mpris-mock-fixture') --output artifacts/system-popover-reflow-effects
]
^nu tests/ci/run-native.nu text_sizing_input -- ...[
    (artifact 'text-sizing-fixture/bin/lumen-text-sizing-fixture') --launcher $shell
    --sway $basic --pointer-tool $pointer --output artifacts/text-sizing
]
^nu tests/ci/run-native.nu portal_permissions_input -- ...[
    (artifact 'portal-permissions-native-fixture/bin/lumen-portal-permissions-native-fixture')
    --launcher $shell --sway $basic --pointer-tool $pointer --provider
    (artifact 'portal-permission-provider-fixture/bin/lumen-portal-permission-provider-fixture')
    --output artifacts/portal-permissions
]
^nu tests/ci/run-native.nu files_layout_rust -- ...[
    (artifact 'files-layout-fixture/bin/lumen-files-layout-fixture') --launcher $shell
    --sway $basic --pointer-tool $pointer --output artifacts/files-layout
]
^nu tests/ci/run-native.nu files_layout_rust_effects -- ...[
    (artifact 'files-layout-fixture/bin/lumen-files-layout-fixture') --effects
    --launcher $shell --sway $effects --pointer-tool $pointer --output artifacts/files-layout-effects
]
^nu tests/ci/run-native.nu files_split_panes -- ...[
    (artifact 'files-layout-fixture/bin/lumen-files-layout-fixture') --split-panes
    --launcher $shell --sway $basic --pointer-tool $pointer --output artifacts/files-split-panes
]
^nu tests/ci/run-native.nu appearance_controls -- ...[
    (artifact 'appearance-controls-fixture/bin/lumen-appearance-controls-fixture')
    --launcher $shell --sway $basic --output artifacts/appearance-controls
]
