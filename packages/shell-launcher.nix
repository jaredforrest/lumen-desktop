{ pkgs, name, runtimeInputs, environment, user, quickshell, assets }:
let
  runtime = (import ./owned-rust.nix { inherit pkgs; }) {
    pname = "lumen-shell-launcher";
    version = "0.1.0";
    src = ../res/lumen-desktop/shell-launcher;
    cargoLock.lockFile = ../res/lumen-desktop/shell-launcher/Cargo.lock;
    env = {
      LUMEN_SHELL_SWAYMSG = "${pkgs.sway}/bin/swaymsg";
      LUMEN_SHELL_QUICKSHELL = "${quickshell}/bin/quickshell";
      LUMEN_SHELL_ASSETS = "${assets}/shell";
    };
  };
in pkgs.runCommand name {
  nativeBuildInputs = [ pkgs.makeBinaryWrapper ];
  meta.mainProgram = name;
} ''
  mkdir -p "$out/bin"
  makeBinaryWrapper ${runtime}/bin/lumen-shell-launcher "$out/bin/${name}" \
    --prefix PATH : ${pkgs.lib.escapeShellArg (pkgs.lib.makeBinPath runtimeInputs)} \
    --suffix PATH : ${
      pkgs.lib.escapeShellArg "/etc/profiles/per-user/${user}/bin:/run/current-system/sw/bin:/run/wrappers/bin"
    } \
    ${
      pkgs.lib.concatStringsSep " \\\n    " (
        pkgs.lib.mapAttrsToList (
          key: value: "--set ${pkgs.lib.escapeShellArg key} ${pkgs.lib.escapeShellArg value}"
        ) environment
      )
    }
''
