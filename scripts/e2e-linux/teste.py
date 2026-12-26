"""Roteiro para o contêiner criado por rodar. Não usar na sessão pessoal."""
import array
import csv
import http.server
import json
import os
from pathlib import Path
import random
import re
import sqlite3
import subprocess as sp
import sys
import threading
import time
import traceback
import wave

agora = time.monotonic
pausa = time.sleep
saida = Path("saida")
perfil = Path(os.environ["PROSA_HOME"])
motor = "base-q8_0"
modelo = Path("/models", f"ggml-{motor}.bin")
assert modelo.is_file() and perfil == Path("/work/perfil")
sinal = Path("abrindo")
trava = Path("esperar")
app = None
falhas = []
log = (saida / "prosa.log").open("a")
comandos = "/target/release/prosa-cli"
with open("/clips/manifest.tsv") as arquivo:
    refs = {r[0]: r[3] for r in csv.reader(arquivo, delimiter="\t")}
clipes = {
    "curto": ["cv82"], "10s": ["fl1907"], "30s": ["fl1937"],
    "120s": "fl1860 fl1907 fl1776 fl1937 fl1690 fl1832 fl1931 fl1786".split(),
    "silencio": [], "ruido": [],
}


def preparar():
    for nome, ids in clipes.items():
        with wave.open(nome + ".wav", "wb") as destino:
            destino.setparams((1, 2, 16000, 0, "NONE", "NONE"))
            for i in ids:
                with wave.open(f"/clips/{i}.wav") as fonte:
                    assert fonte.getparams()[:3] == (1, 2, 16000)
                    destino.writeframes(fonte.readframes(fonte.getnframes()))
            if not ids:
                rng = random.Random(42)
                nivel = 450 if nome == "ruido" else 0
                destino.writeframes(array.array("h", (rng.randint(-nivel, nivel) for _ in range(80000))))


def wer(ids, texto):
    def palavras(s):
        return re.findall(r"\w+", s.casefold())

    ref = palavras(" ".join(refs[i] for i in ids))
    recebido = palavras(texto)
    linha = list(range(len(recebido) + 1))
    for i, a in enumerate(ref, 1):
        anterior, linha = linha, [i]
        for j, b in enumerate(recebido, 1):
            linha.append(min(linha[-1]+1, anterior[j]+1, anterior[j-1]+(a != b)))
    return round(100 * linha[-1] / len(ref), 1)


def registrar(**dados):
    dados["carga"] = os.getloadavg()
    linha = json.dumps(dados, ensure_ascii=False)
    print(linha, flush=True)
    with (saida / "resultados.jsonl").open("a") as f:
        print(linha, file=f)


def exigir(ok, motivo):
    if not ok:
        raise RuntimeError(motivo)


def caso(nome, funcao, *args, **opcoes):
    print("Início", nome, flush=True)
    try:
        funcao(*args, **opcoes)
        registrar(caso=nome, passou=True)
    except Exception as e:
        falhas.append(nome)
        registrar(caso=nome, passou=False, motivo=str(e))
        traceback.print_exc(file=log)
        log.flush()
        sp.run(["grim", str(saida / (nome + "-falha.png"))], timeout=5)
        trava.unlink(missing_ok=True)
        if app and app.poll() is None:
            sp.run([comandos, "cancel"], timeout=4)
            pausa(.6)


def executar(*args):
    return sp.check_output(args, text=True, timeout=6).strip()


def esperar(teste, limite=10):
    fim = agora() + limite
    while agora() < fim:
        if teste():
            return
        pausa(.04)
    raise TimeoutError(f"sem resposta em {limite} s")


def fase():
    exigir(app.poll() is None, f"Prosa saiu com código {app.returncode}")
    return json.loads(executar(comandos, "status", "--json"))["phase"]


def fechar():
    global app
    trava.unlink(missing_ok=True)
    if app:
        if app.poll() is None:
            executar(comandos, "quit")
        try:
            codigo = app.wait(timeout=12)
        except sp.TimeoutExpired:
            app.kill()
            app.wait()
            raise
        finally:
            app = None
        exigir(codigo == 0, f"saída {codigo}")


