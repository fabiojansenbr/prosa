ARG BASE=prosa-sway-x86:local
FROM ${BASE}
RUN pacman -R --noconfirm pipewire-pulse && \
    pacman -Syu --noconfirm pulseaudio && pacman -Scc --noconfirm
