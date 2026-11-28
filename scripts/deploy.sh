#!/usr/bin/env bash
# Põe dist/kernelzgate no ar. Nada compila no destino.
#   scripts/deploy.sh <destino-ssh | local> <pasta absoluta> [porta]
# Cada subpasta de <pasta>/instancias/ é uma instância. Sem nenhuma, cria "principal".
# Não instala serviço do sistema: o host não volta sozinho depois de um reboot.
set -euo pipefail
destino="${1:?destino}"
pasta="${2:?pasta absoluta no destino}"
porta="${3:-8620}"
[[ "$pasta" =~ ^/[A-Za-z0-9._/-]+$ ]] || { echo "pasta inválida: $pasta" >&2; exit 2; }
[[ "$porta" =~ ^[0-9]+$ ]] || { echo "porta inválida: $porta" >&2; exit 2; }
dist="$(cd "$(dirname "$0")/.." && pwd)/dist"
[ -f "$dist/kernelzgate.sha256" ] || { echo "rode scripts/release.sh antes" >&2; exit 2; }
hash="$(cut -d' ' -f1 "$dist/kernelzgate.sha256")"
versao="$pasta/versoes/${hash:0:16}"

no_destino() {
    if [ "$destino" = local ]; then bash -c "$1"; else ssh "$destino" "$1"; fi
}

no_destino "mkdir -p '$versao' '$pasta/instancias'"
if [ "$destino" = local ]; then
    cp "$dist/kernelzgate" "$versao/kernelzgate.novo"
else
    scp -q "$dist/kernelzgate" "$destino:$versao/kernelzgate.novo"
fi

no_destino "set -eu
cd '$pasta'
echo '$hash  $versao/kernelzgate.novo' | sha256sum --check --quiet
chmod +x '$versao/kernelzgate.novo'
mv -f '$versao/kernelzgate.novo' '$versao/kernelzgate'

# Só encerra o processo anotado se ele for mesmo um kernelzgate desta pasta.
if [ -f pid ]; then
    antigo=\$(cat pid)
    case \"\$(readlink /proc/\$antigo/exe 2>/dev/null || true)\" in
        '$pasta'/versoes/*)
            kill \$antigo
            while kill -0 \$antigo 2>/dev/null; do sleep 0.1; done ;;
    esac
fi

ln -sfn '$versao/kernelzgate' kernelzgate
set -- instancias/*/
[ -d \"\$1\" ] || { mkdir -p instancias/principal/unidades; set -- instancias/*/; }
setsid nohup '$versao/kernelzgate' servir \"\$@\" --porta $porta > host.log 2>&1 < /dev/null &
echo \$! > pid
for _ in \$(seq 100); do
    grep -q '^ouvindo em ' host.log && break
    kill -0 \$(cat pid) 2>/dev/null || break
    sleep 0.1
done
grep '^ouvindo em ' host.log || { cat host.log >&2; exit 1; }"
