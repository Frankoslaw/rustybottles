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

Each source is installed separately. Processing stops on the first failure; earlier successful installs remain in place. `--cleanup-source` applies to each successful install.

Use `--list-executables` to see relative paths, `--exe PATH` to select one, or `--deep-copy` to keep the full extracted tree. `rustybottles install --help` lists the extraction and selection options.

## Bottles

Configure `[bottles]` and optional engine overrides as shown in `rustybottles.example.toml`, then pass `--config FILE` or place the configuration in the current directory or home. A configured Bottles integration selects the bottle after extraction and creates the requested shortcut and library entries. An explicit `--install-path` takes precedence over the configured bottle installation directory.

Use `--bottles-root`, `--bottle`, and `--bottles-install-path` to configure the destination from the CLI. `--no-bottles` disables a configured integration. The `--shortcut-entry`, `--no-shortcut-entry`, `--library-entry`, `--no-library-entry`, `--rpgmaker-quirks`, and `--no-rpgmaker-quirks` flags override the resolved settings.

Executable icon extraction for library entries uses `wrestool` and `icotool` from icoutils. If either is unavailable or extraction fails, the installer warns and continues registration. Close Bottles while installing: each metadata file is replaced atomically, but updates to multiple Bottles files are not a single transaction.
