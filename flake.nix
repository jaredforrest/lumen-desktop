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
      testBusConfig = pkgs.writeText "lumen-test-session.conf" ''
        <busconfig><type>session</type><listen>unix:tmpdir=/tmp</listen><auth>EXTERNAL</auth><policy context="default"><allow send_destination="*"/><allow receive_sender="*"/><allow own="*"/></policy></busconfig>
      '';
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
        ./outputs/project-checks.nix
        ./outputs/settings-and-recovery.nix
      ];
      devShells.${system}.default = pkgs.mkShell {
        shellHook = "${pkgs.nushell}/bin/nu ${./packages/develop-models.nu} ${import ./packages/model-scripts.nix { inherit pkgs; }}";
        buildInputs = [ (pkgs.callPackage ./packages/artifact-staging.nix { }) ];
        packages = [ pkgs.nodejs pkgs.nushell pkgs.bubblewrap (import ./tests/desktop/portal-permission-provider-rust { inherit pkgs; }) (import ./tests/desktop/portal-pane-rust { inherit pkgs; }) (pkgs.callPackage ./tests/desktop/provider-isolation { inherit pkgs; }) (import ./tests/desktop/capture-observation-shim { inherit pkgs; }) (import ./tests/desktop/application-isolation { inherit pkgs; }) (pkgs.callPackage ./packages/ci-native-namespace-policy.nix { }) (pkgs.callPackage ./packages/office-capability-records.nix { }) privateBus browserPipeChild settings (pkgs.callPackage ./packages/file-preview.nix { }) (pkgs.callPackage ./packages/shell-ipc.nix { }) (pkgs.callPackage ./packages/power-status.nix { }) (pkgs.callPackage ./packages/portal-permissions.nix { }) pkgs.nix pkgs.git pkgs.dbus quickshell pkgs.sway pkgs.grim pkgs.wtype pkgs.foot pkgs.imagemagick pkgs.gitleaks pkgs.util-linux ];
        __EGL_VENDOR_LIBRARY_FILENAMES = "${pkgs.mesa}/share/glvnd/egl_vendor.d/50_mesa.json";
        QML_IMPORT_PATH = "${pkgs.qt6.qtmultimedia}/lib/qt-6/qml";
        QT_PLUGIN_PATH = "${pkgs.qt6.qtmultimedia}/lib/qt-6/plugins";
        LUMEN_TEST_SETTINGS_COMMAND = "${settings}/bin/lumen-nix-settings";
      };
    };
}
