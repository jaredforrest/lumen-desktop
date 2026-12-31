^nu tests/ci/run-native.nu interaction_regression -- ...[
    (artifact 'dock-interaction-fixture/bin/lumen-dock-interaction-fixture') interaction
    --launcher $shell --sway $basic --pointer-tool $pointer --source $env.PWD --output artifacts/interactions
]
^nu tests/ci/run-native.nu accessibility_protocol -- ...[
    (artifact 'accessibility-protocol-fixture/bin/lumen-accessibility-protocol-fixture')
    --launcher $shell --sway $basic --at-spi-prefix $atspi --output artifacts/accessibility
    --full-shell
]
^nu tests/ci/run-native.nu force_quit_surface -- ...[
    (artifact 'force-quit-native/bin/lumen-force-quit-native') --sway $basic --wtype wtype
    --shell-source ($env.PWD | path join res lumen-desktop shell) --output artifacts/force-quit
]
^nu tests/ci/run-native.nu force_quit_broker -- ...[
    (artifact 'force-quit-native/bin/lumen-force-quit-native') --acceptance --broker
    (artifact 'application-control/bin/lumen-application-control') --sway $basic
    --wtype wtype --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard')
    --shell-source ($env.PWD | path join res lumen-desktop shell) --output artifacts/force-quit-native-basic
]
^nu tests/ci/run-native.nu force_quit_broker_effects -- ...[
    (artifact 'force-quit-native/bin/lumen-force-quit-native') --acceptance --broker
    (artifact 'application-control/bin/lumen-application-control') --sway $effects
    --wtype wtype --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard')
    --shell-source ($env.PWD | path join res lumen-desktop shell) --software-driver (artifact 'software-driver')
    --effects --output artifacts/force-quit-native-effects
]
^nu tests/ci/run-native.nu spaces_placement -- ...[
    (artifact 'spaces-placement-fixture/bin/lumen-spaces-placement-fixture') --launcher $shell
    --sway $basic --output artifacts/spaces
]
^nu tests/ci/run-native.nu application_desktops_basic -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') application
    --launcher $shell --sway $basic --client $client --output artifacts/application-desktops-basic
]
^nu tests/ci/run-native.nu application_desktops_effects -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') application
    --launcher $shell --sway $effects --client $client --effects --output artifacts/application-desktops-effects
]
^nu tests/ci/run-native.nu application_desktops_legacy_basic -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') application
    --launcher $shell --sway (artifact 'compositor-all-desktops-legacy/bin/sway')
    --client $client --output artifacts/application-desktops-legacy-basic
]
^nu tests/ci/run-native.nu application_desktops_legacy_effects -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') application
    --launcher $shell --sway (artifact 'compositor-all-desktops-legacy-effects/bin/sway')
    --client $client --effects --output artifacts/application-desktops-legacy-effects
]
^nu tests/ci/all-desktops-projection.nu $shell $basic $effects
^nu tests/ci/run-native.nu display_spaces_native -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') display
    --launcher $shell --sway $basic --client $client --output artifacts/display-spaces-native
]
