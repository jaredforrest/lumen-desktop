# Cache misses are nonfatal. The shell can always compile the models itself.
def main [core: path, source: path] {
    let cache = $env.QML_DISK_CACHE_PATH
    let marker = ($cache | path join .precompiled)
    if ($marker | path exists) { return }
    try {
        ^($core | path join mkdir) -p -m700 $cache
        ^($core | path join install) -m600 ...(glob ($source | path join '*')) $cache
        ^($core | path join touch) $marker
    } catch {
        print --stderr 'Compiled cache unavailable. Using normal QML compilation.'
    }
}
