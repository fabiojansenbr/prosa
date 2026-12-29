"""Cada alteração reflete o conteúdo efetivo de uma entrada GTK 4."""
import gi
import os
from pathlib import Path

gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib

janela = Gtk.Window(title="Destino GTK")
corpo = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
janela.set_child(corpo)


def entrada(arquivo):
    campo = Gtk.Entry()
    corpo.append(campo)
    if os.environ.get("ETAPA") == "latencia":
        from latencia import registrar_edicao
        campo.connect("changed", registrar_edicao, Path(arquivo))
    else:
        campo.connect("changed", lambda e: Path(arquivo).write_text(e.get_text()))
    foco = Gtk.EventControllerFocus()
    foco.connect("enter", lambda _: Path("campo.txt").write_text(arquivo))
    campo.add_controller(foco)
    if os.environ.get("ETAPA") in ("comandos", "protecao"):
        from comandos_locais import publicar_selecao

        def atualizar(*_):
            publicar_selecao(campo, foco, Path(arquivo).with_suffix(".json"))

        campo.connect("notify::cursor-position", atualizar)
        campo.connect("notify::selection-bound", atualizar)
        foco.connect("notify::contains-focus", atualizar)
        atualizar()
    return campo


campo = entrada("gtk.txt")
if os.environ.get("ETAPA") == "comandos":
    # Um texto igual em outra entrada exige que o Prosa confira a identidade do campo.
    campo.set_text("Vou hoje")
    outro = entrada("gtk2.txt")
    outro.set_text("Vou hoje")
elif os.environ.get("ETAPA") == "protecao":
    campo.set_text("Ação 🍋 hoje")
    senha = Gtk.PasswordEntry()
    corpo.append(senha)
    # Só registrar a ocorrência de alterações. Nunca consultar o conteúdo.
    senha.connect("changed", lambda _: Path("senha-alterada").touch())
    foco_senha = Gtk.EventControllerFocus()
    foco_senha.connect("enter", lambda _: Path("campo.txt").write_text("senha"))
    foco_senha.connect("leave", lambda _: Path("campo.txt").write_text(""))
    senha.add_controller(foco_senha)
janela.present()
campo.grab_focus()
GLib.MainLoop().run()
