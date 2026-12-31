{ lib, cfg, hostSwayPackage, readerCommand, spaces, audioKey, mediaKey, menuCommand, desktopAction,
  ... }:
{
  readerBindings = lib.optionalAttrs cfg.integrations.readerCommands.enable (lib.mapAttrs (_: command:
    "exec ${readerCommand}/bin/lumen-reader-command ${command}") cfg.shortcuts.readerBindings);
  baseDesktopKeybindings = {
    "Mod4+Tab" = "exec ${desktopAction}/bin/lumen-desktop-action app-switcher";
    "Mod4+Shift+Tab" = "exec ${desktopAction}/bin/lumen-desktop-action app-switcher-reverse";
    "--release Super_L" = "exec ${desktopAction}/bin/lumen-desktop-action app-switcher-commit";
    "--release Super_R" = "exec ${desktopAction}/bin/lumen-desktop-action app-switcher-commit";
    "Control+Left" = "exec ${spaces}/bin/lumen-spaces switch previous";
    "Control+Right" = "exec ${spaces}/bin/lumen-spaces switch next";
    "Mod4+Control+g" = "exec ${desktopAction}/bin/lumen-desktop-action window-groups";
    "Control+Up" = "exec ${desktopAction}/bin/lumen-desktop-action overview";
    "Control+Down" = "exec ${desktopAction}/bin/lumen-desktop-action app-windows";
    "Mod4+Control+Shift+d" = "exec ${desktopAction}/bin/lumen-desktop-action dock";
    "Mod4+Control+Shift+n" = "exec ${desktopAction}/bin/lumen-desktop-action notifications-toggle";
    "Mod4+Control+Shift+c" = "exec ${desktopAction}/bin/lumen-desktop-action controls";
    "Mod4+Control+Shift+f" = "exec ${hostSwayPackage}/bin/swaymsg lumen_window fill";
    "Mod4+Control+d" = "exec ${desktopAction}/bin/lumen-desktop-action show-desktop";
    "Mod4+Control+l" = "exec ${desktopAction}/bin/lumen-desktop-action window-layout";
    "Mod4+Control+f" = "exec ${hostSwayPackage}/bin/swaymsg fullscreen toggle";
    "Mod4+grave" = "exec ${desktopAction}/bin/lumen-desktop-action window-next";
    "Mod4+Shift+grave" = "exec ${desktopAction}/bin/lumen-desktop-action window-previous";
    "Mod4+Mod1+t" = "exec ${desktopAction}/bin/lumen-desktop-action text-tools";
    "Mod4+n" = "exec ${desktopAction}/bin/lumen-desktop-action notifications-toggle";
    "Control+F3" = "exec ${desktopAction}/bin/lumen-desktop-action dock";
    "XF86AudioRaiseVolume" = "exec ${audioKey}/bin/lumen-audio-key up";
    "XF86AudioLowerVolume" = "exec ${audioKey}/bin/lumen-audio-key down";
    "XF86AudioMute" = "exec ${audioKey}/bin/lumen-audio-key mute";
    "XF86AudioPlay" = "exec ${mediaKey}/bin/lumen-media-key play-pause";
    "XF86AudioNext" = "exec ${mediaKey}/bin/lumen-media-key next";
    "XF86AudioPrev" = "exec ${mediaKey}/bin/lumen-media-key previous";
  } // builtins.listToAttrs (map (n: { name = "Mod4+Mod1+F${toString n}";
          value = "exec ${menuCommand}/bin/lumen-menu-command slot ${toString n}"; }) (lib.range 1 12));
}
