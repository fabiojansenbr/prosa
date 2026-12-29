"""Três áudios de 30 s sem fala, para ver se o motor escreve o que ninguém disse.

    python3 sem-fala.py PASTA_SAIDA

- `sem-fala/silencio.wav`: silêncio digital.
- `sem-fala/ruido.wav`: ruído branco a -30 dBFS, como um ventilador perto do microfone.
- `sem-fala/avisos.wav`: os sons de aviso do macOS (/System/Library/Sounds), um a cada 2 s,
  como chegam ao Assistente quando ele ouve a saída do sistema. Precisa do ffmpeg.
"""
from array import array
from pathlib import Path
import random
import subprocess
import sys
import wave

RATE = 16_000


def write(path, samples):
    with wave.open(str(path), "wb") as out:
        out.setparams((1, 2, RATE, 0, "NONE", ""))
        out.writeframes(array("h", samples).tobytes())


def main(target):
    folder = target / "sem-fala"
    folder.mkdir(parents=True, exist_ok=True)
    write(folder / "silencio.wav", [0] * (30 * RATE))
    chance = random.Random(30)
    sigma = 32767 * 10 ** (-30 / 20)
    write(folder / "ruido.wav", [max(-32768, min(32767, round(chance.gauss(0, sigma)))) for _ in range(30 * RATE)])
    sounds = sorted(Path("/System/Library/Sounds").glob("*.aiff"))
    mix = [0] * (30 * RATE)
    for number, sound in enumerate(sounds[:14]):
        raw = subprocess.run(["ffmpeg", "-v", "error", "-i", sound, "-ar", str(RATE), "-ac", "1", "-f", "s16le", "-"],
                             check=True, capture_output=True).stdout
        samples = array("h")
        samples.frombytes(raw[:len(raw) // 2 * 2])
        start = (1 + 2 * number) * RATE
        for i, s in enumerate(samples[:2 * RATE]):
            mix[start + i] = s
    write(folder / "avisos.wav", mix)
    print(len(sounds[:14]), "avisos")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(Path(sys.argv[1]))
