# rustybottles

Install a game into a new directory under the given parent:

```sh
rustybottles install game.zip --install-path ~/Games
```

Install multiple paths or quote a glob for the application to expand:

```sh
rustybottles install game1.zip game2.7z --install-path ~/Games
rustybottles install '~/Downloads/*.zip' --install-path ~/Games
```

Each source is installed separately. Failed sources are reported and processing continues with the remaining sources; the command exits unsuccessfully if any source fails. `--cleanup-source` applies to each successful install. Files named like `game.part1.rar`, `game.part2.rar` are treated as one source; pass any part or a glob matching them. All parts are removed only after successful installation when source cleanup is enabled.

Use `--list-executables` to see relative paths, repeat `--exe PATH` to select specific executables, or `--deep-copy` to keep the full extracted tree. When multiple executables are found, select one or more with space and confirm with Enter. Each selection is installed separately; multiple selections use their executable names as destination folder names, adding a numeric suffix when names repeat. If a later installation fails, earlier installations remain and the source is preserved. `rustybottles install --help` lists the extraction and selection options.

Temporary extraction is normally staged next to the source and removed afterward. If that location is unavailable, the system temporary directory is used. Set `TMPDIR` to choose another temporary location; allow space for both nested archives and their extracted contents.

## Installation and shell completions

Build and install the release binary with `just install`. It installs to `~/.local/bin` by default; set `INSTALL_DIR` to choose another directory. Use `just uninstall` to remove it.

Run `just install-completions` to install completions for your current shell, or set `COMPLETION_SHELL` to `bash`, `fish`, or `zsh`. For zsh, add the completion directory (by default `~/.zfunc`) to `fpath`. You can also generate a completion script directly:

```sh
rustybottles --generate-completion bash
```

The install recipes prompt before replacing an existing file. Build with Cargo's `builtin-unpacking` feature if you want embedded archive support; the default release uses local utilities.

## Bottles

Configure `[bottles]` and optional engine overrides as shown in `rustybottles.example.toml`, then pass `--config FILE` or place the configuration in the current directory or home. A configured Bottles integration selects the bottle after extraction and creates the requested shortcut and library entries. An explicit `--install-path` takes precedence over the configured bottle installation directory.

By default, choose one of the existing bottles interactively for each selected game. Before the choice, the installer displays the executable and the files and folders beside it; press Space or Enter to continue. Use `--no-bottle-preview` to skip this step. Use `--bottle NAME` to select a bottle explicitly or `--bottle-auto` to use the configured bottle and matching engine overrides. Use `--bottles-root` and `--bottles-install-path` to configure the destination from the CLI. `--no-bottles` disables a configured integration. The `--shortcut-entry`, `--no-shortcut-entry`, `--library-entry`, `--no-library-entry`, `--rpgmaker-quirks`, and `--no-rpgmaker-quirks` flags override the resolved settings.

Executable icon extraction for library entries uses `wrestool` and `icotool` from icoutils. If either is unavailable or extraction fails, the installer warns and continues registration. Close Bottles while installing: each metadata file is replaced atomically, but updates to multiple Bottles files are not a single transaction.
