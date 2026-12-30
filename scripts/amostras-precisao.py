"""Baixa 20 amostras CC0 do Common Voice em português e verifica a revisão e os falantes.

Requer Python 3.9+, curl e ffmpeg. Executar em uma pasta vazia.
Os grupos são regiões associadas aos rótulos de sotaque autodeclarado, não estimativas da população.
"""
from base64 import b64decode
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
import csv
import json
import subprocess
import wave
import time

DATASET = "MatheusMarquesEiras/mozilla-common-voice-converted-to-parquet-pt"
REVISION = "909d996a2a84784f1eae8da8a8329f7539a1f43a"
EXPECTED_SHA256 = "b04942c003c4d3482dec7bb82e8db9710069de9959dd3d3332bdfab533201a2b"
GROUPS = {
    "BR-Nordeste": [7518, 8318, 9330, 9506],
    "BR-Sudeste": [7724, 8763, 9393, 9440],
    "BR-Sul": [8040, 8481, 9226, 9353],
    "BR-Norte": [8971, 9292, 9434, 9452],
    "PT-Portugal": [7712, 9023, 9493, 9504],
}

def get_json(url):
    time.sleep(2)  # Evitar rajadas de consultas ao serviço de dados.
    return json.loads(subprocess.check_output([
        "curl", "--fail", "--silent", "--show-error", "--location",
        "--max-time", "30", "--retry", "3", "--retry-max-time", "180", url,
    ]))

def prepare():
    directory = Path.cwd()
    if any((directory / f).exists() for f in ["manifest.tsv", "origem.tsv", *[f"cv{i}.wav" for group in GROUPS.values() for i in group]]):
        raise FileExistsError("Escolha uma pasta de saída vazia.")
    metadata = get_json(f"https://huggingface.co/api/datasets/{DATASET}")
    if metadata["sha"] != REVISION or metadata["cardData"]["license"] != "cc0-1.0":
        raise ValueError("Verifique a revisão e a licença do conjunto antes de continuar.")
    speakers, references = set(), set()
    ordered = []
    with TemporaryDirectory(dir=directory) as stage:
        out = Path(stage)
        with (out / "manifest.tsv").open("w", newline="", encoding="utf-8") as mf, (out / "origem.tsv").open("w", newline="", encoding="utf-8") as info:
            write = csv.writer(mf, delimiter="\t", lineterminator="\n").writerow
            record = csv.writer(info, delimiter="\t", lineterminator="\n").writerow
            write(["id","grupo","referencia","arquivo","fonte"])
            record(["id","sotaque_declarado","segundos","mp3_sha256","wav_sha256"])
            for group, indices in GROUPS.items():
                for key in indices:
                    url = f"https://datasets-server.huggingface.co/rows?dataset={DATASET}&config=default&split=test&offset={key}&length=1"
                    rec, = get_json(url)["rows"]
                    row = rec["row"]
                    client = row["client_id"]
                    ref = row["sentence"].strip()
                    if (rec["row_idx"] != key or not client or client in speakers or
                            not ref or ref in references or not row["accent"] or
                            row["down_votes"] != 0 or row["up_votes"] < 2 or
                            row["locale"] != "pt" or rec.get("truncated_cells")):
                        raise ValueError(f"Amostra inválida em test/{key}")
                    speakers.add(client)
                    references.add(ref)
                    mp3 = b64decode(row["audio_bytes"], validate=True)
                    name = f"cv{key}"
                    wav = out / f"{name}.wav"
                    subprocess.run(["ffmpeg", "-loglevel", "error", "-nostdin", "-i", "pipe:0", "-map_metadata", "-1", "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le", str(wav)], input=mp3, check=True)
                    with wave.open(str(wav)) as f:
                        if (f.getnchannels(), f.getsampwidth(), f.getframerate()) != (1,2,16000) or f.getnframes() == 0:
                            raise ValueError(f"WAV inválido em test/{key}")
                        duration = f.getnframes() / 16000
                    ordered.append((name, group, ref, row["accent"], sha256(mp3).hexdigest()))
                    write([name,group,ref,wav.name,url])
                    record([name,row["accent"],duration,sha256(mp3).hexdigest(),sha256(wav.read_bytes()).hexdigest()])
                    print(group, key, row["accent"], round(duration, 2), flush=True)
        encoded = json.dumps(ordered, ensure_ascii=False, separators=(",", ":")).encode()
        if sha256(encoded).hexdigest() != EXPECTED_SHA256:
            raise ValueError("Áudio, grupo, referência ou sotaque divergente da amostra original.")
        for f in out.iterdir():
            f.rename(directory / f.name)

if __name__ == "__main__":
    prepare()
