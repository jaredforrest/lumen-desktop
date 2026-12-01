{ pkgs }:
let qt = pkgs.qt6.qtdeclarative;
in assert pkgs.lib.versions.majorMinor qt.version == "6.12";
qt.overrideAttrs (old: {
  pname = "lumen-qt-qml-cache-runtime";
  patches = (old.patches or []) ++ [
    ./qtqml-quickshell-disk-cache-6.12.patch
    ./qtqml-quickshell-source-url-6.12.patch
    ./qtqml-quickshell-implicit-import-6.12.patch
  ];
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
