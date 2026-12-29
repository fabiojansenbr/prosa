#!/usr/bin/env python3
"""Compara duas compilações do teste primeiro_ditado em processos Unix separados."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import resource
from statistics import median
import subprocess


def cpu():
    r = resource.getrusage(resource.RUSAGE_CHILDREN)
    return r.ru_utime + r.ru_stime


def milissegundos(valor):
    medida = re.fullmatch(r"(\d+(?:\.\d+)?)(s|ms|µs|ns)", valor)
    if not medida:
        raise ValueError(valor)
    return float(medida[1]) * {"s": 1000, "ms": 1, "µs": 0.001, "ns": 0.000001}[medida[2]]


def medir(binario, modelo):
    inicio = cpu()
    p = subprocess.run(
        [binario.resolve(), "--ignored", "--exact",
         "reserva_durante_abertura_preserva_primeiro_ditado", "--nocapture"],
        env={**os.environ, "PROSA_TEST_MODEL": str(modelo.resolve())},
        capture_output=True, text=True, timeout=240,
    )
    gasto = cpu() - inicio
    resultado = re.search(
        r'^abertura=(\S+), até o primeiro texto=(\S+), texto="(.+)"$',
        p.stderr, re.MULTILINE,
    )
    if p.returncode or not resultado or "1 passed; 0 failed" not in p.stdout:
        raise RuntimeError(p.stderr + p.stdout)
    texto = resultado[3]
    return dict(
        abertura_ms=round(milissegundos(resultado[1]), 3),
        primeiro_texto_ms=round(milissegundos(resultado[2]), 3),
        cpu_processo_ms=round(gasto * 1000, 3),
        texto=texto,
        referencia_exata_sem_pontuacao=(
            " ".join(re.findall(r"\w+", texto.lower())) ==
            "a sicília é a maior ilha do mar mediterrâneo"
        ),
    )


def comparar(antes, depois, modelo):
    binarios = {"A": antes, "B": depois}
    rodadas = []
    for i, modo in enumerate("ABBABAAB", 1):
        rodadas.append(dict(rodada=i, modo=modo, **medir(binarios[modo], modelo)))
    tempos = ("abertura_ms", "primeiro_texto_ms", "cpu_processo_ms")
    medianas = {
        modo: {k: median(r[k] for r in rodadas if r["modo"] == modo) for k in tempos}
        for modo in binarios
    }
    return dict(
        sha256={k: hashlib.sha256(b.read_bytes()).hexdigest() for k, b in binarios.items()},
        modelo=modelo.name,
        rodadas=rodadas,
        medianas_ms=medianas,
        textos_identicos=len({r["texto"] for r in rodadas}) == 1,
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("antes", type=Path)
    parser.add_argument("depois", type=Path)
    parser.add_argument("modelo", type=Path)
    args = parser.parse_args()
    resultado = comparar(args.antes, args.depois, args.modelo)
    print(json.dumps(resultado, ensure_ascii=False, indent=2))
    if not resultado["textos_identicos"]:
        raise SystemExit("As transcrições divergiram")
