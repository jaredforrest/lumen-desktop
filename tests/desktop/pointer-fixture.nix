{ pkgs, fixture }:
let
  pins = {
    click-pointer = { rev = "c7145f2e8aae6366e7cd4eba58aa3ae3b213ee49";
        hash = "sha256-RBetmkymIujMl7RdIlygkeJGL3otUxCINwUK4QEstp4="; };
    drag-pointer = { rev = "4f22ba6c34018e3c372736096022f33013749e65";
        hash = "sha256-iix0euzFy+kQnyOt913voYGykxWxBTgHbXD2ZlRyELo="; };
    pointer-driver = { rev = "2ddab3ee8900e4704b4d69ac0709ebe2f1f33308";
        hash = "sha256-BfE0JwvxarKbC9cMo2PqlUHH4MRN0Ll7C4UEMlw1wzM="; };
    projection-pointer-ack = { rev = "5b813cf2f0add349e4952dc0d34e9c66024197a1";
        hash = "sha256-oTUkceKc+/96Pm6N2QUZza3YnHnA46ssz1xo4PFgdgw="; };
  };
  pin = pins.${fixture};
in
pkgs.wlrctl.overrideAttrs (old: {
  src = assert old.version == "0.2.2"; pkgs.fetchzip {
    url = "https://codeload.github.com/jaredforrest/wlrctl/legacy.tar.gz/${pin.rev}";
    extension = "tar.gz";
    inherit (pin) hash;
  };
})
