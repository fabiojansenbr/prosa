"""Ensaio local reproduzível. Ver docs/evidencias/002-avaliacao.md."""
import argparse
import array
import csv
import hashlib
import json
import math
from pathlib import Path
import random
import re
import subprocess
import sys
import tempfile
import unicodedata
import unittest
import wave

ROOT = Path(__file__).resolve().parents[1]
TESTS = ROOT / "crates/prosa-local/tests"
# Os dois nomes de cada par também concorrem no dicionário.
CASES = [
    ("nomes", "Mande o relatório para Sara.", "Sara"),
    ("nomes", "Mande o relatório para Lara.", "Lara"),
    ("nomes", "A reunião é com Marina.", "Marina"),
    ("nomes", "A reunião é com Mariana.", "Mariana"),
    ("nomes", "Avise o Bruno.", "Bruno"),
    ("nomes", "Avise o Breno.", "Breno"),
    ("técnicos", "Publique no GitHub.", "GitHub"),
    ("técnicos", "Atualize o Kubernetes.", "Kubernetes"),
    ("técnicos", "Confira o banco PostgreSQL.", "PostgreSQL"),
    ("técnicos", "Reinicie o Docker.", "Docker"),
    ("curtas", "Pode enviar.", ""),
    ("curtas", "Amanhã cedo.", ""),
    ("curtas", "Muito obrigado.", ""),
    ("curtas", "Sim.", ""),
]
TERMS = [term for _, _, term in CASES if term]
HINTS = {"sem": [], "todos": TERMS}
for category in ("nomes", "técnicos"):
    HINTS[category] = [term for group, _, term in CASES if group == category]


class Tests(unittest.TestCase):
    def test_errors(self):
        self.assertEqual(errors("Olá, o José", "olá José!"), 1)
        self.assertEqual(errors("Olá.", "ola"), 1)
        self.assertEqual(errors("A B", "A C D"), 2)
        self.assertEqual(errors("4", "quatro"), 1)
        self.assertEqual(errors("Saída", "sai\u0301da"), 0)

    def test_pairing(self):
        row = {"arquivo": "a.wav", "texto": "A"}
        self.assertEqual(align(["a.wav"], [row]), ["A"])
        for paths, rows in [(["a.wav"], []), (["b.wav"], [row]), ([], [row])]:
            with self.assertRaises(ValueError):
                align(paths, rows)

    def test_noise(self):
        data = array.array("h", [-1000, 1000] * 8000)
        noisy = mix(data, 1)
        self.assertEqual(noisy, mix(data, 1))
        self.assertNotEqual(noisy, mix(data, 2))
        ratio = sum(x*x for x in data) / sum((a-b)**2 for a, b in zip(data, noisy))
        self.assertAlmostEqual(10 * math.log10(ratio), 15, delta=0.25)

    def test_terms(self):
        self.assertTrue(hit("Sara", "Olá, SARA!"))
        self.assertFalse(hit("Sara", "Saragoça"))
        self.assertFalse(hit("Marina", "Mariana"))

    def test_literal_terms_allow_punctuation_and_canonical_unicode(self):
        for text in ("Olá, Sara!", "«Sara»", "‘Sara’", "'Sara'", "(Sara)…", "—Sara—",
                     "Sara: amanhã", "Saragoça e Sara.", "eco-Sara, Sara."):
            self.assertTrue(literal_hit("Sara", text), text)
        self.assertTrue(literal_hit("José", "Jose\u0301."))
        self.assertTrue(literal_hit("Jose\u0301", "José."))
        self.assertTrue(literal_hit("São Paulo", "Em São Paulo."))
        self.assertTrue(literal_hit("C++", "Use C++."))

    def test_literal_terms_keep_case_accents_and_boundaries(self):
        self.assertTrue(hit("PostgreSQL", "postgreSQL"))
        self.assertFalse(literal_hit("PostgreSQL", "postgreSQL"))
        self.assertFalse(literal_hit("José", "Jose"))
        self.assertFalse(literal_hit("", ""))
        for text in ("SARA", "Sara1", "Sara_2", "αSara", "Sara\u0338", "Saração",
                     "eco-Sara", "Sara‑Silva", "d’Sara", "Sara's", "x/Sara", "Sara.io"):
            self.assertFalse(literal_hit("Sara", text), text)

    def test_literal_scores_count_each_reference_once_even_when_empty(self):
        rows = [dict(termo=t, tipo="original") for t in ("Sara", "GitHub", "Lara", "")]
        texts = ["Sara e Sara.", "Github.", "", "Sara"]
        self.assertEqual(literal_scores(rows, texts), {
            "original": dict(termos=3, acertos=2, literais=1, nomes=1, técnicos=0)})
        with self.assertRaises(ValueError):
            literal_scores(rows, texts[:-1])

    def test_hints_do_not_hide_errors_outside_the_dictionary(self):
        rows = [
            dict(referencia="Diga Sara", termo="Sara", tipo="original", grupo="Luciana nomes"),
            dict(referencia="Abra o Docker", termo="Docker", tipo="original", grupo="Joana técnicos"),
            dict(referencia="", termo="", tipo="original", grupo="controle"),
        ]
        result = hint_scores(rows, ["Diga Lara", "Abra o Docker", "Olá"])
        self.assertEqual(result["original"], dict(
            audios=2, palavras=5, erros=1, vazios=0, indevidos=1, nomes=0, técnicos=1))
        self.assertEqual(result["controles_com_texto"], 1)
        with self.assertRaises(ValueError):
            hint_scores(rows, ["Diga Sara"])


