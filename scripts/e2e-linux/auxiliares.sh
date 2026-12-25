#!/bin/bash
set -eu
pasta=/src/scripts/e2e-linux
gcc -shared -fPIC -o espera.so "$pasta/espera.c" -ldl
xml=$(find "$HOME/.cargo/registry/src" -name wlr-virtual-pointer-unstable-v1.xml -print -quit)
wayland-scanner client-header "$xml" ponteiro.h
wayland-scanner private-code "$xml" ponteiro.c
gcc -I. -o clique "$pasta/clique.c" ponteiro.c -lwayland-client
