#!/bin/sh
# Compile the villa to WebAssembly. First: rustup target add wasm32-unknown-unknown
cd "$(dirname "$0")" || exit 1
if [ "$#" -eq 0 ]; then set -- --release; fi
exec cargo build --target wasm32-unknown-unknown "$@"
