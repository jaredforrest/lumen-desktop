^nu tests/ci/run-native.nu calendar_widget_native -- ...[
    (artifact 'calendar-widget-fixture/bin/lumen-calendar-widget-fixture') --launcher $shell
    --sway $basic --pointer-tool $pointer --calendar-runtime (artifact 'calendar-runtime/bin/desktop-calendar')
    --output artifacts/calendar-widget
]
^nu tests/ci/run-native.nu calendar_widget_native_effects -- ...[
    (artifact 'calendar-widget-fixture/bin/lumen-calendar-widget-fixture') --effects
    --launcher $shell --sway $effects --pointer-tool $pointer --calendar-runtime
    (artifact 'calendar-runtime/bin/desktop-calendar') --output artifacts/calendar-widget-effects
]
^nu tests/ci/run-native.nu calendar_card -- ...[
    (artifact 'calendar-qa/bin/lumen-calendar-qa') card --assets res/lumen-desktop/shell
    --launcher $shell --output artifacts/calendar-card
]
^nu tests/ci/run-native.nu calendar_window -- ...[
    (artifact 'calendar-qa/bin/lumen-calendar-qa') window --assets res/lumen-desktop/shell
    --launcher $shell --output artifacts/calendar-window
]
^nu tests/ci/run-native.nu calendar_popover -- ...[
    (artifact 'calendar-qa/bin/lumen-calendar-qa') popover --assets res/lumen-desktop/shell
    --launcher $shell --output artifacts/calendar-popover
]
^nu tests/ci/run-native.nu widget_visibility_native -- ...[
    (artifact 'widget-visibility-fixture/bin/lumen-widget-visibility-fixture')
    --launcher $shell --sway $basic --pointer-tool $pointer --calendar-runtime
    (artifact 'calendar-runtime/bin/desktop-calendar') --output artifacts/widget-visibility
]
^nu tests/ci/run-native.nu widget_visibility_native_effects -- ...[
    (artifact 'widget-visibility-fixture/bin/lumen-widget-visibility-fixture')
    --effects --launcher $shell --sway $effects --pointer-tool $pointer --calendar-runtime
    (artifact 'calendar-runtime/bin/desktop-calendar') --output artifacts/widget-visibility-effects
]
^nu tests/ci/run-native.nu fullscreen_menu_native -- ...[
    (artifact 'fullscreen-menu-fixture/bin/lumen-fullscreen-menu-fixture') --launcher $shell
    --sway $basic --pointer-tool $pointer --source $env.PWD --output artifacts/fullscreen-menu
]
^nu tests/ci/run-native.nu fullscreen_menu_native_effects -- ...[
    (artifact 'fullscreen-menu-fixture/bin/lumen-fullscreen-menu-fixture') --effects
    --launcher $shell --sway $effects --pointer-tool $pointer --source $env.PWD
    --output artifacts/fullscreen-menu-effects
]
^nu tests/ci/run-native.nu media_control_native -- ...[
    (artifact 'media-control-fixture/bin/lumen-media-control-fixture') --launcher $shell
    --sway $basic --pointer-tool $pointer --provider (artifact 'mpris-mock-fixture/bin/lumen-mpris-mock-fixture')
    --atspi $atspi --output artifacts/media-controls
]
