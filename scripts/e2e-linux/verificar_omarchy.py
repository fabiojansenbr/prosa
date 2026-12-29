"""Recalcula os resultados do ensaio 025 sem publicar áudio nem transcrições.

    python3 scripts/e2e-linux/verificar_omarchy.py docs/evidencias/025-omarchy*.json

O código de saída indica integridade. A meta de latência aparece em cada
resultado. Sem --pacote ou --jsonl, só se verifica o formato dos respectivos
hashes. Para conferir as tentativas e recalcular os erros do texto bruto,
use --manifesto curtos.json --jsonl base=resultados.jsonl. Repita --jsonl
por modelo. Os demais usam as contagens do arquivo de evidências.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import random
import re
import runpy

from latencia import resumo


# Pares [id, palavras] dos 39 originais em três passagens com semente 42.
# A mesma assinatura vale para todos os modelos, pacotes e dispositivos.
LOTE = "8a6ab98749e66d6a5e4c409f8941b611212a8c9f787166786187655b43cecf07"


def conferir_hash(valor, arquivo=None):
    if not isinstance(valor, str) or not re.fullmatch("[0-9a-f]{64}", valor):
        raise ValueError("SHA-256 inválido")
    if arquivo is not None:
        dados = arquivo.read_bytes()
        if sha256(dados).hexdigest() != valor:
            raise ValueError(f"SHA-256 divergente em {arquivo}")
        return dados


def indicadores(tempos, erros, palavras):
    geral = resumo(tempos)
    entregas = [t for t in tempos if t is not None]
    validos = resumo(entregas) if entregas else {}
    # Uma falha na colagem pode ter texto bruto correto. Não inferir o
    # conteúdo reconhecido a partir do tempo de entrega.
    if any(type(e) is not int or e < 0 for e in erros):
        raise ValueError("Contagem de erros inválida")
    corretas_no_prazo = sum(t is not None and t <= 300_000_000 and e == 0
                            for t, e in zip(tempos, erros, strict=True))
    return dict(**geral, mediana_entregas_ms=validos.get("mediana_ms"),
                p95_entregas_ms=validos.get("p95_ms"),
                meta_300_ms=geral["p95_ms"] is not None and geral["p95_ms"] <= 300,
                palavras=palavras, erros=sum(erros), wer=round(100 * sum(erros) / palavras, 2),
                frases_corretas=erros.count(0), corretas_ate_300_ms=corretas_no_prazo)


def sequencia(manifesto, palavras):
    clipes = json.loads(manifesto.read_bytes(), object_pairs_hook=sem_duplicatas)
    if not isinstance(clipes, list) or len(clipes) != 39:
        raise ValueError("Esperadas 39 amostras no manifesto")
    for c in clipes:
        if not isinstance(c, dict) or not isinstance(c.get("referencia"), str):
            raise ValueError("Referência ausente no manifesto")
        conferir_hash(c.get("sha256"))
    if len({c["sha256"] for c in clipes}) != len(clipes):
        raise ValueError("Áudio duplicado no manifesto")
    ordem = random.Random(42)
    indices = list(range(len(clipes)))
    for rodada in range(1, 4):
        ordem.shuffle(indices)
        for i in indices:
            ref = clipes[i]["referencia"]
            yield f"latencia-{rodada}-amostra{i}", clipes[i].get("id"), len(palavras(ref)), ref


def historico(teste, nome, anterior, sucesso, monotono=False):
    item = teste.get("item")
    if not isinstance(item, dict) or not isinstance(item.get("raw"), str):
        raise ValueError(f"{nome} sem histórico bruto para calcular os erros")
    if (type(item.get("id")) is not int or item["id"] <= anterior
            or item.get("app") != "gtk application" or item.get("failed") not in (0, 1)):
        raise ValueError(f"Histórico inválido ou repetido em {nome}")
    escrita = (not item["failed"] and item["raw"] and isinstance(item.get("text"), str)
               and item["text"] and teste.get("colado") == item["text"])
    if sucesso:
        if not escrita or type(teste.get("ms")) is not int or teste["ms"] < 0:
            raise ValueError(f"Entrega diferente do histórico em {nome}")
    else:
        # No GTK, o sinal pode chegar com marca inválida. O caso falha,
        # mas a transcrição permanece disponível na linha de teste.
        if ("ms" not in teste or teste["ms"] is not None
                or (teste.get("colado") != "" and not (monotono and escrita))):
            raise ValueError(f"Falha com escrita inconsistente em {nome}")
        # Não imputar omissões a uma gravação que nem chegou ao reconhecimento.
        if not item["raw"] and not (item["failed"] and item.get("error") == "Não ouvi nenhuma fala"):
            raise ValueError(f"{nome} sem reconhecimento verificável")
    return item


def conferir_log(conteudo, modelo, plano, campos, erros):
    eventos = {"etapa", "inicio", "relogio", "teste", "caso", "medicao", "latencia"}
    linhas = [json.loads(linha, object_pairs_hook=sem_duplicatas)
              for linha in conteudo.splitlines()]
    if any(not isinstance(e, dict) or len(eventos.intersection(e)) != 1 for e in linhas):
        raise ValueError("Evento ambíguo ou desconhecido no JSONL")
    registros = iter(linhas)

    def ler(tipo, nome=None):
        evento = next(registros, None)
        if evento is None:
            raise ValueError(f"JSONL incompleto em {nome or tipo}")
        if tipo not in evento:
            if tipo == "teste" and evento.get("caso") == nome:
                raise ValueError(f"{nome} sem teste e sem bruto para calcular os erros")
            raise ValueError(f"Evento inesperado em {nome or tipo}")
        if nome is not None and evento[tipo] != nome:
            raise ValueError(f"Tentativa ausente, repetida ou fora de ordem em {nome}")
        return evento

    cabecalho = ler("etapa", "latencia")
    motor = "large-v3-turbo" if modelo == "preciso" else modelo
    clipes = {f"amostra{i}": [f"amostra{i}"] for i in range(39)}
    if cabecalho.get("modelo") != motor + "-q8_0" or cabecalho.get("clipes") != clipes:
        raise ValueError("Modelo ou clipes divergentes no JSONL")
    ler("inicio", "normal")
    relogio = "time_ns"
    if len(linhas) > 2 and "relogio" in linhas[2]:
        relogio = "monotonic_ns"
        if ler("relogio", relogio).get("evento") != "Gtk.Entry::changed":
            raise ValueError("Evento GTK incompatível no JSONL")
    primeiro = ler("teste", "aquecimento")
    anterior = historico(primeiro, "aquecimento", 0, True)["id"]
    tempos = campos[f"tempo_{modelo}_ns"]
    for pos, (nome, amostra, n, ref) in enumerate(plano):
        if (amostra, n) != (campos["id"][pos], campos["palavras"][pos]):
            raise ValueError(f"Manifesto divergente em {nome}")
        teste = ler("teste", nome)
        caso = ler("caso", nome)
        medicao = ler("medicao", nome)
        ns = tempos[pos]
        sucesso = ns is not None
        if (caso.get("passou") is not sucesso or "ns" not in medicao
                or type(medicao["ns"]) is not type(ns) or medicao["ns"] != ns):
            raise ValueError(f"Medição divergente em {nome}")
        item = historico(teste, nome, anterior, sucesso, relogio == "monotonic_ns")
        anterior = item["id"]
        if ns is not None and teste["ms"] != round(ns / 1e6):
            raise ValueError(f"Tempo divergente em {nome}")
        if erros(ref, item["raw"]) != campos[f"erros_{modelo}"][pos]:
            raise ValueError(f"Erros do bruto divergentes em {nome}")
    if ler("latencia")["latencia"] != resumo(tempos) or next(registros, None) is not None:
        raise ValueError("Resumo divergente ou eventos extras no JSONL")
    return relogio


def verificar(dados, pacote=None, jsonl=None, manifesto=None):
    if (not isinstance(dados, dict) or not isinstance(dados.get("plataforma"), str)
            or not dados["plataforma"].strip()):
        raise ValueError("Plataforma ausente")
    conferir_hash(dados.get("pacote_sha256"), pacote)
    hashes = dados.get("sha256_jsonl")
    if not isinstance(hashes, dict) or not hashes:
        raise ValueError("Faltam os hashes dos modelos")
    arquivos = jsonl or {}
    if manifesto and not arquivos:
        raise ValueError("--manifesto requer pelo menos um --jsonl")
    if arquivos.keys() - hashes.keys():
        raise ValueError("JSONL de modelo ausente na série")
    esperadas = ["id", "palavras"]
    logs = {}
    for modelo, valor in hashes.items():
        if not re.fullmatch(r"[a-zA-Z0-9._-]+", modelo):
            raise ValueError("Modelo inválido")
        logs[modelo] = conferir_hash(valor, arquivos.get(modelo))
        esperadas.extend([f"tempo_{modelo}_ns", f"erros_{modelo}"])
    colunas = dados.get("colunas")
    if (not isinstance(colunas, list) or colunas[:2] != esperadas[:2]
            or not all(isinstance(c, str) for c in colunas)
            or sorted(colunas) != sorted(esperadas)):
        raise ValueError("Colunas incompatíveis com os modelos")
    linhas = dados.get("registros")
    if not isinstance(linhas, list) or len(linhas) != 117 or any(
            not isinstance(row, list) or len(row) != len(colunas) for row in linhas):
        raise ValueError("Esperados 117 registros completos")
    pares = json.dumps([row[:2] for row in linhas], separators=(",", ":")).encode()
    if sha256(pares).hexdigest() != LOTE:
        raise ValueError("Amostras, ordem ou palavras divergentes do lote 025")
    campos = dict(zip(colunas, zip(*linhas)))
    palavras = sum(campos["palavras"])
    resultados = {m: indicadores(campos[f"tempo_{m}_ns"], campos[f"erros_{m}"], palavras)
                  for m in hashes}
    if manifesto:
        avaliador = runpy.run_path(str(Path(__file__).resolve().parents[1] / "avaliar-precisao.py"))
        plano = list(sequencia(manifesto, avaliador["words"]))
        for m in arquivos:
            resultados[m]["relogio"] = conferir_log(logs[m], m, plano, campos, avaliador["errors"])
    return resultados


def sem_duplicatas(pares):
    obj = dict(pares)
    if len(obj) != len(pares):
        raise ValueError("Chave duplicada")
    return obj


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("series", type=Path, nargs="+")
    parser.add_argument("--pacote", type=Path)
    parser.add_argument("--jsonl", action="append", default=[], metavar="MODELO=ARQUIVO")
    parser.add_argument("--manifesto", type=Path, metavar="curtos.json")
    args = parser.parse_args()
    try:
        arquivos = sem_duplicatas([s.split("=", 1) for s in args.jsonl])
        logs = {m: Path(p) for m, p in arquivos.items()}
        saida = {}
        for serie in args.series:
            dados = json.loads(serie.read_text(), object_pairs_hook=sem_duplicatas)
            saida[str(serie)] = verificar(dados, args.pacote, logs, args.manifesto)
        print(json.dumps(saida, ensure_ascii=False, indent=2))
    except (OSError, ValueError) as e:
        parser.error(str(e))
