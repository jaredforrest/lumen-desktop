{ pkgs }:
pkgs.rustPlatform.buildRustPackage {
  pname = "gridcraft-native";
  version = "0.5.0";
  src = pkgs.fetchFromGitHub {
    owner = "jaredforrest";
    repo = "gridcraft";
    rev = "4d772064243871332a828916bd74e4853f77da91";
    hash = "sha256-bnmayXp2ZJm/+NbH8SeT+F6+J/MBmQGDrJ5dU3dL9TA=";
  };
  cargoHash = "sha256-UxRu5rY+cH/uxbT+c7j2r+t4jbV7V6rd/ZgVGML87Yc=";
  nativeBuildInputs = [ pkgs.pkg-config ];
  buildInputs = [ pkgs.wayland pkgs.libxkbcommon pkgs.libGL pkgs.alsa-lib ];
  cargoBuildFlags = [ "--package" "gridcraft" "--package" "gridcraft-cli" ];
  cargoTestFlags = [ "--package" "gridcraft-ui-egui" "--lib" "native_close" ];
  postCheck = ''
    cargo test --offline --profile release --target ${pkgs.stdenv.hostPlatform.rust.rustcTarget} --package gridcraft-engine --lib persistent_history -j "$NIX_BUILD_CORES"
    cargo test --offline --profile release --target ${pkgs.stdenv.hostPlatform.rust.rustcTarget} --package gridcraft-ui-egui --lib persistent_history -j "$NIX_BUILD_CORES"
    cargo test --offline --profile release --target ${pkgs.stdenv.hostPlatform.rust.rustcTarget} --package gridcraft-engine --lib lumen_atomic_output -j "$NIX_BUILD_CORES"
    cargo test --offline --profile release --target ${pkgs.stdenv.hostPlatform.rust.rustcTarget} --package gridcraft-ui-egui --lib pdf_output -j "$NIX_BUILD_CORES"
  '';
  RUSTFLAGS = "-D warnings";
  strictDeps = true;
  meta = {
    description = "Pinned spreadsheet provider with protected native close requests";
    homepage = "https://github.com/storytold/gridcraft";
    license = with pkgs.lib.licenses; [ mit asl20 ];
    platforms = [ "x86_64-linux" ];
  };
}
