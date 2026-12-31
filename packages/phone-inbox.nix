{ pkgs }:
(import ./owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-phone-inbox";
  version = "0.1.0";
  passthru.nativeReviewProtocol = 1;
  nativeBuildInputs = [ pkgs.pkg-config pkgs.cmake pkgs.typescript ];
  buildInputs = [ pkgs.openssl pkgs.aws-lc ];
  dontUseCmakeConfigure = true;
  src = ../res/lumen-desktop/phone-inbox;
  cargoLock.lockFile = ../res/lumen-desktop/phone-inbox/Cargo.lock;
}
