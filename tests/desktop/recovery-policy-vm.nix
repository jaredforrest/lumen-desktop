{ nixpkgs, system }:
let
  pkgs = import nixpkgs { inherit system; };
  fixture = import ./session-recovery-rust { inherit pkgs; };
  recovery = import ../../packages/session-recovery.nix {
    inherit pkgs;
    terminal = "${fixture}/bin/foot";
    shell = "${fixture}/bin/recovery-shell";
  };
  consumer = nixpkgs.lib.nixosSystem {
    inherit system;
    modules = [ ../../modules/desktop.nix ({ lib, ... }: {
      options.home-manager.users = lib.mkOption { type = lib.types.attrsOf lib.types.raw; default = {}; };
      config = {
        system.stateVersion = "26.05";
        services.lumen-desktop = { enable = true; user = "fixture"; settingsPackage = pkgs.hello;
          integrations.shellRecovery.fallbackPackage = recovery; };
      };
    }) ];
  };
  homeArgs = {
    config = {
      home = { username = "fixture"; homeDirectory = "/home/fixture"; };
      programs.rofi.package = pkgs.rofi;
    };
    lib = nixpkgs.lib;
  };
  home = consumer.config.home-manager.users.fixture homeArgs;
  shell = home.systemd.user.services.lumen-desktop-shell;
  fallback = (nixpkgs.lib.evalModules { modules = [ ({ lib, ... }: {
    options.value = lib.mkOption { type = lib.types.attrs; };
    config.value = home.systemd.user.services.lumen-desktop-recovery;
  }) ]; }).config.value;
  disabled = (consumer.extendModules {
          modules = [ {services.lumen-desktop.integrations.shellRecovery.enableFallback = false;} ]; }).config;
  disabledHome = disabled.home-manager.users.fixture homeArgs;
  disabledShell = disabledHome.systemd.user.services.lumen-desktop-shell;
  driver = import ./recovery-policy-driver.nix { inherit pkgs; };
  vm = import ./recovery-policy-machine.nix {
    inherit nixpkgs system driver shell disabledShell fallback;
  };
in pkgs.runCommand "lumen-recovery-policy-vm" { nativeBuildInputs = [ pkgs.coreutils ]; } ''
  mkdir -p "$out"
  export NIX_DISK_IMAGE="$TMPDIR/recovery-policy.qcow2"
  set -o pipefail
  set +e
  # Software-emulated boot on hosted CPUs has a separate budget from the
  # unchanged thirty-second assertions inside the guest controller.
  timeout 600 ${vm.config.system.build.vm}/bin/run-recovery-policy-vm 2>&1 | tee "$out/serial.log"
  result=''${PIPESTATUS[0]}
  set -e
  test "$result" -eq 1
  grep -q LUMEN_RECOVERY_POLICY_PASS "$out/serial.log"
  if grep -q LUMEN_RECOVERY_POLICY_FAIL "$out/serial.log"; then exit 1; fi
''
