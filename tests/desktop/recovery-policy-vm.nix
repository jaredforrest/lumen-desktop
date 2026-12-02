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
  disabled = (consumer.extendModules { modules = [ {services.lumen-desktop.integrations.shellRecovery.enableFallback = false;} ]; }).config;
  disabledHome = disabled.home-manager.users.fixture homeArgs;
  disabledShell = disabledHome.systemd.user.services.lumen-desktop-shell;
  driver = pkgs.runCommand "lumen-recovery-policy-driver" {
    nativeBuildInputs = [ pkgs.rustc pkgs.stdenv.cc ];
    VM_RUNUSER = "${pkgs.util-linux}/bin/runuser";
    VM_ENV = "${pkgs.coreutils}/bin/env";
    VM_SYSTEMCTL = "${pkgs.systemd}/bin/systemctl";
    VM_JOURNALCTL = "${pkgs.systemd}/bin/journalctl";
  } ''
    mkdir -p "$out/bin"
    rustc --edition=2024 -D warnings ${./recovery-policy-vm.rs} -o "$out/bin/lumen-recovery-policy"
  '';
  unit = original: counter: {
    unitConfig = builtins.removeAttrs original.Unit [ "Description" "After" "Wants" "Requires" ];
    serviceConfig = original.Service // { ExecStart = "${driver}/bin/lumen-recovery-policy crash /home/fixture/${counter}"; };
  };
  vm = nixpkgs.lib.nixosSystem {
    inherit system;
    modules = [ (nixpkgs + "/nixos/modules/virtualisation/qemu-vm.nix") ({ lib, ... }: {
      system.stateVersion = "26.05";
      nix.enable = false;
      environment.etc."lumen-recovery-policy-fixture".text = "disposable-recovery-policy\n";
      networking.hostName = "recovery-policy";
      networking.useDHCP = false;
      users.users.fixture = { isNormalUser = true; uid = 1000; linger = true; hashedPassword = "!"; };
      virtualisation = {
        graphics = false; memorySize = 1024; cores = 2; diskSize = 1024;
        useNixStoreImage = true; mountHostNixStore = false; writableStore = false;
        sharedDirectories = lib.mkForce {};
        qemu.forceAccel = false;
        qemu.options = [ "-machine accel=tcg" "-device isa-debug-exit,iobase=0xf4,iosize=0x4" ];
        qemu.networkingOptions = lib.mkForce [ "-nic none" ];
      };
      systemd.user.targets.recovery-test-session = {
        description = "Disposable graphical session owner";
        requires = [ "graphical-session.target" ];
        after = [ "graphical-session.target" ];
        unitConfig.PartOf = [ "graphical-session.target" ];
      };
      systemd.user.services.lumen-desktop-shell = unit shell "attempts";
      systemd.user.services.recovery-disabled = unit disabledShell "disabled-attempts";
      systemd.user.services.lumen-desktop-recovery = {
        unitConfig = builtins.removeAttrs fallback.Unit [ "Description" ];
        serviceConfig = fallback.Service // {
          Environment = [ "RECOVERY_TERMINAL=/home/fixture/fallback-terminal" "RECOVERY_SHELL_RECEIPT=/home/fixture/fallback-shell" "RECOVERY_SHELL_HOLD=1" ];
        };
      };
      systemd.user.services.recovery-client = {
        unitConfig.PartOf = [ "graphical-session.target" ];
        serviceConfig.ExecStart = "${driver}/bin/lumen-recovery-policy client";
      };
      systemd.services.recovery-policy-acceptance = {
        wantedBy = [ "multi-user.target" ]; after = [ "user@1000.service" ]; wants = [ "user@1000.service" ];
        serviceConfig = { Type = "oneshot"; ExecStart = "${driver}/bin/lumen-recovery-policy driver"; StandardOutput = "tty"; StandardError = "tty"; TTYPath = "/dev/ttyS0"; };
      };
      systemd.services."serial-getty@ttyS0".enable = false;
    }) ];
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
