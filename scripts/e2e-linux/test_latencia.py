"""Controles sem microfone ou compositor para a medição de ponta a ponta."""
from hashlib import sha256
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch
import wave

from latencia import preparar, registrar_edicao, resumo, tempo_edicao


class Latencia(unittest.TestCase):
    def test_mede_na_entrada_do_evento_sem_contar_a_leitura_do_campo(self):
        with TemporaryDirectory() as pasta, patch("latencia.time.monotonic_ns") as relogio:
            arquivo = Path(pasta) / "gtk.txt"
            campo = Mock()
            relogio.return_value = 300_000_040

            def ler():
                relogio.return_value += 100_000_000
                return "Texto anterior. Olá!"

            campo.get_text.side_effect = ler
            registrar_edicao(campo, arquivo)
            texto = "Texto anterior. Olá!".encode()
            self.assertEqual(tempo_edicao(arquivo, 40, texto), 300_000_000)
            self.assertEqual(arquivo.read_bytes(), texto)
            self.assertNotIn("Texto anterior", arquivo.with_suffix(".evento").read_text())

    def test_recusa_edicao_de_outra_tentativa_e_marca_inconsistente(self):
        with TemporaryDirectory() as pasta, patch("latencia.time.monotonic_ns") as relogio:
            arquivo = Path(pasta) / "gtk.txt"
            campo = Mock()
            campo.get_text.side_effect = ["Oi", "Oi de novo"]
            relogio.return_value = 110
            registrar_edicao(campo, arquivo)
            with self.assertRaisesRegex(ValueError, "intervalo"):
                tempo_edicao(arquivo, 111, b"Oi")
            relogio.return_value = 120
            registrar_edicao(campo, arquivo)
            relogio.return_value = 119
            with self.assertRaisesRegex(ValueError, "intervalo"):
                tempo_edicao(arquivo, 111, b"Oi de novo")
            relogio.return_value = 130
            self.assertEqual(tempo_edicao(arquivo, 111, b"Oi de novo"), 9)
            arquivo.write_bytes(b"XX de novo")
            for esperado in (b"Oi de novo", b"XX de novo"):
                with self.assertRaisesRegex(ValueError, "diferente"):
                    tempo_edicao(arquivo, 111, esperado)

    def test_usa_posto_arredondado_para_cima_sem_arredondar_o_tempo(self):
        ns = [300_000_001] * 6 + [300_000_000] * 95
        self.assertEqual(resumo(ns), dict(
            tentativas=101, entregas=101, falhas=0, ate_300_ms=95,
            mediana_ms=300, p95_ms=300.000001))

    def test_falhas_nao_somem_da_distribuicao(self):
        self.assertEqual(resumo([1_000_000] * 95 + [None] * 5)["p95_ms"], 1)
        self.assertIsNone(resumo([1_000_000] * 94 + [None] * 6)["p95_ms"])
        self.assertEqual(resumo([None])["falhas"], 1)
        for valores in ([], [-1], [False], [0, "1"], [3, {}]):
            with self.assertRaises(ValueError):
                resumo(valores)

    def test_somente_originais_ate_cinco_segundos(self):
        with TemporaryDirectory() as pasta:
            raiz = Path(pasta)
            casos = []
            for i, n in enumerate((80000, 80001, 40000, 32000)):
                p = raiz / f"{i}.wav"
                with wave.open(str(p), "wb") as f:
                    f.setparams((1, 2, 16000, 0, "NONE", "NONE"))
                    f.writeframes(b"\x01\x00" * n)
                casos.append(dict(id=str(i), grupo="controle" if i == 2 else "fala",
                                  referencia="teste", arquivo=str(p),
                                  tipo="ruído" if i == 3 else "original",
                                  sha256=sha256(p.read_bytes()).hexdigest()))
            manifesto = raiz / "casos.json"
            manifesto.write_text(json.dumps(casos))
            preparar(manifesto, raiz / "lote")
            selecao = (raiz / "lote/curtos.json").read_text()
            self.assertNotIn(str(raiz), selecao)
            self.assertEqual([c["id"] for c in json.loads(selecao)], ["0"])
            manifesto.write_text(json.dumps(casos + [casos[0]]))
            with self.assertRaisesRegex(ValueError, "repetido"):
                preparar(manifesto, raiz / "duplicado")
            (raiz / "0.wav").write_bytes(b"alterado")
            with self.assertRaisesRegex(ValueError, "alterado"):
                preparar(manifesto, raiz / "invalido")