def words(text):
    return re.findall(r"[^\W_]+", unicodedata.normalize("NFC", text.casefold()))


def hit(term, text):
    return term.casefold() in words(text)


def literal_hit(term, text):
    """Exige grafia exata em NFC. Pontuação entre letras pode unir um composto."""
    term = unicodedata.normalize("NFC", term)
    text = unicodedata.normalize("NFC", text)
    if not term:
        return False

    def word_at(index):
        if not 0 <= index < len(text):
            return False
        category = unicodedata.category(text[index])
        return category[0] in "LNM" or category == "Pc"

    def joined(index, step):
        return word_at(index) or (
            0 <= index < len(text) and text[index] in "-‐‑'’./@"
            and word_at(index + step))

    start = text.find(term)
    while start >= 0:
        if not joined(start - 1, -1) and not joined(start + len(term), 1):
            return True
        start = text.find(term, start + 1)
    return False


def literal_scores(rows, texts):
    """Pontua as mesmas referências com e sem exigência de grafia literal."""
    result = {}
    for row, text in zip(rows, texts, strict=True):
        term = row["termo"]
        if not term:
            continue
        counts = result.setdefault(row["tipo"], dict(
            termos=0, acertos=0, literais=0, nomes=0, técnicos=0))
        counts["termos"] += 1
        counts["acertos"] += hit(term, text)
        if literal_hit(term, text):
            counts["literais"] += 1
            for key in ("nomes", "técnicos"):
                counts[key] += term in HINTS[key]
    return result


def errors(ref, actual):
    target = words(actual)
    dist = list(range(len(target) + 1))
    for i, a in enumerate(words(ref), 1):
        prev, dist = dist, [i]
        for j, b in enumerate(target, 1):
            dist.append(min(prev[j] + 1, dist[-1] + 1, prev[j-1] + (a != b)))
    return dist[-1]


def align(paths, rows):
    if [str(p) for p in paths] != [r["arquivo"] for r in rows]:
        raise ValueError("Arquivos ausentes, extras ou fora de ordem")
    return [r["texto"] for r in rows]


def mix(samples, seed):
    rng = random.Random(seed)
    rms = math.sqrt(sum(n*n for n in samples) / len(samples))
    deviation = rms / (10 ** (15 / 20))
    return array.array("h", (min(32767, max(-32768, round(x + rng.gauss(0, deviation))))
                             for x in samples))


