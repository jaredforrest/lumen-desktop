def main [source: path] {
    cd $source
    $env.OUT_DIR = $env.TMPDIR
    let builder = ($env.OUT_DIR | path join build-page)
    ^rustc --edition=2024 -Dwarnings build.rs -o $builder
    ^$builder
    let html = (open --raw ($env.OUT_DIR | path join index.html))
    let script = ($html | split row '<script nonce="__NONCE__">' | get 1 | split row '</script>' | first)
    $script | ^node --check
    $html | save $env.out
}
