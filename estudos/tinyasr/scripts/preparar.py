"""Prepara os áudios do estudo a partir do conjunto de teste do FLEURS (Google, CC BY 4.0).

    python3 preparar.py PASTA_FLEURS PASTA_SAIDA
    python3 preparar.py --vozes PASTA_COMMON_VOICE PASTA_SAIDA

PASTA_FLEURS tem `pt_br/`, `en_us/` e `es_419/`, cada uma com `test.tsv` e a pasta `test/` extraída
de `audio/test.tar.gz` (https://huggingface.co/datasets/google/fleurs, pasta `data/`).

Escreve em PASTA_SAIDA, sempre em WAV de 16 kHz, mono, 16 bits:

- `pt/`, `en/`, `es/` e os manifestos `pt.tsv`, `en.tsv`, `es.tsv` (arquivo, referência). Português
  inteiro; inglês e espanhol com 300 falas sorteadas. As falas abaixo de -40 dBFS são amplificadas
  para -25 dBFS (ver `louder`).
- `pt-ruido/` e `pt-ruido.tsv`: 200 falas em português com ruído gaussiano a 15 dB do RMS da fala.
- `continuo.wav` e `continuo.tsv`: cerca de seis minutos de falas em português emendadas com
  pausas de 0,3 a 3 s, com o começo e o fim de cada fala, para o ensaio ao vivo.
- `curtas.lista`: as 40 primeiras falas em português de até 9 s, para o ensaio de ditado.
- `*.lista`: um caminho por linha, para a opção `--lista` da bancada.

A seleção usa uma semente fixa: a mesma entrada dá os mesmos arquivos.

A segunda forma escreve `cv.tsv` e `cv.lista` com as 20 gravações do Common Voice que
`scripts/amostras-precisao.py` baixa (rode-o antes, em PASTA_COMMON_VOICE) e as quatro falas de
`crates/prosa-local/tests/audio/`, as mesmas vozes de docs/evidencias/002-avaliacao.md.
"""
from array import array
from pathlib import Path
import csv
import math
import random
import re
import struct
import sys
import wave

RATE = 16_000
FRAME = RATE // 50
QUIET = 10 ** (-40 / 20)
LANGUAGES = {"pt": ("pt_br", None), "en": ("en_us", 300), "es": ("es_419", 300)}