def abrir(modo="normal", lento=False, mudo=False, **extra):
    global app
    fechar()
    arq = perfil / "modelos" / modelo.name
    arq.unlink(missing_ok=True)
    if modo == "danificado":
        with arq.open("wb") as f:
            f.truncate(modelo.stat().st_size)
    elif modo != "ausente":
        arq.symlink_to(modelo)
    cfg = dict(onboarded=True, sounds=False, mute_others=mudo, live_text=True,
               # A leitura da tela depende dos textos da faixa.
               indicator="bar",
               stt=dict(kind="local", model=motor, languages=["pt"]),
               cleanup="full" if modo.startswith("ia") else "verbatim",
               short_words=0 if modo == "ia" else 5,
               llm=dict(kind="custom", base_url="http://127.0.0.1:18765/v1", model="teste"))
    cfg.update(extra)
    # Os cliques procuram os textos em português, seja qual for o idioma do contêiner.
    cfg["interface"] = "pt"
    (perfil / "config.json").write_text(json.dumps(cfg))
    env = os.environ.copy()
    if lento:
        sinal.unlink(missing_ok=True)
        trava.touch()
        env["LD_PRELOAD"] = "/work/espera.so"
    app = sp.Popen(["/target/release/prosa", "--hidden"], env=env, stdout=log, stderr=log)
    esperar(lambda: fase() == "idle", 20)
    registrar(inicio=modo, pid=app.pid, abertura_controlada=lento)


def item():
    with sqlite3.connect(f"file:{perfil}/prosa.db?mode=ro", uri=True) as banco:
        banco.row_factory = sqlite3.Row
        r = banco.execute("SELECT id,app,raw,text,failed,error,duration_ms,audio FROM history ORDER BY id DESC LIMIT 1").fetchone()
        return dict(r) if r else {"id": 0}


def foto(nome):
    caminho = saida / (nome + ".png")
    executar("grim", str(caminho))
    return caminho


def foco(destino):
    alvo = "foot" if destino == "foot" else "GTK Application"
    executar("swaymsg", f'[app_id="^{re.escape(alvo)}$"] focus')
    arvore = executar("swaymsg", "-t", "get_tree", "-r")
    atual = sp.check_output(["jq", "-r", "..|objects|select(.focused==true).app_id"],
                            input=arvore, text=True).strip()
    exigir(atual == alvo, f"foco em {atual}")


def som():
    sons = json.loads(executar("pactl", "-f", "json", "list", "sink-inputs"))
    return {s["properties"].get("application.name"): s["mute"] for s in sons}


def cpu_whisper():
    for arq in Path(f"/proc/{app.pid}/task").glob("*/stat"):
        try:
            colunas = arq.read_text().split()
        except FileNotFoundError:
            continue
        if colunas[1] == "(prosa-whisper)":
            return int(colunas[13]) + int(colunas[14])
    return 0


