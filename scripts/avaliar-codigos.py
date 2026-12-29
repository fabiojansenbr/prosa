"""Mede o reconhecimento de códigos de quatro algarismos ditados em português."""
import argparse
import array
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import random
import re
import runpy
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory
import unicodedata
import unittest
import wave

DIGITOS = "zero um dois três quatro cinco seis sete oito nove".split()


def referencias():
    # Cada voz lê 500 códigos. Metade deles começa com zero.
    rng = random.Random(42)
    codigos = rng.sample(range(1000), 500) + rng.sample(range(1000, 10000), 500)
    for i, n in enumerate(codigos):
        yield dict(codigo=f"{n:04}", voz=("Luciana", "Joana")[i % 2],
                   ritmo=(150, 165, 180, 195)[(i // 2) % 4])


def sintetizar(pasta, caso):
    caminho = pasta / (caso["codigo"] + ".wav")
    fala = "Código " + " ".join(DIGITOS[int(d)] for d in caso["codigo"]) + "."
    subprocess.run(["say", "-v", caso["voz"], "-r", str(caso["ritmo"]),
                    "--file-format=WAVE", "--data-format=LEI16@16000",
                    "-o", caminho, fala], check=True, timeout=30)
    return dict(caso, sha256=conferir_audio(caminho))


def conferir_audio(caminho):
    if caminho.is_symlink() or not caminho.is_file() or caminho.stat().st_size > 256_000:
        raise ValueError(f"Arquivo de áudio inválido em {caminho}")
    with wave.open(str(caminho)) as wav:
        if (wav.getnchannels(), wav.getsampwidth(), wav.getframerate()) != (1, 2, 16000):
            raise ValueError(f"Formato incorreto em {caminho}")
        pcm = array.array("h", wav.readframes(wav.getnframes()))
        if sys.byteorder == "big":
            pcm.byteswap()
        if not 16000 <= len(pcm) == wav.getnframes() <= 80000 or max(map(abs, pcm)) < 2000:
            raise ValueError(f"Duração ou sinal inválido em {caminho}")
    return sha256(caminho.read_bytes()).hexdigest()


def gerar(pasta):
    pasta.mkdir()
    with ThreadPoolExecutor(max_workers=4) as pool:
        casos = list(pool.map(lambda caso: sintetizar(pasta, caso), referencias()))
    if len({c["sha256"] for c in casos}) != len(casos):
        raise ValueError("Áudios repetidos")
    (pasta / "codigos.json").write_text(json.dumps(casos, indent=2) + "\n")


def carregar(pasta):
    manifesto = pasta / "codigos.json"
    if manifesto.is_symlink() or not manifesto.is_file() or manifesto.stat().st_size > 512_000:
        raise ValueError("Manifesto ausente ou inválido")
    casos = json.loads(manifesto.read_text())
    vistos = set()
    for caso, esperado in zip(casos, referencias(), strict=True):
        if any(caso[k] != v for k, v in esperado.items()):
            raise ValueError("As referências mudaram de ordem ou conteúdo")
        caminho = pasta / (caso["codigo"] + ".wav")
        digest = conferir_audio(caminho)
        if digest != caso["sha256"] or digest in vistos:
            raise ValueError(f"Áudio repetido ou alterado em {caminho}")
        vistos.add(digest)
    return casos


def leitura(texto):
    """Só dígitos ou seus nomes individuais, sem ignorar sinais, valores ou sufixos."""
    frase = unicodedata.normalize("NFC", texto.strip().casefold())
    if len(frase.splitlines()) != 1:
        return None
    partes = re.fullmatch(r"(?:código[,:]?\s+)?([a-zê0-9]+(?:\s+[a-zê0-9]+)*)[.?!]?", frase)
    if not partes:
        return None
    resultado = ""
    for valor in partes[1].split():
        if valor.isdigit():
            resultado += valor
        elif valor in DIGITOS:
            resultado += str(DIGITOS.index(valor))
        else:
            return None
    return resultado


def classificar(codigo, texto):
    valor = leitura(texto)
    if not texto.strip():
        return "vazio"
    if valor is None:
        # Uma lista contém os dígitos, mas não foi entregue como código único.
        lista = re.fullmatch(r"(?:código[,:]?\s+)?([0-9](?:, +[0-9]){3})[.?!]?",
                             texto.strip().casefold())
        if lista and re.sub("[, ]", "", lista[1]) == codigo:
            return "lista"
        frases = texto.strip().removesuffix(".").split(". ")
        if len(frases) == 2 and all(leitura(parte) == codigo for parte in frases):
            return "duplicado"
        return "fora_do_formato"
    if codigo == valor:
        return "correto"
    if 0 < len(valor) < len(codigo) and valor.zfill(len(codigo)) == codigo:
        return "perdeu_zeros_iniciais"
    if any(codigo[i] == codigo[i-1] and codigo[:i] + codigo[i+1:] == valor
           for i in range(1, len(codigo))):
        return "perdeu_repeticao"
    return "digitos_diferentes"


def resumo(casos, textos):
    grupos = {}
    for caso, texto in zip(casos, textos, strict=True):
        codigo = caso["codigo"]
        classe = classificar(codigo, texto)
        for grupo in ("total", caso["voz"], "com_zero" if codigo.startswith("0") else "sem_zero",
                      str(caso["ritmo"])):
            dados = grupos.setdefault(grupo, dict(casos=0, correto=0, perdeu_zeros_iniciais=0,
                                                  perdeu_repeticao=0, duplicado=0, lista=0,
                                                  digitos_diferentes=0, fora_do_formato=0, vazio=0))
            dados["casos"] += 1
            dados[classe] += 1
    return grupos


def assinatura(caminho):
    digest = sha256()
    with caminho.open("rb") as arquivo:
        for bloco in iter(lambda: arquivo.read(1024 * 1024), b""):
            digest.update(bloco)
    return digest.hexdigest()


def dispositivo(log, backend):
    prefixo = "Dispositivo em uso "
    ids = [linha.removeprefix(prefixo) for linha in log.splitlines() if linha.startswith(prefixo)]
    if len(ids) != 1 or not (ids[0] == backend == "cpu" or ids[0].startswith(backend + ":")):
        raise ValueError("Não foi possível confirmar o dispositivo")
    return ids[0]


def avaliar(pasta, avaliador, modelo, backend, registros=None):
    casos = carregar(pasta)
    avaliador = avaliador.resolve(strict=True)
    hashes = assinatura(avaliador), assinatura(modelo)
    metricas = runpy.run_path(str(Path(__file__).with_name("avaliar-precisao.py")))
    textos, aparelhos = [], set()
    for i in range(0, len(casos), 100):
        arquivos = [pasta / (c["codigo"] + ".wav") for c in casos[i:i+100]]
        processo = subprocess.run([avaliador, modelo, "--backend", backend, *arquivos],
                                  capture_output=True, text=True)
        if processo.returncode:
            sys.stderr.write(processo.stderr)
            processo.check_returncode()
        aparelhos.add(dispositivo(processo.stderr, backend))
        if len(aparelhos) != 1:
            raise ValueError("Mudança de dispositivo entre os lotes")
        textos.extend(metricas["align"](arquivos, list(map(json.loads, processo.stdout.splitlines()))))
    if carregar(pasta) != casos or hashes != (assinatura(avaliador), assinatura(modelo)):
        raise ValueError("O conjunto, o avaliador ou o modelo mudou durante o ensaio")
    if registros:
        registrar(registros, casos, textos)
    return relatorio(casos, textos, modelo, aparelhos.pop(), hashes)


def registrar(destino, casos, textos):
    with destino.open("x", encoding="utf-8", newline="\n") as saida:
        for caso, texto in zip(casos, textos, strict=True):
            print(json.dumps([caso["codigo"], texto], ensure_ascii=False), file=saida)


def relatorio(casos, textos, modelo, aparelho, hashes):
    def soma(valores):
        dados = json.dumps(valores, ensure_ascii=False, separators=(",", ":"))
        return sha256(dados.encode()).hexdigest()

    return dict(modelo=modelo.name, dispositivo=aparelho, sha256_avaliador=hashes[0],
                sha256_modelo=hashes[1], sha256_audios=soma([c["sha256"] for c in casos]),
                sha256_textos=soma(textos), resultados=resumo(casos, textos))


class Testes(unittest.TestCase):
    def test_amostra(self):
        casos = list(referencias())
        self.assertEqual(len(set(c["codigo"] for c in casos)), 1000)
        for voz in ("Joana", "Luciana"):
            self.assertEqual(sum(c["voz"] == voz for c in casos), 500)
            self.assertEqual(sum(c["voz"] == voz and c["codigo"].startswith("0")
                                 for c in casos), 250)

    def test_formato(self):
        for texto in ("Código: 0013.", "zero zero um três", "Código, 00 1 três", "0 0 1 3"):
            self.assertEqual(leitura(texto), "0013")
        for texto in ("013", "Código 0013,00", "Código -0013", "+0013", "0013 ou 0012",
                      "Código 0013%", "0013A", "0.013", "Código 0133", "Código um 0013"):
            self.assertNotEqual(leitura(texto), "0013")

    def test_nao_junta_linhas_e_distingue_perda_parcial_de_zeros(self):
        self.assertIsNone(leitura("Código 00\n42"))
        casos = [dict(voz="Luciana", ritmo=180, codigo=v) for v in ("0042", "0006", "0000")]
        self.assertEqual(resumo(casos, ["042", "006", "00"])["total"]["perdeu_zeros_iniciais"], 3)

    def test_dispositivo_exigido(self):
        log = "Dispositivo em uso metal:Apple M2"
        self.assertEqual(dispositivo(log, "metal"), "metal:Apple M2")
        self.assertEqual(dispositivo("Dispositivo em uso cpu", "cpu"), "cpu")
        for invalido in ("", log + "\n" + log, "Dispositivo em uso cpu"):
            with self.assertRaises(ValueError):
                dispositivo(invalido, "metal")

    def test_recusa_wav_trocado(self):
        with TemporaryDirectory() as tmp:
            pasta = Path(tmp)
            caso = next(referencias())
            caminho = pasta / (caso["codigo"] + ".wav")
            with wave.open(str(caminho), "wb") as wav:
                wav.setparams((1, 2, 16000, 0, "NONE", ""))
                wav.writeframes(b"\x00\x30" * 16000)
            self.assertEqual(conferir_audio(caminho), assinatura(caminho))
            (pasta / "codigos.json").write_text(json.dumps([dict(caso, sha256="0" * 64)]))
            with self.assertRaisesRegex(ValueError, "alterado"):
                carregar(pasta)

    def test_lista_nao_confunde_decimal_com_codigo(self):
        self.assertEqual(classificar("5649", "Código 5, 6, 4, 9."), "lista")
        for texto in ("Código 5, 6, 9, 4.", "Código 56,49", "5,6,4,9"):
            self.assertEqual(classificar("5649", texto), "fora_do_formato")

    def test_registros_do_ensaio(self):
        raiz = Path(__file__).resolve().parents[1]
        linhas = (raiz / "crates/prosa-core/tests/codigos-sinteticos.jsonl").read_text(encoding="utf-8")
        pares = list(map(json.loads, linhas.splitlines()))
        casos = list(referencias())
        self.assertEqual([r[0] for r in pares], [c["codigo"] for c in casos])
        medido = json.loads((raiz / "docs/evidencias/025-codigos.json").read_text(encoding="utf-8"))
        textos = [r[1] for r in pares]
        self.assertEqual(resumo(casos, textos), medido["resultados"])
        dados = json.dumps(textos, ensure_ascii=False, separators=(",", ":"))
        self.assertEqual(sha256(dados.encode()).hexdigest(), medido["sha256_textos"])

    def test_releitura_preserva_a_repeticao_que_existe_no_audio(self):
        raiz = Path(__file__).resolve().parents[1]
        linhas = (raiz / "crates/prosa-core/tests/codigos-sinteticos.jsonl").read_text(encoding="utf-8")
        codigos = [k for k, s in map(json.loads, linhas.splitlines()) if classificar(k, s) == "duplicado"]
        dados = json.loads((raiz / "docs/evidencias/025-repetir.json").read_text(encoding="utf-8"))
        self.assertEqual(dados["referencias"], codigos)
        ensaios = dados["ensaios"]
        self.assertEqual(len(ensaios), 4)
        contagens = {}
        for item in ensaios:
            n = item["copias"]
            acertos = sum(re.findall(r"\w+", texto.casefold()) == ["código", k] * n
                          for k, texto in zip(codigos, item["textos"], strict=True))
            self.assertEqual(acertos, item["corretas"])
            contagens[n, item["janela"]] = acertos
        self.assertEqual(contagens, {(1, "normal"): 0, (1, "completa"): 22,
                                      (2, "normal"): 6, (2, "completa"): 22})

    def test_duplicacao_e_repeticao(self):
        self.assertEqual(classificar("0603", "código 0603. Código 0603."), "duplicado")
        self.assertEqual(classificar("0603", "Código 0603. Código 0604."), "fora_do_formato")
        self.assertEqual(classificar("0811", "Código 081."), "perdeu_repeticao")
        self.assertEqual(classificar("0811", "Código 811."), "perdeu_zeros_iniciais")
        self.assertEqual(classificar("0811", "Código 088."), "digitos_diferentes")

    def test_falhas_entram_no_denominador(self):
        casos = [dict(voz="Joana", ritmo=165, codigo="0042")] * 5
        textos = ["Código 0042", "42", "0024", "0042 reais", ""]
        self.assertEqual(resumo(casos, textos)["total"], dict(
            casos=5, correto=1, perdeu_zeros_iniciais=1,
            perdeu_repeticao=0, duplicado=0, lista=0, digitos_diferentes=1, fora_do_formato=1, vazio=1))
        with self.assertRaises(ValueError):
            resumo(casos, textos[:-1])

    def test_releitura_seletiva_do_preciso(self):
        raiz = Path(__file__).resolve().parents[1]
        pasta = raiz / "docs/evidencias"
        antes = json.loads((pasta / "025-codigos.json").read_text(encoding="utf-8"))
        depois = json.loads((pasta / "025-releitura.json").read_text(encoding="utf-8"))
        for campo in ("sha256_audios", "sha256_modelo", "dispositivo"):
            self.assertEqual(antes[campo], depois[campo])

        def ler(nome):
            arquivo = raiz / "crates/prosa-core/tests" / nome
            return list(map(json.loads, arquivo.read_text(encoding="utf-8").splitlines()))

        r5 = ler("codigos-sinteticos.jsonl")
        r6 = ler("codigos-sinteticos-r6.jsonl")
        self.assertEqual([k for k, _ in r5], [k for k, _ in r6])
        textos = [s for _, s in r6]
        dados = json.dumps(textos, ensure_ascii=False, separators=(",", ":"))
        self.assertEqual(sha256(dados.encode()).hexdigest(), depois["sha256_textos"])
        self.assertEqual(resumo(referencias(), textos), depois["resultados"])

        duplicados = [k for k, s in r5 if classificar(k, s) == "duplicado"]
        mudancas = [k for (k, a), (_, b) in zip(r5, r6, strict=True) if a != b]
        self.assertEqual(mudancas, duplicados)
        self.assertEqual(len(duplicados), 22)
        saidas = dict(r6)
        self.assertEqual([p["copias"] for p in depois["pares"]], [1, 2])
        for par in depois["pares"]:
            for k, texto in zip(duplicados, par["textos"], strict=True):
                self.assertEqual(classificar(k, saidas[k]), "correto")
                self.assertEqual(re.findall(r"\w+", texto.casefold()), ["código", k] * par["copias"])

    def test_ensaio_em_fluxo_e_controles_gerais(self):
        pasta = Path(__file__).resolve().parents[1] / "docs/evidencias"
        dados = json.loads((pasta / "025-releitura.json").read_text(encoding="utf-8"))
        controles = dados["outros_audios"]
        self.assertEqual(controles["total"], 137)
        self.assertEqual(controles["diferencas"], [])
        self.assertEqual(controles["r5"], controles["r6"])
        duplicados = json.loads((pasta / "025-repetir.json").read_text(encoding="utf-8"))
        ordem = [(k, n) for k in duplicados["referencias"] for n in (1, 2)]
        resultados = {}
        for versao in ("r5", "r6"):
            leituras = dados["fluxo"][versao]["leituras"]
            self.assertEqual([(r["codigo"], r["copias"]) for r in leituras], ordem)
            acertos = set()
            for n in (1, 2):
                grupo = [r for r in leituras if r["copias"] == n]
                certos = {r["codigo"] for r in grupo
                          if re.findall(r"\w+", r["texto"].casefold()) == ["código", r["codigo"]] * n}
                acertos.update((k, n) for k in certos)
                tempos = sorted(r["ms"] for r in grupo)
                self.assertGreater(tempos[0], 0)
                resultados[versao, n] = len(certos), round(statistics.median(tempos)), round(tempos[20])
            if versao == "r5":
                anteriores = acertos
            else:
                self.assertTrue(anteriores <= acertos)
        self.assertEqual(resultados, {("r5", 1): (15, 181, 720), ("r5", 2): (8, 207, 767),
                                      ("r6", 1): (22, 697, 1398), ("r6", 2): (20, 1483, 1519)})

    def test_controles_independentes_de_codigos(self):
        raiz = Path(__file__).resolve().parents[1]
        arquivo = raiz / "docs/evidencias/025-controles-codigos.json"
        dados = json.loads(arquivo.read_text(encoding="utf-8"))
        casos = dados["leituras"]
        codigos = {n for c in casos for n in c["esperado"]}
        self.assertEqual(len(codigos), 32)
        self.assertTrue(codigos.isdisjoint(c["codigo"] for c in referencias()))
        self.assertTrue(all(re.fullmatch(r"[0-9]{4,6}", n) for n in codigos))

        def ditado(numero):
            return " ".join(DIGITOS[int(d)] for d in numero[0])

        for c in casos:
            self.assertEqual(re.findall(r"\d+", c["referencia"]), c["esperado"])
            self.assertEqual(re.sub(r"\d+", ditado, c["referencia"]), c["fala"])
            self.assertEqual(len(c["esperado"]), 1 if c["grupo"] == "unico" else 2)
            self.assertEqual(len(set(c["esperado"])), 2 if c["grupo"] == "distinto" else 1)
        for campo, chave in (("sha256", "audios"), ("r5", "r5"), ("r6", "r6")):
            lista = json.dumps([c[campo] for c in casos], ensure_ascii=False, separators=(",", ":"))
            self.assertEqual(sha256(lista.encode()).hexdigest(), dados["sha256_" + chave])
        self.assertEqual(dados["sha256_r6_inicial"], dados["sha256_r6"])
        self.assertEqual(dados["diferencas_entre_as_r6"], [])

        def palavras(texto):
            return re.findall(r"\w+", texto.casefold())

        grupos = {k: [c for c in casos if c["grupo"] == k]
                  for k in ("unico", "repetido", "distinto", "contexto")}
        grupos["repetido_rapido"] = [c for c in grupos["repetido"] if c["ritmo"] >= 225]
        grupos["total"] = casos
        self.assertEqual([len(g) for g in grupos.values()], [16, 16, 16, 16, 8, 64])
        for nome, grupo in grupos.items():
            medido = dados["resultados"][nome]
            self.assertEqual(sum(c["r5"] == c["r6"] for c in grupo), medido["identicas"])
            for versao in ("r5", "r6"):
                numeros = sum(re.findall(r"\d+", c[versao]) == c["esperado"] for c in grupo)
                textos = sum(palavras(c[versao]) == palavras(c["referencia"]) for c in grupo)
                self.assertEqual(medido[versao], dict(casos=len(grupo), sequencias_exatas=numeros,
                                                      palavras_exatas=textos))


if __name__ == "__main__":
    if sys.argv[1:] == ["teste"]:
        unittest.main(argv=sys.argv[:1])
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pasta", type=Path)
    parser.add_argument("--gerar", action="store_true", help="Gerar WAVs em pasta nova no macOS")
    parser.add_argument("--avaliador", type=Path)
    parser.add_argument("--registros", type=Path, help="Salvar referências e textos em JSONL novo")
    parser.add_argument("--modelo", type=Path)
    parser.add_argument("--backend", choices=("cpu", "metal", "vulkan", "cuda"), default="cpu")
    args = parser.parse_args()
    if bool(args.avaliador) != bool(args.modelo) or not (args.gerar or args.avaliador):
        parser.error("Use --gerar ou informe --avaliador e --modelo juntos")
    if args.registros and not args.avaliador:
        parser.error("--registros requer --avaliador e --modelo")
    if args.gerar:
        gerar(args.pasta)
    if args.avaliador:
        resultado = avaliar(args.pasta, args.avaliador, args.modelo, args.backend, args.registros)
        print(json.dumps(resultado, ensure_ascii=False, indent=2))
