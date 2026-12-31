source native-layout.nu
source native-render.nu
source native-applications.nu

for variant in [basic effects] {
    let sway = if $variant == 'effects' { $effects } else { $basic }
    let flags = if $variant == 'effects' { ['--effects'] } else { [] }
    source native-motion.nu
    source native-typography.nu
}

source native-session.nu