def ditar(nome, audio="curto", destino="foot", acao="colar", lento=False, mudo=False, folga=0):
    foco(destino)
    arquivo = Path(destino + ".txt")
    inicio = arquivo.stat().st_size if arquivo.exists() else 0
    anterior = item()["id"]
    executar(comandos, "start", "ditar")
    esperar(lambda: fase() == "recording", 3)
    pausa(.23)
    if mudo:
        registrar(durante=som())
        exigir(som().get("tocador") is True, "não silenciou")
    if nome.startswith("cauda-"):
        fluxos = json.loads(executar("pactl", "-f", "json", "list", "source-outputs"))
        for fluxo in fluxos:
            props = fluxo["properties"]
            if "cpal" in props.get("application.name", ""):
                registrar(captura=nome, latencia=props.get("node.latency"),
                          bloco=props.get("pulse.attr.fragsize"), formato=fluxo["sample_specification"])
    cpu_inicio = cpu_whisper()
    player = sp.Popen(["paplay", "--latency-msec=40", audio + ".wav"])
    try:
        if acao == "atalho":
            pausa(.6)
            executar(comandos, "start", "perguntar")
            executar(comandos, "stop", "perguntar")
            exigir(fase() == "recording", "segundo atalho encerrou")
        if audio in ("30s", "120s"):
            pausa(23)
            foto(nome + "-gravando")
        exigir(player.wait(timeout=140) == 0, "paplay falhou")
    finally:
        if player.poll() is None:
            player.terminate()
            player.wait()
    pausa(.12 + folga)
    if lento:
        exigir(sinal.exists() and trava.exists(), "abertura não interceptada")
    if audio in ("30s", "120s"):
        consumo = (cpu_whisper() - cpu_inicio) / os.sysconf("SC_CLK_TCK")
        registrar(gravando=nome, cpu_whisper_s=consumo)
    t = time.time_ns()
    if acao == "cancelar":
        executar(comandos, "cancel")
    else:
        executar(comandos, "stop", "ditar")
        if lento:
            pausa(.15)
            exigir(fase() == "processing", "não esperou pela abertura")
            trava.unlink()
        if acao == "processando":
            esperar(lambda: fase() == "processing", 2)
            executar(comandos, "cancel")
    esperar(lambda: fase() == "idle", 150)
    pausa(.25 if acao in ("colar", "atalho", "ia") else 1)
    atual = item()
    recebido = arquivo.read_bytes()[inicio:].decode() if arquivo.exists() else ""
    ms = round((arquivo.stat().st_mtime_ns - t) / 1e6) if recebido else None
    dados = dict(teste=nome, colado=recebido, ms=ms, item=atual if atual["id"] > anterior else None)
    if recebido and clipes[audio]:
        dados["wer"] = wer(clipes[audio], recebido)
    registrar(**dados)
    if not nome.startswith("mem-"):
        foto(nome)
    if acao in ("colar", "atalho", "ia"):
        exigir(atual["id"] > anterior and not atual["failed"], "sem sucesso no histórico")
        exigir(recebido and recebido == atual["text"], "colagem diferente do histórico")
        if acao == "ia":
            exigir(recebido == CORRECAO, "faltou revisão")
    else:
        exigir(not recebido, "colou indevidamente")
        if acao == "erro":
            exigir(atual["id"] > anterior and atual["failed"] and atual["error"], "sem mensagem")
            if audio in ("silencio", "ruido"):
                exigir(re.search("fala|som|microfone", atual["error"], re.I), "erro inesperado")
        if acao == "falha-ia":
            exigir(atual["id"] > anterior and atual["raw"] and atual["failed"], "perdeu o bruto")
    if audio in ("30s", "120s"):
        exigir(consumo > 0, "sem atividade do Whisper durante a gravação")
    if mudo:
        # O destino dispõe de um segundo para ler antes da restauração assíncrona.
        esperar(lambda: executar("wl-paste", "-n") == "anterior", 4)
        registrar(depois=som(), clipboard=executar("wl-paste", "-n"))
        exigir(som().get("tocador") is False and executar("wl-paste", "-n") == "anterior", "não restaurou")


CORRECAO = "Correção local confirmada."


class Servidor(http.server.BaseHTTPRequestHandler):
    falhar = False
    pedidos = 0
    resposta = CORRECAO
    corpo = ""

    def do_POST(self):
        corpo = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if self.path != "/v1/chat/completions" or not corpo.get("messages"):
            self.send_error(400)
            return
        Servidor.pedidos += 1
        Servidor.corpo = json.dumps(corpo["messages"], ensure_ascii=False)
        if Servidor.falhar:
            self.send_error(503)
            return
        resposta = json.dumps({"choices": [{"message": {"role": "assistant", "content": Servidor.resposta}}]}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(resposta)))
        self.end_headers()
        self.wfile.write(resposta)


def revisao(falhar):
    Servidor.falhar = falhar
    antes = Servidor.pedidos
    ditar("ia-erro" if falhar else "ia", audio="10s" if falhar else "curto",
          destino="gtk", acao="falha-ia" if falhar else "ia", folga=2.2 if falhar else 0)
    exigir(Servidor.pedidos > antes, "servidor local não recebeu pedido")


def curto():
    """A fala curta sai sem a IA, que está ligada e responderia outra coisa."""
    Servidor.falhar = False
    antes = Servidor.pedidos
    ditar("ia-curto", audio="curto", destino="gtk")
    exigir(Servidor.pedidos == antes, "mandou o texto curto para a IA")
    exigir(item()["raw"] == item()["text"] != CORRECAO, "mudou o texto curto")


