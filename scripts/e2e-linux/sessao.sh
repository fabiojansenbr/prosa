#!/bin/bash
set -eu
XDG_RUNTIME_DIR=$(mktemp -d)
export XDG_RUNTIME_DIR
export WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1
# WEBKIT_DISABLE_DMABUF_RENDERER fica de fora: com ela o WebKit só redesenha na faixa o que mudou.
export LIBGL_ALWAYS_SOFTWARE=1
export WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1 GDK_BACKEND=wayland
export PROSA_HOME=/work/perfil PROSA_HIDDEN=1 OMP_NUM_THREADS=2
mkdir -p saida "$PROSA_HOME/modelos"
exec >>saida/sessao.log 2>&1
printf 'output * mode 1280x800\nfocus_follows_mouse no\nxwayland disable\n' > sway.conf
sway -c "$PWD/sway.conf" &
if command -v pipewire-pulse >/dev/null; then
    pipewire &
    # O WirePlumber encerra se tentar conectar antes de o servidor abrir o socket.
    for _ in {1..100}; do
        if [[ -S $XDG_RUNTIME_DIR/pipewire-0 ]]; then break; fi
        sleep .1
    done
    test -S "$XDG_RUNTIME_DIR/pipewire-0"
    wireplumber &
    pipewire-pulse &
else
    pulseaudio --exit-idle-time=-1 --daemonize=no &
fi
for _ in {1..100}; do
    if test -S "$XDG_RUNTIME_DIR/wayland-1" && pactl info >/dev/null; then break; fi
    sleep .1
done
export WAYLAND_DISPLAY=wayland-1
sockets=("$XDG_RUNTIME_DIR"/sway-ipc.*.sock)
[[ ${#sockets[@]} == 1 && -S ${sockets[0]} ]] || exit 1
export SWAYSOCK="${sockets[0]}"
swaymsg -t get_outputs
pactl load-module module-null-sink sink_name=microfone
pactl load-module module-remap-source master=microfone.monitor source_name=entrada
# Sob carga, o PipeWire pode aceitar os módulos antes de poder selecioná-los.
for _ in {1..100}; do
    if pactl set-default-sink microfone && pactl set-default-source entrada &&
       [[ $(pactl get-default-sink) == microfone && $(pactl get-default-source) == entrada ]]; then
        break
    fi
    sleep .1
done
test "$(pactl get-default-sink)" = microfone
test "$(pactl get-default-source)" = entrada
LC_ALL=C pactl info | grep -E '^(Server Name|Server Version|Default Sample Specification):'
pactl list sources short
# Mantém um teclado no assento mesmo entre duas chamadas de wtype.
wtype -s 3600000 &
sleep .3
foot sh -c 'stty raw -echo; exec cat >> /work/foot.txt' &
GTK_A11Y=atspi python /src/scripts/e2e-linux/campo.py &
for _ in {1..150}; do
    swaymsg -t get_tree -r | grep -q 'Destino GTK' && break
    sleep .1
done
swaymsg '[title="Destino GTK"] focus'
wtype -s 150 -k End
env | grep -E '^(XDG_RUNTIME_DIR|WAYLAND_DISPLAY|SWAYSOCK|DBUS_SESSION_BUS_ADDRESS|PROSA_HOME|PROSA_HIDDEN|WEBKIT_.*|LIBGL_.*|GDK_BACKEND|OMP_NUM_THREADS)=' > ambiente
exec sleep infinity
