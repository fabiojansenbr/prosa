"""Lê as rodadas da bancada e escreve as tabelas do estudo.

    python3 pontuar.py PASTA_AUDIOS PASTA_RESULTADOS [resumo.json]

Imprime as tabelas em Markdown e, com o terceiro argumento, grava os mesmos números em JSON.

Erro por palavra: distância de edição em palavras dividida pelas palavras da referência. As duas
frases passam pela mesma limpeza: NFKC, minúsculas e só letras e algarismos, com acentos. "19" e
"dezenove" contam como palavras diferentes, então há uma segunda conta só com as falas cuja
referência não tem algarismo. O intervalo é de 95%, por reamostragem das falas (1.000 sorteios).
"""
from pathlib import Path
import json
import random
import re
import statistics
import sys
import unicodedata


def words(text):
    return re.findall(r"[^\W_]+", unicodedata.normalize("NFKC", text).lower())


def distance(a, b):
    row = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        previous, row[0] = row[0], i
        for j, y in enumerate(b, 1):
            previous, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, previous + (x != y))
    return row[-1]


def read(path):
    lines = [json.loads(l) for l in path.read_text(encoding="utf-8").splitlines() if l.strip()]
    summary = next((l for l in lines if l.get("resumo")), {})
    return [l for l in lines if not l.get("resumo")], summary


def manifest(path):
    rows = [l.split("\t") for l in path.read_text(encoding="utf-8").splitlines() if l]
    return {Path(r[0]).name: r[1:] for r in rows}


