^nu tests/ci/run-native.nu $'screen_reader_input_($compositor)' -- ...[
    (artifact 'accessibility-workflows-fixture/bin/lumen-accessibility-workflows-fixture') screen-reader-input
    ...$flags --launcher $shell --sway $sway --orca (artifact 'screen-reader-package')
    --atspi $atspi --dispatcher (artifact 'speech-dispatcher-package') --dispatcher-source
    (artifact 'speech-dispatcher-source') --speech-tool
    (artifact 'speech-transport-fixture/bin/lumen-speech-transport-fixture') --schema-compiler
    (artifact 'screen-reader-tools-package/bin/glib-compile-schemas') --isolation-tool
    (artifact 'screen-reader-tools-package/bin/unshare') --reader-command
    (artifact 'reader-command-enabled-package/bin/lumen-reader-command') --lock-client $lock
    --output $'artifacts/screen-reader-input-($compositor)'
]
^nu tests/ci/run-native.nu $'capture_native_input_($compositor)' -- ...[
    (artifact 'capture-native-fixture/bin/lumen-capture-native-fixture') --source $env.PWD ...$flags
    --launcher $shell --sway $sway --pointer-tool $pointer --pipewire $pipewire
    --capture-shim (artifact 'capture-observation-shim/bin/lumen-capture-observation-shim')
    --at-spi-prefix $atspi --output $'artifacts/capture-native-($compositor)'
]
^nu tests/ci/run-native.nu $'clock_native_($compositor)' -- ...[
    (artifact 'native-input-fixtures/bin/lumen-clock-native-fixture') ...$flags
    --launcher $shell --sway $sway --pointer-tool $pointer --at-spi-prefix $atspi
    --output $'artifacts/clock-native-($compositor)'
]
^nu tests/ci/run-native.nu $'settings_search_($compositor)' -- ...[
    (artifact 'settings-search-fixture/bin/lumen-settings-search-fixture') ...$flags
    --launcher $shell --sway $sway --pointer-tool $pointer --output $'artifacts/settings-search-($compositor)'
]
^nu tests/ci/run-native.nu $'search_native_input_($compositor)' -- ...[
    (artifact 'search-native-fixture/bin/lumen-search-native-fixture') ...$flags
    --launcher $shell --sway $sway --pointer-tool $pointer --output $'artifacts/search-native-($compositor)'
]
^nu tests/ci/run-native.nu $'input_composition_($compositor)' -- ...[
    (artifact 'search-native-fixture/bin/lumen-input-composition-fixture') ...$flags
    --launcher $shell --sway $sway --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard')
    --font-config (artifact 'owned-font-config') --software-driver (artifact 'software-driver')
    --output $'artifacts/input-composition-($compositor)'
]
^nu tests/ci/run-native.nu $'group_membership_($compositor)' -- ...[
    (artifact 'native-groups-fixture/bin/lumen-native-groups-fixture') membership ...$flags
    --launcher $shell --sway $sway --client $client --pointer-tool $pointer --locker $lock
    --output $'artifacts/group-membership-($compositor)'
]
^nu tests/ci/run-native.nu $'group_selector_($compositor)' -- ...[
    (artifact 'native-groups-fixture/bin/lumen-native-groups-fixture') selector ...$flags
    --launcher $shell --sway $sway --client $client --pointer-tool $pointer --locker $lock
    --output $'artifacts/group-selector-($compositor)'
]
^nu tests/ci/run-native.nu $'window_groups_($compositor)' -- ...[
    (artifact 'native-groups-fixture/bin/lumen-native-groups-fixture') window-groups ...$flags
    --launcher $shell --sway $sway --client $client --keyboard wtype --pointer-tool $pointer
    --locker $lock --output $'artifacts/window-groups-($compositor)'
]
^nu tests/ci/run-native.nu $'widget_catalogue_($compositor)' -- ...[
    (artifact 'widget-catalogue-fixture/bin/lumen-widget-catalogue-fixture') ...$flags
    --launcher $shell --sway $sway --pointer-tool $pointer --source $env.PWD --output
    $'artifacts/widget-catalogue-($compositor)'
]
^nu tests/ci/run-native.nu $'dialog_lifetime_($compositor)' -- ...[
    (artifact 'dialog-lifetime-fixture/bin/lumen-dialog-lifetime-fixture') ...$flags
    --sway $sway --client $client --output $'artifacts/dialog-manager-lifetime-($compositor)'
]
