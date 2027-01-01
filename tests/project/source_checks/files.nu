def language-errors [path: path, relative: string] {
    mut errors = []
    if ($path | str ends-with '.py') {
        $errors = ($errors | append $'First-party Python source restored: ($relative)')
    }
    if (['.sh' '.bash' '.fish' '.ps1' '.lua' '.rb' '.pl'] | any {|suffix| $path | str ends-with $suffix }) {
        $errors = ($errors | append $'Unapproved script source restored: ($relative)')
    }
    if ($path =~ '(?i)\.[cm]?jsx?$') {
        $errors = ($errors | append $'Use TypeScript for QML models and the Electron adapter: ($relative)')
    }
    if (['.cpp' '.cc' '.cxx' '.hpp' '.hh' '.hxx'] | any {|suffix| $path | str ends-with $suffix }) {
        $errors = ($errors | append $'First-party C++ source restored: ($relative)')
    }
    $errors
}

def compiler-errors [path: path, relative: string, content: string] {
    mut errors = []
    if (['.nu' '.nix'] | any {|suffix| $path | str ends-with $suffix }) {
        for hit in ($content | parse -r '(?m)^\s*\^?rustc\s+(?<arguments>[^\r\n]+)') {
            if $hit.arguments !~ '-D(?:warnings|\s+warnings)(?:\s|$)' {
                $errors = ($errors | append $'Standalone Rust compiler lacks warning denial: ($relative)')
            }
        }
    }
    if ($path | str ends-with '.rs') {
        for hit in ($content | parse -r '(?s)Command::new\("rustc"\)\s*\.args\(\[(?<arguments>[^\]]*)\]') {
            if $hit.arguments !~ '"-Dwarnings"|"-D"\s*,\s*"warnings"' {
                $errors = ($errors | append $'Nested Rust compiler lacks warning denial: ($relative)')
            }
        }
    }
    $errors
}

def nix-errors [path: path, relative: string, content: string] {
    mut errors = []
    let upstream_rust_builders = [
        packages/wordcraft-source.nix packages/gridcraft-source.nix packages/deckcraft-source.nix
    ]
    let owned = $relative != 'packages/owned-rust.nix' and $relative not-in $upstream_rust_builders
    if $owned and ($content | str contains 'pkgs.rustPlatform.buildRustPackage') {
        $errors = ($errors | append $'Owned Rust package bypasses the shared warning policy: ($relative)')
    }
    for hit in ($content | parse -r '(?:import|callPackage)\s+(?<target>\.{1,2}/[\w./-]+)') {
        let imported = (($path | path dirname) | path join $hit.target)
        if not ($imported | path exists) {
            $errors = ($errors | append $'Missing Nix import: ($relative) -> ($hit.target)')
        }
    }
    $errors
}