def interval(pairs, draws=1000):
    """Erro e intervalo de 95% a partir de (erros, palavras) por fala."""
    rate = lambda sample: 100 * sum(e for e, _ in sample) / max(1, sum(n for _, n in sample))
    chance = random.Random(0)
    rates = sorted(rate(chance.choices(pairs, k=len(pairs))) for _ in range(draws))
    return rate(pairs), rates[draws * 25 // 1000], rates[draws * 975 // 1000 - 1]


def score(lines, references):
    """Por fala: nome, erros e total em palavras, erros e total em letras, referência com algarismo."""
    out = []
    for line in lines:
        name = Path(line["arquivo"]).name
        reference, said = words(references[name][0]), words(line["texto"])
        letters = distance(" ".join(reference), " ".join(said))
        digit = any(c.isdigit() for w in reference for c in w)
        out.append((name, distance(reference, said), len(reference), letters, len(" ".join(reference)), digit))
    return out


def label(name):
    name = name.replace("whisper-", "Whisper ").replace("tinyasr", "tinyasr")
    name = name.replace("large-v3-turbo-q8_0", "turbo").replace("small-q8_0", "small").replace("base-q8_0", "base")
    for old, new in (("-guloso", " (feixe 1)"), ("-4threads", " (4 threads)"), ("-economico", " (econômico)"),
                     ("-legendas", " (prévia de 0,9 s)"), ("-cpu", " (CPU)"), ("-com", " com dicionário"),
                     ("-sem", " sem dicionário"), ("-reuniao", " (janela de reunião)"),
                     ("-reforco3", " com dicionário, reforço 3"), ("-reforco6", " com dicionário, reforço 6"),
                     ("-2pistas", " (2 pistas)")):
        name = name.replace(old, new)
    return name


ORDER = ("tinyasr", "Whisper base", "Whisper small", "Whisper turbo")


def table(header, rows):
    position = lambda row: next((i for i, name in enumerate(ORDER) if str(row[0]).startswith(name)), len(ORDER))
    if header[0] == "Motor":
        rows = sorted(rows, key=position)
    print("| " + " | ".join(header) + " |")
    print("| --- |" + " ---: |" * (len(header) - 1))
    for row in rows:
        print("| " + " | ".join(str(c) for c in row) + " |")
    print()


def fmt(x, digits=1):
    return "—" if x is None else f"{x:.{digits}f}".replace(".", ",")


def accuracy(audios, results, summary):
    for code, title in (("pt", "Português (919 falas)"), ("en", "Inglês (300 falas)"),
                        ("es", "Espanhol (300 falas)"), ("pt-ruido", "Português com ruído a 15 dB (200 falas)"),
                        ("cv", "Common Voice e falas do projeto (24 falas, 165 palavras)")):
        if not (audios / f"{code}.tsv").exists():
            continue
        references = manifest(audios / f"{code}.tsv")
        runs, lines_of = {}, {}
        for path in sorted(results.glob(f"arquivo-{code}-*.jsonl")):
            motor = path.stem[len(f"arquivo-{code}-"):]
            if code == "pt" and motor.startswith("ruido-"):
                continue
            lines, resume = read(path)
            if len(lines) != len(references):
                print(f"<!-- {path.name}: {len(lines)} de {len(references)} falas, fora da tabela -->")
                continue
            runs[motor] = (score(lines, references), resume)
            lines_of[motor] = lines
        if not runs:
            continue
        print(f"### {title}\n")
        base = {s[0]: s for s in runs.get("tinyasr", ([], {}))[0]}
        rows = []
        for motor, (scores, resume) in runs.items():
            wer, low, high = interval([(s[1], s[2]) for s in scores])
            cer = 100 * sum(s[3] for s in scores) / sum(s[4] for s in scores)
            plain = [(s[1], s[2]) for s in scores if not s[5]]
            wer_plain = 100 * sum(e for e, _ in plain) / sum(n for _, n in plain)
            # Diferença pareada para o tinyasr, fala a fala.
            gap = ""
            if base and motor != "tinyasr":
                chance = random.Random(0)
                pairs = [(s[1], base[s[0]][1], s[2]) for s in scores]
                diff = lambda sample: 100 * sum(a - b for a, b, _ in sample) / sum(n for _, _, n in sample)
                draws = sorted(diff(chance.choices(pairs, k=len(pairs))) for _ in range(1000))
                gap = f"{diff(pairs):+.1f} [{draws[25]:+.1f} a {draws[974]:+.1f}]".replace(".", ",")
            empty = sum(1 for l in lines_of[motor] if not l["texto"].strip())
            # Com número na referência, quantas vezes o motor escreveu algarismo.
            numbered = [l for l, s in zip(lines_of[motor], scores) if s[5]]
            digits = sum(1 for l in numbered if any(c.isdigit() for c in l["texto"]))
            rows.append((label(motor), f"{fmt(wer)} [{fmt(low)} a {fmt(high)}]", fmt(wer_plain), fmt(cer), gap,
                         empty, f"{digits}/{len(numbered)}", fmt(resume.get("vezes_tempo_real"), 0),
                         resume.get("aparelho", ""), fmt(resume.get("pico_mb"), 0)))
            summary.setdefault("precisao", {}).setdefault(code, {})[motor] = {
                "erro_por_palavra": round(wer, 2), "intervalo": [round(low, 2), round(high, 2)],
                "erro_sem_algarismos": round(wer_plain, 2), "erro_por_letra": round(cer, 2),
                "falas": len(scores), "falas_sem_algarismos": len(plain), "falas_sem_texto": empty,
                "algarismo_quando_a_referencia_tem": [digits, len(numbered)],
                "vezes_tempo_real": resume.get("vezes_tempo_real"), "aparelho": resume.get("aparelho"),
                "pico_mb": resume.get("pico_mb"), "cpu_s": resume.get("cpu_s"), "audio_s": resume.get("audio_s"),
            }
        table(("Motor", "Erro por palavra, % [95%]", "Sem algarismos, %", "Erro por letra, %",
               "Diferença para o tinyasr, pontos", "Falas sem texto", "Escreveu algarismo", "× tempo real",
               "Aparelho", "Pico de memória, MB"), rows)


def speed(results, summary):
    rows = []
    for path in sorted(results.glob("cpu-*.jsonl")):
        _, resume = read(path)
        motor = path.stem[len("cpu-"):]
        rows.append((label(motor), resume.get("threads", "auto"), fmt(resume["vezes_tempo_real"], 0),
                     fmt(resume["cpu_s"] / resume["audio_s"] * 100, 1), fmt(resume["abrir_ms"], 0),
                     fmt(resume["pico_mb"], 0)))
        summary.setdefault("cpu", {})[motor] = resume
    if rows:
        print("### Só processador, 60 falas em português\n")
        table(("Motor", "Threads", "× tempo real", "CPU por segundo de áudio, % de um núcleo", "Abrir, ms",
               "Pico de memória, MB"), rows)


def quantile(values, q):
    values = sorted(values)
    return values[min(len(values) - 1, int(len(values) * q))] if values else None


def dictation(audios, results, summary):
    references = manifest(audios / "pt.tsv")
    rows = []
    for path in sorted(results.glob("ditado-*.jsonl")):
        lines, resume = read(path)
        motor = path.stem[len("ditado-"):]
        scores = score(lines, references)
        wer = 100 * sum(s[1] for s in scores) / sum(s[2] for s in scores)
        ends = [l["fim_ms"] for l in lines]
        firsts = [l["primeiro_texto_s"] for l in lines if l["primeiro_texto_s"] is not None]
        cpu = 100 * sum(l["cpu_s"] for l in lines) / sum(l["fala_s"] for l in lines)
        rows.append((label(motor), resume.get("aparelho", ""), fmt(statistics.median(ends), 0),
                     fmt(quantile(ends, 0.95), 0), fmt(max(ends), 0),
                     fmt(statistics.median(firsts), 2) if firsts else "—", f"{len(firsts)}/{len(lines)}",
                     fmt(cpu, 0), fmt(wer), fmt(resume.get("pico_mb"), 0)))
        summary.setdefault("ditado", {})[motor] = {
            "fim_mediana_ms": statistics.median(ends), "fim_p95_ms": quantile(ends, 0.95), "fim_pior_ms": max(ends),
            "primeiro_texto_mediana_s": statistics.median(firsts) if firsts else None,
            "com_parcial": len(firsts), "falas": len(lines), "cpu_de_um_nucleo": cpu / 100,
            "erro_por_palavra": round(wer, 2), "pico_mb": resume.get("pico_mb"), "aparelho": resume.get("aparelho"),
        }
    if rows:
        print("### Ditado em tempo real, 40 falas curtas em português\n")
        table(("Motor", "Aparelho", "Fim da fala ao texto, mediana ms", "p95 ms", "Pior ms",
               "Primeiro texto na tela, mediana s", "Falas com parcial", "CPU, % de um núcleo",
               "Erro por palavra, %", "Pico de memória, MB"), rows)


def live(audios, results, summary):
    marks = [l.split("\t") for l in (audios / "continuo.tsv").read_text(encoding="utf-8").splitlines() if l]
    marks = [(float(m[0]), float(m[1]), m[2]) for m in marks]
    reference = [w for m in marks for w in words(m[2])]
    rows = []
    for path in sorted(results.glob("aovivo-*.jsonl")):
        events, resume = read(path)
        motor = path.stem[len("aovivo-"):]
        final = [e for e in events if e["tipo"] == "final"]
        said = [w for e in final for w in words(e["texto"])]
        wer = 100 * distance(reference, said) / len(reference)
        first, whole, done = [], [], []
        for start, end, _ in marks:
            # Texto que já cobre o começo da fala, a fala inteira (meio segundo de folga) e a
            # fala inteira em texto definitivo.
            seen = [e["t"] - start for e in events if e["de"] < end and e["ate"] > start + 0.3]
            shown = [e["t"] - end for e in events if e["de"] < end and e["ate"] >= end - 0.5]
            fixed = [e["t"] - end for e in final if e["de"] < end and e["ate"] >= end - 0.5]
            first.append(min(seen) if seen else None)
            whole.append(min(shown) if shown else None)
            done.append(min(fixed) if fixed else None)
        def stats(values):
            got = [v for v in values if v is not None]
            return (statistics.median(got) if got else None, quantile(got, 0.9), max(got) if got else None,
                    len(values) - len(got))
        f, w, d = stats(first), stats(whole), stats(done)
        within = sum(1 for v in first if v is not None and v <= 3)
        partials = sum(1 for e in events if e["tipo"] == "parcial")
        rows.append((label(motor), resume.get("aparelho", ""), f"{fmt(f[0])} / {fmt(f[1])} / {fmt(f[2])}",
                     f"{within}/{len(marks)}", f"{fmt(w[0])} / {fmt(w[1])} / {fmt(w[2])}",
                     f"{fmt(d[0])} / {fmt(d[1])} / {fmt(d[2])}", fmt(partials / resume["audio_s"] * 60, 0),
                     fmt(resume["cpu_de_um_nucleo"] * 100, 0), fmt(resume.get("pico_mb"), 0), fmt(wer)))
        summary.setdefault("aovivo", {})[motor] = {
            "primeiro_texto_s": f[:3], "primeiro_texto_em_3s": within, "falas": len(marks),
            "fala_inteira_na_tela_s": w[:3], "fala_inteira_definitiva_s": d[:3],
            "sem_cobertura": [f[3], w[3], d[3]], "parciais_por_minuto": partials / resume["audio_s"] * 60,
            "cpu_de_um_nucleo": resume["cpu_de_um_nucleo"], "pico_mb": resume.get("pico_mb"),
            "erro_por_palavra": round(wer, 2), "aparelho": resume.get("aparelho"), "fim_ms": resume.get("fim_ms"),
        }
    if rows:
        print(f"### Ao vivo, {len(marks)} falas em {round(marks[-1][1])} s de áudio contínuo\n")
        print("Os três atrasos são mediana / percentil 90 / pior, em segundos.\n")
        table(("Motor", "Aparelho", "Do começo da fala ao primeiro texto", "Até 3 s",
               "Do fim da fala à fala inteira na tela", "Do fim da fala ao texto definitivo",
               "Atualizações por minuto", "CPU, % de um núcleo", "Pico de memória, MB", "Erro por palavra, %"), rows)


def no_speech(results, summary):
    rows = []
    for path in sorted(results.glob("semfala-*.jsonl")):
        events, resume = read(path)
        clip, motor = path.stem[len("semfala-"):].split("-", 1)
        final = " ".join(e["texto"] for e in events if e["tipo"] == "final")
        shown = max((len(words(e["texto"])) for e in events), default=0)
        rows.append((clip, label(motor), len(words(final)), shown, final[:80] or "—",
                     fmt(resume["cpu_de_um_nucleo"] * 100, 0)))
        summary.setdefault("sem_fala", {}).setdefault(clip, {})[motor] = {
            "palavras_definitivas": len(words(final)), "maximo_na_tela": shown, "texto": final,
            "cpu_de_um_nucleo": resume["cpu_de_um_nucleo"],
        }
    if rows:
        print("### Áudio sem fala, 30 s cada, pelo caminho ao vivo\n")
        table(("Áudio", "Motor", "Palavras definitivas", "Máximo de palavras na tela", "Texto", "CPU, % de um núcleo"), rows)


def long(results, summary):
    rows = []
    for path in sorted(results.glob("longo-*.jsonl")):
        laps, resume = read(path)
        motor = path.stem[len("longo-"):]
        memory = [l["memoria_mb"] for l in laps]
        said = [l["palavras"] for l in laps]
        rows.append((label(motor), fmt(resume["audio_s"] / 60, 0), resume["pistas"],
                     " ".join(fmt(m, 0) for m in memory), fmt(max(l["pico_mb"] for l in laps), 0),
                     f"{min(said)} a {max(said)}", fmt(resume["vezes_tempo_real"], 1)))
        summary.setdefault("longo", {})[motor] = {
            "audio_s": resume["audio_s"], "pistas": resume["pistas"], "memoria_mb_por_volta": memory,
            "pico_mb": max(l["pico_mb"] for l in laps), "palavras_por_volta": said,
            "vezes_tempo_real": resume["vezes_tempo_real"], "cpu_s": resume["cpu_s"],
        }
    if rows:
        print("### Sessão longa do tinyasr, o mesmo áudio de 6 min dez vezes seguidas\n")
        table(("Rodada", "Minutos de áudio", "Sessões ao mesmo tempo", "Memória ao fim de cada volta, MB",
               "Pico, MB", "Palavras por volta", "× tempo real por sessão"), rows)


def language(results, summary):
    rows = []
    for seconds in (3, 5, 10):
        cells, times = [], []
        for code in ("pt", "en", "es"):
            path = results / f"idioma-{code}-{seconds}s.jsonl"
            if not path.exists():
                break
            lines, _ = read(path)
            right = sum(1 for l in lines if l["idioma"] == code)
            cells.append(f"{right}/{len(lines)}")
            times += [l["ms"] for l in lines]
            summary.setdefault("idioma", {}).setdefault(f"{seconds}s", {})[code] = [right, len(lines)]
        else:
            rows.append((f"{seconds} s", *cells, fmt(statistics.median(times), 0)))
    if rows:
        print("### Detecção de idioma do tinylid entre pt, en e es\n")
        table(("Áudio ouvido", "Português", "Inglês", "Espanhol", "Tempo mediano, ms"), rows)


def terms(audios, results, summary):
    path = audios / "termos.tsv"
    if not path.exists():
        return
    references = manifest(path)
    suggested = {t.strip().lower() for t in (audios / "termos.palavras").read_text(encoding="utf-8").split(",")}
    rows = []
    for path in sorted(results.glob("termos-*.jsonl")):
        lines, _ = read(path)
        motor = path.stem[len("termos-"):]
        hit = {"nomes": [0, 0], "técnicos": [0, 0]}
        intruders = 0
        for line in lines:
            reference, term = references[Path(line["arquivo"]).name]
            said = set(words(line["texto"]))
            if term:
                group = hit["técnicos" if term in ("GitHub", "Kubernetes", "PostgreSQL", "Docker") else "nomes"]
                group[1] += 1
                group[0] += term.lower() in said
            intruders += bool((said & suggested) - set(words(reference)))
        scores = score(lines, references)
        wer = 100 * sum(s[1] for s in scores) / sum(s[2] for s in scores)
        rows.append((label(motor), f"{hit['nomes'][0]}/{hit['nomes'][1]}", f"{hit['técnicos'][0]}/{hit['técnicos'][1]}",
                     intruders, fmt(wer)))
        summary.setdefault("termos", {})[motor] = {"nomes": hit["nomes"], "tecnicos": hit["técnicos"],
                                                   "falas_com_termo_intruso": intruders, "erro_por_palavra": round(wer, 2)}
    if rows:
        print("### Dicionário: 28 falas sintéticas com os dez termos sugeridos\n")
        table(("Motor", "Nomes certos", "Termos técnicos certos", "Falas com termo intruso", "Erro por palavra, %"), rows)


def main():
    audios, results = Path(sys.argv[1]), Path(sys.argv[2])
    summary = {}
    accuracy(audios, results, summary)
    speed(results, summary)
    dictation(audios, results, summary)
    live(audios, results, summary)
    no_speech(results, summary)
    long(results, summary)
    language(results, summary)
    terms(audios, results, summary)
    if len(sys.argv) > 3:
        Path(sys.argv[3]).write_text(json.dumps(summary, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    main()
