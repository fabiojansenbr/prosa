"""Controles do ensaio de eco sem modelo, rede ou dispositivo de áudio."""
import json
from pathlib import Path
import runpy
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
audio = runpy.run_path(str(HERE / "avaliar-eco.py"))
speech = runpy.run_path(str(HERE / "palavras.py"))
ids = [row["id"] for row in json.loads((HERE / "entradas.json").read_text())]


def cases():
    groups = ["sem_eco", "direto", "invertido", "reflexao", "so_eco"]
    for i, source in enumerate(ids):
        for offset in (1, 4, 9, 13):
            for group in groups:
                yield dict(saida=source, local=ids[(i + offset) % len(ids)], grupo=group,
                           reducao_db="6", ns="1000", amostras_modificadas="0")


class Evaluation(unittest.TestCase):
    def test_thresholds_and_modified_samples(self):
        rows = list(cases())
        rows[0]["amostras_modificadas"] = "1"
        rows[1]["reducao_db"] = "5.99999"
        rows[4]["reducao_db"] = "15"
        result = audio["summarize"](rows, ids, False)
        self.assertEqual(result["sem_eco"]["intactos"], 79)
        self.assertEqual(result["direto"]["aprovados"], 79)
        self.assertEqual(result["invertido"]["aprovados"], 80)
        self.assertEqual(result["so_eco"]["aprovados"], 1)

    def test_pair_coverage(self):
        rows = list(cases())
        for batch, reserve in [(rows[:-1], False), (rows[:-1] + rows[:1], False), (rows, True)]:
            with self.assertRaises(ValueError):
                audio["summarize"](batch, ids, reserve)
        all_pairs = {(a, b) for a in ids for b in ids if a != b}
        main = {(r["saida"], r["local"]) for r in rows}
        rest = [dict(rows[0], saida=a, local=b) for a, b in all_pairs - main]
        result = audio["summarize"](rest, ids, True)
        self.assertEqual(result["sem_eco"]["intactos"], 300)

    def test_divergent_inputs(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder)
            (path / f"{ids[0]}.wav").write_bytes(b"RIFF")
            (path / "manifest.tsv").write_text("incompleto")
            with self.assertRaisesRegex(ValueError, "diverge"):
                audio["prepare"](path, path, False)
            with self.assertRaisesRegex(ValueError, "Manifesto"):
                speech["inputs"](path, path)


if __name__ == "__main__":
    unittest.main()
