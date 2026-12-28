{ pkgs, runtime, cachedQml }:
pkgs.runCommand "lumen-quickshell-cached-${runtime.version}" {
  nativeBuildInputs = [ pkgs.patchelf pkgs.rustc pkgs.stdenv.cc pkgs.qt6.wrapQtAppsHook ];
  inherit (runtime) buildInputs;
} ''
  cp -a ${runtime} "$out"
  chmod u+w "$out" "$out/bin" "$out/share" "$out/share/lumen-desktop" "$out/bin/.quickshell-wrapped"
  rm "$out/bin/quickshell" "$out/bin/qs"
  mv "$out/bin/.quickshell-wrapped" "$out/bin/quickshell"
  patchelf --print-needed "$out/bin/quickshell" | grep -qx libQt6Qml.so.6
  originalRpath=$(patchelf --print-rpath "$out/bin/quickshell")
  patchelf --set-rpath "${cachedQml}/lib:$originalRpath" "$out/bin/quickshell"
  outputBin=out
  qtOwnPathsHook
  wrapQtApp "$out/bin/quickshell"
  ln -s quickshell "$out/bin/qs"
  rustc --edition=2024 -D warnings ${../tests/desktop/qml-cache.rs} -o cache-check
  export QT_PLUGIN_PATH=${pkgs.qt6.qtbase}/${pkgs.qt6.qtbase.qtPluginPrefix}
  export QML_IMPORT_PATH=${runtime}/lib/qt-6/qml:${pkgs.qt6.qtdeclarative}/lib/qt-6/qml
  ./cache-check "$out/bin/quickshell" "$TMPDIR/cache-fixture" > cache-check.log 2>&1 || { cat cache-check.log; exit 1; }
  mkdir -p "$out/share/lumen-desktop"
  cp cache-check.log "$out/share/lumen-desktop/qml-cache-check.log"
''
