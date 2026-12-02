{ pkgs }:
let
  shell = "${pkgs.bash}/bin/bash";
  base = pkgs.speechd.override {
    withLibao = false;
    withFlite = false;
    withEspeak = false;
    withPico = false;
  };
  dispatcher = base.overrideAttrs (old: {
    src = pkgs.fetchFromGitHub {
      owner = "jaredforrest";
      repo = "speechd";
      rev = "005bab264c5f1676a87767e732413321ecd1c9fa";
      hash = "sha256-QbP54q4PjzyunbFqPrd8gYsjqg6OIcXdxSwPG9rRq3Q=";
    };
    # This source already includes the Nixpkgs shell backport.
    patches = builtins.filter (patch: (patch.name or "") != "use-binsh.patch") old.patches;
    configureFlags = old.configureFlags ++ [ "--with-generic-shell=${shell}" ];
  });
  proof = pkgs.writeTextDir "share/lumen-fixtures/speech-shell.json" (
    builtins.toJSON {
      inherit shell;
      scope = "Test-only generic module execution shell; quoted payload and pipeline failure semantics unchanged";
    }
  );
in pkgs.symlinkJoin {
  name = "lumen-test-speech-dispatcher";
  paths = [ dispatcher proof ];
}
