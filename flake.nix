{
  description = "Omni Utility: 522 offline native Rust tools and GAP v2.2.0 gateway (Infinite Agent Labs)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    graphprotocol = {
      url = "github:vnknowledge2014/GraphProtocol/636c2edaf66c29f8b68d72d4078b665cc98fb9e9";
      flake = false;
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
      graphprotocol,
    }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];

      forAllSystems =
        f:
        nixpkgs.lib.genAttrs systems (
          system:
          let
            pkgs = import nixpkgs {
              inherit system;
              overlays = [ (import rust-overlay) ];
            };
            rustToolchain = pkgs.rust-bin.stable.latest.default;
          in
          f {
            inherit system pkgs rustToolchain;
          }
        );
    in
    {
      packages = forAllSystems (
        { pkgs, rustToolchain, ... }:
        let
          omni-utility = pkgs.callPackage ./nix/package.nix {
            inherit graphprotocol rustToolchain;
          };
        in
        {
          inherit omni-utility;
          default = omni-utility;
        }
      );

      apps = forAllSystems (
        { system, ... }:
        let
          pkg = self.packages.${system}.default;
        in
        {
          default = {
            type = "app";
            program = "${pkg}/bin/omni-utility";
          };
          omni-utility = {
            type = "app";
            program = "${pkg}/bin/omni-utility";
          };
          omni-utility-server = {
            type = "app";
            program = "${pkg}/bin/omni-utility-server";
          };
        }
      );

      devShells = forAllSystems (
        { pkgs, rustToolchain, ... }:
        let
          devRust = rustToolchain.override {
            extensions = [
              "rust-src"
              "clippy"
              "rustfmt"
              "rust-analyzer"
            ];
          };
        in
        {
          default = pkgs.mkShell {
            packages = [
              devRust
              pkgs.pkg-config
              pkgs.cmake
              pkgs.perl
              pkgs.protobuf
              pkgs.python3
              pkgs.jq
            ]
            ++ pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux [
              pkgs.dav1d
            ];

            PROTOC = "${pkgs.protobuf}/bin/protoc";
            PROTOC_INCLUDE = "${pkgs.protobuf}/include";
          };
        }
      );

      overlays.default = final: _prev: {
        omni-utility = self.packages.${final.stdenv.hostPlatform.system}.default;
      };

      nixosModules = {
        omni-utility = import ./nix/module.nix { inherit self; };
        default = self.nixosModules.omni-utility;
      };
    };
}
