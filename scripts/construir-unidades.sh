#!/usr/bin/env bash
# Compila as unidades de teste como componentes WebAssembly.
# `assincrona` usa o alvo wasip3 (WASI 0.3); as demais, wasip2.
set -euo pipefail
cd "$(dirname "$0")/../testes/unidades"
cargo build --release --workspace --exclude assincrona --target wasm32-wasip2 "$@"
cargo build --release -p assincrona --target wasm32-wasip3 "$@"
