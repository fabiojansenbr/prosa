"""Controles negativos sem exigir GPU nem modelo local."""
import json
from pathlib import Path
import runpy
import unittest
from unittest.mock import patch
from subprocess import CompletedProcess

modulo = runpy.run_path(Path(__file__).with_name("comparar-repetir.py"))


class CompararRepetir(unittest.TestCase):
    def test_recusa_troca_omissao_e_silencio_com_texto(self):
        arquivos = ["a", "b", "silencio", "a"]
        for textos, aparelho in [
            (["fala", "outra", "", "fala"], "cpu"),
            (["fala", "outra", "", "fala"], "metal:"),
            (["fala", "outra", "ruído", "fala"], "metal:M2"),
            (["fala", "", "", "fala"], "metal:M2"),
            (["fala", "outra", "", "mudou"], "metal:M2"),
            (["fala", "outra", ""], "metal:M2"),
        ]:
            linhas = [json.dumps(dict(arquivo=a, texto=t)) for a, t in zip(arquivos, textos)]
            with self.subTest(textos=textos, aparelho=aparelho), self.assertRaises(ValueError):
                modulo["conferir"]("metal", arquivos, "\n".join(linhas),
                                  f"Dispositivo em uso {aparelho}")

    @patch("subprocess.run")
    def test_diferenca_de_grafia_ou_pontuacao_reprova(self, executar):
        def lote(args, **_):
            self.assertEqual(args[4], "--repetir")
            cpu = args[3] == "cpu"
            nome = "cpu" if cpu else "metal:M2"
            texto = "Mesa para 4?" if cpu else variante
            linhas = [json.dumps(dict(arquivo=str(a), texto=t))
                      for a, t in zip(args[5:], [texto, "B", "C", "D", "", texto], strict=True)]
            return CompletedProcess(args, 0, "\n".join(linhas), f"Dispositivo em uso {nome}")

        executar.side_effect = lote
        for variante in ("Mesa para quatro?", "Mesa para 4."):
            with self.subTest(variante=variante), self.assertRaisesRegex(SystemExit, "fala1.wav"):
                modulo["comparar"]("avaliar", "modelo", "metal")


if __name__ == "__main__":
    unittest.main()
