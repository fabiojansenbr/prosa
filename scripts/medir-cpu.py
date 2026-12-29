#!/usr/bin/env python3
"""Compara a CPU do avaliador de WAVs em Unix com o mesmo áudio e modelo."""
import argparse
import hashlib
import json
from pathlib import Path
import resource
import statistics
import subprocess
import tempfile
import wave

AUDIO = Path(__file__).resolve().parents[1] / "crates/prosa-local/tests/audio"


def sample(path):
    parts = []
    for i in range(1, 5):
        with wave.open(str(AUDIO / f"fala{i}.wav"), "rb") as f:
            if (f.getnchannels(), f.getframerate(), f.getsampwidth()) != (1, 16000, 2):
                raise ValueError("Formato de amostra inesperado")
            parts.append(f.readframes(f.getnframes()))
    data = b"".join(parts) * 5
    with wave.open(str(path), "wb") as f:
        f.setparams((1, 2, 16000, 0, "NONE", "not compressed"))
        f.writeframes(data)
    return len(data) / 32000, hashlib.sha256(data).hexdigest()


def cpu():
    r = resource.getrusage(resource.RUSAGE_CHILDREN)
    return r.ru_utime + r.ru_stime


def compare(before, after, model):
    runs = {"antes": [], "depois": []}
    with tempfile.TemporaryDirectory(prefix="prosa-cpu-") as tmp:
        wav = Path(tmp) / "longo.wav"
        seconds, digest = sample(wav)
        for label, exe in [("antes", before), ("depois", after), ("depois", after), ("antes", before)]:
            start = cpu()
            result = subprocess.check_output([exe, model, wav], text=True, timeout=600)
            elapsed = cpu() - start
            row = json.loads(result)
            if row["arquivo"] != str(wav) or not row["texto"].strip():
                raise ValueError("O avaliador não transcreveu a amostra")
            runs[label].append({
                "cpu_s_por_min": elapsed * 60 / seconds,
                "texto_sha256": hashlib.sha256(row["texto"].encode()).hexdigest(),
            })
    means = {k: statistics.mean(r["cpu_s_por_min"] for r in v) for k, v in runs.items()}
    identical = len({r["texto_sha256"] for v in runs.values() for r in v}) == 1
    return {
        "duracao_s": seconds, "pcm_sha256": digest, "modelo": model.name,
        "execucoes": runs, "media_cpu_s_por_min": means, "textos_identicos": identical,
        "reducao_percentual": 100 * (1 - means["depois"] / means["antes"]) if identical else None,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("antes", "depois", "modelo"):
        parser.add_argument("--" + arg, type=Path, required=True)
    args = parser.parse_args()
    print(json.dumps(compare(args.antes.resolve(), args.depois.resolve(), args.modelo.resolve()), indent=2))
