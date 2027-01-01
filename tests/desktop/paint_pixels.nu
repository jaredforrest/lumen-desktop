def luminance [color] {
    let channels = ([r g b] | each {|key|
        let value = ($color | get $key)
        if $value <= 0.04045 { $value / 12.92 } else { (($value + 0.055) / 1.055) ** 2.4 }
    })
    ($channels.0 * 0.2126 + $channels.1 * 0.7152 + $channels.2 * 0.0722)
}
export def contrast-ratio [a b] {
    let one = (luminance $a)
    let two = (luminance $b)
    (([$one $two] | math max) + 0.05) / (([$one $two] | math min) + 0.05)
}

export def rgb [pixel] {
    {r: (($pixel.r | into int) / 255), g: (($pixel.g | into int) / 255), b: (($pixel.b | into int) / 255)}
}

export def distance [actual color] {
    [r g b] | each {|key| (((($actual | get $key) - ($color | get $key)) * 255) | math abs)} | math max
}
export def count-color [capture geometry target] {
    let histogram = (^magick $capture -crop $geometry +repage -format '%c' histogram:info: | lines)
    mut count = 0
    for line in $histogram {
        let parsed = ($line | parse -r '^\s*(?<count>\d+): \((?<r>\d+),(?<g>\d+),(?<b>\d+)')
        if ($parsed | is-empty) { continue }
        let pixel = ($parsed | first)
        let actual = [($pixel.r | into int) ($pixel.g | into int) ($pixel.b | into int)]
        if ((($actual.0 - $target.0) | math abs) <= 4 and
            (($actual.1 - $target.1) | math abs) <= 4 and
            (($actual.2 - $target.2) | math abs) <= 4) {
            $count += ($pixel.count | into int)
        }
    }
    $count
}

export def check-frame [locale row] {
    let dimensions = (^magick identify -format '%w %h' $row.capture | str trim | split row ' ')
    if ($dimensions.0 | into int) <= 380 or ($dimensions.1 | into int) != 128 {
        error make {msg: $'Calendar frame dimensions wrong: ($locale) ($row.iso)'}
    }
    let background = (if $row.mode == light { [245 245 247] } else { [69 69 75] })
    let ink = (if $row.mode == light { [23 23 23] } else { [245 245 247] })
    let red = (if $row.mode == light { [185 57 49] } else { [241 109 104] })
    for offset in [0 148] {
        let full = (count-color $row.capture $'128x128+($offset)+0' $background)
        let day = (count-color $row.capture $'108x79+($offset + 10)+37' $ink)
        let weekday = (count-color $row.capture $'118x30+($offset + 5)+14' $red)
        if $full <= 1000 or $day <= 30 or $weekday <= 8 {
            let counts = $'background=($full) day=($day) weekday=($weekday)'
            error make {msg: $'Calendar ink missing: ($locale) ($row.iso) ($row.mode) offset=($offset) ($counts)'}
        }
    }
}
