{
  description = "Lumen desktop shell, session services and compositor integration";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/19160084b0cc42000496021458929aa1b5c34f81";
  inputs.compositor-packages.url = "github:NixOS/nixpkgs/e713fda5ec9fad59317d86214b1ee646a11896ea";
  outputs = { self, nixpkgs, compositor-packages }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs { inherit system; config.allowUnfree = true; };
      compositorPkgs = import compositor-packages { inherit system; };
      quickshell = import ./packages/quickshell-runtime.nix { inherit pkgs; };
      settings = import ./packages/settings-adapter.nix { inherit pkgs; };
      session = import ./packages/session.nix { inherit pkgs; settingsPackage = settings; };
      auth = import ./packages/lumen-auth.nix { inherit pkgs; };
      profileBridge = import ./packages/lumen-native-profile.nix { inherit pkgs; nixSettings = settings; };
      office = import ./packages/craft-office.nix { inherit pkgs profileBridge; };
      testBusConfig = pkgs.writeText "lumen-test-session.conf" (builtins.concatStringsSep "" [
        "<busconfig><type>session</type><listen>unix:tmpdir=/tmp</listen>"
        "<auth>EXTERNAL</auth>"
        ''<policy context="default"><allow send_destination="*"/>''
        ''<allow receive_sender="*"/><allow own="*"/></policy>''
        "</busconfig>\n"
      ]);
      privateBus = import ./packages/private-bus.nix { inherit pkgs testBusConfig; };
      browserPipeChild = import ./packages/browser-pipe-child.nix { inherit pkgs; };
      context = {
        inherit pkgs system self nixpkgs compositorPkgs quickshell settings session auth
          profileBridge office testBusConfig privateBus browserPipeChild;
      };
      collect = files: builtins.foldl' (outputs: path:
        let
          additions = import path context;
          duplicates = builtins.attrNames (builtins.intersectAttrs outputs additions);
        in assert pkgs.lib.assertMsg (duplicates == [])
          "Duplicate flake outputs: ${builtins.toString duplicates}";
          outputs // additions
      ) {} files;
    in {
      nixosModules.default = import ./modules/desktop.nix;
      lib = {
        source = self;
        mkSession = import ./packages/session.nix;
        settingsSchema = import ./packages/desktop-settings-schema.nix;
      };
      packages.${system} = collect [
        ./outputs/desktop.nix
        ./outputs/remote-and-vault.nix
        ./outputs/desktop-fixtures.nix
        ./outputs/workflow-fixtures.nix
        ./outputs/test-environments.nix
      ];
      checks.${system} = collect [
        ./outputs/native-checks.nix
        ./outputs/launcher-checks.nix
        ./outputs/greeter-checks.nix
        ./outputs/lock-checks.nix
        ./outputs/project-checks.nix ./outputs/unattended.nix
        ./outputs/settings-and-recovery.nix
      ];
      devShells.${system}.default = import ./packages/development-shell.nix {
        inherit pkgs quickshell privateBus browserPipeChild settings;
      };
    };
}
