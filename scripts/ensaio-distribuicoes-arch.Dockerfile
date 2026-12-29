# Preparação com rede, sem contexto de build nem arquivos de distribuição.
FROM archlinux:base-devel
# O isolamento interno do pacman não funciona no contêiner emulado.
RUN sed -i '/^\[options\]/a DisableSandbox' /etc/pacman.conf && \
    pacman -Syu --noconfirm --needed alsa-lib dbus desktop-file-utils gtk-layer-shell gtk3 \
        hicolor-icon-theme libayatana-appindicator webkit2gtk-4.1 wl-clipboard xdg-utils && \
    pacman -Scc --noconfirm
