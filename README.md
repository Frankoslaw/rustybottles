# rustybottles

`rustybottles` processes game archives and installs the executables it finds into [Bottles](https://usebottles.com/) bottles. It can extract nested archives, identify the main executable, create Bottle shortcuts and optionally add entries to the Bottles library.

## Usage

```text
rustybottles [OPTIONS] <PATH_OR_GLOB>...
```

The input can be a file, several files, or a glob pattern. Shell variables in paths are expanded by the program.

```sh
rustybottles game.zip
rustybottles ~/Downloads/*.zip
rustybottles game1.zip game2.7z
```

Options:

```text
-c, --config <FILE>              Use a configuration file other than rustybottles.toml
-j, --parallel-installs <COUNT>  Maximum concurrent preparations (alias: --jobs)
-h, --help             Print help
-V, --version          Print version
```

## Install a release

The prebuilt **Linux x86-64** executable is statically linked and runs without
Nix, Rust, or a particular glibc version.

Install the latest published release with either command:

```sh
curl -fsSL https://raw.githubusercontent.com/Frankoslaw/rustybottles/main/install.sh | sh
wget -qO- https://raw.githubusercontent.com/Frankoslaw/rustybottles/main/install.sh | sh
```

The installer downloads the binary and SHA-256 checksum, verifies it, checks that
the executable runs, and installs to `~/.local/bin`. Add that directory to `PATH`.
It replaces an existing binary only after those checks succeed. Configuration
files are managed separately; start with `rustybottles.example.toml` below.

To choose a version or install directory:

```sh
curl -fsSL https://raw.githubusercontent.com/Frankoslaw/rustybottles/main/install.sh | \
  RUSTYBOTTLES_VERSION=v0.2.1 INSTALL_DIR="$HOME/bin" sh
```

These URLs become available once this branch is merged into `main` and the first
release is published. Downloading and reviewing `install.sh` before running it is
also supported: `sh install.sh`.

## Shell completions

Generate completions with the CLI and redirect stdout to your shell's directory:

```sh
# Bash
mkdir -p ~/.local/share/bash-completion/completions
rustybottles --generate-completion bash > ~/.local/share/bash-completion/completions/rustybottles

# Fish
mkdir -p ~/.config/fish/completions
rustybottles --generate-completion fish > ~/.config/fish/completions/rustybottles.fish

# Zsh (add ~/.zfunc to fpath before calling compinit)
mkdir -p ~/.zfunc
rustybottles --generate-completion zsh > ~/.zfunc/_rustybottles
```

## Configuration

Start with the included example:

```sh
cp rustybottles.example.toml rustybottles.toml
```

At minimum, review `[app]` and `[bottles]` for your system. The example is configured for Bottles installed as a Flatpak; adjust `bottles.root`, `bottle`, and `install_path` to match your bottle.

The configuration has these sections:

- `[app]` controls the working directory, copy-only staging, cleanup, and deletion of the original after successful installation.
- `[extract]` enables archive extraction. `extract_until` can be `"executable"`, `"noarchives"`, or `"maxdepth"`; `password` is optional.
- `[executable]` controls executable discovery. `search_pattern` defaults to `"*.exe"`; `prefer_longest` and `ignore_common` help select the main executable.
- `[bottles]` selects the Bottles root and bottle, installation directory, shortcut/library creation, force behavior, and RPG Maker compatibility handling.
- `[overrides.<name>]` detects special layouts by marker files and applies per-label bottle settings. The example includes `rpgmaker` and `unity` overrides.

Names used by `shortcut_tmpl` and `library_tmpl` support `{game_name}`, `{exe_name}`, `{folder_name}`, `{date}`, `{folder_hash}`, and `{exe_hash}`.

Run with the default configuration:

```sh
rustybottles path/to/game.zip
```

Or specify another configuration explicitly:

```sh
rustybottles --config ~/config/rustybottles.toml path/to/game.zip
```

Set `RUST_LOG=debug` for more detailed logs. The default log level is `info`.
Worker logs preserve colors when stderr is a terminal. Set `RUST_LOG_STYLE=always`
to keep colors when redirecting output, or `RUST_LOG_STYLE=never` to disable them.
A nonempty `NO_COLOR` also disables colors, including in workers.

## Nix

With Nix enabled, build or run the flake from a checkout:

```sh
nix run . -- --config rustybottles.toml path/to/game.zip
nix develop                 # enter the development shell
nix build                   # build the package
nix profile install .       # install rustybottles into your user profile
```

To use it in a NixOS flake, add this repository as an input and include its package in `environment.systemPackages`:

```nix
environment.systemPackages = [
  rustybottles.packages.${system}.default
];
```

`flake.lock` pins the build inputs; `rust-toolchain.toml` pins a dated Rust
nightly with rustfmt, Clippy, and the musl target. Both development and release
checks use these tools, including on GitHub Actions. The `unrar` crate builds its
vendored C++ sources; a separately installed `unrar` package is unnecessary.

```sh
nix develop --no-update-lock-file --command sh scripts/check.sh
sh scripts/package-release.sh  # nix build .#release; writes binary + checksum to dist/
```

The release derivation builds against musl and checks that the binary has no
dynamic interpreter or shared-library dependencies. Only Cargo files, source,
and tests enter the package source. `just check`, `just build`, and `just install`
provide shortcuts for checks, the Nix package, and the prebuilt release installer.

## Bulk installation

Quote globs to let rustybottles expand them: `rustybottles 'downloads/*.zip'`.
Files matched by multiple arguments are processed once. Each input gets a unique
workspace, so identical archive filenames cannot collide during extraction.

`app.parallel_installs` limits simultaneous preparation processes (default: **4**).
Use `rustybottles -j 2 'downloads/*.zip'` or `--parallel-installs 2` to override
that config value for one run; `--jobs` is also accepted. Use `-j 1` for sequential
preparation. This limits active installs, not total RAM usage; large individual
archives can still need substantial memory. `app.install_timeout_secs` defaults to 180 seconds; both settings must
be positive integers. The budget covers active preparation and registration time;
time waiting for another input or the sequential registration phase is excluded.
Timed-out workers are terminated and reaped, including native archive operations.

After all file operations finish, successful inputs register shortcuts and library
entries sequentially. An input failure does not stop the rest; the final summary
reports successes and failures, and any failure produces a nonzero exit status.
Sources are always copied. Legacy `source_strategy` values are accepted but ignored.
`delete_original = true` deletes an input only after its complete pipeline succeeds.
Without `[bottles]`/`[executable]`, a successful extraction-only pipeline also counts
as success. Failed inputs retain their sources. `cleanup_workdir = false` retains
isolated workspaces and stage logs for inspection. Partial destination files may
remain after failure; use `bottles.force = true` to retry. Two inputs targeting the
same destination in one batch are rejected, even when force is enabled.

## Development and releases

Enter the pinned Nix development environment and enable the hook:

```sh
nix develop --command pre-commit install
```

The hook requires **every commit** to increase the staged `package.version` above
`HEAD` using SemVer precedence. Prerelease versions are supported; changes to build
metadata alone do not count as a bump. It checks the index, so an unstaged bump
cannot accidentally satisfy it. Update `Cargo.toml`, run
`nix develop --command cargo check` to refresh `Cargo.lock`, and stage both. Nix reads the version directly from `Cargo.toml`.
Git hooks are local; each contributor must install them.

After committing the version bump, start a release from a clean checkout:

```sh
./scripts/release.sh v0.2.1
```

The script validates that the tag matches the committed version, runs the shared
Nix checks and static release build, creates an annotated tag, and pushes **only
that tag** to `origin`. It does not merge or push the branch. A failed push leaves the tag available to retry with
`git push origin refs/tags/v0.2.1`.

The release workflow reuses Nix when available (installs it otherwise), runs the
same checks and Nix build as locally, uploads `rustybottles-linux-x86_64` and
`rustybottles-linux-x86_64.sha256`, then creates a **draft** GitHub release with
generated notes. Prerelease tags are marked accordingly. Review the draft and publish it
in GitHub; the installer’s `latest` option uses the latest published stable
release. Rerunning the workflow can replace draft assets, but refuses to modify
a published release. The workflow can also be dispatched manually against a tag.

Offline tests for the installer and SemVer hook:

```sh
python3 -m unittest discover -s tests -p 'test_*.py'
```
