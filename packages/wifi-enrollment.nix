{ pkgs, quickshell ? pkgs.quickshell }:
pkgs.writeTextFile {
  name = "lumen-wifi-enrollment";
  destination = "/bin/lumen-wifi-enrollment";
  executable = true;
  text = ''
    #!${pkgs.nushell}/bin/nu
    $env.QT_QPA_PLATFORM = "wayland"
    $env.QT_QUICK_BACKEND = "software"
    exec ${quickshell}/bin/quickshell --path ${../res/lumen-desktop/wifi-enrollment}
  '';
}
