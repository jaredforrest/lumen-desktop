{ pkgs, user, homeDirectory, rofiPackage, assets, nearbySharingProvider, nearbySharingLabel,
  remoteClient, quickshell, shellQuickshell, backgroundRemoval, auth, services, tools, commands, sharing
  }:
import ./shell-launcher.nix {
  inherit pkgs user assets;
  quickshell = shellQuickshell;
  name = "lumen-desktop-shell";
  # Desktop entries launched through Rofi inherit this service's PATH.
  # Entries such as ChatGPT use `env` from coreutils in their Exec command.
  runtimeInputs = import ./session-path.nix {
    inherit pkgs rofiPackage remoteClient quickshell backgroundRemoval auth services tools commands sharing;
  };
  environment = {
    LUMEN_SEARCH_ROOTS = builtins.toJSON (map (name: "${homeDirectory}/${name}") [
            "Desktop" "Documents" "Downloads" "Pictures" "Music" "Videos" "data" ]);
    LUMEN_NEARBY_SHARING_LABEL = nearbySharingLabel;
    LUMEN_NEARBY_SHARING_PROVIDER =
        if nearbySharingProvider == null then "" else "${nearbySharingProvider}/bin/lumen-nearby-provider";
    LUMEN_NOTIFICATION_HELPER = "${tools.notificationRuntime}/bin/lumen-notifications";
    LUMEN_DESKTOP_ASSETS = "${assets}";
    LUMEN_REFERENCE_ICON_CACHE = if builtins.isAttrs assets then assets.referenceIconCache or "[]" else "[]";
    LUMEN_LAUNCH_SCOPES = "1";
    LUMEN_UNIFIED_OWNED_HEADERS = "1";
    U2NET_HOME = "${pkgs.linkFarm "desktop-subject-model" [{ name = "u2netp.onnx"; path = pkgs.fetchurl {
      url = "https://github.com/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx";
      hash = "sha256-MJyEaSWN2nQnk9zg6+qObdOTF0+Jk0cz7MixTHb03dg=";
    }; }]}";
    LUMEN_DICTATION_MODEL = "${pkgs.fetchurl {
      url = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin";
      hash = "sha256-oDd5yG3zMjB19eeWyyzlAp8A7Ihp7uP9+4l6/jbG0AI=";
    }}";
    LUMEN_FILE_SERVICE = "1";
    LUMEN_FILE_JOBS_BIN = "${services.fileJobsRust}/bin/lumen-file-jobs";
    LUMEN_FILES_BIN = "${services.fileSurfacesRust}/bin/lumen-files-rust-wip";
    LUMEN_DISPLAY_SPACES_BIN = "${tools.spacesRust}/bin/lumen-display-spaces";
    LUMEN_NIX_SETTINGS_BIN = "${services.nixSettings}/bin/lumen-nix-settings";
    LUMEN_SEARCH_BIN = "${services.fileSurfacesRust}/bin/lumen-search-rust-wip";
    LUMEN_OWNED_PREVIEW_BIN = "${services.fileSurfacesRust}/bin/lumen-owned-preview-rust-wip";
    LUMEN_FILE_PREVIEW_BIN = "${services.filePreviewRust}/bin/lumen-file-preview";
    LUMEN_FILE_TAGS_BIN = "${services.fileTagsRust}/bin/lumen-file-tags";
    LUMEN_BATCH_RENAME_BIN = "${services.batchRenameRust}/bin/lumen-batch-rename";
    LUMEN_FILE_WATCH_BIN = "${services.fileWatchRust}/bin/lumen-file-watch";
    GLOBAL_MENU_ENABLED = "1";
    LUMEN_CONTEXT_TOOLS = "${services.contextTools}/bin/lumen-context-tools";
    GLOBAL_MENU_BRIDGE = "${services.menuRuntime}/share/global-menu/bridge";
    QT_QPA_PLATFORMTHEME = "gnome";
    # The shell reads GNOME fonts, icons and colours before its first GTK dialog.
    QGNOMEPLATFORM_DEFER_GTK = "1";
    LUMEN_LAUNCH_QT_PLUGIN_PREFIX = builtins.concatStringsSep ":" [
      "${services.shellTheme}/${pkgs.qt6.qtbase.qtPluginPrefix}"
      "${services.qtTheme5}/${pkgs.qt5.qtbase.qtPluginPrefix}"
      "${pkgs.qt6.qtmultimedia}/lib/qt-6/plugins"
      "${pkgs.qt6.qtimageformats}/${pkgs.qt6.qtbase.qtPluginPrefix}"
    ];
    LUMEN_LAUNCH_QML_IMPORT_PREFIX = "${pkgs.qt6.qtmultimedia}/lib/qt-6/qml";
    QT_LINUX_ACCESSIBILITY_ALWAYS_ON = "1";
    QT_QPA_PLATFORM = "wayland";
    QSG_RHI_BACKEND = "opengl";
  };
}
