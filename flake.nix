{
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  outputs = {nixpkgs, ...}: let
    system = "x86_64-linux";
    pkgs = nixpkgs.legacyPackages.${system};
    libs = with pkgs; [fontconfig libxkbcommon wayland libGL libx11 libxcursor libxi libxrandr libxcb];
    runtime = pkgs.lib.makeLibraryPath libs;
  in {
    devShells.${system}.default = pkgs.mkShell {
      packages = with pkgs; [cargo rustc pkg-config clippy rustfmt zenity] ++ libs;
      LD_LIBRARY_PATH = runtime;
    };
    packages.${system}.default = pkgs.rustPlatform.buildRustPackage {
      pname = "kiln";
      version = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).package.version;
      src = pkgs.lib.fileset.toSource {
        root = ./.;
        fileset = pkgs.lib.fileset.unions [./Cargo.toml ./Cargo.lock ./build.rs ./src ./ui ./kiln.desktop ./LICENSE];
      };
      cargoLock.lockFile = ./Cargo.lock;
      nativeBuildInputs = [pkgs.pkg-config pkgs.makeWrapper];
      buildInputs = libs;
      postInstall = ''
        wrapProgram $out/bin/kiln --prefix LD_LIBRARY_PATH : ${runtime} --prefix PATH : ${pkgs.lib.makeBinPath [pkgs.zenity pkgs.xdg-utils]}
        install -Dm644 kiln.desktop $out/share/applications/kiln.desktop
        install -Dm644 ui/kiln.svg $out/share/icons/hicolor/scalable/apps/kiln.svg
      '';
    };
  };
}
