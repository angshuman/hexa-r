# Justfile for hexadb-rust
# Install just: https://github.com/casey/just
#
# On Windows (recommended):
#   scoop install just
#   or
#   cargo install just
#
# Usage:
#   just test
#   just build
#   just run --features cli --bin hexadb -- --help
#   just perf

set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]

# Detect if we're on Windows and use the gnu toolchain
# because the default msvc linker is often broken for this project.
win_toolchain := if os_family() == "windows" { "+stable-x86_64-pc-windows-gnu" } else { "" }

# Run all tests (skips ignored perf tests)
test:
    cargo {{win_toolchain}} test

# Run tests including the big perf test (can be slow)
test-all:
    cargo {{win_toolchain}} test -- --ignored

# Build the library only (fast, no CLI deps)
build:
    cargo {{win_toolchain}} build

# Build the full CLI (requires proper C++ tools on Windows for msvc, or gnu)
build-cli:
    cargo {{win_toolchain}} build --features cli

# Run the CLI (example: just run-cli -- --help)
run-cli *args:
    cargo {{win_toolchain}} run --features cli --bin hexadb -- {{args}}

# Quick perf test (100k objects by default)
perf count="100000":
    cargo {{win_toolchain}} run --features cli --bin hexadb -- perf testperf --count {{count}}

# Clean build artifacts
clean:
    cargo clean

# Check the code without building
check:
    cargo {{win_toolchain}} check

# Format + clippy (when you have them installed)
lint:
    cargo {{win_toolchain}} fmt -- --check
    cargo {{win_toolchain}} clippy -- -D warnings

# Install the binary with CLI features
install:
    cargo {{win_toolchain}} install --path . --features cli --bin hexadb
