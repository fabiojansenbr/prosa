"""Verifica a confirmação do clipboard em /work na sessão descartável de sessao.sh.

    set -a; source ambiente
    python -B /src/scripts/e2e-linux/confirmar_colagem.py /caminho/prosa_platform-HASH

O executável é o teste de prosa-platform compilado com cargo test --no-run.
Apenas o processo de teste recebe um hyprctl simulado. Sway, foot, wl-copy,
wl-paste e a tecla do controle positivo são reais. Não valida o Lua no Hyprland.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess as sp
from tempfile import TemporaryDirectory
import time


# A janela em foco e seu pid vêm do Sway. A resposta a eval simula as
# mensagens do compositor. Qualquer envio inesperado fica registrado.
HYPRCTL = r"""#!/bin/sh
set -eu
case "$1" in
    -j)
        case "$2" in
            activewindow)
                swaymsg -t get_tree -r | jq -c '
                    [.. | objects | select(.focused and .pid)][0]
                    | if . then {address: ("0x" + (.id | tostring)),
                                 class: .app_id, title: .name, pid} else {} end'
                ;;
            locked)
                echo consulta >> "$LAB/eventos"
                touch "$LAB/armado"
                echo false
                ;;
            *) exit 2 ;;
        esac
        ;;
    eval)
        if [ ! -f "$LAB/avaliado" ]; then
            touch "$LAB/avaliado"
            case "$CASO" in
                troca|reserva)
                    printf %s 'ditado de outro aplicativo' | wl-copy --type text/plain >/dev/null
                    echo troca >> "$LAB/eventos"
                    if [ "$CASO" = reserva ]; then
                        echo "eval indisponível"
                        exit 0
                    fi
                    ;;
            esac
            echo modificador >> "$LAB/eventos"
            echo prosa:tecla
        else
            echo tecla >> "$LAB/eventos"
            wtype -M ctrl -M shift -k v -m shift -m ctrl
            echo prosa:colada
        fi
        ;;
    *) exit 2 ;;
esac
"""

# Armar só após a consulta do bloqueio evita interferir na cópia de segurança
# ou no observador da seleção primária. A restauração relê os bytes reais.
WL_PASTE = r"""#!/bin/sh
set -eu
if [ "$*" = "--no-newline --type text/plain" ] && [ -f "$LAB/armado" ]; then
    echo leitura >> "$LAB/eventos"
    case "$CASO" in
        erro)
            rm "$LAB/armado"
            echo erro >> "$LAB/eventos"
            printf %s ditado
            exit 1
            ;;
        travado)
            rm "$LAB/armado"
            echo travado >> "$LAB/eventos"
            sleep 2
            echo atrasado >> "$LAB/eventos"
            ;;
    esac
