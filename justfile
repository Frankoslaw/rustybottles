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

# Install the fixture interactively into a fresh, gitignored demo directory.
demo-install: build-test
    #!/usr/bin/env sh
    set -eu
    demo_parent="$(mktemp -d .local-test/installs/demo-XXXXXX)"
    cargo run -- install .local-test/nested.tar.gz --target "$demo_parent/game"
