{ pkgs }:
let
  fonts = pkgs.fetchFromGitHub {
    owner = "storytold";
    repo = "craft-fonts";
    rev = "8dcdacd5153e64560d109541a47d806f26f048c0";
    hash = "sha256-4E9OrthE5z39xFXpvpwn4Fn6RH3wX2sF56rZZejZT+I=";
  };
in pkgs.rustPlatform.buildRustPackage {
  pname = "wordcraft-native";
  version = "0.5.0";
  src = pkgs.fetchFromGitHub {
    owner = "jaredforrest";
    repo = "wordcraft";
    rev = "0b696bdc7a19e1fa48c8ba4bbf8737cdbdf1c20d";
    hash = "sha256-jYJ0aRbphIMhVLmY+TxlRsRc/lqtuR05+dK4EJlEROU=";
  };
  cargoHash = "sha256-OljEFWaPOT3nmWU/xVTcbn3ePAdEYkhG6/U4ysVG9Kc=";
  nativeBuildInputs = [ pkgs.pkg-config ];
  buildInputs = [ pkgs.wayland pkgs.libxkbcommon pkgs.libGL pkgs.alsa-lib ];
  cargoBuildFlags = [ "--package" "wordcraft" "--package" "wordcraft-cli" ];
  cargoTestFlags = [ "--package" "wordcraft-ui-egui" "--lib" "print" ];
  postCheck = (import ./craft-post-check.nix { inherit pkgs; }) [
    { package = "wordcraft-ui-egui"; test = "file_dialogs"; }
    { package = "wordcraft-engine"; test = "lumen_atomic_output"; }
    { package = "wordcraft-engine"; test = "document_versions_ownership"; }
    { package = "wordcraft-engine"; test = "copy_confirmation"; }
    { package = "wordcraft-engine"; test = "persistent_history"; }
    { package = "wordcraft-ui-egui"; test = "persistent_history"; }
  ];
  CRAFT_FONTS_DIR = fonts;
  CRAFT_FONTS_REQUIRED = "1";
  RUSTFLAGS = "-D warnings";
  strictDeps = true;
  meta = {
    description = "Pinned document provider with visible print handoff failure";
    license = with pkgs.lib.licenses; [ mit asl20 ];
    platforms = [ "x86_64-linux" ];
  };
}
