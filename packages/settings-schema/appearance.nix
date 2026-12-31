{ lib }:
let inherit (lib) mkOption types;
in {
  appearance = mkOption {
    type = types.submodule {
      options = {
        mode = mkOption { type = types.enum [ "auto" "light" "dark" "black" ]; default = "auto"; };
        accent = mkOption { type = types.enum [ "blue" "purple" "pink" "red" "orange" "yellow" "green" "graphite" ];
            default = "blue"; };
        iconAppearance = mkOption { type = types.enum [ "default" "auto" "dark" ]; default = "auto"; };
        switchToAppSpace = mkOption { type = types.bool; default = true; };
        dockPosition = mkOption { type = types.enum [ "bottom" "left" "right" ]; default = "bottom"; };
        dockMinimizeDestination = mkOption { type = types.enum [ "application" "windows" ]; default = "application"; };
        dockAutoHide = mkOption { type = types.bool; default = false; };
        dockSize = mkOption { type = types.ints.between 32 72; default = 48; };
        dockFiles = mkOption {
            type = types.addCheck (types.listOf (types.addCheck (types.strMatching "/[^[:cntrl:]]*") (path:
                    lib.stringLength path <= 4096))) (paths: lib.length paths == lib.length (lib.unique paths));
            default = []; };
        dockFolders = mkOption {
          type = types.addCheck (types.listOf (types.submodule { options = {
            path = mkOption { type = types.addCheck (types.strMatching "/[^[:cntrl:]]*") (path:
                        lib.stringLength path <= 4096); };
            sort = mkOption { type = types.enum [ "name" "modified" "size" "type" ]; default = "modified"; };
            descending = mkOption { type = types.bool; default = true; };
            presentation = mkOption { type = types.enum [ "list" "grid" "auto" ]; default = "auto"; };
          }; })) (folders: lib.length folders == lib.length (lib.unique (map (folder: folder.path) folders)));
          default = [];
        };
        dockPins = mkOption {
          type = types.nullOr (types.addCheck (types.listOf (types.strMatching "[-_.A-Za-z0-9]+")) (pins:
                      lib.length pins == lib.length (lib.unique pins) &&
                      lib.all (pin: lib.stringLength pin <= 256) pins));
          default = null;
        };
        dockRecentApps = mkOption { type = types.bool; default = true; };
        dockIndicators = mkOption { type = types.bool; default = true; };
        dockMagnification = mkOption { type = types.bool; default = true; };
        scrollbars = mkOption { type = types.enum [ "auto" "when_scrolling" "always" ]; default = "auto"; };
        reduceTransparency = mkOption { type = types.bool; default = false; };
        increaseContrast = mkOption { type = types.bool; default = false; };
        textScale = mkOption { type = types.enum [ 1 1.15 1.3 1.5 ]; default = 1; };
        sidebarIconSize = mkOption { type = types.enum [ "small" "medium" "large" ]; default = "medium"; };
        reduceMotion = mkOption { type = types.bool; default = false; };
      };
    };
    default = {};
  };
}
