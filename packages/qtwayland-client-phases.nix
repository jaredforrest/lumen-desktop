{ qt }:
let
  options = "-DCMAKE_BUILD_TYPE=Release -DCMAKE_CXX_FLAGS=-Werror";
  pinnedClient = "${qt}/lib/libQt6WaylandClient.so";
in
{
  configurePhase = ''
    runHook preConfigure
    set -o pipefail
    cmake -S . -B build -G Ninja -DCMAKE_INSTALL_PREFIX="$out" ${options} 2>&1 | tee configure.log
    if grep -E 'CMake Warning|[Ww]arning:' configure.log; then
      echo "Qt Wayland client configuration emitted a warning" >&2
      exit 1
    fi
    runHook postConfigure
  '';
  buildPhase = ''
    runHook preBuild
    set -o pipefail
    cmake --build build --parallel "$NIX_BUILD_CORES" --target WaylandClient 2>&1 | tee build.log
    if grep -E 'CMake Warning|[Ww]arning:' build.log; then
      echo "Qt Wayland client build emitted a warning" >&2
      exit 1
    fi
    runHook postBuild
  '';
  installPhase = ''
    runHook preInstall
    mkdir -p "$out/lib"
    cp -a build/lib/libQt6WaylandClient.so* "$out/lib/"
    test "$(patchelf --print-soname "$out/lib/libQt6WaylandClient.so")" = "$(patchelf --print-soname ${pinnedClient})"
    nm -D --defined-only ${qt}/lib/libQt6WaylandClient.so | awk '{print $3}' | sort > pinned-symbols
    nm -D --defined-only "$out/lib/libQt6WaylandClient.so" | awk '{print $3}' | sort > rebuilt-symbols
    cmp pinned-symbols rebuilt-symbols
    mkdir -p "$out/share/lumen-desktop/abi"
    for configHeader in qtwaylandclient-config.h qtwaylandclient-config_p.h; do
      builtHeader=$(find build/src/plugins/platforms/wayland -type f -name "$configHeader")
      pinnedHeader=$(find ${qt}/include/QtWaylandClient -type f -name "$configHeader")
      test -n "$builtHeader" && test -n "$pinnedHeader"
      cmp "$builtHeader" "$pinnedHeader"
      cp "$builtHeader" "$out/share/lumen-desktop/abi/$configHeader"
    done
    runHook postInstall
  '';
}