fi
PATH="${PATH#*:}"
exec wl-paste "$@"
"""

WTYPE = r"""#!/bin/sh
set -eu
echo wtype >> "$LAB/eventos"
PATH="${PATH#*:}"
exec wtype "$@"
"""


def exigir(ok, motivo):
    if not ok:
        raise RuntimeError(motivo)


def conferir_sessao():
    env = os.environ
    exigir(Path.cwd() == Path("/work") and env.get("PROSA_HOME") == "/work/perfil"
           and not env.get("HYPRLAND_INSTANCE_SIGNATURE") and not Path("/dev/snd").exists(),
           "Use somente a sessão descartável de sessao.sh")
    runtime = Path(env["XDG_RUNTIME_DIR"]).resolve()
    ipc = Path(env["SWAYSOCK"]).resolve()
    exigir(runtime.parent == Path("/tmp") and ipc.parent == runtime and ipc.is_socket()
           and env["WAYLAND_DISPLAY"] == "wayland-1" and (runtime / "wayland-1").is_socket(),
           "Faltam os sockets privados da sessão")
    telas = json.loads(sp.check_output(["swaymsg", "-t", "get_outputs", "-r"], timeout=5))
    exigir(len(telas) == 1 and telas[0]["name"].startswith("HEADLESS-"),
           "O Sway precisa de uma única saída virtual")


def executar(binario, caso):
    positivo = caso == "controle"
    with TemporaryDirectory(dir="/work") as tmp:
        pasta = Path(tmp)
        for nome, programa in (("hyprctl", HYPRCTL), ("wl-paste", WL_PASTE), ("wtype", WTYPE)):
            arq = pasta / nome
            arq.write_text(programa)
            arq.chmod(0o700)
        env = dict(os.environ, HYPRLAND_INSTANCE_SIGNATURE="prosa-teste",
                   PATH=tmp + ":" + os.environ["PATH"], LAB=tmp, CASO=caso, TMPDIR=tmp)
        if positivo:
            teste = "live_pastes_and_gives_the_clipboard_back"
            env.pop("PROSA_TEST_CLIPBOARD_REPLACEMENT", None)
        else:
            teste = "live_refuses_a_replaced_clipboard_before_paste"
            # O ramo filho chama insert uma vez e exige Delivery::NotDelivered.
            env["PROSA_TEST_CLIPBOARD_REPLACEMENT"] = "ditado de outro aplicativo"
            sp.run(["wl-copy", "--type", "text/plain"], input=b"antes",
                   stdout=sp.DEVNULL, stderr=sp.DEVNULL, check=True, timeout=5)
        nome = "linux::tests::live::" + teste
        resultado = sp.check_output([binario, "--ignored", "--exact", nome, "--test-threads=1"],
                                    env=env, timeout=65, text=True)
        exigir("1 passed" in resultado, f"Teste não executado em {caso}")
        eventos = (pasta / "eventos").read_text().splitlines()
        if positivo:
            exigir(eventos.count("tecla") == eventos.count("wtype") == 3
                   and eventos[:4] == ["consulta", "leitura", "modificador", "leitura"],
                   f"Controle positivo sem nova confirmação após o modificador: {eventos}")
        else:
            esperado = {
                "troca": ["consulta", "leitura", "troca", "modificador", "leitura"],
                "reserva": ["consulta", "leitura", "troca", "leitura"],
                "erro": ["consulta", "leitura", "erro"],
                "travado": ["consulta", "leitura", "travado"],
            }[caso]
            exigir(eventos[:len(esperado)] == esperado and set(eventos) <= set(esperado),
                   f"Sequência inesperada em {caso}: {eventos}")
            atual = sp.check_output(["wl-paste", "--no-newline", "--type", "text/plain"], timeout=5)
            copia = b"ditado de outro aplicativo" if "troca" in esperado else b"antes"
            exigir(atual == copia, f"Cópia final incorreta em {caso}")
        print(json.dumps(dict(caso=caso, eventos=eventos, passou=True)), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binario", type=Path)
    binario = parser.parse_args().binario.resolve(strict=True)
    conferir_sessao()
    executar(binario, "controle")
    with TemporaryDirectory(dir="/work") as tmp:
        recebidos = Path(tmp) / "recebidos"
        terminal = sp.Popen(["foot", "-T", "troca-antes-da-tecla", "sh", "-c",
                             'stty raw -echo; exec cat > "$1"', "sh", str(recebidos)])
        try:
            prazo = time.monotonic() + 10
            while not recebidos.exists() and time.monotonic() < prazo:
                exigir(terminal.poll() is None, "Terminal encerrado")
                time.sleep(.05)
            exigir(recebidos.exists(), "Terminal não abriu")
            for caso in ("troca", "reserva", "erro", "travado"):
                executar(binario, caso)
            # O marcador comprova que o destino esteve apto a receber teclas.
            sp.run(["wtype", "ok"], check=True, timeout=5)
            prazo = time.monotonic() + 5
            while not recebidos.read_bytes().endswith(b"ok") and time.monotonic() < prazo:
                time.sleep(.05)
            exigir(recebidos.read_bytes() == b"ok", "O terminal recebeu conteúdo indevido")
        finally:
            terminal.kill()
            terminal.wait()


if __name__ == "__main__":
    main()
