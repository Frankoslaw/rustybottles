{
  description = "rustybottles, a utility for managing Bottles installations";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay.url = "github:oxalica/rust-overlay";
    rust-overlay.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs = { nixpkgs, rust-overlay, ... }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs {
        inherit system;
        overlays = [ (import rust-overlay) ];
      };
      rust = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
      source = pkgs.lib.fileset.toSource {
        root = ./.;
        fileset = pkgs.lib.fileset.unions [
          ./Cargo.toml ./Cargo.lock ./src
          (pkgs.lib.fileset.fileFilter (file: file.hasExt "rs") ./tests)
        ];
      };
      build = packageSet: (packageSet.makeRustPlatform {
        cargo = rust;
        rustc = rust;
      }).buildRustPackage {
        pname = "rustybottles";
        version = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).package.version;
        src = source;
        cargoLock.lockFile = ./Cargo.lock;
        # Use Cargo.lock's vendored native libraries, as the dev shell does.
        dontCargoUseSystemLibs = true;
        meta = {
          description = "A utility for managing Bottles installations";
          mainProgram = "rustybottles";
          platforms = [ system ];
        };
      };
      release = (build pkgs.pkgsCross.musl64).overrideAttrs (old: {
        # Keep host build scripts dynamic; only the shipped musl target is static.
        CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS = "-C target-feature=+crt-static";
        nativeBuildInputs = old.nativeBuildInputs ++ [ pkgs.binutils ];
        postInstall = ''
          if readelf -l "$out/bin/rustybottles" | grep -q INTERP ||
             readelf -d "$out/bin/rustybottles" | grep -q NEEDED; then
            echo "Release executable must be fully static" >&2
            exit 1
          fi
        '';
      });
    in {
      packages.${system} = {
        default = build pkgs;
        inherit release;
      };
      devShells.${system}.default = pkgs.mkShell {
        packages = [
          rust
          pkgs.python3
          pkgs.git
          pkgs.just
          pkgs.pre-commit
          pkgs.shellcheck
        ];
      };
    };
}