def falar(nome, comando, destino):
    """Grava com qualquer comando de `start` e devolve o que chegou ao programa."""
    foco(destino)
    arquivo = Path(destino + ".txt")
    antes = arquivo.read_bytes() if arquivo.exists() else b""
    executar(comandos, "start", *comando)
    esperar(lambda: fase() == "recording", 3)
    pausa(.23)
    foto(nome + "-gravando")
    executar("paplay", "--latency-msec=40", "curto.wav")
    pausa(.12)
    executar(comandos, "stop")
    esperar(lambda: fase() == "idle", 60)
    pausa(1)
    foto(nome)
    depois = arquivo.read_bytes() if arquivo.exists() else b""
    # A entrada do GTK é regravada inteira; o terminal só acumula.
    recebido = depois[len(antes):].decode()
    registrar(teste=nome, colado=recebido, item=item())
    return recebido


def linhas(liga):
    """Várias linhas só entram no terminal quando a pessoa deixou."""
    Servidor.resposta = "Comprar:\n- pão\n- leite"
    recebido = falar(f"linhas-{liga}", ["ditar"], "foot")
    Servidor.resposta = CORRECAO
    exigir(item()["text"].count("\n") == 2, "o histórico perdeu as linhas")
    esperado = item()["text"] if liga else ""
    exigir(recebido.replace("\r", "\n") == esperado, "colagem errada no terminal")


def idioma():
    """O comando escolhe o idioma da tradução, entre os que estão em Ajustes."""
    recusa = sp.run([comandos, "start", "traduzir", "ja"], capture_output=True, text=True, timeout=6)
    exigir(recusa.returncode == 2 and fase() == "idle", "aceitou idioma fora da lista")
    for codigo, nome in (("es", "Spanish"), ("en", "English")):
        falar(f"idioma-{codigo}", ["traduzir", codigo], "foot")
        exigir(f"Target language: {nome} ({codigo})" in Servidor.corpo, f"não pediu {nome}")


def trocar_interface():
    """Trocar o idioma do Prosa recomeça a página da faixa, que volta a aparecer já traduzida."""
    executar(comandos, "show")
    pausa(1)
    executar("swaymsg", "fullscreen enable")
    clicar("troca-antes", "English")
    preferencias = perfil / "config.json"
    esperar(lambda: json.loads(preferencias.read_text())["interface"] == "en")
    pausa(2)
    texto = executar("tesseract", str(foto("troca-depois")), "stdout", "-l", "por", "--psm", "11")
    exigir("No account" in texto, "a janela não mudou de idioma")
    executar("swaymsg", "fullscreen disable")
    colado = falar("troca", ["ditar"], "foot")
    exigir(colado and colado == item()["text"], "não colou depois da troca")
    faixa = [r["text"] or "" for r in ler_tela(saida / "troca-gravando.png") if int(r["top"]) < 48]
    registrar(faixa=faixa)
    exigir({"Dictate", "Cancel"} <= set(faixa), "a faixa não apareceu em inglês")


def ler_tela(caminho, modo="11"):
    dados = executar("tesseract", str(caminho), "stdout", "-l", "por", "--psm", modo, "tsv")
    return csv.DictReader(dados.splitlines(), delimiter="\t", quoting=csv.QUOTE_NONE)


def parciais():
    referencia = set(re.findall(r"\w{4,}", refs["fl1937"].casefold()))
    reconhecidas = set()
    for destino in ("foot", "gtk"):
        for r in ler_tela(saida / f"{destino}-30s-gravando.png"):
            if int(r["top"]) < 48 and 270 <= int(r["left"]) < 720:
                reconhecidas.update(re.findall(r"\w{4,}", (r["text"] or "").casefold()))
    comuns = sorted(reconhecidas & referencia)
    registrar(palavras_na_faixa=comuns)
    exigir(len(comuns) >= 2, "não confirmei a prévia na faixa por OCR")


def clicar(nome, palavra):
    pausa(.65)
    tela = foto(nome)
    # Cada modo de leitura deixa passar alguma palavra que está na tela.
    for r in (r for modo in ("11", "3") for r in ler_tela(tela, modo)):
        # A faixa do erro também pode dizer “histórico” ou oferecer “Repetir”.
        if int(r["top"]) < 48:
            continue
        if palavra.casefold() in (r["text"] or "").casefold():
            x = int(r["left"]) + int(r["width"]) // 2
            y = int(r["top"]) + int(r["height"]) // 2
            executar("./clique", str(x), str(y))
            return
    raise RuntimeError(f"não encontrei {palavra} em {nome}")


