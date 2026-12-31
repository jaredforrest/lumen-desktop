^nu tests/ci/run-native.nu $'owned_window_context_($compositor)' -- ...[
    (artifact 'owned-window-context-fixture/bin/lumen-owned-window-context-fixture') ...$flags
    --full-shell --launcher $shell --sway $sway --output $'artifacts/owned-window-context-($compositor)'
]
^nu tests/ci/run-native.nu $'menubar_($compositor)' -- ...[
    (artifact 'menu-native-fixture/bin/lumen-menu-native-fixture') menubar ...$flags
    --launcher $shell --sway $sway --pointer-tool $pointer --at-spi-prefix $atspi
    --output $'artifacts/menubar-($compositor)'
]
^nu tests/ci/run-native.nu $'menu_keyboard_($compositor)' -- ...[
    (artifact 'menu-native-fixture/bin/lumen-menu-native-fixture') keyboard ...$flags
    --launcher $shell --sway $sway --pointer-tool $pointer --at-spi-prefix $atspi
    --exporter (artifact 'menu-exporter-fixture/bin/lumen-menu-exporter-fixture')
    --output $'artifacts/menu-keyboard-($compositor)'
]
^nu tests/ci/run-native.nu $'shortcut_hints_($compositor)' -- ...[
    (artifact 'shortcut-hints-fixture/bin/lumen-shortcut-hints-fixture') ...$flags
    --launcher $shell --sway $sway --font-config ((artifact 'owned-font-config') | path expand)
    --software-driver ((artifact 'software-driver') | path expand) --fixtures (artifact 'shortcut-fixtures')
    --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard')
    --output $'artifacts/shortcut-hints-($compositor)'
]
