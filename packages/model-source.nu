def main [source: path, scripts: path, relative: string] {
    ^cp -r $source $env.out
    let assets = ($env.out | path join $relative)
    ^chmod -R u+w $assets
    ^cp -r $"($scripts)/." $assets
    rm ($assets | path join tsconfig.json) ($assets | path join runtime.d.ts)
    for section in [shell global-menu] {
        for path in (glob ($assets | path join $section '*.ts')) { rm $path }
    }
}