def noisy(path, dest, seed):
    with wave.open(str(path)) as source:
        params = source.getparams()
        if (params.nchannels, params.sampwidth, params.framerate) != (1, 2, 16000):
            raise ValueError(path)
        samples = array.array("h", source.readframes(params.nframes))
    if sys.byteorder == "big":
        samples.byteswap()
    data = mix(samples, seed)
    if sys.byteorder == "big":
        data.byteswap()
    with wave.open(str(dest), "wb") as out:
        out.setparams(params)
        out.writeframes(data.tobytes())


def prepare(folder):
    folder.mkdir()
    records = []
    refs = (TESTS / "modelo.rs").read_text().split("const SAID:")[1].split("];")[0]
    audios = sorted((TESTS / "audio").glob("fala*.wav"))
    for path, ref in zip(audios, re.findall(r'"(.*?)"', refs), strict=True):
        records.append((path.stem, "Common Voice", ref, path, ""))
    for voice in ("Luciana", "Joana"):
        for i, (group, ref, term) in enumerate(CASES):
            name = f"{voice}-{i:02}"
            dest = folder / f"{name}.wav"
            with tempfile.TemporaryDirectory() as tmp:
                aiff = Path(tmp) / "voz.aiff"
                subprocess.run(["say", "-v", voice, "-o", aiff, ref], check=True)
                subprocess.run(["ffmpeg", "-v", "error", "-i", aiff, "-ar", "16000",
                                "-ac", "1", "-c:a", "pcm_s16le", dest], check=True)
            records.append((name, f"{voice} {group}", ref, dest, term))
    silence = folder / "silencio.wav"
    with wave.open(str(silence), "wb") as out:
        out.setparams((1, 2, 16000, 0, "NONE", ""))
        out.writeframes(bytes(64000))
    records.append(("silencio", "controle", "", silence, ""))
    return records


def expand(records, folder):
    expanded = []
    for seed, (name, group, ref, orig, term) in enumerate(records, 1):
        if group == "controle":
            expanded.append(dict(id=name, grupo=group, referencia=ref, arquivo=str(orig), termo=term,
                                 tipo="original", sha256=hashlib.sha256(orig.read_bytes()).hexdigest()))
            continue
        altered = folder / f"ruido-{seed}.wav"
        noisy(orig, altered, seed)
        for kind, path in [("original", orig), ("ruído", altered)]:
            expanded.append(dict(id=name, grupo=group, referencia=ref, arquivo=str(path),
                                 termo=term, tipo=kind, sha256=hashlib.sha256(path.read_bytes()).hexdigest()))
    return expanded


def measure(exe, model, rows, terms=TERMS, backend=None):
    paths = [r["arquivo"] for r in rows]
    hints = ["--palavras", ",".join(terms)] if terms else []
    device = ["--backend", backend] if backend else []
    data = subprocess.run([exe, model, *device, *hints, *paths],
                          stdout=subprocess.PIPE, text=True, check=True)
    return align(paths, [json.loads(line) for line in data.stdout.splitlines()])


def hint_scores(rows, texts):
    """Mantém os mesmos denominadores, inclusive para termos fora da lista ativa."""
    result = {"controles_com_texto": 0}
    for row, text in zip(rows, texts, strict=True):
        if row["grupo"] == "controle":
            result["controles_com_texto"] += bool(text)
            continue
        ref = row["referencia"]
        counts = result.setdefault(row["tipo"], dict(
            audios=0, palavras=0, erros=0, vazios=0, indevidos=0, nomes=0, técnicos=0))
        counts["audios"] += 1
        counts["palavras"] += len(words(ref))
        counts["erros"] += errors(ref, text)
        counts["vazios"] += not text
        counts["indevidos"] += any(hit(t, text) and not hit(t, ref) for t in TERMS)
        for key in ("nomes", "técnicos"):
            if row["termo"] in HINTS[key]:
                counts[key] += hit(row["termo"], text)
    return result


