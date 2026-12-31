{ pkgs, ... }:
{
  test-remote-client = import ../packages/remote-client.nix { inherit pkgs; };
  test-remote-client-fixture = import ../tests/desktop/remote-client-rust { inherit pkgs; };
  test-remote-clipboard-server = pkgs.xrdp.overrideAttrs (old: {
    postPatch = (old.postPatch or "") + ''
      substituteInPlace sesman/chansrv/chansrv.c --replace-fail \
        'config_path = XRDP_CFG_PATH "/sesman.ini";' \
        'config_path = "/run/fixture/xrdp/sesman.ini";'
      substituteInPlace xrdp/xrdp_wm.c --replace-fail \
        'tconfig_load_gfx(XRDP_CFG_PATH "/gfx.toml",' \
        'tconfig_load_gfx("/run/fixture/xrdp/gfx.toml",'
    '';
  });
  test-remote-x11vnc = pkgs.symlinkJoin {
    name = "lumen-private-x11vnc";
    paths = [ (pkgs.x11vnc.overrideAttrs (_: {
      src = pkgs.fetchFromGitHub {
        owner = "jaredforrest";
        repo = "x11vnc";
        rev = "6d7c005469996e9030dbe39282bda283e729f47b";
        hash = "sha256-XABDrhaUx6b9d6dyD+8gubD+xZLF8kZzTrvzkXsQsQQ=";
      };
    })) ];
    nativeBuildInputs = [ pkgs.makeWrapper ];
    postBuild = ''
      wrapProgram $out/bin/x11vnc --unset WAYLAND_DISPLAY --set XDG_SESSION_TYPE x11
    '';
  };
  test-remote-adapter = pkgs.callPackage ../packages/remote-desktop.nix { };
  test-remote-vnc-server = pkgs.wayvnc;
  test-remote-rdp-server = pkgs.freerdp;
  test-remote-ssh-server = pkgs.openssh;
  test-remote-tls-tools = pkgs.openssl;
  test-remote-secret-service = pkgs.gnome-keyring;
  test-remote-icons = pkgs.adwaita-icon-theme;
  test-remote-xserver = pkgs.xorg-server;
  test-vault-server = pkgs.vaultwarden;
  test-vault-web = pkgs.vaultwarden.webvault;
  test-vault-cli = pkgs.bitwarden-cli;
  test-vault-browser = pkgs.brave;
  test-vault-tools = pkgs.symlinkJoin { name = "disposable-vault-tools";
      paths = [ pkgs.openssl.bin pkgs.nss.tools pkgs.dbus ]; };
}
