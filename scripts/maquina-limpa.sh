#!/usr/bin/env bash
# Faz o deploy do dist/ em contêineres que nunca compilaram nada, sem rede.
#   scripts/maquina-limpa.sh [imagem...]
# Precisa de Docker (serve o sem root), de dist/ (scripts/release.sh) e das
# unidades de teste. O tempo conta desde baixar a imagem até GET /saude = 200.
set -euo pipefail
raiz="$(cd "$(dirname "$0")/.." && pwd)"
eco="$raiz/testes/unidades/target/wasm32-wasip2/release/eco.wasm"
[ -f "$raiz/dist/kernelzgate" ] || { echo "rode scripts/release.sh antes" >&2; exit 2; }
[ -f "$eco" ] || { echo "rode scripts/construir-unidades.sh antes" >&2; exit 2; }
sem_root="/run/user/$(id -u)/docker.sock"
if [ -z "${DOCKER_HOST:-}" ] && [ -S "$sem_root" ]; then export DOCKER_HOST="unix://$sem_root"; fi
docker info > /dev/null

LIMITE=300
imagens=("$@")
[ ${#imagens[@]} -gt 0 ] || imagens=(ubuntu:24.04 ubuntu:22.04 debian:12)

caixa=""
trap '[ -z "$caixa" ] || docker rm -f "$caixa" > /dev/null' EXIT
falhas=0
for imagem in "${imagens[@]}"; do
    echo "== $imagem"
    docker rmi -f "$imagem" > /dev/null 2>&1 || true
    inicio=$(date +%s%N)
    docker pull -q "$imagem" > /dev/null
    caixa=$(docker run -d --network none \
        -v "$raiz/dist:/entrega/dist:ro" -v "$raiz/scripts:/entrega/scripts:ro" -v "$eco:/entrega/eco.wasm:ro" \
        "$imagem" sleep 600)  # PID 1 sem init, de propósito
    if docker exec "$caixa" bash -c '
        set -e
        ldd --version | head -1
        for c in cargo rustc cc gcc clang; do ! command -v $c || { echo "a imagem tem $c"; exit 1; }; done
        /entrega/scripts/deploy.sh local /srv/kg
    '; then
        ms=$(( ($(date +%s%N) - inicio) / 1000000 ))
        echo "do zero até /saude = 200: $((ms / 1000)).$((ms % 1000 / 100)) s (limite ${LIMITE} s)"
        [ "$ms" -le $((LIMITE * 1000)) ] || { echo "FALHOU: passou do limite"; falhas=1; }
        # Uma unidade executa de verdade, e o retorno funciona também aqui.
        timeout 120 docker exec "$caixa" bash -c '
            set -e
            pedir() {
                exec 3<>/dev/tcp/127.0.0.1/8620
                printf "$1 $2 HTTP/1.0\r\nHost: x\r\nContent-Length: ${#3}\r\n\r\n%s" "$3" >&3
                cat <&3
                exec 3>&-
            }
            cp /entrega/eco.wasm /srv/kg/instancias/principal/unidades/
            r=$(pedir POST /entrada/principal ola)
            case "$r" in *" 200 "*ola) echo "entrada respondida pela unidade" ;; *) echo "$r"; exit 1 ;; esac
            mkdir /tmp/ruim
            printf "#!/bin/sh\nexit 1\n" > /tmp/ruim/kernelzgate
            (cd /tmp/ruim && sha256sum kernelzgate > kernelzgate.sha256)
            ! KERNELZGATE_DIST=/tmp/ruim /entrega/scripts/deploy.sh local /srv/kg 2> /tmp/erro
            grep -q "a versão anterior voltou" /tmp/erro || { cat /tmp/erro; exit 1; }
            case "$(pedir GET /saude "")" in *" 200 "*principal*) echo "binário defeituoso: a anterior voltou" ;; *) exit 1 ;; esac
        ' || { echo "FALHOU: depois de instalado"; falhas=1; }
    else
        echo "FALHOU: instalação"
        falhas=1
    fi
    docker rm -f "$caixa" > /dev/null
    caixa=""
done
[ "$falhas" = 0 ] && echo "todas as imagens passaram"
exit "$falhas"
