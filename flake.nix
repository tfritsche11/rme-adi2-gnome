{
  description = "RME ADI-2 DAC FS control for GNOME: D-Bus service + GNOME Shell extension";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.05";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in {
      packages = forAllSystems (pkgs: rec {
        adi2-dbus-service = pkgs.callPackage ./nix/adi2-dbus-service.nix { };
        gnome-extension = pkgs.callPackage ./nix/gnome-extension.nix { };
        default = adi2-dbus-service;
      });
    };
}
