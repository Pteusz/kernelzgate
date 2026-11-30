#!/usr/bin/env bash
# Põe dist/kernelzgate no ar. Nada compila no destino.
#   scripts/deploy.sh <destino-ssh | local> <pasta absoluta> [porta] [--servico]
# Cada subpasta de <pasta>/instancias/ é uma instância. Sem nenhuma, cria "principal".
#
# Se a versão nova não responder GET /saude com 200 em 30 s, a anterior volta.
#
# --servico instala kernelzgate-<porta>.service (systemd do usuário, sem sudo).
# Para o host subir no boot sem ninguém logado, uma vez só no destino:
#     loginctl enable-linger
# Instalado o serviço, os deploys seguintes nessa pasta e porta passam por ele.
set -euo pipefail
servico=nao
args=()
for a in "$@"; do
    case "$a" in
        --servico) servico=sim ;;
        *) args+=("$a") ;;
    esac
done
destino="${args[0]:?destino}"
pasta="${args[1]:?pasta absoluta no destino}"
porta="${args[2]:-8620}"
[[ "$pasta" =~ ^/[A-Za-z0-9._/-]+$ ]] || { echo "pasta inválida: $pasta" >&2; exit 2; }
[[ "$porta" =~ ^[0-9]+$ ]] || { echo "porta inválida: $porta" >&2; exit 2; }
pasta="${pasta%/}"
dist="${KERNELZGATE_DIST:-$(cd "$(dirname "$0")/.." && pwd)/dist}"
[ -f "$dist/kernelzgate.sha256" ] || { echo "rode scripts/release.sh antes" >&2; exit 2; }
hash="$(cut -d' ' -f1 "$dist/kernelzgate.sha256")"
[[ "$hash" =~ ^[0-9a-f]{64}$ ]] || { echo "sha256 inválido em $dist" >&2; exit 2; }
versao="$pasta/versoes/${hash:0:16}"

# Roda no destino o script que chega pela entrada.
no_destino() {
    if [ "$destino" = local ]; then bash -s; else ssh "$destino" bash -s; fi
}

no_destino <<< "mkdir -p '$versao' '$pasta/instancias'"
if [ "$destino" = local ]; then
    cp "$dist/kernelzgate" "$versao/kernelzgate.novo"
else
    scp -q "$dist/kernelzgate" "$destino:$versao/kernelzgate.novo"
fi

