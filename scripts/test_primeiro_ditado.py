"""Controles do comparador Unix do primeiro ditado."""
import importlib.util
from pathlib import Path
from subprocess import CompletedProcess
import unittest
from unittest.mock import patch

ARQUIVO = Path(__file__).with_name("medir-primeiro-ditado.py")
SPEC = importlib.util.spec_from_file_location("medir_primeiro_ditado", ARQUIVO)
ensaio = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(ensaio)


def resultado(texto, codigo=0):
    log = f'abertura=106.5ms, até o primeiro texto=1.2s, texto="{texto}"\n'
    return CompletedProcess([], codigo, stdout="1 passed; 0 failed", stderr=log)


class Comparacao(unittest.TestCase):
    def test_detecta_divergencia_e_erro_persistente(self):
        erro = resultado("A cicilha é a maior ilha do mar Mediterrâneo.")
        certo = resultado("A Sicília é a maior ilha do mar Mediterrâneo.")
        with patch.object(ensaio.subprocess, "run", side_effect=[erro] * 15 + [certo]):
            a = ensaio.comparar(ARQUIVO, ARQUIVO, ARQUIVO)
            b = ensaio.comparar(ARQUIVO, ARQUIVO, ARQUIVO)
        self.assertTrue(a["textos_identicos"])
        self.assertFalse(a["rodadas"][0]["referencia_exata_sem_pontuacao"])
        self.assertFalse(b["textos_identicos"])
        self.assertTrue(b["rodadas"][-1]["referencia_exata_sem_pontuacao"])
        self.assertEqual("".join(r["modo"] for r in a["rodadas"]), "ABBABAAB")
        self.assertEqual(a["medianas_ms"]["B"]["primeiro_texto_ms"], 1200)
        self.assertEqual(a["medianas_ms"]["A"]["abertura_ms"], 106.5)

    def test_medicao_ausente_ou_teste_falho(self):
        for caso in [resultado("teste", 1), CompletedProcess([], 0, "", "")]:
            with patch.object(ensaio.subprocess, "run", return_value=caso):
                with self.assertRaises(RuntimeError):
                    ensaio.medir(ARQUIVO, ARQUIVO)