def historico():
    antigo = item()
    exigir(antigo["failed"] and antigo["raw"], "sem falha para repetir")
    Servidor.falhar = False
    executar(comandos, "show")
    pausa(1)
    executar("swaymsg", "fullscreen enable")
    clicar("inicio", "Histórico")
    clicar("lista", "Buscar")
    executar("wtype", "-s", "150", "inexistentezz")
    pausa(.5)
    vazio = executar("tesseract", str(foto("sem-resultados")), "stdout", "-l", "por", "--psm", "11")
    exigir("nada encontrado" in vazio.lower(), "busca de controle não ficou vazia")
    executar("wtype", "-s", "150", "-M", "ctrl", "-k", "a", "-m", "ctrl", "GTK")
    pausa(.5)
    clicar("busca", "application")
    clicar("item", "Repetir")
    esperar(lambda: item()["text"] == CORRECAO and not item()["failed"], 30)
    exigir(item()["id"] == antigo["id"], "mudou de item")
    registrar(repetido=item())
    pausa(.4)
    foto("repetido")


def restaurar():
    abrir(mudo=True)
    tocador = sp.Popen(["paplay", "--client-name=tocador", "--raw", "/dev/zero"])
    try:
        esperar(lambda: som().get("tocador") is False)
        executar("wl-copy", "anterior")
        ditar("restaurar", mudo=True)
    finally:
        tocador.terminate()
        tocador.wait()


def reiniciar():
    erros = []
    for i in range(12):
        try:
            abrir(lento=i < 6)
            if i < 6:
                esperar(sinal.exists)
                executar(comandos, "quit")
                pausa(.15)
                trava.unlink()
                exigir(app.wait(timeout=10) == 0, f"saída {app.returncode}")
            fechar()
        except Exception as e:
            erros.append([i, str(e)])
            try:
                fechar()
            except Exception:
                pass
    registrar(aberturas=12, durante_abertura=6, erros=erros)
    exigir(not erros, str(erros))


def som_reiniciado():
    """O Prosa guarda uma conexão com o serviço de som, que pode reiniciar a qualquer momento."""
    abrir()
    ditar("antes-de-reiniciar-o-som")
    executar("pkill", "-x", "pipewire-pulse")
    pausa(1)
    sp.Popen(["pipewire-pulse"], stdout=log, stderr=log)
    esperar(lambda: sp.run(["pactl", "info"], capture_output=True).returncode == 0)
    fontes = executar("pactl", "list", "sources", "short")
    if "entrada" not in fontes:
        executar("pactl", "load-module", "module-null-sink", "sink_name=microfone")
        executar("pactl", "load-module", "module-remap-source", "master=microfone.monitor",
                 "source_name=entrada")
        pausa(.5)
    executar("pactl", "set-default-source", "entrada")
    executar("pactl", "set-default-sink", "microfone")
    ditar("depois-de-reiniciar-o-som")


def memoria():
    abrir()
    for i in range(31):
        if i:
            ditar(f"mem-{i}")
        status = Path(f"/proc/{app.pid}/status").read_text()
        abertos = len(os.listdir(f"/proc/{app.pid}/fd"))
        registrar(ditados=i, rss_kib=int(re.search(r"VmRSS:\s+(\d+)", status)[1]),
                  threads=int(re.search(r"Threads:\s+(\d+)", status)[1]), descritores=abertos,
                  clientes=executar("pactl", "list", "clients").count("cpal-pulseaudio"))
        # Os primeiros ditados ainda abrem o que fica guardado.
        if i == 5:
            base = abertos
    # A bandeja relê os microfones a cada 30 s.
    pausa(95)
    abertos = len(os.listdir(f"/proc/{app.pid}/fd"))
    registrar(parado_s=95, descritores=abertos)
    exigir(abertos <= base + 3, f"descritores: {base} no quinto ditado, {abertos} no fim")


def cauda():
    # Repete o mesmo trecho com silêncio extra, sem alterar a configuração de captura.
    duracoes = []
    for nome, folga in (("cauda-normal", 0), ("cauda-pausa", 2.2)):
        ditar(nome, folga=folga)
        with wave.open(str(perfil / "audio" / item()["audio"])) as f:
            duracoes.append(f.getnframes() / f.getframerate())
    registrar(wav_normal_s=duracoes[0], wav_pausa_s=duracoes[1])
    exigir(duracoes[0] + .25 >= duracoes[1], "o áudio guardado perdeu mais de 250 ms")