def read_float_wav(path):
    """Amostras de um WAV de 16 kHz mono em ponto flutuante de 32 bits ou inteiro de 16."""
    data = path.read_bytes()
    if data[:4] != b"RIFF" or data[8:12] != b"WAVE":
        raise ValueError(f"{path}: não é WAV")
    at, kind = 12, None
    while at + 8 <= len(data):
        size = struct.unpack_from("<I", data, at + 4)[0]
        body = data[at + 8:at + 8 + size]
        if data[at:at + 4] == b"fmt ":
            tag, channels, rate, _, _, bits = struct.unpack_from("<HHIIHH", body)
            if channels != 1 or rate != RATE or (tag, bits) not in ((3, 32), (1, 16)):
                raise ValueError(f"{path}: formato inesperado {tag} {channels} {rate} {bits}")
            kind = "f" if tag == 3 else "h"
        elif data[at:at + 4] == b"data":
            samples = array(kind)
            samples.frombytes(body[:len(body) // samples.itemsize * samples.itemsize])
            return [s / 32768 for s in samples] if kind == "h" else list(samples)
        at += 8 + size + size % 2
    raise ValueError(f"{path}: sem áudio")


def write_wav(path, samples):
    pcm = array("h", (max(-32768, min(32767, round(s * 32767))) for s in samples))
    with wave.open(str(path), "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(RATE)
        out.writeframes(pcm.tobytes())


def rms(samples):
    return math.sqrt(sum(s * s for s in samples) / max(1, len(samples)))


def louder(samples):
    """Fala gravada baixo demais sobe para -25 dBFS, sem cortar picos; as outras ficam como estão.

    Boa parte do inglês do FLEURS está perto de -60 dBFS, onde o Prosa ouve silêncio. Um microfone
    de verdade não entrega esse nível. O ganho é aplicado no original em ponto flutuante.
    """
    level = rms(samples)
    if not 0 < level < QUIET:
        return samples
    gain = min(10 ** (-25 / 20) / level, 0.98 / max(abs(s) for s in samples))
    return [s * gain for s in samples]


def speech_span(samples):
    """Primeira e última amostra com volume de fala: três blocos de 20 ms seguidos acima do limiar."""
    levels = [rms(samples[i:i + FRAME]) for i in range(0, len(samples), FRAME)]
    voice = sorted(levels)[(len(levels) - 1) * 95 // 100] * 0.08
    loud = [i for i in range(len(levels) - 2) if all(l >= voice for l in levels[i:i + 3])]
    if not loud:
        return 0, len(samples)
    return loud[0] * FRAME, min(len(samples), (loud[-1] + 3) * FRAME)


def rows(folder):
    """Linhas do test.tsv com áudio presente. Colunas: id, arquivo, texto, texto normalizado, ..."""
    with (folder / "test.tsv").open(encoding="utf-8", newline="") as source:
        for row in csv.reader(source, delimiter="\t", quoting=csv.QUOTE_NONE):
            if len(row) >= 4 and (folder / "test" / row[1]).is_file():
                yield row


def main(source, target):
    target.mkdir(parents=True, exist_ok=True)
    portuguese = []
    for code, (name, limit) in LANGUAGES.items():
        chosen = sorted(rows(source / name), key=lambda r: r[1])
        if limit:
            chosen = random.Random(2026).sample(chosen, limit)
        (target / code).mkdir(exist_ok=True)
        with (target / f"{code}.tsv").open("w", encoding="utf-8", newline="") as manifest:
            write = csv.writer(manifest, delimiter="\t", lineterminator="\n", quoting=csv.QUOTE_NONE, quotechar=None).writerow
            for row in chosen:
                samples = louder(read_float_wav(source / name / "test" / row[1]))
                path = target / code / row[1]
                write_wav(path, samples)
                write([path, row[2].strip()])
                if code == "pt":
                    portuguese.append((path, row[2].strip(), row[0], samples))
        paths = [str(target / code / row[1]) for row in chosen]
        (target / f"{code}.lista").write_text("\n".join(paths) + "\n", encoding="utf-8")
        if code == "pt":
            short = [str(p[0]) for p in portuguese if len(p[3]) <= 9 * RATE][:40]
            (target / "curtas.lista").write_text("\n".join(short) + "\n", encoding="utf-8")
        print(code, len(chosen), "falas")

    # Ruído: 15 dB abaixo do RMS do arquivo todo, como em docs/evidencias/002-avaliacao.md.
    noise = random.Random(15)
    noisy = noise.sample(portuguese, 200)
    (target / "pt-ruido").mkdir(exist_ok=True)
    with (target / "pt-ruido.tsv").open("w", encoding="utf-8", newline="") as manifest:
        write = csv.writer(manifest, delimiter="\t", lineterminator="\n", quoting=csv.QUOTE_NONE, quotechar=None).writerow
        paths = []
        for path, reference, _, samples in noisy:
            sigma = rms(samples) / 10 ** (15 / 20)
            out = target / "pt-ruido" / path.name
            write_wav(out, [s + noise.gauss(0, sigma) for s in samples])
            write([out, reference])
            paths.append(str(out))
    (target / "pt-ruido.lista").write_text("\n".join(paths) + "\n", encoding="utf-8")

    # Contínuo: uma fala por frase do FLEURS, de 4 a 15 s, até passar de seis minutos.
    order = random.Random(360)
    pool = [p for p in portuguese if 4 * RATE <= len(p[3]) <= 15 * RATE]
    order.shuffle(pool)
    stream, marks, seen = [], [], set()
    floor = lambda n: [order.gauss(0, 1e-4) for _ in range(n)]
    stream += floor(RATE)
    for path, reference, sentence, samples in pool:
        if sentence in seen:
            continue
        seen.add(sentence)
        first, last = speech_span(samples)
        marks.append(((len(stream) + first) / RATE, (len(stream) + last) / RATE, reference, path.name))
        stream += samples
        stream += floor(round(order.uniform(0.3, 3.0) * RATE))
        if len(stream) > 360 * RATE:
            break
    write_wav(target / "continuo.wav", stream)
    with (target / "continuo.tsv").open("w", encoding="utf-8", newline="") as manifest:
        write = csv.writer(manifest, delimiter="\t", lineterminator="\n", quoting=csv.QUOTE_NONE, quotechar=None).writerow
        for start, end, reference, name in marks:
            write([f"{start:.2f}", f"{end:.2f}", reference, name])
    print("contínuo", len(marks), "falas,", round(len(stream) / RATE), "s")


def voices(source, target):
    tests = Path(__file__).resolve().parents[3] / "crates/prosa-local/tests"
    said = (tests / "modelo.rs").read_text(encoding="utf-8").split("const SAID:")[1].split("];")[0]
    rows = list(zip(sorted((tests / "audio").glob("fala*.wav")), re.findall(r'"(.*?)"', said), strict=True))
    with (source / "manifest.tsv").open(encoding="utf-8", newline="") as manifest:
        for row in csv.DictReader(manifest, delimiter="\t", quoting=csv.QUOTE_NONE):
            rows.append((source / row["arquivo"], row["referencia"]))
    target.mkdir(parents=True, exist_ok=True)
    (target / "cv.tsv").write_text("".join(f"{path}\t{reference}\n" for path, reference in rows), encoding="utf-8")
    (target / "cv.lista").write_text("".join(f"{path}\n" for path, _ in rows), encoding="utf-8")
    print("vozes", len(rows), "falas")


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "--vozes":
        voices(Path(sys.argv[2]), Path(sys.argv[3]))
    elif len(sys.argv) == 3:
        main(Path(sys.argv[1]), Path(sys.argv[2]))
    else:
        sys.exit(__doc__)
