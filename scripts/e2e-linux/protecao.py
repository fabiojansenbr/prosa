"""Somente no Sway descartável de pacote. Nenhuma senha real participa do ensaio."""
import http.server
import json
import os
from pathlib import Path
import shutil
import subprocess as sp
import threading
import wave

import teste as t
from comandos_locais import selecoes

original = "Ação 🍋 hoje"
expansao = "Assinatura confirmada"
normal = Path("gtk.txt")
marcador = Path("senha-alterada")


def em_senha():
    campo = selecoes()[0]
    return campo and not campo["foco"] and Path("campo.txt").read_text() == "senha"


def selecionado():
    campo = selecoes()[0]
    return campo and campo["foco"] and (campo["inicio"], campo["fim"]) == (0, len(original))


def ditar(modo, referencia=None):
    t.foco("gtk")
    if modo == "direto":
        t.exigir(em_senha(), "senha sem foco no início")
    else:
        t.executar("wtype", "-M", "ctrl", "-k", "a", "-m", "ctrl")
        t.esperar(selecionado, 3)
    t.exigir(normal.read_text() == original, "texto inicial incorreto")
    indice = t.item()["id"]
    terminal = Path("foot.txt").read_bytes()
    t.executar("wl-copy", "anterior")
    with wave.open("voz.wav") as wav:
        duracao = wav.getnframes() / wav.getframerate()
    with sp.Popen(["wtype", "-s", "100", "-P", "F8", "-", "-p", "F8", "-s", "100"],
                  stdin=sp.PIPE) as tecla:
        t.esperar(lambda: t.fase() == "recording", 5)
        t.pausa(.8)
        t.exigir(em_senha() if modo == "direto" else selecionado(), "foco incorreto ao gravar")
        if modo == "troca":
            t.executar("wtype", "-k", "Tab")
            t.esperar(em_senha, 3)
        t.pausa(duracao - .4)
        t.exigir(t.fase() == "recording", "gravação terminou antes de soltar F8")
        t.exigir(selecionado() if modo == "normal" else em_senha(), "foco incorreto ao soltar F8")
        tecla.stdin.close()
        t.exigir(tecla.wait(timeout=3) == 0, "falha ao soltar F8")
    t.esperar(lambda: t.fase() == "idle", 45)
    t.pausa(.6)
    atual = t.item()
    t.exigir(atual["id"] > indice and atual["raw"], "sem transcrição")
    t.exigir(atual["app"] == "gtk application", "aplicativo diferente no histórico")
    t.exigir(not marcador.exists(), "o campo protegido sofreu alteração")
    t.exigir(Path("foot.txt").read_bytes() == terminal, "o terminal recebeu texto")
    t.exigir(t.Servidor.pedidos == 0, "o revisor recebeu o comando")
    t.esperar(lambda: t.executar("wl-paste", "-n") == "anterior", 4)
    if modo == "normal":
        t.exigir(not atual["failed"] and atual["text"] == expansao and normal.read_text() == expansao,
                 "a expansão não substituiu a seleção")
        # O GTK pode registrar a exclusão da seleção e a inserção separadamente.
        desfazer = ("wtype", "-M", "ctrl", "-k", "z", "-m", "ctrl")
        t.executar(*desfazer)
        t.esperar(lambda: normal.read_text() != expansao, 3)
        t.pausa(.25)
        duas_acoes = normal.read_text() == ""
        if duas_acoes:
            t.executar(*desfazer)
        t.esperar(lambda: normal.read_text() == original, 3)
        t.registrar(ctrl_z=2 if duas_acoes else 1, original_restaurado=True)
    else:
        t.exigir(em_senha() and normal.read_text() == original, "foco ou texto alterado")
        t.exigir(atual["raw"] == referencia, "transcrição diferente do controle")
        t.exigir(atual["failed"] and not atual["text"] and
                 "campo em foco fora do terminal" in (atual["error"] or ""),
                 "faltou recusa por destino do atalho")
    return atual["raw"]


def controle():
    t.exigir(em_senha() and not marcador.exists(), "estado incorreto antes do controle")
    t.executar("wtype", "x")
    t.esperar(marcador.exists, 3)


t.registrar(etapa="protecao", modelo=t.motor)
(t.perfil / "atalhos.json").write_text(json.dumps([dict(name="assinatura", text=expansao)]))
os.environ["PROSA_TEST_WAV"] = str(Path("voz.wav").resolve())
shutil.copyfile("/clips/atalho.wav", "voz.wav")
with http.server.HTTPServer(("127.0.0.1", 18765), t.Servidor) as servidor:
    threading.Thread(target=servidor.serve_forever, daemon=True).start()
    try:
        t.abrir("ia")
        t.executar("swaymsg", f"bindsym --no-repeat F8 exec {t.comandos} start ditar")
        t.executar("swaymsg", f"bindsym --release F8 exec {t.comandos} stop ditar")
        referencia = t.caso("f8-atalho-desfazer", ditar, "normal")
        if referencia:
            t.caso("troca-para-senha", ditar, "troca", referencia)
            t.caso("inicio-em-senha", ditar, "direto", referencia)
            t.caso("detector-de-alteracao", controle)
    finally:
        servidor.shutdown()
        t.fechar()
raise SystemExit(bool(t.falhas))
