"""Sintetiza as 14 frases de nomes e termos técnicos de scripts/avaliar-precisao.py.

    python3 termos.py PASTA_SAIDA

Usa as vozes Luciana e Joana do macOS (`say`) e o ffmpeg. Escreve `termos/`, `termos.tsv`
(arquivo, referência, termo esperado), `termos.lista` e `termos.palavras` (o dicionário: os dez
termos, que concorrem em todos os áudios). Voz sintética não substitui gente falando: serve para
ver se o dicionário muda o texto.
"""
from pathlib import Path
import subprocess
import sys

CASES = [
    ("Mande o relatório para Sara.", "Sara"),
    ("Mande o relatório para Lara.", "Lara"),
    ("A reunião é com Marina.", "Marina"),
    ("A reunião é com Mariana.", "Mariana"),
    ("Avise o Bruno.", "Bruno"),
    ("Avise o Breno.", "Breno"),
    ("Publique no GitHub.", "GitHub"),
    ("Atualize o Kubernetes.", "Kubernetes"),
    ("Confira o banco PostgreSQL.", "PostgreSQL"),
    ("Reinicie o Docker.", "Docker"),
    ("Pode enviar.", ""),
    ("Amanhã cedo.", ""),
    ("Muito obrigado.", ""),
    ("Sim.", ""),
]
VOICES = ["Luciana", "Joana"]


def main(target):
    folder = target / "termos"
    folder.mkdir(parents=True, exist_ok=True)
    rows = []
    for voice in VOICES:
        for number, (reference, term) in enumerate(CASES, 1):
            wav = folder / f"{number:02}-{voice.lower()}.wav"
            aiff = wav.with_suffix(".aiff")
            subprocess.run(["say", "-v", voice, "-o", aiff, reference], check=True)
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", aiff, "-ar", "16000", "-ac", "1",
                            "-c:a", "pcm_s16le", wav], check=True)
            aiff.unlink()
            rows.append((str(wav), reference, term))
    (target / "termos.tsv").write_text("".join("\t".join(r) + "\n" for r in rows), encoding="utf-8")
    (target / "termos.lista").write_text("".join(r[0] + "\n" for r in rows), encoding="utf-8")
    terms = [term for _, term in CASES if term]
    (target / "termos.palavras").write_text(", ".join(terms) + "\n", encoding="utf-8")
    print(len(rows), "falas")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(Path(sys.argv[1]))
