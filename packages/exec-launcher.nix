{ pkgs }:
{ name, command, runtimeInputs ? [ ] }:
pkgs.runCommand name {
  nativeBuildInputs = [ pkgs.makeBinaryWrapper ];
  meta.mainProgram = name;
} ''
  mkdir -p "$out/bin"
  makeBinaryWrapper ${pkgs.lib.escapeShellArg command} "$out/bin/${name}" \
    ${pkgs.lib.optionalString (runtimeInputs != [ ])
      "--prefix PATH : ${pkgs.lib.escapeShellArg (pkgs.lib.makeBinPath runtimeInputs)}"}
''
