{ nixpkgs, system, driver, shell, disabledShell, fallback }:
let
  unit = original: counter: {
    unitConfig = builtins.removeAttrs original.Unit [ "Description" "After" "Wants" "Requires" ];
    serviceConfig = original.Service // {
        ExecStart = "${driver}/bin/lumen-recovery-policy crash /home/fixture/${counter}"; };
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
          Environment = [
            "RECOVERY_TERMINAL=/home/fixture/fallback-terminal"
            "RECOVERY_SHELL_RECEIPT=/home/fixture/fallback-shell"
            "RECOVERY_SHELL_HOLD=1"
          ];
        };
      };
      systemd.user.services.recovery-client = {
        unitConfig.PartOf = [ "graphical-session.target" ];
        serviceConfig.ExecStart = "${driver}/bin/lumen-recovery-policy client";
      };
      systemd.services.recovery-policy-acceptance = {
        wantedBy = [ "multi-user.target" ]; after = [ "user@1000.service" ]; wants = [ "user@1000.service" ];
        serviceConfig = { Type = "oneshot"; ExecStart = "${driver}/bin/lumen-recovery-policy driver";
            StandardOutput = "tty"; StandardError = "tty"; TTYPath = "/dev/ttyS0"; };
      };
      systemd.services."serial-getty@ttyS0".enable = false;
    }) ];
  };
in vm
