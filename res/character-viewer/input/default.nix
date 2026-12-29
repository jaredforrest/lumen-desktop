{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-character-input";
  version = "0.1.0";
  src = ./.;
  cargoLock.lockFile = ./Cargo.lock;
  nativeBuildInputs = [ pkgs.pkg-config ];
  buildInputs = [ pkgs.gtk3 pkgs.libxkbcommon pkgs.wayland ];
  env.LUMEN_INPUT_PROTOCOL = import ../protocols;
  outputs = [ "out" "tests" ];
  postInstall = ''
    mkdir -p "$tests/bin"
    mv "$out/bin/lumen-test-input-method" "$tests/bin/"
  '';
}
