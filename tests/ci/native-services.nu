^nu tests/ci/run-native.nu application_isolation_native -- ...[
    (artifact 'application-isolation-package/bin/lumen-application-isolation') probe
    --source $env.PWD --output artifacts/application-isolation
]
build test-capture-pipewire capture-pipewire
build test-capture-observer capture-observer
build test-capture-protocol-fixture capture-protocol-fixture
build test-dialog-lifetime-fixture dialog-lifetime-fixture
build test-hot-corners-fixture hot-corners-fixture
build test-dock-matrix-fixture dock-matrix-fixture
build test-dock-interaction-fixture dock-interaction-fixture
build test-paired-picker-fixture paired-picker-fixture
build test-paired-layouts-fixture paired-layouts-fixture
build test-edge-layouts-fixture edge-layouts-fixture
build test-window-relationships-fixture window-relationships-fixture
build test-xwayland-relationships-fixture xwayland-relationships-fixture
^nu tests/ci/run-native.nu capture_protocol -- ...[
    (artifact 'capture-protocol-fixture/bin/lumen-capture-protocol-fixture') --pipewire $pipewire
    --observer (artifact 'capture-observer/bin/lumen-capture-observation') --output artifacts/capture-protocol
]
^nu tests/ci/run-native.nu live_transparency_native -- ...[
    (artifact 'display-visual-fixtures/bin/lumen-live-transparency-fixture') --launcher $shell
    --sway $basic --pointer-tool $pointer --source res/lumen-desktop --output artifacts/live-transparency-basic
]
^nu tests/ci/run-native.nu live_transparency_native_effects -- ...[
    (artifact 'display-visual-fixtures/bin/lumen-live-transparency-fixture') --launcher $shell
    --sway $effects --pointer-tool $pointer --source res/lumen-desktop --effects
    --output artifacts/live-transparency-effects
]
build reader-command reader-command-package
build test-reader-command reader-command-enabled-package
build test-reader-commands-provider-fixture reader-commands-provider-fixture
^nu tests/ci/run-native.nu reader_commands_provider -- ...[
    (artifact 'reader-commands-provider-fixture/bin/lumen-reader-commands-provider-fixture')
    --disabled (artifact 'reader-command-package') --enabled (artifact 'reader-command-enabled-package')
    --output artifacts/reader-command-provider
]
build test-screen-reader screen-reader-package
build test-screen-reader-atspi screen-reader-atspi-package
build test-screen-reader-tools screen-reader-tools-package
build test-speech-dispatcher speech-dispatcher-package
build test-speech-source speech-dispatcher-source
build test-speech-transport-fixture speech-transport-fixture
build test-accessibility-workflows-fixture accessibility-workflows-fixture
build test-accessibility-protocol-fixture accessibility-protocol-fixture
build test-gi-binding-native-fixture gi-binding-native-fixture
^nu tests/ci/run-native.nu screen_reader_transport -- ...[
    (artifact 'speech-transport-fixture/bin/lumen-speech-transport-fixture') --dispatcher
    (artifact 'speech-dispatcher-package') --dispatcher-source (artifact 'speech-dispatcher-source')
    --output artifacts/screen-reader-transport
]
^nu tests/ci/run-native.nu atspi_action_metadata_rust -- ...[
    (artifact 'accessibility-workflows-fixture/bin/lumen-accessibility-workflows-fixture') action-metadata
    --atspi $atspi --launcher $shell --sway $basic --output artifacts/screen-reader-action-metadata-rust
]
^nu tests/ci/run-native.nu gi_closure_callbacks -- ...[
    (artifact 'gi-binding-native-fixture/bin/lumen-gi-binding-native-fixture') closures
    --output artifacts/screen-reader-closures
]
^nu tests/ci/run-native.nu atspi_action_metadata -- ...[
    (artifact 'gi-binding-native-fixture/bin/lumen-gi-binding-native-fixture') action-metadata
    --atspi $atspi --launcher $shell --sway $basic --output artifacts/screen-reader-action-metadata
]
build test-session-lock session-lock
build test-constraint-client constraint-client
build test-window-relationships window-relationships-client
build test-physical-keyboard physical-keyboard
build test-xwayland-relationships xwayland-relationships-client
build test-xwayland-server xwayland-server
build test-clipboard-producer clipboard-producer
build clipboard-observer clipboard-observer

^nu tests/ci/group-presentation.nu $shell $basic $effects
^nu tests/ci/desktop-transfer.nu $shell $basic $effects
