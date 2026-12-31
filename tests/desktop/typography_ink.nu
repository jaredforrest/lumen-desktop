# Some fixtures supply RGB channels normalized by Qt. Others use hex strings.
def channels [color] {
    if ($color | describe | str starts-with record) {
        return ([r g b] | each {|key| ($color | get $key) * 255 | math round | into int })
    }
    let rgb = ($color | parse -r '(?<rgb>[0-9a-fA-F]{6})$' | first | get rgb)
    [
        ($rgb | str substring 0..<2 | into int --radix 16)
        ($rgb | str substring 2..<4 | into int --radix 16)
        ($rgb | str substring 4..<6 | into int --radix 16)
    ]
}

def region [bounds] {
    if $bounds == null { return {args: [], area: 0} }
    let x = ($bounds.x | math round | into int)
    let y = ($bounds.y | math round | into int)
    let width = ($bounds.width | math round | into int)
    let height = ($bounds.height | math round | into int)
    if $width <= 0 or $height <= 0 { error make {msg: 'Empty typography text crop'} }
    {args: ['-crop' $'($width)x($height)+($x)+($y)' '+repage'], area: ($width * $height)}
}

export def ink-count [frame: path, bounds, color, tolerance: int, --limit] {
    let crop = (region $bounds)
    let target = (channels $color)
    let histogram = (^magick $frame ...$crop.args -format '%c' histogram:info: | lines)
    mut pixels = 0
    for line in $histogram {
        let parsed = ($line | parse -r '^\s*(?<count>\d+): \((?<r>\d+),(?<g>\d+),(?<b>\d+)')
        if ($parsed | is-empty) { continue }
        let pixel = ($parsed | first)
        let actual = [($pixel.r | into int) ($pixel.g | into int) ($pixel.b | into int)]
        if ($actual | zip $target | all {|pair| (($pair.0 - $pair.1) | math abs) <= $tolerance }) {
            $pixels += ($pixel.count | into int)
        }
    }
    if $pixels < 4 or ($limit and $pixels >= ($crop.area * 0.6)) {
        error make {msg: $'Invalid text ink in ($frame), pixels=($pixels), area=($crop.area)'}
    }
}
