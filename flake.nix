{
  description = "Nix flake for XylarBlox";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs =
    {
      self,
      nixpkgs,
      flake-utils,
    }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        pkgs = nixpkgs.legacyPackages.${system};
        cargoToml = fromTOML (builtins.readFile ./Cargo.toml);
      in
      {
        packages.xylarblox = pkgs.rustPlatform.buildRustPackage {
          pname = "xylarblox";
          version = cargoToml.package.version;
          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;

          nativeBuildInputs = with pkgs; [
            pkg-config
            wrapGAppsHook4
            lld
            clang
          ];
          buildInputs = with pkgs; [
            gtk4
            gtk4-layer-shell
            libadwaita
          ];

          postInstall = ''
            install -Dm644 data/org.xylarblox.XylarBlox.desktop \
              "$out/share/applications/org.xylarblox.XylarBlox.desktop"
            install -Dm644 data/org.xylarblox.XylarBlox.xml \
              "$out/share/mime/packages/org.xylarblox.XylarBlox.xml"
            mkdir -p "$out/share/icons"
            cp -r data/icons/hicolor "$out/share/icons/"
          '';
        };
        packages.default = self.packages.${system}.xylarblox;
      }
    );
}
