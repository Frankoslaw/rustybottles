# Build the Nix package.
build:
    nix build --no-update-lock-file

# Remove compiled artifacts.
clean:
    nix develop --no-update-lock-file --command cargo clean

# Run the same checks as GitHub Actions.
check:
    nix develop --no-update-lock-file --command sh scripts/check.sh

# Install the prebuilt Linux release.
install:
    sh install.sh

# Remove rustybottles from INSTALL_DIR.
uninstall:
    rm -f "${INSTALL_DIR:-$HOME/.local/bin}/rustybottles"
