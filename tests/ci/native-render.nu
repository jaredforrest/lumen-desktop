for mode in [light dark] {
    for frame in [off on] {
        ^nu tests/ci/run-native.nu $'surface_matrix_($mode)_($frame)' -- ...[
            (artifact 'surface-matrix-fixture/bin/lumen-surface-matrix-fixture')
            --launcher $shell --sway $basic --theme $mode --native-frame $frame
            --source res/lumen-desktop --output $'artifacts/surfaces-($mode)-($frame)'
        ]
    }
}
^nu tests/ci/run-native.nu native_hot_corners -- ...[
    (artifact 'hot-corners-fixture/bin/lumen-hot-corners-fixture') --sway $basic
    --pointer $pointer --keyboard wtype --lock $lock --output artifacts/hot-corners
]
^nu tests/ci/run-native.nu dock_matrix -- ...[
    (artifact 'dock-matrix-fixture/bin/lumen-dock-matrix-fixture') --sway $basic
    --pointer $pointer --assets ($env.PWD | path join res lumen-desktop shell)
    --output artifacts/dock-matrix
]
^nu tests/ci/run-native.nu window_frames_render -- ...[
    (artifact 'window-frames-fixture/bin/lumen-window-frames-fixture') --core-only
    --launcher $shell --sway $basic --pointer-tool $pointer --output artifacts/native-layouts
]
^nu tests/ci/run-native.nu icon_render_bootstrap -- ...[
    (artifact 'icon-render-fixture/bin/lumen-icon-render-fixture') --bootstrap-check
]
^nu tests/ci/run-native.nu icon_render -- ...[
    (artifact 'icon-render-fixture/bin/lumen-icon-render-fixture') --assets
    ($env.PWD | path join res lumen-desktop shell) --launcher $shell --sway $basic
    --output artifacts/icon-grid
]
^nu tests/ci/run-native.nu mixed_output_scale_native -- ...[
    (artifact 'display-visual-fixtures/bin/lumen-mixed-output-scale-fixture') --launcher $shell
    --sway $basic --pointer-tool $pointer --source res/lumen-desktop --output artifacts/mixed-output-scale-basic
]
^nu tests/ci/run-native.nu mixed_output_scale_native_effects -- ...[
    (artifact 'display-visual-fixtures/bin/lumen-mixed-output-scale-fixture') --launcher $shell
    --sway $effects --pointer-tool $pointer --source res/lumen-desktop --effects
    --output artifacts/mixed-output-scale-effects
]
for variant in [basic effects] {
    let sway = if $variant == 'effects' { $effects } else { $basic }
    let flags = if $variant == 'effects' { ['--effects'] } else { [] }
    ^nu tests/ci/run-native.nu $'preferred_zoom_native_($variant)' -- ...[
        (artifact 'preferred-zoom-fixture/bin/lumen-preferred-zoom-fixture') --source $env.PWD
        --rapid --launcher $shell --sway $sway --pointer-tool $pointer ...$flags
        --output $'artifacts/preferred-zoom-($variant)'
    ]
    for backend in [software opengl] {
        for frame in [on off] {
            ^nu tests/ci/run-native.nu $'content_clipping_($variant)_($backend)_($frame)' -- ...[
                (artifact 'content-clipping-fixture/bin/lumen-content-clipping-fixture')
                --source $env.PWD --launcher $shell --sway $sway --pointer-tool $pointer ...$flags
                --native-frame $frame --content-backend $backend --output
                $'artifacts/content-clipping-($variant)-($backend)-($frame)'
            ]
        }
    }
    for frame in [on off] {
        ^nu tests/ci/run-native.nu $'consumer_fit_($variant)_($frame)' -- ...[
            (artifact 'consumer-fit-fixture/bin/lumen-consumer-fit-fixture') --launcher $shell
            --sway $sway ...$flags --native-frame $frame --output $'artifacts/consumer-fit-($variant)-($frame)'
        ]
    }
}
