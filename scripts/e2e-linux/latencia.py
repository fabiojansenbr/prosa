"""Preparação e resumo de ditados curtos em ambiente descartável."""
from hashlib import sha256
import json
from pathlib import Path
import sys
import time
import wave


def registrar_edicao(campo, arquivo):
    """Callback de changed. Cronometra antes de ler o campo e de gravar em disco."""
    instante = time.monotonic_ns()
    conteudo = campo.get_text().encode()
    # Publicar a marca antes do texto que acorda o leitor. O resumo vincula
    # o instante ao campo inteiro, inclusive se houver várias edições seguidas.
    marca = arquivo.with_suffix(".evento")
    temporario = marca.with_suffix(".tmp")
    temporario.write_text(json.dumps([instante, sha256(conteudo).hexdigest()]))
    temporario.replace(marca)
    arquivo.write_bytes(conteudo)


def tempo_edicao(arquivo, parada, esperado):
    instante, assinatura = json.loads(arquivo.with_suffix(".evento").read_text())
    if type(instante) is not int or not parada <= instante <= time.monotonic_ns():
        raise ValueError("Evento GTK fora do intervalo da tentativa")
    if assinatura != sha256(esperado).hexdigest() or arquivo.read_bytes() != esperado:
        raise ValueError("Evento GTK diferente da colagem esperada")
    return instante - parada


def preparar(manifesto, destino):
    """Copiar apenas PCM verificado e referências, sem caminhos do host."""
    destino.mkdir()
    casos = []
    for c in json.loads(manifesto.read_text()):
        if c["tipo"] != "original" or c["grupo"] == "controle":
            continue
        caminho = Path(c["arquivo"])
        if sha256(caminho.read_bytes()).hexdigest() != c["sha256"]:
            raise ValueError(f'Arquivo alterado em {c["id"]}')
        with wave.open(str(caminho)) as wav:
            if wav.getparams()[:3] != (1, 2, 16000) or not wav.getnframes():
                raise ValueError(f'Formato inválido em {c["id"]}')
            if wav.getnframes() > 80000:
                continue
            if len(wav.readframes(wav.getnframes())) != wav.getnframes() * 2:
                raise ValueError(f'PCM incompleto em {c["id"]}')
        (destino / f"amostra{len(casos)}.wav").write_bytes(caminho.read_bytes())
        casos.append({k: c[k] for k in ("id", "grupo", "referencia", "sha256")})
    if not casos or len({c["sha256"] for c in casos}) != len(casos):
        raise ValueError("Seleção vazia ou com áudio repetido")
    (destino / "curtos.json").write_text(json.dumps(casos, ensure_ascii=False, indent=2))
    print("Áudios originais de até 5 s", len(casos))


def resumo(tempos):
    # Um erro de entrega ocupa uma posição no fim da distribuição.
    # Assim, perder os ditados lentos não melhora o percentil.
    n = len(tempos)
    validos = [t for t in tempos if t is not None]
    if not n or any(type(t) is not int or t < 0 for t in validos):
        raise ValueError("Medição vazia ou tempo inválido")
    validos.sort()

    def percentil(p):
        pos = (p * n + 99) // 100
        return validos[pos - 1] / 1e6 if pos <= len(validos) else None

    return dict(tentativas=n, entregas=len(validos), falhas=n-len(validos),
                ate_300_ms=sum(t <= 300_000_000 for t in validos),
                mediana_ms=percentil(50), p95_ms=percentil(95))


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("Uso: python3 latencia.py casos.json NOVA_PASTA")
    preparar(Path(sys.argv[1]), Path(sys.argv[2]))
