# Imagem x86_64 descartável para exercitar o pacote do Arch no Sway.
FROM archlinux:base-devel
RUN sed -i '/^\[options\]/a DisableSandbox' /etc/pacman.conf && \
    pacman -Syu --needed --noconfirm alsa-lib dbus gtk-layer-shell gtk3 \
      hicolor-icon-theme libayatana-appindicator webkit2gtk-4.1 wl-clipboard xdg-utils \
      sway gtk4 python-gobject vulkan-icd-loader foot grim wtype jq \
      pipewire pipewire-pulse pipewire-alsa wireplumber libpulse mesa ttf-dejavu && \
    pacman -Scc --noconfirm
RUN useradd -m dev && mkdir -p /work /target/release && chown dev /work && \
    if getcap /usr/bin/sway | grep -q cap_; then setcap -r /usr/bin/sway; fi
WORKDIR /work
