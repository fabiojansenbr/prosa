#!/bin/bash
set -eu
export XDG_RUNTIME_DIR=$(mktemp -d)
export WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1
# WEBKIT_DISABLE_DMABUF_RENDERER fica de fora: com ela o WebKit só redesenha na faixa o que mudou.
export LIBGL_ALWAYS_SOFTWARE=1
export WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1 GDK_BACKEND=wayland
export PROSA_HOME=/work/perfil PROSA_HIDDEN=1 OMP_NUM_THREADS=2
mkdir -p saida "$PROSA_HOME/modelos"
exec >>saida/sessao.log 2>&1
printf 'output * mode 1280x800\nfocus_follows_mouse no\nxwayland disable\n' > sway.conf
sway -c "$PWD/sway.conf" &
pipewire &
wireplumber &
pipewire-pulse &
for i in {1..100}; do
    if test -S "$XDG_RUNTIME_DIR/wayland-1" && pactl info >/dev/null; then break; fi
    sleep .1
done
export WAYLAND_DISPLAY=wayland-1
export SWAYSOCK=$(echo "$XDG_RUNTIME_DIR"/sway-ipc.*.sock)
swaymsg -t get_outputs
pactl load-module module-null-sink sink_name=microfone
pactl load-module module-remap-source master=microfone.monitor source_name=entrada
sleep .5
pactl set-default-source entrada
test "$(pactl get-default-source)" = entrada
pactl list sources short
# Mantém um teclado no assento mesmo entre duas chamadas de wtype.
wtype -s 3600000 &
sleep .3
foot sh -c 'stty raw -echo; exec cat >> /work/foot.txt' &
python /src/scripts/e2e-linux/campo.py &
for i in {1..150}; do
    swaymsg -t get_tree -r | grep -q 'Destino GTK' && break
    sleep .1
done
swaymsg '[title="Destino GTK"] focus'
wtype -s 150 -k End
env | grep -E '^(XDG_RUNTIME_DIR|WAYLAND_DISPLAY|SWAYSOCK|DBUS_SESSION_BUS_ADDRESS|PROSA_HOME|PROSA_HIDDEN|WEBKIT_.*|LIBGL_.*|GDK_BACKEND|OMP_NUM_THREADS)=' > ambiente
exec sleep infinity
