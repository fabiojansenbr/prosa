"""Recalcula a grafia literal do ensaio 025 com os WAVs e JSONL arquivados."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import runpy
import sys
import unittest

HERE = Path(__file__).resolve().parent
METRICS = runpy.run_path(str(HERE / "avaliar-precisao.py"))
BASELINE = HERE.parent / "docs/evidencias/025-dicionario.json"


def digest(values):
    return sha256("".join(value + "\n" for value in values).encode()).hexdigest()


def check_manifest(rows, expected_hash):
    if len({r["arquivo"] for r in rows}) != len(rows) or not rows:
        raise ValueError("Conjunto vazio ou duplicado")
    if digest(r["sha256"] for r in rows) != expected_hash:
        raise ValueError("Lote diferente do ensaio 025")
    expected = [(f"{voice}-{i:02}", kind, ref, term)
                for voice in ("Luciana", "Joana")
                for i, (_, ref, term) in enumerate(METRICS["CASES"]) if term
                for kind in ("original", "ruído")]
    actual = [(r["id"], r["tipo"], r["referencia"], r["termo"]) for r in rows if r["termo"]]
    if actual != expected:
        raise ValueError("Referências de termos diferentes do ensaio 025")
    for row in rows:
        if sha256(Path(row["arquivo"]).read_bytes()).hexdigest() != row["sha256"]:
            raise ValueError("Áudio modificado")


def score(rows, records, baseline):
    texts = METRICS["align"]([r["arquivo"] for r in rows], records)
    checksum = digest(texts)
    if checksum != baseline["sha256_textos"]:
        raise ValueError("Transcrições diferentes do ensaio 025")
    if dict(sha256_textos=checksum, **METRICS["hint_scores"](rows, texts)) != baseline:
        raise ValueError("Métricas anteriores divergiram do ensaio 025")
    return dict(sha256_textos=checksum, **METRICS["literal_scores"](rows, texts))


def evaluate(manifest, folder):
    baseline = json.loads(BASELINE.read_text(encoding="utf-8"))
    rows = json.loads(manifest.read_text(encoding="utf-8"))
    check_manifest(rows, baseline["sha256_lote"])
    if baseline["dicas"] != METRICS["HINTS"]:
        raise ValueError("Dicas diferentes do ensaio 025")
    models = {}
    for model, variants in baseline["modelos"].items():
        models[model] = {}
        prefix = "dicas" if model == "preciso" else "metal"
        for key, previous in variants.items():
            path = folder / f"{prefix}-{model}-{key.replace('é', 'e')}.jsonl"
            with path.open(encoding="utf-8") as lines:
                models[model][key] = score(rows, [json.loads(line) for line in lines], previous)
    return dict(fonte=BASELINE.name, sha256_lote=baseline["sha256_lote"],
                audios=len(rows), modelos=models)


class Tests(unittest.TestCase):
    def test_replay_verifies_order_hash_and_previous_counts(self):
        rows = [dict(arquivo=term, grupo="nomes", termo=term, referencia=term, tipo="original")
                for term in ("Sara", "Lara")]
        records = [dict(arquivo="Sara", texto="SARA"), dict(arquivo="Lara", texto="Lara.")]
        previous = dict(sha256_textos=digest(["SARA", "Lara."]), controles_com_texto=0,
                        original=dict(audios=2, palavras=2, erros=0, vazios=0, indevidos=0,
                                      nomes=2, técnicos=0))
        self.assertEqual(score(rows, records, previous)["original"]["literais"], 1)
        for invalid in (records[::-1], records[:-1], [dict(records[0], texto="Sara"), records[1]]):
            with self.assertRaises(ValueError):
                score(rows, invalid, previous)
        with self.assertRaises(ValueError):
            score(rows, records, dict(previous, controles_com_texto=1))

    def test_manifest_rejects_missing_terms_even_when_audio_hashes_match(self):
        row = dict(arquivo="a.wav", sha256="abc", termo="")
        with self.assertRaisesRegex(ValueError, "Referências"):
            check_manifest([row], digest(["abc"]))


if __name__ == "__main__":
    if sys.argv[1:] == ["teste"]:
        unittest.main(argv=sys.argv[:1])
    else:
        parser = argparse.ArgumentParser(description=__doc__)
        parser.add_argument("manifesto", type=Path, help="casos.json do ensaio 025")
        parser.add_argument("pasta", type=Path, help="JSONL metal-{base,small}-* e dicas-preciso-*")
        args = parser.parse_args()
        print(json.dumps(evaluate(args.manifesto, args.pasta), ensure_ascii=False, indent=2))
