{ pkgs, system, self, quickshell, settings, session, privateBus, browserPipeChild, ... }:
{
  group-presentation-schema = let
    evaluate = values: import ../packages/desktop-settings-schema.nix { inherit (pkgs) lib; inherit values; };
    rejects = value: !(builtins.tryEval (builtins.deepSeq (evaluate { windows.groupWindowMode = value; }) true))
        .success;
  in assert (evaluate { }).windows.groupWindowMode == "all_together";
     assert (evaluate { windows.groupWindowMode = "one_at_a_time"; }).windows.groupWindowMode == "one_at_a_time";
     assert rejects true && rejects 1 && rejects null && rejects "one" && rejects "ONE_AT_A_TIME";
     pkgs.writeText "lumen-group-presentation-schema" "passed";
  placement-schema = let
    evaluate = values: import ../packages/desktop-settings-schema.nix { inherit (pkgs) lib; inherit values; };
    defaults = evaluate { };
    enabled = evaluate { windows.rememberOwnedGeometry = true; };
    edited = evaluate { windows = { rememberOwnedGeometry = true; tileGap = 12; }; };
    rejects = value: !(builtins.tryEval (builtins.deepSeq (evaluate { windows.rememberOwnedGeometry = value; }) true))
        .success;
  in assert defaults.windows.rememberOwnedGeometry == false;
     assert enabled.windows.rememberOwnedGeometry == true && enabled.windows.tileGap == 8;
     assert edited.windows.rememberOwnedGeometry == true && edited.windows.tileGap == 12;
     assert rejects 1 && rejects "true" && rejects null;
     pkgs.writeText "lumen-placement-schema" "passed";
  session-recovery-fallback = let
    fixture = import ../tests/desktop/session-recovery-rust { inherit pkgs; };
    recovery = import ../packages/session-recovery.nix {
      inherit pkgs;
      systemctl = "${fixture}/bin/systemctl";
      terminal = "${fixture}/bin/foot";
      shell = "${fixture}/bin/recovery-shell";
    };
  in pkgs.runCommand "lumen-session-recovery-fallback" { } ''
    ${fixture}/bin/lumen-session-recovery-fixture --command ${recovery}/bin/lumen-session-recovery
    touch $out
  '';
  transport-frame-fixture = import ../tests/desktop/transport-frame-rust { inherit pkgs; };
  backend-units = let
    inputs = import ./backend-inputs.nix {
      inherit pkgs privateBus browserPipeChild quickshell settings session;
    };
  in builtins.derivation {
    name = "lumen-backend-units";
    inherit system;
    builder = "${pkgs.nushell}/bin/nu";
    args = [
      "${../tests/project/backend_units.nu}"
      "${import ../packages/model-source.nix { inherit pkgs; root = self; }}"
    ];
    PATH = pkgs.lib.makeBinPath ([ pkgs.nushell ] ++ inputs);
    LUMEN_SHELL_IPC_BIN = "${pkgs.callPackage ../packages/shell-ipc.nix { }}/bin/lumen-shell-ipc";
  };
}
