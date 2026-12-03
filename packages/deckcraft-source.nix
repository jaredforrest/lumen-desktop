{ pkgs }:
let
  fonts = pkgs.fetchFromGitHub {
    owner = "storytold";
    repo = "craft-fonts";
    rev = "43913056ce82a3fdad0ef69f6b88d1dc922a8104";
    hash = "sha256-u1fC5spekizPXnrK6uiKEZSr2SJOaBF4ffLDbKkywEY=";
  };
in pkgs.rustPlatform.buildRustPackage {
  pname = "deckcraft-native";
  version = "0.5.0";
  src = pkgs.fetchFromGitHub {
    owner = "jaredforrest";
    repo = "deckcraft";
    rev = "0f3b8036dac7660ff3d516d25358ac1d15526a71";
    hash = "sha256-FqtfmGyOexV0SGKfLrqmk+/FL1a9jCjraLCkN6j3Hzg=";
  };
  cargoHash = "sha256-RqOeQpB7m4/9X74YC3gdrwUQfBGctVUIRIkREjzMEoI=";
  nativeBuildInputs = [ pkgs.pkg-config ];
  buildInputs = [ pkgs.wayland pkgs.libxkbcommon pkgs.libGL pkgs.alsa-lib ];
  cargoBuildFlags = [ "--package" "deckcraft" "--package" "deckcraft-cli" ];
  cargoTestFlags = [ "--package" "deckcraft-ui-egui" "--lib" "pdf_output" ];
  postCheck = ''
    cargo test --offline --profile release --target ${pkgs.stdenv.hostPlatform.rust.rustcTarget} --package deckcraft-engine --lib persistent_history -j "$NIX_BUILD_CORES"
    cargo test --offline --profile release --target ${pkgs.stdenv.hostPlatform.rust.rustcTarget} --package deckcraft-ui-egui --lib persistent_history -j "$NIX_BUILD_CORES"
    cargo test --offline --profile release --target ${pkgs.stdenv.hostPlatform.rust.rustcTarget} --package deckcraft-engine --lib lumen_atomic_output -j "$NIX_BUILD_CORES"
    cargo test --offline --profile release --target ${pkgs.stdenv.hostPlatform.rust.rustcTarget} --package deckcraft-engine --lib output_formats -j "$NIX_BUILD_CORES"
  '';
  CRAFT_FONTS_DIR = fonts;
  CRAFT_FONTS_REQUIRED = "1";
  RUSTFLAGS = "-D warnings";
  strictDeps = true;
  meta = {
    description = "Pinned presentation provider with captured PDF output";
    license = with pkgs.lib.licenses; [ mit asl20 ];
    platforms = [ "x86_64-linux" ];
  };
}
