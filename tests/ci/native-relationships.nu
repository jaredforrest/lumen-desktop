^nu tests/ci/run-native.nu $'desktop_lifecycle_($compositor)' -- ...[
    (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') lifecycle ...$flags
    --launcher $shell --sway $sway --pointer-tool $pointer --output $'artifacts/desktop-lifecycle-($compositor)'
]
for scenario in [owned-inactive owned-inactive-native] {
    ^nu tests/ci/run-native.nu $'($scenario)_($compositor)' -- ...[
        (artifact 'desktop-policy-fixture/bin/lumen-desktop-policy-fixture') $scenario ...$flags
        --launcher $shell --sway $sway --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard')
        --output $'artifacts/($scenario)-($compositor)'
    ]
}
^nu tests/ci/run-native.nu $'window_relationships_($compositor)' -- ...[
    (artifact 'window-relationships-fixture/bin/lumen-window-relationships-fixture') ...$flags
    --sway $sway --client $client --keyboard wtype --state-bin (artifact 'desktop-state/bin/lumen-desktop-state')
    --output $'artifacts/window-relationships-($compositor)'
]
^nu tests/ci/run-native.nu $'xwayland_relationships_($compositor)' -- ...[
    (artifact 'xwayland-relationships-fixture/bin/lumen-xwayland-relationships-fixture') ...$flags
    --sway $sway --client (artifact 'xwayland-relationships-client/bin/lumen-test-xwayland-relationships')
    --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard')
    --xwayland (artifact 'xwayland-server/bin/Xwayland') --output $'artifacts/xwayland-relationships-($compositor)'
]
^nu tests/ci/run-native.nu $'xwayland_no_xres_($compositor)' -- ...[
    (artifact 'xwayland-relationships-fixture/bin/lumen-xwayland-relationships-fixture') ...$flags
    --sway $sway --client (artifact 'xwayland-relationships-client/bin/lumen-test-xwayland-relationships')
    --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard')
    --xwayland (artifact 'xwayland-server/bin/Xwayland') --without-xres --output
    $'artifacts/xwayland-no-xres-($compositor)'
]
^nu tests/ci/run-native.nu $'xwayland_projection_($compositor)' -- ...[
    (artifact 'xwayland-relationships-fixture/bin/lumen-xwayland-relationships-fixture')
    --projection ...$flags --sway $sway --client
    (artifact 'xwayland-relationships-client/bin/lumen-test-xwayland-relationships')
    --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard')
    --xwayland (artifact 'xwayland-server/bin/Xwayland') --output
    $'artifacts/xwayland-relationships-projection-($compositor)'
]
^nu tests/ci/run-native.nu $'xwayland_projection_no_xres_($compositor)' -- ...[
    (artifact 'xwayland-relationships-fixture/bin/lumen-xwayland-relationships-fixture')
    --projection --without-xres ...$flags --sway $sway --client
    (artifact 'xwayland-relationships-client/bin/lumen-test-xwayland-relationships')
    --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard')
    --xwayland (artifact 'xwayland-server/bin/Xwayland') --output
    $'artifacts/xwayland-relationships-projection-no-xres-($compositor)'
]
^nu tests/ci/run-native.nu $'xwayland_transfer_($compositor)' -- ...[
    (artifact 'xwayland-relationships-fixture/bin/lumen-xwayland-relationships-fixture')
    --transfer ...$flags --sway $sway --client
    (artifact 'xwayland-relationships-client/bin/lumen-test-xwayland-relationships')
    --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard')
    --xwayland (artifact 'xwayland-server/bin/Xwayland') --output
    $'artifacts/xwayland-relationships-transfer-($compositor)'
]
^nu tests/ci/run-native.nu $'xwayland_transfer_no_xres_($compositor)' -- ...[
    (artifact 'xwayland-relationships-fixture/bin/lumen-xwayland-relationships-fixture')
    --transfer --without-xres ...$flags --sway $sway --client
    (artifact 'xwayland-relationships-client/bin/lumen-test-xwayland-relationships')
    --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard')
    --xwayland (artifact 'xwayland-server/bin/Xwayland') --output
    $'artifacts/xwayland-relationships-transfer-no-xres-($compositor)'
]
let projection_legacy = if $compositor == 'compositor-effects' {
    artifact 'compositor-all-desktops-legacy-effects/bin/sway'
} else {
    artifact 'compositor-all-desktops-legacy/bin/sway'
}
^nu tests/ci/run-native.nu $'xwayland_projection_legacy_($compositor)' -- ...[
    (artifact 'xwayland-relationships-fixture/bin/lumen-xwayland-relationships-fixture')
    --projection ...$flags --sway $projection_legacy --client
    (artifact 'xwayland-relationships-client/bin/lumen-test-xwayland-relationships')
    --keyboard (artifact 'physical-keyboard/bin/lumen-test-physical-keyboard')
    --xwayland (artifact 'xwayland-server/bin/Xwayland') --output
    $'artifacts/xwayland-relationships-projection-legacy-($compositor)'
]
