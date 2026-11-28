#!/usr/bin/env bash
# Compila as unidades de teste como componentes WebAssembly.
# As unidades `async` usam o alvo wasip3 (WASI 0.3); as demais, wasip2.
set -euo pipefail
cd "$(dirname "$0")/../testes/unidades"
P3="assincrona dobrador-lento entrada-assincrona confirmador-lento"
fora=() so=()
for u in $P3; do fora+=(--exclude "$u"); so+=(-p "$u"); done
cargo build --release --workspace "${fora[@]}" --target wasm32-wasip2 "$@"
cargo build --release "${so[@]}" --target wasm32-wasip3 "$@"
