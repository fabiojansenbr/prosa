"""Medições da etapa de comandos no ambiente de teste."""
import json
from pathlib import Path
import time


def publicar_selecao(campo, foco, arquivo):
    # GtkEditable mede os dois extremos em caracteres, inclusive na seleção inversa.
    cursor = campo.get_position()
    inicio, fim = campo.get_selection_bounds() or (cursor, cursor)
    dados = dict(foco=foco.get_property("contains-focus"), cursor=cursor,
                 inicio=inicio, fim=fim)
    temporario = arquivo.with_suffix(".tmp")
    temporario.write_text(json.dumps(dados))
    temporario.replace(arquivo)


def selecoes(pasta=Path(".")):
    def ler(nome):
        try:
            return json.loads((pasta / nome).read_text())
        except (OSError, ValueError):
            return None

    return [ler("gtk.json"), ler("gtk2.json")]


def motivo_recusa(erro):
    # Não reproduzir mensagens que possam conter dados do destino.
    if "mantenha a mesma seleção e janela" in (erro or ""):
        return "campo ou seleção não confirmados"
    if "campo em foco fora do terminal" in (erro or ""):
        return "destino do atalho não confirmado"
    return "comando recusado"


def acompanhar_parada(esperar, fase, registrar, audio, troca, primeira):
    # Do retorno de stop à observação de idle. A escrita no GTK é conferida depois.
    ultima = None

    def ocioso():
        nonlocal ultima
        ultima = fase()
        return ultima == "idle"

    inicio = time.monotonic_ns()
    try:
        esperar(ocioso, 45)
    finally:
        # Reaproveitar a última leitura, inclusive antes de cancelar por timeout.
        duracao = time.monotonic_ns() - inicio
        registrar(espera_comando=audio, troca=troca, primeira_tentativa=primeira,
                  apos_stop_ms=duracao / 1_000_000, ultima_fase=ultima)


def conferir_edicao(caso, comando_local, registrar):
    if caso("editar", comando_local, "editar", "Vou amanhã", primeira=True):
        caso("desfazer", comando_local, "desfazer", "Vou hoje")
    else:
        # A falha de editar já determina a saída da suíte.
        registrar(caso="desfazer", passou=False, executado=False, dependencia="editar",
                  motivo="não executado porque editar falhou")
