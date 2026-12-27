.PHONY: build test

# Where cellsh was built.
CELLSH ?= $(CURDIR)/../cellsh/bin/cellsh

build:
	cargo build --release --target wasm32-wasip1

test: build
	tests/test.sh $(CELLSH) target/wasm32-wasip1/release/python.wasm
