#!/usr/bin/env python3
"""Confere os NSIS locais da série 0.3 e prepara uma pasta para o Windows Sandbox."""
import argparse
import hashlib
import json
import lzma
from pathlib import Path
import struct
import subprocess
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET
import zlib

ROOT = Path(__file__).resolve().parents[1]
NSIS = b"\xef\xbe\xad\xdeNullsoftInst"
# Publicações conferidas contra a chave do atualizador no tauri.conf.json.
RELEASES = {
    "0.3.0": "b5a688bd1a39f45aee1ff12f7516b0695959f7c6f2bdcae5cf120109f5de17a7",
    "0.3.1": "7f32f13403070850d588a3c8fba28b47a601365402f9e71d6ed3d7788be9a03e",
}
LICENSES = {
    "licencas/Prosa.txt": "LICENSE",
    "licencas/Terceiros.txt": "LICENCAS-DE-TERCEIROS.txt",
    "licencas/whisper.cpp.txt": "crates/prosa-local/vendor/whisper.cpp/LICENSE",
}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def uninstaller(stub, icons, payload):
    """Reproduz a escrita do uninstall.exe dos dois NSIS previamente conferidos."""
    # O NSIS reutiliza o iniciador do instalador, substituindo os ícones.
    image = bytearray(stub)
    pos = 0
    while pos + 4 <= len(icons):
        size, = struct.unpack_from("<I", icons, pos)
        pos += 4
        if not size:
            if pos != len(icons):
                raise ValueError("Dados após o fim da tabela de ícones NSIS")
            break
        if pos + 4 + size > len(icons):
            raise ValueError("Ícone NSIS truncado")
        offset, = struct.unpack_from("<I", icons, pos)
        pos += 4
        if offset + size > len(image):
            raise ValueError("Ícone fora do iniciador NSIS")
        image[offset:offset + size] = icons[pos:pos + size]
        pos += size
    else:
        raise ValueError("Tabela de ícones NSIS sem terminador")
    image.extend(payload)
    # O CRC embutido cobre o arquivo a partir do segundo setor de 512 bytes.
    if zlib.crc32(image[512:-4]) != int.from_bytes(image[-4:], "little"):
        raise ValueError("CRC do desinstalador NSIS incorreto")
    return bytes(image)


def inspect(folder, version, fixtures=None):
    name = f"Prosa_{version}_x64-setup.exe"
    package = (folder / name).read_bytes()
    if digest(package) != RELEASES[version]:
        raise ValueError(f"SHA-256 incorreto para {name}")
    # Layout NSIS sólido LZMA dos dois instaladores conhecidos, sem executar o stub.
    header = package.index(NSIS) - 4
    start = header + 28
    if package[start:start + 5] != bytes.fromhex("5d00008000"):
        raise ValueError("Compressão NSIS inesperada")
    content = lzma.decompress(package[start + 5:-4], format=lzma.FORMAT_RAW, filters=[
        dict(id=lzma.FILTER_LZMA1, dict_size=8 << 20, lc=3, lp=0, pb=2)
    ])
    pos = 0
    files = {}
    previous = b""
    while pos < len(content):
        size, = struct.unpack_from("<I", content, pos)
        pos += 4
        block = content[pos:pos + size]
        if len(block) != size:
            raise ValueError("Bloco NSIS truncado")
        pos += size
        if block.startswith(b"MZ"):
            pe, = struct.unpack_from("<I", block, 60)
            if block[pe:pe + 6] == b"PE\0\0\x64\x86":
                if "prosa.exe" in files or f"FileVersion\0\0{version}\0".encode("utf-16le") not in block:
                    raise ValueError("Executável x64 ambíguo ou versão incorreta")
                files["prosa.exe"] = block
        elif block.startswith(b"\x01\0\0\0" + NSIS):
            if pos != len(content):
                raise ValueError("Posição inesperada do desinstalador NSIS")
            files["uninstall.exe"] = uninstaller(package[:header], previous, block)
        elif block.startswith((b"MIT License", b"Third-party")):
            for dest, src in LICENSES.items():
                if block == (ROOT / src).read_bytes():
                    files[dest] = block
        previous = block
    if set(files) != {"prosa.exe", "uninstall.exe", *LICENSES}:
        raise ValueError(f"Conteúdo incompleto em {name}")
    if fixtures:
        for dest, block in files.items():
            path = fixtures / version / dest
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(block)
    hashes = {dest: digest(block) for dest, block in files.items()}
    return package, dict(name=name, version=version, sha256=digest(package), files=hashes)


def prepare(rows, output):
    # Mapear apenas arquivos de teste, nunca a pasta de downloads ou o repositório.
    output.mkdir()
    inputs = output / "entradas"
    inputs.mkdir()
    for package, info in rows:
        (inputs / info["name"]).write_bytes(package)
    manifest = json.dumps([info for _, info in rows], indent=2).encode("utf-8")
    (inputs / "pacotes.json").write_bytes(manifest)
    # Vincula o roteiro às versões, instaladores e arquivos internos já conferidos.
    script = Path(__file__).with_suffix(".ps1").read_text(encoding="utf-8")
    marker = "__MANIFEST_SHA256__"
    if script.count(marker) != 1:
        raise ValueError("Modelo do ensaio sem marcador único da soma do manifesto")
    (inputs / "ensaio.ps1").write_text(script.replace(marker, digest(manifest)), encoding="utf-8")
    config = ET.Element("Configuration")
    for item in ("Networking", "ClipboardRedirection", "AudioInput", "VideoInput"):
        ET.SubElement(config, item).text = "Disable"
    folder = ET.SubElement(ET.SubElement(config, "MappedFolders"), "MappedFolder")
    ET.SubElement(folder, "HostFolder").text = str(inputs.resolve())
    ET.SubElement(folder, "SandboxFolder").text = r"C:\EnsaioProsa"
    ET.SubElement(folder, "ReadOnly").text = "true"
    ET.SubElement(ET.SubElement(config, "LogonCommand"), "Command").text = (
        r"powershell.exe -NoLogo -NoProfile -NoExit -File C:\EnsaioProsa\ensaio.ps1"
    )
    ET.indent(config)
    ET.ElementTree(config).write(output / "prosa.wsb", encoding="utf-8")


def run(args, fixtures=None):
    rows = [inspect(folder, v, fixtures) for folder, v in zip([args.anterior, args.atual], RELEASES)]
    for _, info in rows:
        print(info["name"], "prosa.exe x64", info["files"]["prosa.exe"],
              "uninstall.exe", info["files"]["uninstall.exe"], "e três licenças", flush=True)
    if fixtures:
        prepare(rows, fixtures / "validação & controle")
        subprocess.run(["pwsh", "-NonInteractive", "-NoProfile", "-File",
                        Path(__file__).with_name("ensaio-pacotes-windows-controles.ps1"), fixtures],
                       check=True)
    if args.sandbox:
        prepare(rows, args.sandbox)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("anterior", type=Path, help="pasta com o instalador 0.3.0")
    parser.add_argument("atual", type=Path, help="pasta com o instalador 0.3.1")
    parser.add_argument("--sandbox", type=Path, help="pasta nova para a configuração descartável")
    parser.add_argument("--controles", action="store_true",
                        help="testar os validadores com PowerShell 7 em pasta temporária, sem instalar")
    args = parser.parse_args()
    if args.controles:
        with TemporaryDirectory(prefix="prosa-ensaio-") as tmp:
            run(args, Path(tmp))
    else:
        run(args)
