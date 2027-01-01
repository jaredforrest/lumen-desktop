{ pkgs, system, self, ... }:
{
  unattended-update = let
    checks = self.checks.${system};
  in pkgs.linkFarm "lumen-unattended-update" (map (name: { inherit name; path = checks.${name}; }) [
    "app-policy" "source-contracts" "offscreen-qml" "compiled-shell-cache" "shell-launcher"
  ]);
}
