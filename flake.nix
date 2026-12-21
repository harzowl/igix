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
            alsa-lib
            cargo-deny
            cargo-llvm-cov
            cargo-machete
            cargo-mutants
            cargo-nextest
            pkg-config
            libx11
            libxcb
            libxcursor
            libxi
            libxinerama
            libxkbcommon
            libxrandr
            libxxf86vm
            mold
            nixfmt
            prettier
            (python3.withPackages (ps: [ ps.mistune ]))
            ruff
            shellcheck
            shfmt
            taplo
            typos
            rust-bin.stable."1.100.1".default
            vulkan-loader
            wayland
          ];
          shellHook = ''
            export LD_LIBRARY_PATH=${
              pkgs.lib.makeLibraryPath [
                pkgs.alsa-lib
                pkgs.libx11
                pkgs.libxcb
                pkgs.libxcursor
                pkgs.libxi
                pkgs.libxinerama
                pkgs.libxkbcommon
                pkgs.libxrandr
                pkgs.libxxf86vm
                pkgs.vulkan-loader
                pkgs.wayland
              ]
            }''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}
            if [ -d /run/opengl-driver/lib ]; then
              export LD_LIBRARY_PATH="/run/opengl-driver/lib''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
            fi
            if [ -d /run/opengl-driver/share/vulkan/icd.d ] \
              && [ -z "''${VK_ADD_DRIVER_FILES:-}" ] \
              && [ -z "''${VK_DRIVER_FILES:-}" ] \
              && [ -z "''${VK_ICD_FILENAMES:-}" ]; then
              export VK_ADD_DRIVER_FILES=/run/opengl-driver/share/vulkan/icd.d
            fi
          '';
        };
      });
    };
}
