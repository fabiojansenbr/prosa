"""Testes dos controles acústicos sem depender das vozes instaladas no Mac."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from controles_curtos import FRASES, avaliar, gerar


class ControlesCurtos(unittest.TestCase):
    def test_ruidos_reproduziveis_e_falas_separadas_dos_controles(self):
        with TemporaryDirectory() as tmp, patch("controles_curtos.subprocess.run") as rodar:
            import wave

            def simular_voz(comando, **opcoes):
                if comando[0] == "afconvert":
                    arquivo = comando[-1]
                    valor = 4000 + int(arquivo.stem)
                    with wave.open(str(arquivo), "wb") as wav:
                        wav.setparams((1, 2, 16000, 0, "NONE", ""))
                        wav.writeframes(valor.to_bytes(2, "little") * 16000)

            rodar.side_effect = simular_voz
            lote = gerar(Path(tmp))
            self.assertEqual(len(lote), 32)
            self.assertEqual([ref for _, ref, _ in lote if ref], list(FRASES))
            self.assertEqual(lote, gerar(Path(tmp)))

            rodar.side_effect = None
            linhas = [dict(arquivo=str(p), texto=ref) for p, ref, _ in lote]
            linhas[0]["texto"] = "Fala inventada"
            linhas[-1]["texto"] = ""
            rodar.return_value.stdout = "\n".join(map(json.dumps, linhas))
            self.assertEqual(avaliar("avaliar", "modelo", lote), dict(
                falsos_positivos=["silencio01"], falas_vazias=["fala16"],
                frases_corretas=15, erros=3, palavras=53))
            rodar.return_value.stdout = "\n".join(map(json.dumps, reversed(linhas)))
            with self.assertRaisesRegex(ValueError, "ordem"):
                avaliar("avaliar", "modelo", lote)
