{ pkgs }:
let
  qt = pkgs.qt6.qtbase;
  pluginStart = "^qt_internal_add_plugin(QWaylandIntegrationPlugin$";
  protocolStart = "^qt6_generate_wayland_protocol_client_sources";
  components = "BuildInternals Core CorePrivate Gui GuiPrivate Network DBus OpenGL";
in assert qt.version == "6.12.0";
pkgs.stdenv.mkDerivation ({
  dontWrapQtApps = true;
  pname = "lumen-qt-wayland-client-runtime";
  inherit (qt) version;
  src = pkgs.fetchFromGitHub {
    owner = "jaredforrest";
    repo = "qtbase";
    rev = "549dae3d9264025071d87aac9730b5a1ea3f1468";
    hash = "sha256-gwDaruhg4fxb1koXbQ+PHtub6TDfZyL5hRhTJ3Zbul0=";
  };
  patches = qt.patches or [ ];
  nativeBuildInputs = (qt.nativeBuildInputs or [ ]) ++ [ pkgs.cmake pkgs.ninja pkgs.pkg-config pkgs.wayland-scanner pkgs
          .patchelf pkgs.binutils qt ];
  buildInputs = (qt.buildInputs or [ ]) ++ (qt.propagatedBuildInputs or [ ]) ++ [
      qt pkgs.wayland pkgs.wayland-protocols pkgs.libxkbcommon ];
  NIX_CFLAGS_COMPILE = qt.NIX_CFLAGS_COMPILE or "";
  postPatch = ''
    waylandCmake=src/plugins/platforms/wayland/CMakeLists.txt
    test "$(grep -c '${pluginStart}' "$waylandCmake")" -eq 1
    test "$(grep -c '${protocolStart}' "$waylandCmake")" -ge 1
    test "$(grep -c '^    add_subdirectory(plugins)$' "$waylandCmake")" -eq 1
    sed -i '/${pluginStart}/,/${protocolStart}/{ /${protocolStart}/!d; }' "$waylandCmake"
    sed -i '/^    add_subdirectory(plugins)$/d' "$waylandCmake"
    cat > CMakeLists.txt <<'EOF'
cmake_minimum_required(VERSION 3.22)
include(.cmake.conf)
project(QtWaylandClientRuntime VERSION ${qt.version} LANGUAGES C CXX)
# Qt otherwise selects the deprecated OLD linker-deduplication policy.
set(QT_FORCE_CMP0156_TO_VALUE NEW)
find_package(Qt6 ${qt.version} EXACT CONFIG REQUIRED COMPONENTS ${components})
find_package(Wayland REQUIRED COMPONENTS Client Cursor)
find_package(WaylandScanner REQUIRED)
find_package(Qt6WaylandScannerTools ${qt.version} EXACT CONFIG REQUIRED)
qt_internal_project_setup()
qt_build_repo_begin()
add_subdirectory(src/plugins/platforms/wayland)
qt_build_repo_post_process()
qt_build_repo_end()
EOF
  '';
  meta.license = qt.meta.license;
} // import ./qtwayland-client-phases.nix { inherit qt; })
