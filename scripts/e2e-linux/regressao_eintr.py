"""ETAPA=regressao-eintr em scripts/e2e-linux/pacote. Apenas no contêiner."""
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import re
import subprocess

if not Path("/.dockerenv").exists() or Path("/dev/snd").exists() or Path.cwd() != Path("/work"):
    raise SystemExit("Use o roteiro do pacote em contêiner descartável")

os.environ["ETAPA"] = "essencial"  # Mesmo modelo e áudio do teste de ditado.
import teste


def interromper(pid):
    def ativo():
        fluxos = json.loads(teste.executar("pactl", "-f", "json", "list", "source-outputs"))
        return any(f["properties"].get("application.name") == f"cpal-pulseaudio-{pid}"
                   and not f["corked"] for f in fluxos)

    teste.esperar(ativo)
    teste.exigir(teste.fase() == "recording", "a captura terminou antes do teste")
    Path(f"/work/interromper-{pid}").touch(exist_ok=False)


def regressao():
    with ThreadPoolExecutor(max_workers=1) as tarefas:
        pedido = tarefas.submit(interromper, teste.app.pid)
        try:
            teste.ditar("interrupcao", destino="gtk")
        finally:
            pedido.result()
            log = (teste.saida / "prosa.log").read_text()
            def eventos(tipo):
                return re.findall(rf"pulse {tipo} pid={teste.app.pid} tid=(\d+) fd=(\d+)", log)
            erros, retomadas = eventos("EINTR"), eventos("retomado")
            teste.registrar(interrupcoes=erros, retomadas=retomadas)
            teste.exigir(len(erros) == 1, "faltou interromper a espera do cliente de áudio")
            teste.exigir(retomadas == erros, "a thread de áudio não retomou a espera após EINTR")


teste.registrar(etapa="regressao-eintr", modelo=teste.motor, clipes=teste.clipes)
teste.preparar()
subprocess.run(["cc", "-Wall", "-Wextra", "-Werror", "-shared", "-fPIC", "-o",
                "/work/interromper.so", Path(__file__).with_name("interromper.c"), "-ldl"], check=True)
try:
    os.environ["LD_PRELOAD"] = "/work/interromper.so"
    teste.abrir()
    del os.environ["LD_PRELOAD"]
    teste.caso("regressao-eintr", regressao)
finally:
    teste.fechar()
raise SystemExit(bool(teste.falhas))
