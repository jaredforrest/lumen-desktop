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
      owner = "brailcom";
      repo = "speechd";
      rev = "c289e42b8cea16f531079644f117093c2e1f3e0e";
      hash = "sha256-dCnY9YGvtWmhhcUzOeJSGkdiijeaVvw2hAbfTZZGkVE=";
    };
    # Upstream includes the shell backport and changed the service patch context.
    patches = builtins.filter (patch: !(builtins.elem (patch.name or "") [ "use-binsh.patch" "fix-paths.patch" ])) old.patches;
    postPatch = (old.postPatch or "") + ''
      substituteInPlace speech-dispatcher.service.in speech-dispatcherd.service.in \
        --replace-fail /bin/kill ${pkgs.lib.getBin pkgs.util-linux}/bin/kill
    '';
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
