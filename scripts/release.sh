#!/usr/bin/env bash
# Gera dist/kernelzgate: compila uma vez, testa esse arquivo e só então publica.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-3}"

rm -rf dist dist.parcial
scripts/construir-unidades.sh
cargo build --release
mkdir dist.parcial
cp target/release/kernelzgate dist.parcial/
(cd dist.parcial && sha256sum kernelzgate > kernelzgate.sha256)

# Os testes que sobem o host usam exatamente este arquivo.
KERNELZGATE_BIN="$PWD/dist.parcial/kernelzgate" cargo test --release
(cd dist.parcial && sha256sum --check --quiet kernelzgate.sha256)

mv dist.parcial dist
echo "dist/kernelzgate $(cut -d' ' -f1 dist/kernelzgate.sha256)"
