"""Repete um lote em processos separados e verifica a saída normal do avaliador."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess


def conferir(avaliador, modelo, arquivos, rodadas, limite):
    anterior = None
    for i in range(1, rodadas + 1):
        # Um processo pode imprimir até a última linha e cair ao liberar a placa.
        # Espere o encerramento antes de aceitar qualquer resultado do lote.
        lote = subprocess.run([avaliador, modelo, "--backend", "vulkan", *arquivos],
                              capture_output=True, text=True, timeout=limite)
        if lote.returncode:
            raise SystemExit(f"Rodada {i}: saída {lote.returncode} após "
                             f"{len(lote.stdout.splitlines())} linhas")
        prefixo = "Dispositivo em uso "
        placas = [s.removeprefix(prefixo) for s in lote.stderr.splitlines() if s.startswith(prefixo)]
        if len(placas) != 1 or not placas[0].startswith("vulkan:") or not placas[0][7:].strip():
            raise ValueError("Não foi possível confirmar uma única placa Vulkan")
        linhas = list(map(json.loads, lote.stdout.splitlines()))
        if [r["arquivo"] for r in linhas] != [str(p) for p in arquivos]:
            raise ValueError("Arquivos ausentes, extras ou fora de ordem")
        textos = [r["texto"] for r in linhas]
        if not all(isinstance(texto, str) for texto in textos):
            raise ValueError("Texto ausente ou inválido")
        dados = json.dumps(textos, ensure_ascii=False, separators=(",", ":")).encode()
        atual = placas[0], sha256(dados).hexdigest()
        print(i, len(textos), *atual, flush=True)
        if anterior is not None and anterior != atual:
            raise SystemExit(f"Rodada {i}: mudou o dispositivo ou o texto")
        anterior = atual


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("avaliador", type=Path)
    parser.add_argument("modelo", type=Path)
    parser.add_argument("arquivos", type=Path, nargs="+")
    parser.add_argument("--rodadas", type=int, default=12)
    parser.add_argument("--limite", type=int, default=180, help="Segundos por processo")
    args = parser.parse_args()
    if args.rodadas < 2 or args.limite < 1:
        parser.error("Use pelo menos duas rodadas e um limite positivo")
    conferir(args.avaliador.resolve(strict=True), args.modelo, args.arquivos,
             args.rodadas, args.limite)
