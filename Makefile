# Makefile for hexadb-rust
#
# This Makefile provides the same convenient targets as the justfile.
#
# On Windows, it automatically uses the stable-x86_64-pc-windows-gnu toolchain
# because the default msvc linker is frequently broken for this project.
#
# Usage:
#   make test
#   make test-all
#   make build-cli
#   make perf COUNT=250000
#
# On Unix/macOS/Linux: just use normal `make`
# On Windows: you can use `make` if you have it (via Git Bash, MSYS2, or `mingw32-make`)

# Detect Windows
ifeq ($(OS),Windows_NT)
    IS_WINDOWS := 1
else
    IS_WINDOWS := 0
endif

# Choose the right cargo invocation
ifeq ($(IS_WINDOWS),1)
    CARGO := cargo +stable-x86_64-pc-windows-gnu
    $(info Windows detected - using gnu toolchain)
else
    CARGO := cargo
endif

# Default target
.PHONY: help
help:
	@echo "hexadb-rust Makefile"
	@echo ""
	@echo "Common targets:"
	@echo "  make test          - Run normal tests"
	@echo "  make test-all      - Run all tests (including ignored perf tests)"
	@echo "  make build         - Build the library"
	@echo "  make build-cli     - Build with CLI features"
	@echo "  make run-cli ARGS='--help'   - Run the CLI"
	@echo "  make perf COUNT=100000       - Run perf test"
	@echo "  make clean         - Clean build artifacts"
	@echo "  make check         - Check the code"

.PHONY: test
test:
	$(CARGO) test

.PHONY: test-all
test-all:
	$(CARGO) test -- --ignored

.PHONY: build
build:
	$(CARGO) build

.PHONY: build-cli
build-cli:
	$(CARGO) build --features cli

.PHONY: run-cli
run-cli:
	$(CARGO) run --features cli --bin hexadb -- $(ARGS)

.PHONY: perf
perf:
	$(CARGO) run --features cli --bin hexadb -- perf testperf --count $(or $(COUNT),100000)

.PHONY: clean
clean:
	$(CARGO) clean

.PHONY: check
check:
	$(CARGO) check

.PHONY: install
install:
	$(CARGO) install --path . --features cli --bin hexadb

# For convenience when using mingw32-make on Windows
.PHONY: test-windows
test-windows:
	cargo +stable-x86_64-pc-windows-gnu test
