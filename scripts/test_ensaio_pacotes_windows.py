"""Exercita o formato do desinstalador com bytes sintéticos, sem precisar dos NSIS."""
from pathlib import Path
import runpy
import struct
import unittest
import zlib


uninstaller = runpy.run_path(Path(__file__).with_name("ensaio-pacotes-windows.py"))["uninstaller"]


class Desinstalador(unittest.TestCase):
    stub = b"MZ" + bytes(510) + b"........"
    icons = struct.pack("<II", 2, 517) + b"cd" + struct.pack("<II", 2, 512) + b"ab" + bytes(4)
    expected = stub[:512] + b"ab...cd.abc"
    payload = b"abc" + struct.pack("<I", zlib.crc32(expected[512:]))

    def test_aplica_icones_pelo_deslocamento_e_confere_crc(self):
        self.assertEqual(uninstaller(self.stub, self.icons, self.payload), self.expected + self.payload[-4:])
        with self.assertRaisesRegex(ValueError, "CRC"):
            uninstaller(self.stub, self.icons, b"x" + self.payload[1:])

    def test_recusa_tabela_incompleta_excedente_ou_fora_do_iniciador(self):
        for tabela in (self.icons[:-1], self.icons + b"x", self.icons[:9],
                       struct.pack("<II", 2, len(self.stub) - 1) + b"ab" + bytes(4)):
            with self.subTest(tabela=tabela), self.assertRaises(ValueError):
                uninstaller(self.stub, tabela, self.payload)
