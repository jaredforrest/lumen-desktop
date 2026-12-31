home@{ lib, config, cfg, sessionOwners, pkgs, hotCorners, spaces, wallpaperPreferences, inputPreferences,
  nixSettings, displayLayout, fileOperations, clipboardHistory, notifications, ... }:
(import ./services-workspace.nix home)
  // (import ./services-preferences.nix home)
  // (import ./services-session.nix home)
