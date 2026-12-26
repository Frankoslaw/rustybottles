# rustybottles

`rustybottles` extracts Windows game archives and installs their contents into a directory or a [Bottles](https://usebottles.com/) bottle. It supports nested archives, executable selection, engine-based bottle overrides, and optional Bottles shortcut and library entries.

## Installation

You need Rust and Cargo, [just](https://just.systems/), and the archive utilities used by the default command backend:

| Format | Local utility |
| --- | --- |
| `.tar.gz` / `.tgz` | `tar` with gzip support |
| `.rar` | `unrar` |
| `.zip`, `.7z` | `7z` |

Install the utilities needed for the archives you use and make them available on `PATH`. Bottles library icons extracted from executables additionally use `wrestool` and `icotool` from `icoutils`. If either tool is missing, registration continues with a warning.

From a checkout, build and install into `~/.local/bin`:

```sh
just install
```

Set `INSTALL_DIR` to change the destination, for example `INSTALL_DIR="$HOME/bin" just install`. Add that directory to your `PATH` if necessary. `just install` asks before replacing an existing executable. Other recipes include `just build`, `just clean`, and `just uninstall`.

Install shell completions with `just install-completions`. It detects your shell, or you can set `COMPLETION_SHELL` to `bash`, `fish`, or `zsh`. For zsh, add the completion directory (by default `~/.zfunc`) to `fpath`. Completions can also be generated directly:

```sh
rustybottles --generate-completion bash
```

### Built-in unpacking

The default build calls the local utilities above. To compile optional Rust unpackers instead, install with Cargo:

```sh
cargo install --path . --features builtin-unpacking
```

A build with this feature defaults to the built-in backend; pass `--backend command` to use local utilities. Without the feature, `command` is the only backend. Executable icon extraction still uses `icoutils`.

## Quick start

Install into a new directory under an existing parent directory:

```sh
mkdir -p ~/Games
rustybottles install game.zip --install-path ~/Games --no-bottles
```

An archive named `game.zip` is installed under `~/Games/game`. Inputs can also be directories or individual files. Recognized nested archives are extracted recursively by default.

To inspect and select executables:

```sh
rustybottles install game.zip --list-executables
rustybottles install game.zip --install-path ~/Games --no-bottles --exe 'Game/Game.exe'
rustybottles install game.zip --install-path ~/Games --no-bottles --deep-copy
```

By default, the installer asks which executables to install when several are found. Select with Space and confirm with Enter. Repeat `--exe` to select specific paths, relative to the extracted source root. Each selected executable gets a separate installation. The default shallow install copies the folder containing that executable; `--deep-copy` copies the full extracted tree. For multiple selections, destination folders use executable names, adding numeric suffixes for duplicates.

For several sources, use separate arguments or quote a pattern for rustybottles to expand:

```sh
rustybottles install game1.zip game2.7z --install-path ~/Games --no-bottles
rustybottles install '~/Downloads/*.rar' --install-path ~/Games --no-bottles
```

Numbered files such as `game.part1.rar`, `game.part2.rar`, and `game.part3.rar` are grouped as one source; pass any part or a matching glob. True multi-volume RAR archives are extracted from part 1. The destination name omits `.partN`. Numbered ZIP and 7-Zip archives are also grouped and extracted in order.

Each source is processed separately. If one fails, its error is shown and the remaining sources continue; the command exits unsuccessfully if any source fails. Earlier successful installations remain in place. Source cleanup is disabled by default; when enabled, it runs only after every selected installation from that source succeeds. For numbered archives, this applies to all parts. If an installation fails, partial output may remain at the destination.

Temporary extraction normally uses a temporary directory beside the source, which is removed afterward. If that location is unavailable, the system temporary directory is used. Set `TMPDIR` to choose a temporary location explicitly. Large nested archives need space for both the intermediate archives and their extracted contents.

## Bottles

Copy the example configuration and adapt its paths and bottle names:

```sh
cp rustybottles.example.toml rustybottles.toml
```

The example's `[bottles]` paths are examples for a Flatpak installation, not universal defaults. Set `root`, `bottle`, and `install_path` for your setup. With Bottles configured, run:

```sh
rustybottles install game.zip
```

For each selected executable, rustybottles detects configured engine markers and applies matching overrides. By default, when several bottles exist, it shows the executable and its neighboring files and directories, waits for Space or Enter, and asks you to choose one bottle. Use `--no-bottle-preview` to skip the preview, `--bottle NAME` to choose explicitly, or `--bottle-auto` to use the configured bottle after engine overrides. These choices are independent of executable selection.

Without a Bottles configuration, `--bottles-root`, `--bottle`, and `--bottles-install-path` can supply the destination. An explicit `--install-path` takes precedence over the bottle's configured installation directory. `--no-bottles` disables a configured integration for an ordinary directory install.

Close Bottles while installing. Each metadata file is replaced atomically, but updates to multiple Bottles files are not a single transaction.

## Configuration

A configuration file is optional for directory installs. Pass `--config FILE` explicitly or let rustybottles search, in order:

1. `./rustybottles.toml`
2. `./.rustybottles.toml`
3. `$HOME/rustybottles.toml`
4. `$HOME/.rustybottles.toml`

An explicit file takes precedence. Unknown fields are rejected. The bundled [`rustybottles.example.toml`](rustybottles.example.toml) shows every section and example engine overrides.

### `[app]`

| Field | Default | Description |
| --- | --- | --- |
| `cleanup_source` | `false` | Delete the source file, numbered parts, or source directory after successful installation. |

### `[extract]`

| Field | Default | Description |
| --- | --- | --- |
| `force` | `false` | Replace an existing installation when allowed. |
| `password` | unset | Password passed to archive extractors. |
| `extract_recursive` | `true` | Search for and extract nested archives. |
| `extract_until` | `"noarchives"` | `"executable"` stops a branch when a matching executable is found; `"noarchives"` continues until no nested archives remain; `"maxdepth"` traverses up to `max_depth`. |
| `max_depth` | `32` | Maximum number of nested archive levels, also applied to the other termination modes. |
| `extract_all_branches` | `true` | Process all branches; `false` stops after the first completed branch. |

### `[meta]`

| Field | Default | Description |
| --- | --- | --- |
| `executable_pattern` | `"*.exe"` | Filename glob used to find executables. |
| `name_template` | `"{game_name}"` | Template used for Bottles shortcut and library names. |
| `prefer_longest` | `false` | In `--auto` mode, prefer the longest executable filename. |
| `ignore_common` | `false` | In `--auto` mode, filter common helper and crash-handler names when other candidates exist. |

Templates support `{game_name}`, `{exe_name}`, `{folder_name}`, `{game_folder_name}`, `{date}`, `{folder_hash}`, and `{exe_hash}` when the relevant metadata is available. The date uses `DD.MM.YYYY`; hashes are SHA-256. Unknown or unavailable placeholders remain in the rendered name.

### `[bottles]`

This section is optional. When present, `root` and `bottle` are required; `install_path` is needed for a bottle destination unless `--install-path` supplies an explicit parent. `root` supports `~` and environment-variable expansion.

| Field | Default | Description |
| --- | --- | --- |
| `root` | required | Directory containing the bottle directories. |
| `bottle` | required | Default bottle directory name; used by `--bottle-auto`. |
| `install_path` | unset | Game installation parent relative to the selected bottle. |
| `shortcut_entry` | `true` | Add an executable shortcut to the bottle. |
| `library_entry` | `false` | Add a Bottles library entry. |
| `force` | `false` | Replace existing bottle installations or matching entries when allowed. |
| `rpgmaker_quirks` | `false` | Use compatible RPG Maker package metadata for the game name and icon. |

### `[overrides.<name>]`

Each named rule has a required `search_files` array of marker names or filename globs and an optional `search_recursive` boolean, defaulting to `false`. A rule matches when any marker is found relative to the selected executable's folder. Rules can include an `[overrides.<name>.bottles]` table that overrides any of `root`, `bottle`, `install_path`, `shortcut_entry`, `library_entry`, `force`, and `rpgmaker_quirks`. When several rules match, they are applied in sorted name order. Explicit CLI bottle settings take precedence.

### Migrating from the previous main branch

The rewrite uses a new configuration schema. Move `[executable]` to `[meta]`, rename `search_pattern` to `executable_pattern`, and replace the old `shortcut_tmpl` and `library_tmpl` with the single `meta.name_template`. Rename `create_shortcut` and `create_library` to `shortcut_entry` and `library_entry`, and `delete_original` to `cleanup_source`. The old `workdir`, `cleanup_workdir`, and `source_strategy` fields are no longer supported. Review the example configuration before using an old file.

## CLI reference

```text
rustybottles [--generate-completion SHELL]
rustybottles install [OPTIONS] <ARCHIVES>...
```

`-h` / `--help` shows help and `-V` / `--version` shows the version. Run `rustybottles install --help` for the installed build's exact options.

| Install option | Meaning |
| --- | --- |
| `-c`, `--config FILE` | Load a specific configuration file. |
| `--install-path DIR` | Existing parent for the new game folder; takes precedence over a bottle destination. |
| `--backend command\|builtin` | Select extraction backend; `builtin` requires the build feature. |
| `--password PASSWORD` | Password for encrypted archives. Command-line passwords may be visible to local processes. |
| `--recursive` / `--no-recursive` | Enable or disable nested extraction. |
| `--extract-until executable\|no-archives\|max-depth` | Set the branch termination mode. |
| `--max-depth N` | Set the maximum nested archive depth. |
| `--first-branch` / `--all-branches` | Stop at the first completed branch or process all branches. |
| `--executable-pattern GLOB` | Override the executable filename pattern. |
| `--list-executables` | List relative executable paths without installing. |
| `--exe PATH` | Select an executable path; repeat for several. Conflicts with `--list-executables`, `--deep-copy`, and `--auto`. |
| `--deep-copy` | Install the full extracted tree instead of a selected executable's folder. |
| `--auto` | Select an executable automatically; ambiguous selections fail. |
| `--prefer-longest` / `--ignore-common` | Enable automatic selection heuristics; each requires `--auto`. |
| `--name-template TEMPLATE` | Override the shared shortcut and library name template. |
| `--cleanup-source` / `--keep-source` | Delete sources after success, or keep them even if cleanup is configured. |
| `--force` / `--no-force` | Allow replacement, or refuse it even if configured. |
| `--no-bottles` | Disable configured Bottles integration. |
| `--bottle NAME` / `--bottle-auto` | Choose a bottle explicitly, or use the configured and overridden bottle automatically. |
| `--no-bottle-preview` | Skip the file preview before interactive bottle selection. |
| `--bottles-root DIR` | Override the directory containing bottles. |
| `--bottles-install-path PATH` | Override the installation parent relative to the selected bottle. |
| `--shortcut-entry` / `--no-shortcut-entry` | Enable or disable shortcut registration. |
| `--library-entry` / `--no-library-entry` | Enable or disable library registration. |
| `--rpgmaker-quirks` / `--no-rpgmaker-quirks` | Enable or disable RPG Maker metadata handling. |

The previous main branch's Nix flake and pinned toolchain are not part of this rewrite. The current build and install workflow is Cargo and `just` as described above.
