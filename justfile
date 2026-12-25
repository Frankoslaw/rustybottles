# Build rustybottles in release mode.
build:
    cargo build --release

# Remove compiled artifacts.
clean:
    cargo clean

# Install rustybottles into INSTALL_DIR (defaults to ~/.local/bin).
# Confirm before replacing an existing executable.
install: build
    #!/usr/bin/env bash
    install_dir="${INSTALL_DIR:-$HOME/.local/bin}"
    mkdir -p "$install_dir"
    if [ -e "$install_dir/rustybottles" ] || [ -L "$install_dir/rustybottles" ]; then
        printf 'Warning: %s already exists and will be overwritten.\n' "$install_dir/rustybottles"
        read -r -p 'Continue? [y/N] ' answer
        case "$answer" in
            y|Y|yes|YES) ;;
            *) echo 'Installation cancelled.'; exit 1 ;;
        esac
    fi
    install -m 755 "${CARGO_TARGET_DIR:-target}/release/rustybottles" "$install_dir/rustybottles"
    echo "Installed rustybottles to $install_dir"

# Install completions for the detected shell, or COMPLETION_SHELL.
install-completions: build
    #!/usr/bin/env bash
    shell="${COMPLETION_SHELL:-${SHELL##*/}}"
    case "$shell" in
        bash)
            completion_dir="${XDG_DATA_HOME:-$HOME/.local/share}/bash-completion/completions"
            completion_file="$completion_dir/rustybottles"
            ;;
        fish)
            completion_dir="${XDG_CONFIG_HOME:-$HOME/.config}/fish/completions"
            completion_file="$completion_dir/rustybottles.fish"
            ;;
        zsh)
            completion_dir="${ZSH_COMPLETION_DIR:-$HOME/.zfunc}"
            completion_file="$completion_dir/_rustybottles"
            ;;
        *)
            echo "Unsupported shell '$shell'. Set COMPLETION_SHELL to bash, fish, or zsh." >&2
            exit 1
            ;;
    esac
    mkdir -p "$completion_dir"
    if [ -e "$completion_file" ] || [ -L "$completion_file" ]; then
        printf 'Warning: %s already exists and will be overwritten.\n' "$completion_file"
        read -r -p 'Continue? [y/N] ' answer
        case "$answer" in
            y|Y|yes|YES) ;;
            *) echo 'Completion installation cancelled.'; exit 1 ;;
        esac
    fi
    "${CARGO_TARGET_DIR:-target}/release/rustybottles" --generate-completion "$shell" > "$completion_file"
    echo "Installed $shell completions to $completion_dir"
    if [ "$shell" = zsh ]; then
        echo 'For zsh, ensure this directory is on fpath (for example: fpath=(~/.zfunc $fpath)).'
    fi

# Remove rustybottles from INSTALL_DIR.
uninstall:
    rm -f "${INSTALL_DIR:-$HOME/.local/bin}/rustybottles"

# Generate example nested archive to test installations and folder in which they can be installed.
build-test:
    #!/usr/bin/env sh
    set -eu

    fixture_dir="$(mktemp -d)"
    trap 'rm -rf "$fixture_dir"' EXIT

    mkdir -p "$fixture_dir/1/2" .local-test/installs

    for folder in 1 1/2; do
        echo "Test text file" > "$fixture_dir/$folder/sample.txt"
        echo "Test executable file" > "$fixture_dir/$folder/sample.exe"
    done
    
    tar -czf .local-test/nested.tar.gz -C "$fixture_dir" 1
    (cd "$fixture_dir" && zip -qr nested.zip 1)
    mv "$fixture_dir/nested.zip" .local-test/nested.zip
    printf '%s\n' 'Created .local-test/nested.tar.gz and .local-test/nested.zip (dummy .exe files, not runnable).' 'Local installation parent: .local-test/installs'

# Generate a fixture with two levels of archives.
build-nested-test:
    #!/usr/bin/env sh
    set -eu

    fixture_dir="$(mktemp -d)"
    trap 'rm -rf "$fixture_dir"' EXIT
    mkdir -p "$fixture_dir/outer/1" "$fixture_dir/inner/2" .local-test/installs

    echo "Outer executable" > "$fixture_dir/outer/1/outer.exe"
    echo "Inner executable" > "$fixture_dir/inner/2/inner.exe"
    echo "Inner data" > "$fixture_dir/inner/2/data.txt"

    tar -czf "$fixture_dir/outer/1/2.tar.gz" -C "$fixture_dir/inner" 2
    tar -czf "$fixture_dir/1.tar.gz" -C "$fixture_dir/outer" 1
    mv "$fixture_dir/1.tar.gz" .local-test/nested-archives.tar.gz
    printf '%s\n' 'Created .local-test/nested-archives.tar.gz'

# Install the fixture interactively into a fresh, gitignored demo directory.
demo-install: build-nested-test
    #!/usr/bin/env sh
    set -eu
    demo_parent="$(mktemp -d .local-test/installs/demo-XXXXXX)"
    cargo run -- install .local-test/nested-archives.tar.gz --install-path "$demo_parent"