def formatos():
    # Microfones USB costumam informar 24 bits. O module-remap-source sempre informa float32le.
    falhos = []
    for formato, informado in (("U8", "u8"), ("S16LE", "s16le"), ("S24LE", "s24le"),
                               ("S24_32LE", "s24-32le"), ("S32LE", "s32le"), ("F32LE", "float32le")):
        nome = "formato-" + formato
        executar("pw-cli", "create-node", "adapter",
                 "{ factory.name=support.null-audio-sink media.class=Audio/Source/Virtual "
                 f"object.linger=true node.name={nome} audio.format={formato} audio.rate=48000 "
                 "audio.position=[MONO] }")
        try:
            pausa(.5)
            executar("pw-link", "microfone:monitor_FL", nome + ":input_MONO")
            executar("pactl", "set-default-source", nome)
            fontes = json.loads(executar("pactl", "-f", "json", "list", "sources"))
            visto = [f["sample_specification"] for f in fontes if f["name"] == nome]
            registrar(fonte=nome, formato=visto)
            exigir(visto == [informado + " 1ch 48000Hz"], "o microfone virtual não tem o formato pedido")
            ditar(nome)
        except Exception as erro:
            registrar(formato=formato, erro=str(erro))
            foto(nome)
            falhos.append(formato)
            executar(comandos, "cancel")
        finally:
            executar("pactl", "set-default-source", "entrada")
            executar("pw-cli", "destroy", nome)
    exigir(not falhos, "sem ditado em " + ", ".join(falhos))


def modelo_invalido(modo):
    abrir(modo)
    ditar(modo, acao="erro")
    exigir("modelo" in item()["error"].lower(), "não indicou problema no modelo")
    fechar()


def vulkan(presente):
    exigir(Path("/usr/lib/libvulkan.so.1").exists() == presente, "carregador incorreto")
    exigir(not Path("/dev/dri").exists(), "placa exposta")
    abrir()
    ditar("sem-placa" if presente else "sem-vulkan")
    fechar()


def principal():
    abrir(lento=True)
    caso("abertura", ditar, "abertura", lento=True)
    for audio in clipes:
        if not clipes[audio]:
            caso(audio, ditar, audio, audio, acao="erro")
            continue
        for destino in ("foot", "gtk"):
            nome = destino + "-" + audio
            caso(nome, ditar, nome, audio, destino)
    caso("parciais", parciais)
    for acao in ("cancelar", "processando", "atalho", "rapido-1", "rapido-2"):
        caso(acao, ditar, acao, acao="colar" if acao.startswith("rapido") else acao)
    caso("cauda", cauda)
    caso("formatos", formatos)
    for modo in ("ausente", "danificado"):
        caso(modo, modelo_invalido, modo)
    caso("restaurar", restaurar)
    caso("sem-placa", vulkan, True)
    with http.server.HTTPServer(("127.0.0.1", 18765), Servidor) as servidor:
        threading.Thread(target=servidor.serve_forever, daemon=True).start()
        abrir("ia")
        caso("ia", revisao, False)
        caso("ia-erro", revisao, True)
        caso("historico", historico)
        abrir("ia-curto")
        caso("ia-curto", curto)
        servidor.shutdown()
    recentes()


def recentes():
    with http.server.HTTPServer(("127.0.0.1", 18765), Servidor) as servidor:
        threading.Thread(target=servidor.serve_forever, daemon=True).start()
        abrir("ia", indicator="glow", translate_targets=["en", "es"])
        caso("linhas-no-cartao", linhas, False)
        caso("idioma", idioma)
        abrir("ia", terminal_lines=True)
        caso("linhas-coladas", linhas, True)
        servidor.shutdown()
    # As boas-vindas mostram os idiomas logo no alto.
    abrir(onboarded=False)
    caso("trocar-interface", trocar_interface)
    fechar()
    caso("reiniciar", reiniciar)
    caso("som-reiniciado", som_reiniciado)
    caso("memoria", memoria)


if __name__ == "__main__":
    preparar()
    registrar(etapa=sys.argv[1], modelo=motor, clipes=clipes)
    try:
        if sys.argv[1] == "principal":
            principal()
        elif sys.argv[1] == "recentes":
            recentes()
        elif sys.argv[1] == "formatos":
            abrir()
            caso("formatos", formatos)
        else:
            caso("sem-vulkan", vulkan, False)
    finally:
        fechar()
    sys.exit(bool(falhas))
