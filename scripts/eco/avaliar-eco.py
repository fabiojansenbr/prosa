"""Compara o filtro com a voz local isolada em misturas de falas públicas."""
import argparse
import csv
import hashlib
import json
import math
import re
import shutil
import statistics
import struct
import subprocess
import tempfile
import wave
from pathlib import Path


HERE = Path(__file__).resolve().parent


def digest(data):
    return hashlib.sha256(data).hexdigest()


def prepare(audio, temp, earlier):
    # Usar a ordem fixa da seleção em scripts/amostras-precisao.py.
    cases = json.loads((HERE / "entradas.json").read_text())
    ids = [item["id"] for item in cases]
    if len(ids) != 20 or len(set(ids)) != 20 or any(not re.fullmatch(r"cv[0-9]+", k) for k in ids):
        raise ValueError("Esperadas vinte gravações distintas")
    for item in cases:
        name = item["id"]
        path = audio / f"{name}.wav"
        if digest(path.read_bytes()) != item["sha256"]:
            raise ValueError(f"{name} diverge da referência")
        with wave.open(str(path)) as wav:
            if (wav.getnchannels(), wav.getsampwidth(), wav.getframerate()) != (1, 2, 16000):
                raise ValueError(f"{name} deve ser PCM16 mono de 16 kHz")
            start = (wav.getnframes() - 32000) // 2
            if start != item["inicio"]:
                raise ValueError(f"Início diferente em {name}")
            wav.setpos(start // 2 if earlier else start)
            pcm = struct.unpack("<32000h", wav.readframes(32000))
        rms = math.sqrt(sum(sample * sample for sample in pcm) / len(pcm))
        gain = min(0.04 / rms, 0.45 / max(map(abs, pcm)))
        data = struct.pack("<32000f", *(sample * gain for sample in pcm))
        if not earlier and (gain != item["escala"] or digest(data) != item["sha256_pcm"]):
            raise ValueError(f"Recorte diferente em {name}")
        (temp / f"{name}.f32").write_bytes(data)
    (temp / "ids").write_text("\n".join(ids) + "\n")
    return ids


def summarize(rows, ids, reserve):
    # Pares direcionais. Os mesmos falantes reaparecem na reserva, os pares não.
    groups = ["sem_eco"] if reserve else ["sem_eco", "direto", "invertido", "reflexao", "so_eco"]
    expected = {(ids[i], ids[(i+k) % 20], group)
                for i in range(20) for k in range(1, 20)
                if (k not in {1, 4, 9, 13}) == reserve for group in groups}
    actual = {(r["saida"], r["local"], r["grupo"]) for r in rows}
    if actual != expected or len(rows) != len(expected):
        raise ValueError("Pares ausentes, repetidos ou inesperados")
    result = {}
    for group in groups:
        subset = [r for r in rows if r["grupo"] == group]
        db = [float(r["reducao_db"]) for r in subset]
        stats = {"total": len(subset)}
        if group == "sem_eco":
            stats["intactos"] = sum(int(r["amostras_modificadas"]) == 0 for r in subset)
        else:
            target = 15 if group == "so_eco" else 6
            stats.update(meta_db=target, aprovados=sum(d >= target for d in db),
                         mediana_db=round(statistics.median(db), 3), minimo_db=round(min(db), 3))
        result[group] = stats
    result["ms"] = round(sum(int(row["ns"]) for row in rows) / 1e6, 3)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("audio", type=Path, help="Pasta com os vinte arquivos cv*.wav")
    parser.add_argument("filtro", type=Path, help="Caminho para echo.rs")
    parser.add_argument("saida", type=Path, help="CSV novo")
    parser.add_argument("--reserva", action="store_true", help="Usar os 300 pares sem eco reservados")
    parser.add_argument("--antecipar", action="store_true",
                        help="Começar na metade do deslocamento do recorte central")
    args = parser.parse_args()
    if args.saida.exists():
        parser.error("O CSV de destino já existe")
    with tempfile.TemporaryDirectory() as folder:
        temp = Path(folder)
        ids = prepare(args.audio, temp, args.antecipar)
        shutil.copyfile(args.filtro, temp / "echo.rs")
        shutil.copyfile(HERE / "processar.rs", temp / "processar.rs")
        shutil.copyfile(HERE / "avaliar-eco.rs", temp / "avaliar.rs")
        subprocess.run(["rustc", "--edition", "2021", "-O", "avaliar.rs", "-o", "avaliar"],
                       cwd=temp, check=True, timeout=180)
        command = [str(temp / "avaliar")] + (["reserva"] if args.reserva else [])
        data = subprocess.check_output(command, cwd=temp, timeout=180)
        result = summarize(list(csv.DictReader(data.decode().splitlines())), ids, args.reserva)
        result["recorte"] = "antecipado" if args.antecipar else "central"
        result["sha256_pcm"] = digest(b"".join((temp / (k + ".f32")).read_bytes() for k in ids))
        outputs = temp / "saidas.f32"
        if outputs.stat().st_size != (300 if args.reserva else 400) * 32000 * 4:
            raise ValueError("Saída incompleta")
        result["sha256_saidas_f32le"] = digest(outputs.read_bytes())
        result["sha256_filtro"] = digest((temp / "echo.rs").read_bytes())
        with args.saida.open("xb") as out:
            out.write(data)
        print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
