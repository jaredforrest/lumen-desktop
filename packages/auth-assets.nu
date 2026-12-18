def main [source: path, wallpaper: path] {
    mkdir $env.out
    for file in (glob $"($source)/*.qml") {
        ^cp $file $env.out
    }
    ^ln -s $wallpaper ($env.out | path join wallpaper.png)
}
