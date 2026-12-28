{ pkgs }:
let
  calendarRuntime = (import ./owned-rust.nix { inherit pkgs; }) {
    pname = "lumen-calendar-runtime";
    version = "0.1.0";
    src = ../res/lumen-desktop/shell/calendar-runtime;
    cargoLock.lockFile = ../res/lumen-desktop/shell/calendar-runtime/Cargo.lock;
    cargoBuildFlags = [ "--features" "eds" ];
    cargoTestFlags = [ "--features" "eds" ];
    nativeBuildInputs = [ pkgs.pkg-config ];
    buildInputs = [ pkgs.evolution-data-server pkgs.gnome-online-accounts pkgs.libical pkgs.glib-networking ];
  };
  setupRuntime = (import ./owned-rust.nix { inherit pkgs; }) {
    pname = "lumen-icloud-setup";
    version = "0.1.0";
    src = ../res/lumen-desktop/icloud-setup;
    cargoLock.lockFile = ../res/lumen-desktop/icloud-setup/Cargo.lock;
  };
in { inherit calendarRuntime setupRuntime; }
