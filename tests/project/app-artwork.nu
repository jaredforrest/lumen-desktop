def main [...icons: path] {
    mut hashes = []
    for icon in $icons {
        let hash = (open --raw $icon | hash sha256)
        if $hash in $hashes { error make {msg: $"Duplicate artwork ($icon)"} }
        $hashes = ($hashes | append $hash)
        for size in [32 96] {
            ^rsvg-convert -w $size -h $size -o sample.png $icon
            let coverage = (^magick sample.png -alpha extract -format '%[fx:mean]' info: | into float)
            if $coverage < 0.12 or $coverage > 0.995 {
                error make {msg: $"Invalid dock coverage for ($icon) at ($size)px"}
            }
        }
    }
    $hashes | to json | save $env.out
}
