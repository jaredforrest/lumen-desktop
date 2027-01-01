{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-widget-catalogue-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./.
      ../fixture-support/shell_assets.rs
      ../fixture-support/two_output.rs
      ../fixture-support/controls/child_group.rs
      ../fixture-support/new_session.rs
      ../fixture-support/logged_process.rs
    ];
  };
  sourceRoot = "source/widget-catalogue-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
