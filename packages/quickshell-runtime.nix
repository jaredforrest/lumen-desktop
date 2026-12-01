{ pkgs, cache ? false }:
# Scoped runtime fixes; the system Qt and compiler packages remain unchanged.
let
  waylandRuntime = import ./qtwayland-client-runtime.nix { inherit pkgs; };
  runtime = pkgs.quickshell.overrideAttrs (old: {
  nativeBuildInputs = (old.nativeBuildInputs or [ ]) ++ [ pkgs.patchelf ];
  buildInputs = (old.buildInputs or [ ]) ++ [ pkgs.libsysprof-capture ];
  doCheck = true;
  checkPhase = ''
    runHook preCheck
    identityTestLog="$TMPDIR/lumen-toplevel-identity-test.log"
    ASAN_OPTIONS=detect_leaks=1:halt_on_error=1 UBSAN_OPTIONS=halt_on_error=1 \
      timeout 30s ./src/wayland/toplevel/lumen-toplevel-identity-test -v1 | tee "$identityTestLog"
    runHook postCheck
  '';
  postInstall = (old.postInstall or "") + ''
    patchelf --print-needed "$out/bin/quickshell" | grep -qx libQt6WaylandClient.so.6
    shellRuntimeRpath=$(patchelf --print-rpath "$out/bin/quickshell")
    patchelf --set-rpath "${waylandRuntime}/lib:$shellRuntimeRpath" "$out/bin/quickshell"
    mkdir -p "$out/share/lumen-desktop"
    cp "$identityTestLog" "$out/share/lumen-desktop/toplevel-identity-lifecycle-test.log"
    printf '%s\n' '${waylandRuntime}' > "$out/share/lumen-desktop/qt-wayland-runtime"
  '';
  # These protocol modules are unused; the session talks to its compositor broker.
  cmakeFlags = (old.cmakeFlags or [ ]) ++ [
    "-DHYPRLAND=OFF"
    "-DI3=OFF"
    "-DSCREENCOPY_HYPRLAND_TOPLEVEL=OFF"
    "-DLUMEN_TOPLEVEL_IDENTITY_TESTS=ON"
  ];
  patches = (old.patches or [ ]) ++ [
    ./quickshell-private-profile.patch
    ./quickshell-accessibility-lifecycle.patch
    ./quickshell-compiler-corrections.patch
    ./quickshell-cmake-registry-policy.patch
    ./quickshell-toplevel-identity.patch
  ] ++ pkgs.lib.optional (pkgs.lib.versionOlder old.version "0.3.2")
    ./quickshell-peak-moc-0.3.1.patch;
});
  cachedQml = import ./qtqml-cache-runtime.nix { inherit pkgs; };
in if !cache || pkgs.lib.versions.majorMinor pkgs.qt6.qtdeclarative.version != "6.12" then runtime
else pkgs.runCommand "lumen-quickshell-cached-${runtime.version}" {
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
