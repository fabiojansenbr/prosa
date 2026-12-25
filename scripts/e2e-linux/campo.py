"""Cada alteração reflete o conteúdo efetivo de uma entrada GTK 4."""
import gi
from pathlib import Path

gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib

janela = Gtk.Window(title="Destino GTK")
campo = Gtk.Entry()
janela.set_child(campo)
campo.connect("changed", lambda e: Path("gtk.txt").write_text(e.get_text()))
janela.present()
campo.grab_focus()
GLib.MainLoop().run()
