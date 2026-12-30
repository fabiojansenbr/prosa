"""Verifica o registro da bandeja no barramento privado do Sway de teste."""
from pathlib import Path
import threading

from gi.repository import Gio, GLib

import teste as t

nome = "org.kde.StatusNotifierWatcher"
interface = Gio.DBusNodeInfo.new_for_xml("""
<node>
  <interface name="org.kde.StatusNotifierWatcher">
    <method name="RegisterStatusNotifierItem"><arg type="s" direction="in"/></method>
    <property name="IsStatusNotifierHostRegistered" type="b" access="read"/>
    <property name="RegisteredStatusNotifierItems" type="as" access="read"/>
    <property name="ProtocolVersion" type="i" access="read"/>
  </interface>
</node>
""")
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
registros = []
log = Path(t.log.name)


def dbus(metodo, entrada, retorno, *args):
    resposta = bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus",
                             "org.freedesktop.DBus", metodo, GLib.Variant(entrada, args),
                             GLib.VariantType.new(retorno), Gio.DBusCallFlags.NONE, 2000, None)
    return resposta.unpack()[0]


def registrar(conexao, origem, caminho, contrato, metodo, parametros, chamada):
    pid = dbus("GetConnectionUnixProcessID", "(s)", "(u)", origem)
    registros.append((pid, parametros.unpack()[0]))
    chamada.return_value(GLib.Variant("()", ()))


def propriedade(conexao, origem, caminho, contrato, chave):
    return {
        "IsStatusNotifierHostRegistered": GLib.Variant("b", True),
        "ProtocolVersion": GLib.Variant("i", 0),
        "RegisteredStatusNotifierItems": GLib.Variant("as", [item for _, item in registros]),
    }[chave]


def ciclo(observador):
    t.exigir(dbus("NameHasOwner", "(s)", "(b)", nome) == observador, "barramento inesperado")
    inicio = log.stat().st_size
    try:
        t.abrir("ausente")
        pid = t.app.pid
        if observador:
            t.esperar(lambda: any(origem == pid and item for origem, item in registros), 5)
        # Dar tempo ao fallback assíncrono, mesmo sem o serviço de bandeja.
        t.pausa(1.3)
    finally:
        t.fechar()
    avisos = log.read_bytes()[inicio:].count(b"gtk_widget_get_scale_factor: assertion")
    t.registrar(observador=observador, avisos_escala=avisos, registros=len(registros))
    if observador:
        t.exigir(avisos == 0, "aviso de escala com o serviço de bandeja ativo")


t.registrar(etapa="bandeja")
t.caso("sem-observador", ciclo, False)
objeto = bus.register_object("/StatusNotifierWatcher", interface.interfaces[0], registrar, propriedade, None)
# DO_NOT_QUEUE. O teste só pode ocupar um nome livre no barramento descartável.
t.exigir(dbus("RequestName", "(su)", "(u)", nome, 4) == 1, "observador já em uso")
loop = GLib.MainLoop()
thread = threading.Thread(target=loop.run, daemon=True)
thread.start()
try:
    t.caso("com-observador", ciclo, True)
finally:
    GLib.idle_add(loop.quit)
    thread.join(timeout=3)
    bus.unregister_object(objeto)
    dbus("ReleaseName", "(s)", "(u)", nome)
raise SystemExit(bool(t.falhas))