def report(rows):
    for key in sorted(set((r["grupo"], r["tipo"]) for r in rows)):
        subset = [r for r in rows if (r["grupo"], r["tipo"]) == key]
        terms = [r for r in subset if r["termo"]]
        summary = dict(grupo=key[0], tipo=key[1], n=len(subset), termos=len(terms),
                       palavras=sum(len(words(r["referencia"])) for r in subset),
                       mudancas=sum(r["antes"] != r["depois"] for r in subset))
        for version in ["antes", "depois"]:
            summary[version] = dict(
                erros=sum(errors(r["referencia"], r[version]) for r in subset),
                acertos=sum(hit(r["termo"], r[version]) for r in terms),
                literais=sum(literal_hit(r["termo"], r[version]) for r in terms),
                indevidos=sum(any(hit(t, r[version]) and not hit(t, r["referencia"])
                                  for t in TERMS) for r in subset))
        print(json.dumps(summary, ensure_ascii=False))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destino", type=Path)
    parser.add_argument("--reais", type=Path, help="manifest.tsv de gravações documentadas")
    parser.add_argument("--antes", type=Path)
    parser.add_argument("--depois", type=Path)
    parser.add_argument("--modelo", type=Path)
    parser.add_argument("--backend", choices=("cpu", "metal", "vulkan", "cuda"),
                        help="Exigir o mesmo backend nos avaliadores que oferecem essa opção")
    parser.add_argument("--comparar-dicas", type=Path, metavar="AVALIADOR",
                        help="Comparar quatro listas fixas com o mesmo modelo e os mesmos áudios")
    opts = parser.parse_args()
    if opts.comparar_dicas and (not opts.modelo or opts.antes or opts.depois):
        parser.error("Use --comparar-dicas com --modelo e sem --antes/--depois")
    folder = opts.destino
    manifest = folder / "casos.json"
    if not folder.exists():
        records = prepare(folder)
        if opts.reais:
            with opts.reais.open() as f:
                for r in csv.DictReader(f, delimiter="\t"):
                    records.append((r["id"], r["grupo"], r["referencia"],
                                    opts.reais.parent / r["arquivo"], ""))
        manifest.write_text(json.dumps(expand(records, folder), ensure_ascii=False, indent=2))
    elif opts.reais:
        parser.error("Use uma pasta nova para gerar outro conjunto.")
    rows = json.loads(manifest.read_text())
    if not rows or len({r["arquivo"] for r in rows}) != len(rows):
        raise ValueError("Conjunto vazio ou duplicado")
    def verified_measure(exe, terms=TERMS):
        for r in rows:
            if hashlib.sha256(Path(r["arquivo"]).read_bytes()).hexdigest() != r["sha256"]:
                raise ValueError("Áudio modificado entre as medições")
        return measure(exe, opts.modelo, rows, terms, opts.backend)

    if opts.comparar_dicas:
        results = {}
        for name, terms in HINTS.items():
            texts = verified_measure(opts.comparar_dicas, terms)
            digest = hashlib.sha256("".join(text + "\n" for text in texts).encode()).hexdigest()
            results[name] = dict(sha256_textos=digest, grafia=literal_scores(rows, texts),
                                 **hint_scores(rows, texts))
        print(json.dumps(results, ensure_ascii=False, indent=2))
        if any(r["controles_com_texto"] for r in results.values()):
            sys.exit("O modelo gerou texto em um controle sem fala")
    elif opts.modelo:
        if not opts.antes or not opts.depois:
            parser.error("Forneça ambos os executáveis para comparar")
        for version in ["antes", "depois"]:
            texts = verified_measure(getattr(opts, version))
            for row, text in zip(rows, texts, strict=True):
                row[version] = text
        (folder / (opts.modelo.stem + ".json")).write_text(json.dumps(rows, ensure_ascii=False, indent=2))
        report(rows)


if __name__ == "__main__":
    if sys.argv[1:] == ["teste"]:
        unittest.main(argv=sys.argv[:1])
    else:
        main()
