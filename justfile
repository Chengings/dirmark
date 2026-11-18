# Binary name from Cargo.toml
binary_name := "dirmark"

# Default recipe - show available commands
default:
    @just --list

# Install the binary to ~/.local/bin or fallback to /usr/local/bin
install: release
    #!/usr/bin/env sh
    set -eu
    BINARY="target/release/{{binary_name}}"
    LOCAL_BIN="$HOME/.local/bin"
    SYSTEM_BIN="/usr/local/bin"

    # Try to create and use ~/.local/bin
    if mkdir -p "$LOCAL_BIN" 2>/dev/null && [ -w "$LOCAL_BIN" ]; then
        cp "$BINARY" "$LOCAL_BIN/{{binary_name}}"
        echo "Installed {{binary_name}} to $LOCAL_BIN"
        echo "Make sure $LOCAL_BIN is in your PATH"
    else
        echo "Cannot use $LOCAL_BIN, falling back to $SYSTEM_BIN (requires sudo)"
        sudo cp "$BINARY" "$SYSTEM_BIN/{{binary_name}}"
        echo "Installed {{binary_name}} to $SYSTEM_BIN"
    fi

# Install fish shell functions to ~/.config/fish/functions/
install-fish:
    #!/usr/bin/env sh
    set -eu
    FISH_FUNC="$HOME/.config/fish/functions"
    mkdir -p "$FISH_FUNC"
    cp shell/dm.fish "$FISH_FUNC/dm.fish"
    cp shell/dmf.fish "$FISH_FUNC/dmf.fish"
    echo "Installed dm.fish and dmf.fish to $FISH_FUNC"

# Run all tests
test:
    cargo test

# Run tests with output shown (useful for println! debugging)
test-verbose:
    cargo test -- --nocapture

# Benchmark start-up paths (e.g. `just bench --label phase13 --compare bench/results/<baseline>.json`)
[positional-arguments]
bench *ARGS:
    bench/bench.sh "$@"

# Fast check (no binary produced)
check:
    cargo check

# Debug build
build:
    cargo build

# Release build
release:
    cargo build --release

# Run the program
run:
    cargo run

# Format code
fmt:
    cargo fmt

# Lint with clippy
clippy:
    cargo clippy

# Watch mode - auto-run tests on file changes
watch:
    cargo watch -x test

# Clean build artifacts
clean:
    cargo clean
