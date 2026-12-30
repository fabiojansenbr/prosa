"""Compara o texto exato de Repetir em CPU e GPU nos quatro WAVs públicos."""
import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import wave

AUDIO = Path(__file__).resolve().parents[1] / "crates/prosa-local/tests/audio"


def conferir(dispositivo, arquivos, saida, diagnostico):
    prefixo = "Dispositivo em uso "
    ids = [linha.removeprefix(prefixo) for linha in diagnostico.splitlines()
           if linha.startswith(prefixo)]
    if len(ids) != 1 or ids[0].partition(":")[0] != dispositivo:
        raise ValueError(f"Dispositivo não confirmado para {dispositivo}")
    if (dispositivo == "cpu" and ids[0] != "cpu") or (
            dispositivo != "cpu" and not ids[0].partition(":")[2].strip()):
        raise ValueError(f"Identificação inválida para {dispositivo}")
    dados = [json.loads(linha) for linha in saida.splitlines()]
    if [linha["arquivo"] for linha in dados] != list(map(str, arquivos)):
        raise ValueError("Lote incompleto ou fora de ordem")
    textos = [linha["texto"] for linha in dados]
    if not all(isinstance(t, str) and t.strip() for t in textos[:-2]):
        raise ValueError("Uma fala não produziu texto")
    if textos[-2] != "" or textos[-1] != textos[0]:
        raise ValueError("Texto sobre silêncio ou repetição instável")
    return ids[0], textos[:-2]


def comparar(avaliador, modelo, gpu):
    with TemporaryDirectory() as pasta:
        silencio = Path(pasta) / "silencio.wav"
        with wave.open(str(silencio), "wb") as wav:
            wav.setparams((1, 2, 16000, 0, "NONE", ""))
            wav.writeframes(bytes(64000))
        falas = [AUDIO / f"fala{i}.wav" for i in range(1, 5)]
        arquivos = [*falas, silencio, falas[0]]
        resultados = []
        for dispositivo in ("cpu", gpu):
            lote = subprocess.run(
                [avaliador, modelo, "--backend", dispositivo, "--repetir", *arquivos],
                capture_output=True, encoding="utf-8", timeout=240, check=True)
            nome, textos = conferir(dispositivo, arquivos, lote.stdout, lote.stderr)
            print(nome, "— silêncio e repetição conferidos")
            resultados.append(textos)
        diferentes = [f.name for f, a, b in zip(falas, *resultados, strict=True) if a != b]
        if diferentes:
            raise SystemExit("Repetir divergiu em " + ", ".join(diferentes))
        print("Texto idêntico nas quatro falas, incluindo pontuação e números.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("avaliador", type=Path)
    parser.add_argument("modelo", type=Path)
    parser.add_argument("gpu", choices=["metal", "vulkan", "cuda"])
    args = parser.parse_args()
    comparar(args.avaliador.resolve(strict=True), args.modelo.resolve(strict=True), args.gpu)
