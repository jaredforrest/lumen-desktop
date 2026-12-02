{ pkgs }:
# New-device verification is under review in https://github.com/doy/rbw/pull/319.
pkgs.rbw.overrideAttrs (old: {
  src = assert old.version == "1.15.0"; pkgs.fetchFromGitHub {
    owner = "hans00";
    repo = "rbw";
    rev = "2485ba6a3860f8e13ca56cf83a9f002e7342331e";
    hash = "sha256-fhTRsmVfNwY3eUVOJOBvkWxFj6BplzI0hraLbq9ZMf8=";
  };
})
