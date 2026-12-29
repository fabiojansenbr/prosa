"""Avalia a transcrição de frases completas com e sem eco, usando o exemplo avaliar."""
import argparse
import csv
from hashlib import sha256
import json
from pathlib import Path
import runpy
import shutil
import struct
import subprocess
import tempfile
import wave

HERE = Path(__file__).resolve().parent
accuracy = runpy.run_path(str(HERE.parent / "avaliar-precisao.py"))


def inputs(audio, tmp):
    cases = json.loads((HERE / "entradas.json").read_text())
    manifest = audio / "manifest.tsv"
    if sha256(manifest.read_bytes()).hexdigest() != "bede61c8f96dbe8a9b28fa9c8601f50ea390858e9fa34a8062354006b6511215":
        raise ValueError("Manifesto diferente do ensaio")
    with manifest.open(encoding="utf-8") as f:
        refs = {r["id"]: r["referencia"] for r in csv.DictReader(f, delimiter="\t")}
    if list(refs) != [r["id"] for r in cases] or len(refs) != 20:
        raise ValueError("Amostras inesperadas")
    for item in cases:
        key = item["id"]
        path = audio / f"{key}.wav"
        if sha256(path.read_bytes()).hexdigest() != item["sha256"]:
            raise ValueError(key)
        with wave.open(str(path)) as f:
            samples = struct.unpack(f"<{f.getnframes()}h", f.readframes(f.getnframes()))
        scale = 14745 / max(map(abs, samples))
        pcm = struct.pack(f"<{len(samples)}h", *(round(scale*v) for v in samples))
        (tmp / f"{key}.pcm").write_bytes(pcm)
    (tmp / "ids").write_text("\n".join(refs) + "\n")
    return refs


def evaluate(args, tmp):
    refs = inputs(args.audio, tmp)
    for name in ["palavras.rs", "processar.rs"]:
        shutil.copyfile(HERE / name, tmp / name)
    hashes = {}
    for tag, src in [("antes", args.antes), ("depois", args.depois)]:
        shutil.copyfile(src, tmp / "echo.rs")
        hashes[tag] = sha256((tmp / "echo.rs").read_bytes()).hexdigest()
        subprocess.run(["rustc", "--edition=2021", "-O", "palavras.rs"], cwd=tmp, check=True)
        subprocess.run([tmp / "palavras", tag], cwd=tmp, check=True)
    expected = sorted(f"{key}-{list(refs)[(i + off) % 20]}"
                      for i, key in enumerate(refs) for off in (2, 5, 8, 17))
    for extension in ("pcm", "f32"):
        for tag in ("antes", "depois"):
            files = sorted(tmp.glob(f"*-{tag}.{extension}"))
            if [p.stem.rsplit("-", 1)[0] for p in files] != expected:
                raise ValueError(f"Pares ausentes em {tag}.{extension}")
            digest = sha256()
            for name in files:
                digest.update(name.read_bytes())
            hashes[f"{tag}_{extension}"] = digest.hexdigest()
    if not args.transcrever:
        for key in expected:
            for extension in ("pcm", "f32"):
                first = (tmp / f"{key}-antes.{extension}").read_bytes()
                second = (tmp / f"{key}-depois.{extension}").read_bytes()
                if first != second:
                    raise ValueError(f"Diferença em {key}.{extension}")
        return dict(sha256=hashes, pares_identicos=len(expected))
    evaluator, model = args.transcrever
    paths = []
    for raw in sorted(tmp.glob("*.pcm")):
        wav = raw.with_suffix(".wav")
        with wave.open(str(wav), "wb") as f:
            f.setparams((1, 2, 16000, 0, "NONE", ""))
            f.writeframes(raw.read_bytes())
        paths.append(wav)
    if len(paths) != 260:
        raise ValueError("Esperados vinte controles e oitenta trios")
    result = subprocess.check_output([evaluator, model, "--backend", "cpu", *paths],
                                     text=True, timeout=1800)
    texts = accuracy["align"](paths, [json.loads(s) for s in result.splitlines()])
    stats = {}
    pairs = {}
    for path, text in zip(paths, texts):
        ids = path.stem.split("-")
        tag = ids[-1] if len(ids) > 1 else "isolada"
        ref = refs[ids[0]]
        score = accuracy["errors"](ref, text)
        row = stats.setdefault(tag, dict(frases=0, palavras=0, erros=0, exatas=0, vazias=0))
        row["frases"] += 1
        row["palavras"] += len(accuracy["words"](ref))
        row["erros"] += score
        row["exatas"] += int(score == 0)
        row["vazias"] += int(not text.strip())
        if len(ids) > 1:
            pairs.setdefault("-".join(ids[:2]), {})[tag] = score
    if len(pairs) != 80 or any(set(v) != {"mix", "antes", "depois"} for v in pairs.values()):
        raise ValueError("Trio inválido")
    hashes["modelo"] = sha256(model.read_bytes()).hexdigest()
    hashes["avaliar"] = sha256(evaluator.read_bytes()).hexdigest()
    return dict(sha256=hashes, totais=stats, erros_por_par=pairs)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ["audio", "antes", "depois"]:
        parser.add_argument(arg, type=Path)
    parser.add_argument("--transcrever", nargs=2, type=Path, metavar=("AVALIADOR", "MODELO"),
                        help="Medir erros por palavra. Sem esta opção, exigir áudio idêntico.")
    with tempfile.TemporaryDirectory() as folder:
        print(json.dumps(evaluate(parser.parse_args(), Path(folder)), indent=2))
