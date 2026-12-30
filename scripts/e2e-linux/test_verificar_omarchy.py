"""Controles das séries pareadas do ensaio 025."""
from hashlib import sha256
import json
from pathlib import Path
import random
from tempfile import TemporaryDirectory
import unittest

from latencia import resumo
from verificar_omarchy import sem_duplicatas, verificar


def serie(sufixo="-r2"):
    pasta = Path(__file__).resolve().parents[2] / "docs/evidencias"
    return json.loads((pasta / f"025-omarchy{sufixo}.json").read_text())


class Omarchy(unittest.TestCase):
    def test_preciso_na_rtx_inclui_as_tres_omissoes_no_p95_e_na_wer(self):
        dados = serie("-rtx")
        r = verificar(dados)["preciso"]
        falhas = [(uid, erros) for uid, _, ns, erros in dados["registros"] if ns is None]
        self.assertEqual(falhas, [("cv9353", 6)] * 3)
        self.assertEqual((r["entregas"], r["ate_300_ms"], r["corretas_ate_300_ms"]),
                         (114, 72, 39))
        self.assertEqual((r["p95_ms"], r["p95_entregas_ms"]), (328.354308, 326.030949))
        self.assertEqual((r["erros"], r["wer"], r["frases_corretas"]), (123, 26.97, 63))
        self.assertFalse(r["meta_300_ms"])

    def test_r4_na_rtx_atinge_a_meta_de_tempo_mesmo_com_tres_omissoes(self):
        dados = serie("-rtx-r4")
        r = verificar(dados)["preciso"]
        falhas = [(uid, erros) for uid, _, ns, erros in dados["registros"] if ns is None]
        self.assertEqual(falhas, [("cv9353", 6)] * 3)
        self.assertEqual((r["tentativas"], r["entregas"], r["falhas"]), (117, 114, 3))
        self.assertEqual((r["ate_300_ms"], r["corretas_ate_300_ms"]), (114, 63))
        self.assertEqual((r["mediana_ms"], r["p95_ms"]), (234.380157, 269.01859))
        self.assertEqual((r["erros"], r["wer"], r["frases_corretas"]), (121, 26.54, 63))
        self.assertTrue(r["meta_300_ms"])

    def test_reproduz_as_quatro_series_em_cpu(self):
        for versao, modelo, valores in [
            ("", "base", (87, 56, 286, 62.72, 27, 326.48)),
            ("", "small", (109, 37, 131, 28.73, 57, 714.29)),
            ("-r2", "base", (87, 61, 283, 62.06, 27, 327.44)),
            ("-r2", "small", (107, 42, 142, 31.14, 53, 1032.83)),
        ]:
            with self.subTest(versao=versao, modelo=modelo):
                r = verificar(serie(versao))[modelo]
                self.assertEqual((r["tentativas"], r["palavras"]), (117, 456))
                self.assertIsNone(r["p95_ms"])
                self.assertFalse(r["meta_300_ms"])
                if versao == "-r2":
                    self.assertEqual(r["corretas_ate_300_ms"], 22)
                self.assertEqual((r["entregas"], r["ate_300_ms"], r["erros"], r["wer"],
                                  r["frases_corretas"], round(r["p95_entregas_ms"], 2)), valores)

    def test_modelo_unico_limite_de_112_entregas_e_falhas_com_bruto(self):
        d = serie()
        d["sha256_jsonl"] = {"preciso": "1" * 64}
        d["colunas"] = ["id", "palavras", "tempo_preciso_ns", "erros_preciso"]
        for entregas in (0, 111, 112):
            d["registros"] = [[*row[:2], 300_000_000 if i < entregas else None, 0]
                              for i, row in enumerate(d["registros"])]
            r = verificar(d)["preciso"]
            self.assertEqual(r["meta_300_ms"], entregas == 112)
            self.assertEqual(r["p95_ms"], 300 if entregas == 112 else None)
            self.assertEqual(r["p95_entregas_ms"], 300 if entregas else None)
            self.assertEqual(r["frases_corretas"], 117)
            self.assertEqual(r["corretas_ate_300_ms"], entregas)
        d["registros"][0][2] += 1
        d["registros"][1][3] = 1
        r = verificar(d)["preciso"]
        self.assertFalse(r["meta_300_ms"])
        self.assertEqual(r["corretas_ate_300_ms"], 110)

    def test_rejeita_perdas_duplicacoes_e_mudancas_de_ordem_ou_referencia(self):
        d = serie()
        rows = d["registros"]
        ref_alterada = [rows[0][0], 12, *rows[0][2:]]
        for registros in (rows[:-1], [rows[0][:-1], *rows[1:]], rows[::-1],
                          [ref_alterada, *rows[1:]], [rows[1], *rows[1:]]):
            with self.assertRaises(ValueError):
                verificar(dict(d, registros=registros))

    def test_rejeita_campos_invalidos(self):
        for coluna, valor in [(2, False), (2, -1), (3, None), (5, 1.1), (5, -1), (5, True)]:
            d = serie()
            d["registros"][0][coluna] = valor
            with self.assertRaises(ValueError):
                verificar(d)
        d = serie()
        d["colunas"][3] = "erros_small"
        with self.assertRaisesRegex(ValueError, "Colunas"):
            verificar(d)
        with self.assertRaisesRegex(ValueError, "duplicada"):
            json.loads('{"base":1,"base":2}', object_pairs_hook=sem_duplicatas)

    def test_confere_hashes_se_arquivos_disponiveis(self):
        d = serie()
        with TemporaryDirectory() as tmp:
            caminho = Path(tmp, "arquivo")
            caminho.write_bytes(b"teste")
            d["pacote_sha256"] = d["sha256_jsonl"]["base"] = sha256(b"teste").hexdigest()
            verificar(d, caminho, {"base": caminho})
            caminho.write_bytes(b"alterado")
            with self.assertRaisesRegex(ValueError, "divergente"):
                verificar(d, pacote=caminho)
            with self.assertRaisesRegex(ValueError, "divergente"):
                verificar(d, jsonl={"base": caminho})
        d["sha256_jsonl"]["small"] = "1234"
        with self.assertRaisesRegex(ValueError, "inválido"):
            verificar(d)


