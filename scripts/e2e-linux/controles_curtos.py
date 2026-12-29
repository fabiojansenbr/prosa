"""Ensaio opcional no macOS. Gera WAVs temporários sem abrir o microfone."""
import argparse
import array
from hashlib import sha256
import json
import math
from pathlib import Path
import random
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
import wave

TAXA = 16000
FRASES = (
    "Aline chegou.", "Ligue para o César.", "Mande o convite à Neide.", "O Flávio confirmou.",
    "Sete de maio.", "Até vinte de junho.", "Na quinta pela manhã.", "Marque para doze de outubro.",
    "Quarenta e dois.", "Faltam três minutos.", "Duas caixas de leite.", "Pague nove reais.",
    "Obrigado.", "Estou a caminho.", "Feche a janela.", "O café esfriou.",
)


def sem_fala():
    rng = random.Random(20261229)
    for i, segundos in enumerate((.65, 1.25, 2.5, 4.5)):
        n = round(segundos * TAXA)
        yield "silencio", [0] * n
        estalos = [0] * n
        for j in range(i + 1):
            pos = round(n * (j + 1) / (i + 2))
            pico = rng.randrange(7000, 24500)
            for k in range(160):
                estalos[pos + k] = pico * math.exp(-k / 18) * math.cos((j + 1) * k * .94)
        yield "estalos", estalos
        yield "baixo", [rng.gauss(0, (27, 56, 93, 173)[i]) for _ in range(n)]
        variavel = []
        for j in range(n):
            fase = 2 * math.pi * (j / TAXA) * (1.6, 2.4, 3.2, 1.15)[i]
            ganho = 37 + (1200, 1900, 950, 1770)[i] * (.5 - .5 * math.cos(fase)) ** 2
            variavel.append(rng.gauss(0, 1) * ganho)
        yield "variavel", variavel


def amostras(pasta):
    for i, (tipo, valores) in enumerate(sem_fala()):
        yield f"{tipo}{1+i//4:02}", "", valores
    for i, frase in enumerate(FRASES):
        ritmo = (175, 150, 190, 165)[(i + i // 4) % 4]
        original = pasta / f"{i}.aiff"
        convertido = pasta / f"{i}.wav"
        subprocess.run(["say", "-v", "Luciana", "-r", str(ritmo), "-o", original, frase],
                       check=True, timeout=12)
        subprocess.run(["afconvert", "-f", "WAVE", "-d", "LEI16@16000", "-c", "1",
                        original, convertido], check=True, timeout=12)
        with wave.open(str(convertido)) as entrada:
            if entrada.getparams()[:3] != (1, 2, TAXA):
                raise ValueError("Formato de voz inválido")
            pcm = array.array("h", entrada.readframes(entrada.getnframes()))
            if sys.byteorder == "big":
                pcm.byteswap()
            if len(pcm) != entrada.getnframes() or max(map(abs, pcm)) <= 2000:
                raise ValueError("Síntese de voz incompleta ou sem sinal suficiente")
        yield f"fala{i+1:02}", frase, pcm


def gerar(pasta):
    casos = []
    for nome, ref, valores in amostras(pasta):
        caminho = pasta / f"{nome}.wav"
        pcm = array.array("h", map(round, valores))
        if not 0 < len(pcm) <= 5 * TAXA:
            raise ValueError("Duração fora do intervalo")
        if sys.byteorder == "big":
            pcm.byteswap()
        with wave.open(str(caminho), "wb") as saida:
            saida.setparams((1, 2, TAXA, 0, "NONE", ""))
            saida.writeframes(pcm.tobytes())
        casos.append((caminho, ref, sha256(caminho.read_bytes()).hexdigest()))
    if len(set(h for _, _, h in casos)) != 32:
        raise ValueError("Lote incompleto ou repetido")
    return casos


def avaliar(exe, modelo, casos):
    metricas = runpy.run_path(str(Path(__file__).resolve().parents[1] / "avaliar-precisao.py"))
    caminhos = [p for p, _, _ in casos]
    processo = subprocess.run([exe, modelo, *caminhos], stdout=subprocess.PIPE,
                              text=True, check=True)
    textos = metricas["align"](caminhos, list(map(json.loads, processo.stdout.splitlines())))
    falsos, vazios, erros = [], [], []
    for (p, ref, _), texto in zip(casos, textos, strict=True):
        if ref:
            erros.append(metricas["errors"](ref, texto))
            if not texto:
                vazios.append(p.stem)
        elif texto:
            falsos.append(p.stem)
    return dict(falsos_positivos=falsos, falas_vazias=vazios, frases_corretas=erros.count(0),
                erros=sum(erros), palavras=sum(len(metricas["words"](f)) for f in FRASES))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("avaliador", type=Path)
    parser.add_argument("modelos", type=Path, nargs="+")
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        lote = gerar(Path(tmp))
        medir = [dict(modelo=m.name, **avaliar(args.avaliador, m, lote)) for m in args.modelos]
        print(json.dumps(dict(sha256={p.stem: h for p, _, h in lote}, resultados=medir),
                         indent=2, ensure_ascii=False))
        sys.exit(int(any(r["falsos_positivos"] for r in medir)))