{
    printf "pasta='%s'\nporta='%s'\nhash='%s'\nversao='%s'\nservico='%s'\n" \
        "$pasta" "$porta" "$hash" "$versao" "$servico"
    cat <<'FIM'
# As chaves fazem o bash ler o script inteiro antes de executar.
{
set -eu
cd "$pasta"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
unidade="kernelzgate-$porta.service"
arquivo_unidade="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user/$unidade"

usa_servico() {
    [ -f "$arquivo_unidade" ] && grep -qxF "WorkingDirectory=$pasta" "$arquivo_unidade"
}

# Só encerra o processo anotado se ele for mesmo um kernelzgate desta pasta.
parar() {
    if usa_servico; then
        systemctl --user stop "$unidade"
        systemctl --user reset-failed "$unidade" 2>/dev/null || true
    fi
    [ -f pid ] || return 0
    antigo=$(cat pid)
    case "$(readlink "/proc/$antigo/exe" 2>/dev/null || true)" in
        "$pasta"/versoes/*)
            kill "$antigo"
            # Não é `kill -0`: sem quem recolha o processo (contêiner sem init), o
            # morto fica zumbi e ainda "existe". O zumbi já não tem executável.
            for _ in $(seq 100); do
                readlink "/proc/$antigo/exe" > /dev/null 2>&1 || break
                sleep 0.1
            done
            if readlink "/proc/$antigo/exe" > /dev/null 2>&1; then kill -9 "$antigo"; sleep 0.5; fi ;;
    esac
    rm -f pid
}

iniciar() {
    rm -f host.log
    if usa_servico; then
        systemctl --user start "$unidade"
    else
        set -- instancias/*/
        setsid nohup "$(readlink -f kernelzgate)" servir "$@" --porta "$porta" > host.log 2>&1 < /dev/null &
        echo $! > pid
    fi
}

vivo() {
    if usa_servico; then
        [ "$(systemctl --user show -p ActiveState --value "$unidade")" = active ]
    else
        kill -0 "$(cat pid)" 2>/dev/null
    fi
}

# Sem depender de curl: um destino recém-instalado pode não ter.
saude() {
    timeout 2 bash -c 'exec 3<>"/dev/tcp/127.0.0.1/$1" && printf "GET /saude HTTP/1.0\r\nHost: x\r\n\r\n" >&3 && cat <&3' _ "$porta" 2>/dev/null
}

# "ouvindo em" no log do processo novo garante que não é outro na mesma porta.
esperar() {
    fim=$((SECONDS + 30))
    while [ "$SECONDS" -lt "$fim" ]; do
        if grep -q '^ouvindo em ' host.log 2>/dev/null; then
            resposta=$(saude || true)
            case "${resposta%%$'\n'*}" in *" 200 "*) return 0 ;; esac
        fi
        vivo || return 1
        sleep 0.2
    done
    return 1
}

# Derruba o que acabou de subir, mesmo que não seja o binário que se espera.
derrubar() {
    if usa_servico; then
        parar
    elif [ -f pid ]; then
        kill "$(cat pid)" 2>/dev/null || true
        sleep 0.5
        kill -9 "$(cat pid)" 2>/dev/null || true
        rm -f pid
    fi
}

echo "$hash  $versao/kernelzgate.novo" | sha256sum --check --quiet
chmod +x "$versao/kernelzgate.novo"
mv -f "$versao/kernelzgate.novo" "$versao/kernelzgate"

set -- instancias/*/
[ -d "$1" ] || mkdir -p instancias/principal/unidades

# Confere o que o serviço precisa antes de parar o que está no ar.
novo_servico=nao
if [ "$servico" = sim ] && ! usa_servico; then
    systemctl --user show-environment > /dev/null || { echo "sem systemd de usuário no destino" >&2; exit 1; }
    [ ! -e "$arquivo_unidade" ] || { echo "$unidade já é de outra pasta" >&2; exit 1; }
    novo_servico=sim
fi

anterior=$(readlink kernelzgate 2>/dev/null || true)
parar
if [ "$novo_servico" = sim ]; then
    mkdir -p "$(dirname "$arquivo_unidade")"
    cat > "$arquivo_unidade" <<UNIDADE
[Unit]
Description=kernelzgate na porta $porta

[Service]
WorkingDirectory=$pasta
ExecStart=/bin/sh -c 'exec ./kernelzgate servir instancias/*/ --porta $porta'
StandardOutput=append:$pasta/host.log
StandardError=append:$pasta/host.log
Restart=on-failure
RestartSec=2

[Install]
WantedBy=default.target
UNIDADE
    systemctl --user daemon-reload
    systemctl --user enable --quiet "$unidade"
fi

ln -sfn "$versao/kernelzgate" kernelzgate
iniciar
if esperar; then
    grep '^ouvindo em ' host.log
    printf 'saude: %s\n' "${resposta##*$'\n'}"
    if usa_servico && [ "$(loginctl show-user "$(id -un)" -p Linger --value 2>/dev/null)" != yes ]; then
        echo "aviso: sem linger o host não sobe no boot; rode: loginctl enable-linger" >&2
    fi
    exit 0
fi

echo "a versão ${hash:0:16} não respondeu GET /saude" >&2
cp host.log host.falhou.log 2>/dev/null || true
tail -n 20 host.falhou.log >&2 || true
derrubar
if [ -n "$anterior" ] && [ "$anterior" != "$versao/kernelzgate" ] && [ -x "$anterior" ]; then
    ln -sfn "$anterior" kernelzgate
    iniciar
    if esperar; then
        echo "a versão anterior voltou: $anterior" >&2
    else
        echo "a versão anterior foi religada, mas também não respondeu: veja $pasta/host.log" >&2
    fi
else
    rm -f kernelzgate
    if [ "$novo_servico" = sim ]; then
        systemctl --user disable --quiet "$unidade" || true
        rm -f "$arquivo_unidade"
        systemctl --user daemon-reload
    fi
    echo "não há versão anterior: nada ficou no ar" >&2
fi
exit 1
}
FIM
} | no_destino