class ConferenciaJsonl(unittest.TestCase):
    def setUp(self):
        pasta = TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.log = Path(pasta.name, "resultados.jsonl")
        self.manifesto = Path(pasta.name, "curtos.json")
        self.dados = serie()
        self.dados["colunas"] = ["id", "palavras", "tempo_preciso_ns", "erros_preciso"]
        # Reconstituir a ordem do manifesto com as contagens publicadas.
        indices = list(range(39))
        rng = random.Random(42)
        ordem = []
        for rodada in range(1, 4):
            rng.shuffle(indices)
            ordem.extend((rodada, i) for i in indices)
        clipes = [None] * 39
        for (_, i), (nome, n, *_) in zip(ordem, self.dados["registros"]):
            clipes[i] = dict(id=nome, referencia="Olá " * n, sha256=f"{i:064x}")
        self.manifesto.write_text(json.dumps(clipes))
        self.eventos = [
            dict(etapa="latencia", modelo="large-v3-turbo-q8_0",
                 clipes={f"amostra{i}": [f"amostra{i}"] for i in indices}),
            dict(inicio="normal"),
            dict(teste="aquecimento", colado="Olá", ms=17,
                 item=dict(id=1, app="gtk application", failed=0, raw="Olá", text="Olá")),
        ]
        tempos = []
        for pos, (rodada, i) in enumerate(ordem):
            nome = f"latencia-{rodada}-amostra{i}"
            amostra, n = self.dados["registros"][pos][:2]
            # O primeiro ditado foi reconhecido mas não colado. O segundo
            # foi descartado como silêncio. Os demais perderam um acento.
            ns = None if pos < 2 else 123_456_789
            bruto = "" if pos == 1 else "OLÁ " * (n - 1) + ("OLÁ" if pos == 0 else "ola")
            item = dict(id=pos+2, app="gtk application", raw=bruto, text=bruto, failed=int(pos == 1))
            if pos == 1:
                item["error"] = "Não ouvi nenhuma fala"
            self.eventos.extend([
                dict(teste=nome, colado=bruto if ns else "", item=item, ms=123 if ns else None),
                dict(caso=nome, passou=ns is not None),
                dict(medicao=nome, ns=ns),
            ])
            erros = {0: 0, 1: n}.get(pos, 1)
            self.dados["registros"][pos] = [amostra, n, ns, erros]
            tempos.append(ns)
        self.eventos.append(dict(latencia=resumo(tempos)))

    def conferir(self, eventos):
        self.log.write_text("".join(json.dumps(e) + "\n" for e in eventos))
        self.dados["sha256_jsonl"] = {"preciso": sha256(self.log.read_bytes()).hexdigest()}
        return verificar(self.dados, jsonl={"preciso": self.log}, manifesto=self.manifesto)

    def test_recalcula_bruto_com_os_dois_relogios_sem_imprimir_textos(self):
        antigo = self.conferir(self.eventos)["preciso"]
        self.assertEqual(antigo.pop("relogio"), "time_ns")
        # Simular a marca GTK inválida com escrita e bruto preservados.
        self.eventos[3]["colado"] = self.eventos[3]["item"]["text"]
        self.eventos.insert(2, dict(relogio="monotonic_ns", evento="Gtk.Entry::changed"))
        novo = self.conferir(self.eventos)["preciso"]
        self.assertEqual(novo.pop("relogio"), "monotonic_ns")
        self.assertEqual(novo, antigo)
        self.assertEqual((novo["entregas"], novo["erros"], novo["frases_corretas"]), (115, 121, 1))
        self.assertNotIn("OLÁ", str(novo))
        self.eventos[2]["evento"] = "outro"
        with self.assertRaisesRegex(ValueError, "GTK"):
            self.conferir(self.eventos)

    def test_rejeita_inconsistencias_mesmo_com_hash_atualizado(self):
        teste = self.eventos[9]
        for indice, alteracao in [
            (0, dict(modelo="base-q8_0")),
            (2, dict(colado="")),
            (6, dict(item=dict(self.eventos[6]["item"], error="Falha de abertura"))),
            (9, dict(item=dict(teste["item"], id=3))),
            (9, dict(item=dict(teste["item"], raw="incorreto"))),
            (9, dict(item=None)),
            (9, dict(colado="diferente")),
            (9, dict(ms=124)),
            (10, dict(passou=False)),
            (11, dict(ns=123_456_790)),
            (11, dict(medicao="latencia-4-amostra0")),
            (-1, dict(latencia={})),
        ]:
            with self.subTest(indice=indice, campos=list(alteracao)):
                eventos = list(self.eventos)
                eventos[indice] = dict(eventos[indice], **alteracao)
                with self.assertRaises(ValueError):
                    self.conferir(eventos)

    def test_rejeita_tentativas_sem_bruto_duplicadas_ou_extras(self):
        e = self.eventos
        with self.assertRaisesRegex(ValueError, "sem bruto"):
            self.conferir(e[:3] + e[4:])
        for alterado in [e[:6] + e[3:], e[:6] + e[9:], e[:-1], e + [e[-1]]]:
            with self.assertRaises(ValueError):
                self.conferir(alterado)

    def test_exige_log_e_manifesto_correspondentes(self):
        self.conferir(self.eventos)
        with self.assertRaisesRegex(ValueError, "--jsonl"):
            verificar(self.dados, manifesto=self.manifesto)
        clipes = json.loads(self.manifesto.read_text())
        clipes.reverse()
        self.manifesto.write_text(json.dumps(clipes))
        with self.assertRaisesRegex(ValueError, "Manifesto"):
            self.conferir(self.eventos)
