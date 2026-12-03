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
    rev = "89da6ea517d0a12959b560a0d7978e9d269f9206";
    hash = "sha256-pyZQ2DJYrqWIB0UPjQyHdr0gtoYG/75iNZBfFenl4os=";
  };
  cargoHash = "sha256-RqOeQpB7m4/9X74YC3gdrwUQfBGctVUIRIkREjzMEoI=";
  cargoPatches = [ ./patches/deckcraft-history-lock.patch ];
  patches = [ ./patches/deckcraft-durable-history.patch ];
  postPatch = ''
    cp ${../res/office/atomic_output.rs} crates/engine/src/lumen_atomic_output.rs
    cp ${../res/office/atomic_output.rs} crates/atomic_output.rs
    cp ${../res/office/deck_history.rs} crates/engine/src/lumen_history.rs
    cp ${../res/office/deck_history_ui.rs} crates/ui-egui/src/history_ui.rs
    cp -r ${../res/office/document-history} crates/lumen-document-history
  '';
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
