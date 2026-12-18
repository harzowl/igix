{
  description = "Rust development shell";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    inputs@{ nixpkgs, ... }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];

      forAllSystems =
        function:
        nixpkgs.lib.genAttrs systems (
          system:
          let
            pkgs = import nixpkgs {
              inherit system;
              overlays = [ (import inputs.rust-overlay) ];
            };
          in
          function pkgs
        );
    in
    {
      devShells = forAllSystems (pkgs: {
        default = pkgs.mkShell {
          packages = with pkgs; [
            cargo-deny
            libx11
            libxcb
            libxcursor
            libxi
            libxinerama
            libxkbcommon
            libxrandr
            libxxf86vm
            nixfmt
            prettier
            python3
            ruff
            shfmt
            taplo
            rust-bin.stable."1.100.1".default
            wayland
          ];
          shellHook = ''
            export LD_LIBRARY_PATH=${
              pkgs.lib.makeLibraryPath [
                pkgs.libx11
                pkgs.libxcb
                pkgs.libxcursor
                pkgs.libxi
                pkgs.libxinerama
                pkgs.libxkbcommon
                pkgs.libxrandr
                pkgs.libxxf86vm
                pkgs.wayland
              ]
            }''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}
          '';
        };
      });
    };
}
