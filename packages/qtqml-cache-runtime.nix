{ pkgs }:
let qt = pkgs.qt6.qtdeclarative;
in assert qt.version == "6.12.0";
qt.overrideAttrs (old: {
  pname = "lumen-qt-qml-cache-runtime";
  src = pkgs.fetchFromGitHub {
    owner = "jaredforrest";
    repo = "qtdeclarative";
    rev = "b571a62825d6b64412616a017fc016913b9c358e";
    hash = "sha256-NrB7Tprg8eoJM5yWt1YGU36iWuHMY4sKSrqMv93NMyY=";
  };
  nativeBuildInputs = (old.nativeBuildInputs or []) ++ [ pkgs.patchelf pkgs.binutils ];
  doCheck = false;
  buildPhase = ''
    runHook preBuild
    cmake --build . --parallel "$NIX_BUILD_CORES" --target Qml
    runHook postBuild
  '';
  installPhase = ''
    runHook preInstall
    mkdir -p "$out/lib" "$dev" "$debug"
    cp -a lib/libQt6Qml.so* "$out/lib/"
    patchelf --set-rpath "$(patchelf --print-rpath ${qt}/lib/libQt6Qml.so)" "$out/lib/libQt6Qml.so"
    test "$(patchelf --print-soname "$out/lib/libQt6Qml.so")" = "$(patchelf --print-soname ${qt}/lib/libQt6Qml.so)"
    nm -D --defined-only ${qt}/lib/libQt6Qml.so | awk '{print $3}' | sort > pinned-symbols
    nm -D --defined-only "$out/lib/libQt6Qml.so" | awk '{print $3}' | sort > rebuilt-symbols
    cmp pinned-symbols rebuilt-symbols
    runHook postInstall
  '';
  postInstall = "";
  postFixup = "";
})
