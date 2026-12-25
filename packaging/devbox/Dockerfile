# Ambiente Arch (o mesmo userland do Omarchy) para compilar e testar o Prosa em Wayland.
FROM menci/archlinuxarm:latest
RUN pacman -Syu --noconfirm --disable-sandbox && \
    pacman -S --noconfirm --needed --disable-sandbox \
      base-devel rust clang cmake shaderc spirv-headers vulkan-headers git nodejs npm \
      webkit2gtk-4.1 gtk3 gtk-layer-shell libappindicator-gtk3 librsvg alsa-lib openssl \
      hyprland foot grim wtype wl-clipboard jq \
      pipewire pipewire-pulse pipewire-alsa wireplumber libpulse \
      dbus xorg-xwayland mesa ttf-dejavu espeak-ng && \
    pacman -Scc --noconfirm --disable-sandbox
RUN useradd -m dev
ENV CARGO_TARGET_DIR=/target
WORKDIR /work
