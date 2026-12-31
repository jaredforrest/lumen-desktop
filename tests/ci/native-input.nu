^nu tests/ci/run-native.nu $'owned_preview_input_($compositor)' -- ...[
    (artifact 'preview-input-fixtures/bin/lumen-owned-preview-fixture') ...$flags
    --launcher $shell --sway $sway --output $'artifacts/owned-preview-($compositor)'
]
^nu tests/ci/run-native.nu $'preview_actions_input_($compositor)' -- ...[
    (artifact 'preview-input-fixtures/bin/lumen-preview-actions-fixture') ...$flags
    --launcher $shell --sway $sway --pointer-tool $pointer --output $'artifacts/preview-actions-($compositor)'
]
^nu tests/ci/run-native.nu $'image_markup_input_($compositor)' -- ...[
    (artifact 'preview-input-fixtures/bin/lumen-image-markup-fixture') ...$flags
    --launcher $shell --sway $sway --pointer-tool $pointer --keyboard
    (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard') --output $'artifacts/image-markup-($compositor)'
]
^nu tests/ci/run-native.nu $'files_history_($compositor)' -- ...[
    (artifact 'files-layout-fixture/bin/lumen-files-layout-fixture') --history ...$flags
    --launcher $shell --sway $sway --pointer-tool $pointer --output $'artifacts/files-history-($compositor)'
]
^nu tests/ci/run-native.nu $'batch_rename_($compositor)' -- ...[
    (artifact 'batch-rename-fixture/bin/lumen-batch-rename-fixture') ...$flags
    --launcher $shell --sway $sway --pointer-tool $pointer --output $'artifacts/batch-rename-($compositor)'
]
^nu tests/ci/run-native.nu $'trash_confirmation_($compositor)' -- ...[
    (artifact 'trash-confirmation-fixture/bin/lumen-trash-confirmation-fixture') ...$flags
    --launcher $shell --sway $sway --pointer-tool $pointer --output $'artifacts/trash-confirmation-($compositor)'
]
^nu tests/ci/run-native.nu $'files_selection_($compositor)' -- ...[
    (artifact 'files-layout-fixture/bin/lumen-files-layout-fixture') --selection ...$flags
    --launcher $shell --sway $sway --pointer-tool $pointer --lock-client $lock
    --output $'artifacts/files-selection-($compositor)'
]
^nu tests/ci/run-native.nu $'installed_switcher_($compositor)' -- ...[
    (artifact 'switcher-fixture/bin/lumen-switcher-fixture') installed ...$flags
    --launcher $shell --action (artifact 'desktop-action/bin/lumen-desktop-action')
    --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard')
    --sway $sway --output $'artifacts/installed-switcher-($compositor)'
]
^nu tests/ci/run-native.nu $'shortcut_layout_($compositor)' -- ...[
    (artifact 'switcher-fixture/bin/lumen-switcher-fixture') layout ...$flags --launcher $shell
    --action (artifact 'desktop-action/bin/lumen-desktop-action') --keyboard
    (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard') --sway $sway
    --output $'artifacts/shortcut-layout-($compositor)'
]
^nu tests/ci/run-native.nu $'clipboard_native_($compositor)' -- ...[
    (artifact 'native-input-fixtures/bin/lumen-clipboard-native-fixture') ...$flags
    --launcher $shell --sway $sway --producer (artifact 'clipboard-producer/bin/lumen-test-clipboard-producer')
    --observer (artifact 'clipboard-observer/bin/lumen-clipboard-observer') --pointer-tool $pointer
    --output $'artifacts/clipboard-native-($compositor)'
]
^nu tests/ci/run-native.nu $'search_history_($compositor)' -- ...[
    (artifact 'search-history-fixture/bin/lumen-search-history-fixture') ...$flags
    --launcher $shell --app-launcher (artifact 'app-launcher/bin/lumen-app-launcher')
    --sway $sway --pointer-tool $pointer --output $'artifacts/search-history-($compositor)'
]
